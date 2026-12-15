use std::collections::{HashMap, HashSet};
use std::os::raw::c_void;
use std::sync::Mutex;

use qtbridge::qobject;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};

use windows::core::{PCWSTR, PWSTR, Result};

use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, QueryFullProcessImageNameW,
    GetSystemTimes, 
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, FILETIME, ERROR_NO_MORE_FILES};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, 
    PROCESSENTRY32W, TH32CS_SNAPPROCESS
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};

use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    FILE_ATTRIBUTE_NORMAL, FILE_FLAGS_AND_ATTRIBUTES
};

use windows::Win32::UI::Shell::{
    SHFILEINFOW, SHGetFileInfoW, 
    SHGFI_ICON, SHGFI_LARGEICON
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO, HICON};

use windows::Win32::Graphics::Gdi::{GetObjectW, GetDIBits, CreateCompatibleDC, DeleteDC, DeleteObject, 
    BITMAP, BITMAPINFO, BITMAPINFOHEADER, 
    BI_RGB, DIB_RGB_COLORS
};


#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessError {
    code: u8,
    message: String
}
/*Coduri
    1 - nu se pot afla global system times
    2 - nu se poate afla calea executabilului
    4 - nu se poate citi RAM total
*/

const MAX_ERRORS: usize = 64;
static ERRORS: Mutex<Vec<ProcessError>> = Mutex::new(Vec::new());


fn report_error(code: u8, message: String) {
    let error = ProcessError { code, message };
    let mut errors = ERRORS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    if errors.contains(&error) {
        return;
    }
    if errors.len() >= MAX_ERRORS {
        errors.remove(0);
    }
    errors.push(error);
}


const CREATION_TIME_UNKNOWN: u64 = u64::MAX;

#[derive(Debug)]
pub struct CachedProcess {
    pub pid: u32, pub parent_pid: u32,
    
    pub group: String,
    pub app_name: String,
    pub path: String,
    pub process_name: String,
    pub description: String,
    pub icon_source: String,
    
    pub creation_time: u64,
    pub prev_kernel_time: u64, pub prev_user_time: u64,

    pub cpu: f32, pub cpu_ratio: f32,
    pub ram_mb: f32, pub ram_ratio: f32,
    pub net_mbps: f32, pub net_ratio: f32,
}

impl Default for CachedProcess {
    fn default() -> Self {
        Self {
            pid: u32::MAX, parent_pid: 0,
            
            group: String::from("Background"),
            app_name: String::from(""),
            path: String::from(""),
            process_name: String::from(""),
            description: String::from(""),
            icon_source: String::from(""),
            
            creation_time: CREATION_TIME_UNKNOWN,
            prev_kernel_time: 0, prev_user_time: 0,
            
            cpu: 0.0, cpu_ratio: 0.0,
            ram_mb: 0.0, ram_ratio: 0.0,
            net_mbps: 0.0, net_ratio: 0.0
        }
    }
}

impl CachedProcess {
    fn is_same_process(&self, creation_time: u64, process_name: &str) -> bool {
        self.creation_time == creation_time && self.process_name == process_name
    }

    fn update_cpu(&mut self, times: ProcessTimes, delta_system: u64) {
        if delta_system > 0 { //se schimbă procesul
            let prev_proc = self.prev_kernel_time + self.prev_user_time;
            let curr_proc = times.kernel + times.user;
            let delta_proc = curr_proc.saturating_sub(prev_proc);

            let cpu_pct = (delta_proc as f32 / delta_system as f32) * 100.0;
            self.cpu = cpu_pct.clamp(0.0, 100.0);
            self.cpu_ratio = (self.cpu / 100.0).clamp(0.0, 1.0);
        }

        self.prev_kernel_time = times.kernel;
        self.prev_user_time = times.user;
    }

    fn update_memory(&mut self, usage: MemoryUsage) {
        self.ram_mb = usage.ram_mb;
        self.ram_ratio = usage.ram_ratio;
    }
}

pub struct ExeMetadata {
    pub description: String,
    pub icon_source: String,
}

struct SnapshotEntry {
    pid: u32,
    parent_pid: u32,
    process_name: String,
}

#[derive(Clone, Copy)]
struct ProcessTimes {
    creation: u64,
    kernel: u64,
    user: u64,
}

#[derive(Clone, Copy)]
struct MemoryUsage {
    ram_mb: f32,
    ram_ratio: f32,
}


enum RefreshSpeed {
    High,
    Medium,
    Low,
    Paused,
}

impl RefreshSpeed {
    fn from_label(label: &str) -> Self {
        match label {
            "High" => RefreshSpeed::High,
            "Medium" => RefreshSpeed::Medium,
            "Low" => RefreshSpeed::Low,
            "Paused" => RefreshSpeed::Paused,
            _ => RefreshSpeed::Medium,
        }
    }

    fn interval_ms(&self) -> Option<u16> {
        match self {
            RefreshSpeed::High => Some(400),
            RefreshSpeed::Medium => Some(1000),
            RefreshSpeed::Low => Some(3000),
            RefreshSpeed::Paused => None,
        }
    }
}

pub struct Processes {
    cache: HashMap<u32, CachedProcess>,       
    exe_cache: HashMap<String, ExeMetadata>,

    expanded_pids: HashSet<u32>,              
    prev_system_time: u64,                    

    search_filter: String,
    refresh_speed_ms: u16,
    paused: bool,
}

impl Default for Processes {
    fn default() -> Self {
        Self {
            cache: HashMap::new(),
            exe_cache: HashMap::new(),
            expanded_pids: HashSet::new(),
            prev_system_time: 0,

            search_filter: String::new(),
            refresh_speed_ms: 1000,
            paused: false,
        }
    }
}


fn utf16_slice_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct LangAndCodePage {
    language: u16,
    code_page: u16,
}


struct OwnedHandle(HANDLE);

impl OwnedHandle {
    fn get(&self) -> HANDLE {
        self.0
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}


fn snapshot_processes() -> Result<OwnedHandle> {
    unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.map(OwnedHandle)
}


fn read_snapshot() -> Result<Vec<SnapshotEntry>> {
    let snapshot = snapshot_processes()?;

    let mut process_entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };

    unsafe { Process32FirstW(snapshot.get(), &mut process_entry)?; }

    let mut entries = Vec::new();
    loop {
        entries.push(SnapshotEntry {
            pid: process_entry.th32ProcessID,
            parent_pid: process_entry.th32ParentProcessID,
            process_name: utf16_slice_to_string(&process_entry.szExeFile),
        });

        match unsafe { Process32NextW(snapshot.get(), &mut process_entry) } {
            Ok(()) => {}
            Err(e) if e.code() == ERROR_NO_MORE_FILES.to_hresult() => break, // final normal de listă
            Err(e) => return Err(e),
        }
    }

    Ok(entries)
}

fn read_system_time() -> u64 {
    let mut global_system_idle_time = FILETIME::default();
    let mut global_system_user_time = FILETIME::default();
    let mut global_system_kernel_time = FILETIME::default();

    let result = unsafe {
        GetSystemTimes(
            Some(&mut global_system_idle_time),
            Some(&mut global_system_kernel_time),
            Some(&mut global_system_user_time),
        )
    };

    if result.is_err() {
        report_error(1, String::from("Can't read global system times"));
        return 0;
    }

    filetime_to_u64(global_system_kernel_time) + filetime_to_u64(global_system_user_time)
}

fn read_total_physical_memory() -> u64 {
    let mut memory_status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };

    if unsafe { GlobalMemoryStatusEx(&mut memory_status) }.is_err() {
        report_error(4, String::from("Can't read global RAM usage"));
        return 0;
    }

    memory_status.ullTotalPhys
}

fn open_process(pid: u32) -> Option<OwnedHandle> {
    if pid == 0 {
        return None;
    }

    let handle = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
            false,
            pid,
        ).or_else(|_| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid))
    };

    handle.ok().map(OwnedHandle)
}

fn read_process_times(handle: HANDLE) -> Option<ProcessTimes> {
    let mut creation = FILETIME::default();
    let mut exit = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();

    unsafe {
        GetProcessTimes(
            handle,
            &mut creation,
            &mut exit,
            &mut kernel,
            &mut user,
        )
    }
    .ok()?;

    Some(ProcessTimes {
        creation: filetime_to_u64(creation),
        kernel: filetime_to_u64(kernel),
        user: filetime_to_u64(user),
    })
}

fn read_memory_usage(handle: HANDLE, total_phys: u64) -> Option<MemoryUsage> {
    let cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut process_mem_counters = PROCESS_MEMORY_COUNTERS {
        cb,
        ..Default::default()
    };

    unsafe { GetProcessMemoryInfo(handle, &mut process_mem_counters, cb) }.ok()?;

    let working_set = process_mem_counters.WorkingSetSize;
    Some(MemoryUsage {
        ram_mb: (working_set as f32) / (1024.0 * 1024.0),
        ram_ratio: if total_phys > 0 {
            ((working_set as f64 / total_phys as f64) as f32).clamp(0.0, 1.0)
        } else {
            0.0
        },
    })
}

fn query_image_path(handle: HANDLE) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;

    unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR::from_raw(buf.as_mut_ptr()),
            &mut len,
        )
    }
    .ok()?;

    Some(String::from_utf16_lossy(&buf[..len as usize]))
}

fn encode_rgba_to_png_data_url(width: u32, height: u32, rgba: &[u8]) -> Option<String> {
    let mut png_bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }

    Some(format!("data:image/png;base64,{}", BASE64.encode(&png_bytes)))
}

fn derive_name(description: &str, process_name: &str) -> String {
    let desc = description.trim();
    let is_valid = !desc.is_empty() && !desc.starts_with("TODO:");

    let name = if is_valid { desc } else {process_name};
    if name.len() > 4 && name[name.len() - 4..].eq_ignore_ascii_case(".exe") {
        name[..name.len() - 4].to_string()
    } else {
        name.to_string()
    }
}


fn resolve_exe_metadata(exe_cache: &mut HashMap<String, ExeMetadata>, process: &mut CachedProcess) {
    if let Some(exe_meta) = exe_cache.get(&process.path) {
        process.description = exe_meta.description.clone();
        process.icon_source = exe_meta.icon_source.clone();
    } else if !process.path.is_empty() {
        let wide_path: Vec<u16> = process
            .path
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let path_lpcwstr = PCWSTR::from_raw(wide_path.as_ptr());

        process.description = extract_file_description(path_lpcwstr);
        

        let mut file_info = SHFILEINFOW::default();
        let res = unsafe {
            SHGetFileInfoW(
                path_lpcwstr, 
                FILE_FLAGS_AND_ATTRIBUTES(0) | FILE_ATTRIBUTE_NORMAL, 
                Some(&mut file_info), std::mem::size_of::<SHFILEINFOW>() as u32, 
                SHGFI_ICON | SHGFI_LARGEICON
            )  
        };

        if res > 0 && !file_info.hIcon.is_invalid() {
            let mut icon_info = ICONINFO::default();

            unsafe {
                if GetIconInfo(file_info.hIcon, &mut icon_info).is_ok() {
                    let target_bitmap = if !icon_info.hbmColor.is_invalid() {
                        icon_info.hbmColor
                    } else {
                        icon_info.hbmMask
                    };

                    let mut bitmap = BITMAP::default();

                    let written_size = GetObjectW(
                        target_bitmap.into(), std::mem::size_of::<BITMAP>() as i32, 
                        Some(std::ptr::addr_of_mut!(bitmap).cast())
                    );

                    if written_size > 0 {
                        let width = bitmap.bmWidth;
                        let height = if icon_info.hbmColor.is_invalid() {
                            bitmap.bmHeight / 2
                        } else {
                            bitmap.bmHeight
                        };

                        let hdc = CreateCompatibleDC(None);
                        if !hdc.is_invalid() {
                            let mut pixels = vec![0u8; (width*height*4) as usize];

                            let mut bmi = BITMAPINFO::default();
                            bmi.bmiHeader = BITMAPINFOHEADER { 
                                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, 
                                biWidth: width, biHeight: -height, 
                                biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, 
                                ..Default::default()
                            };

                            let bits = GetDIBits(
                                hdc, target_bitmap, 
                                0, height as u32, 
                                Some(pixels.as_mut_ptr().cast()), 
                                &mut bmi, DIB_RGB_COLORS
                            );

                            if bits > 0 {
                                // Unele iconițe vechi pe 24-bit au canalul alpha 0 peste tot
                                let has_alpha = pixels.chunks_exact(4).any(|px| px[3] != 0);
                                for px in pixels.chunks_exact_mut(4) {
                                    px.swap(0, 2); // BGRA -> RGBA
                                    if !has_alpha {
                                        px[3] = 255;
                                    }
                                }

                                if let Some(data_url) = encode_rgba_to_png_data_url(
                                    width as u32, height as u32, &pixels,
                                ) {
                                    process.icon_source = data_url;
                                }
                            }

                            let _ = DeleteDC(hdc);
                        }
                    }
                    if !icon_info.hbmColor.is_invalid() {
                        let _ = DeleteObject(icon_info.hbmColor.into());
                    }
                    if !icon_info.hbmMask.is_invalid() {
                        let _ = DeleteObject(icon_info.hbmMask.into());
                    }
                } 

                let _ = DestroyIcon(file_info.hIcon);
                
            }
        }

        exe_cache.insert(
            process.path.clone(),
            ExeMetadata {
                description: process.description.clone(),
                icon_source: process.icon_source.clone(),
            },
        );
    }
}


fn build_cached_process(
    entry: &SnapshotEntry,
    process_handle: Option<&OwnedHandle>,
    times: Option<ProcessTimes>,
    exe_cache: &mut HashMap<String, ExeMetadata>,
    total_phys: u64,
) -> CachedProcess {
    let mut process_buffer = CachedProcess {
        pid: entry.pid,
        parent_pid: entry.parent_pid,
        process_name: entry.process_name.clone(),
        creation_time: times.map_or(CREATION_TIME_UNKNOWN, |t| t.creation),
        prev_kernel_time: times.map_or(0, |t| t.kernel),
        prev_user_time: times.map_or(0, |t| t.user),
        ..Default::default()
    };

    if let Some(handle) = process_handle {
        match query_image_path(handle.get()) {
            Some(path) => process_buffer.path = path,
            None => report_error(
                2,
                format!("Cannot get executable path for process {}", process_buffer.pid),
            ),
        }
    }

    resolve_exe_metadata(exe_cache, &mut process_buffer);
    process_buffer.app_name = derive_name(&process_buffer.description, &process_buffer.process_name);

    // 5. Clasifică process_buffer.group ("Apps" dacă are fereastră principală vizibilă,
    //    altfel "Background processes")
    if let Some(usage) = process_handle.and_then(|h| read_memory_usage(h.get(), total_phys)) {
        process_buffer.update_memory(usage);
    }

    process_buffer
}

fn refresh_cached_process(
    cached: &mut CachedProcess,
    parent_pid: u32,
    process_handle: Option<&OwnedHandle>,
    times: Option<ProcessTimes>,
    delta_system: u64,
    total_phys: u64,
) {
    if let Some(times) = times {
        cached.update_cpu(times, delta_system);
    }

    if let Some(usage) = process_handle.and_then(|h| read_memory_usage(h.get(), total_phys)) {
        cached.update_memory(usage);
    }

    cached.parent_pid = parent_pid;
}


fn extract_file_description(path_lpcwstr: PCWSTR) -> String {
    unsafe {
        let mut dummy_handle: u32 = 0;
        let version_info_size = GetFileVersionInfoSizeW(path_lpcwstr, Some(&mut dummy_handle));
        if version_info_size == 0 {
            return String::new();
        }

        let mut buffer = vec![0u8; version_info_size as usize];
        if GetFileVersionInfoW(
            path_lpcwstr,
            None,
            version_info_size,
            buffer.as_mut_ptr().cast(),
        ).is_err() {
            return String::new();
        }

        let trans_query: Vec<u16> = "\\VarFileInfo\\Translation\0".encode_utf16().collect();
        let mut trans_ptr: *mut c_void = std::ptr::null_mut();
        let mut trans_bytes: u32 = 0;

        let sub_block_str = if VerQueryValueW(
            buffer.as_ptr().cast(),
            PCWSTR::from_raw(trans_query.as_ptr()),
            &mut trans_ptr,
            &mut trans_bytes,
        ).as_bool()
            && !trans_ptr.is_null()
            && (trans_bytes as usize) >= std::mem::size_of::<LangAndCodePage>()
        {
            let lang_cp = *trans_ptr.cast::<LangAndCodePage>();
            format!(
                "\\StringFileInfo\\{:04x}{:04x}\\FileDescription\0",
                lang_cp.language, lang_cp.code_page
            )
        } else {
            String::from("\\StringFileInfo\\040904B0\\FileDescription\0")
        };

        let sub_block: Vec<u16> = sub_block_str.encode_utf16().collect();
        let mut value_ptr: *mut c_void = std::ptr::null_mut();
        let mut value_len: u32 = 0;

        let found = VerQueryValueW(
            buffer.as_ptr().cast(),
            PCWSTR::from_raw(sub_block.as_ptr()),
            &mut value_ptr,
            &mut value_len,
        );

        if found.as_bool() && !value_ptr.is_null() && value_len > 0 {
            let value = std::slice::from_raw_parts(value_ptr.cast::<u16>(), value_len as usize);
            let end = value.iter().position(|&c| c == 0).unwrap_or(value.len());
            String::from_utf16_lossy(&value[..end]).trim().to_string()
        } else {
            String::new()
        }
    }
}


impl Processes {
    pub fn collect_processes(&mut self) -> Result<()> {
        let entries = read_snapshot()?;
        let seen_pids: HashSet<u32> = entries.iter().map(|e| e.pid).collect();

        let current_system_time = read_system_time();
        let total_phys = read_total_physical_memory();

        // 0 = interval invalid (primul tick sau `GetSystemTimes` a eșuat)
        let delta_system = if self.prev_system_time > 0 {
            current_system_time.saturating_sub(self.prev_system_time)
        } else {
            0
        };

        for entry in &entries {
            // handle-ul se închide singur la sfârșitul iterației (Drop)
            let process_handle = open_process(entry.pid);
            let times = process_handle.as_ref().and_then(|h| read_process_times(h.get()));
            let current_creation_time = times.map_or(CREATION_TIME_UNKNOWN, |t| t.creation);

            if let Some(cached) = self
                .cache
                .get_mut(&entry.pid)
                .filter(|c| c.is_same_process(current_creation_time, &entry.process_name))
            {
                refresh_cached_process(
                    cached,
                    entry.parent_pid,
                    process_handle.as_ref(),
                    times,
                    delta_system,
                    total_phys,
                );
            } else {
                // === PROCES NOU SAU PID RECICLAT (Cache Miss) ===
                let process_buffer = build_cached_process(
                    entry,
                    process_handle.as_ref(),
                    times,
                    &mut self.exe_cache,
                    total_phys,
                );
                self.cache.insert(entry.pid, process_buffer);
            }
        }

        self.cache.retain(|pid, _| seen_pids.contains(pid));
        self.expanded_pids.retain(|pid| seen_pids.contains(pid));

        self.prev_system_time = current_system_time;

        // 3. Reconstruiește ierarhia părinte-copil după `parent_pid`, aplică `self.expanded_pids`

        Ok(())
    }
}

fn get_process_base_info(pid: u32) {
    todo!()
}

fn get_process_refresh_info(pid: u32) {
    todo!()
}



#[qobject(Singleton)]
impl Processes {
    #[qslot]
    pub fn set_refresh_speed(&mut self, speed_label: String) {
        match RefreshSpeed::from_label(&speed_label).interval_ms() {
            Some(ms) => {
                self.refresh_speed_ms = ms;
                self.paused = false;
            }
            None => self.paused = true,
        }
    }

    #[qslot]
    pub fn refresh_speed_ms(&self) -> u16 {
        self.refresh_speed_ms
    }

    #[qslot]
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    #[qslot]
    pub fn refresh_processes(&mut self) -> String {
        todo!()
    }

    #[qslot]
    pub fn filter_by_name(&mut self, name: String) -> String {
        todo!()
    }

    #[qslot]
    pub fn kill_process(&mut self, _pid: u32) {
        todo!()
    }

    #[qslot]
    pub fn open_process_location(&self, _pid: u32) {
        todo!()
    }

    #[qslot]
    pub fn search_online(&self, _pid: u32) {
        todo!()
    }

    #[qslot]
    pub fn open_properties(&mut self, _pid: u32) {
        todo!()
    }
}