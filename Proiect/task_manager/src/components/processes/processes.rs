use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};
use std::os::raw::c_void;
use std::sync::{Arc, LazyLock, Mutex};

use qtbridge::qobject;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};

use serde::{Serialize};
use windows::core::{BOOL, PCWSTR, PWSTR, Result};

use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, GetSystemTimes, OpenProcess, QueryFullProcessImageNameW,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
};
use windows::Win32::Foundation::{
    CloseHandle, FILETIME, HANDLE, HWND, LPARAM,
    ERROR_ACCESS_DENIED, ERROR_GEN_FAILURE, ERROR_INVALID_HANDLE, ERROR_INVALID_PARAMETER, ERROR_NO_MORE_FILES, ERROR_PARTIAL_COPY, S_FALSE, S_OK
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW,
    PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};

use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    FILE_FLAGS_AND_ATTRIBUTES,
};

use windows::Win32::UI::Shell::{
    SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumWindows, GetIconInfo, GetWindow, GetWindowLongW, GetWindowTextLengthW,
    GetWindowThreadProcessId, IsWindowVisible, HICON, ICONINFO,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, GWL_EXSTYLE, GW_OWNER
};

use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW,
    BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC,
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessesResponse<'a> {
    paused: bool,
    added: Vec<ProcessBaseInfo<'a>>,
    removed: Vec<u32>,
    rows: Vec<ProcessRefreshInfo<'a>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessError {
    code: u8,
    message: String,
}
/*Coduri
    1 - nu se pot afla global system times
    2 - nu se poate afla calea executabilului
    4 - nu se poate citi RAM total
*/

const MAX_ERRORS: usize = 64;
static ERRORS: Mutex<Vec<ProcessError>> = Mutex::new(Vec::new());

const INITIAL_PROCESS_CAPACITY: usize = 256;
const INITIAL_EXE_CAPACITY: usize = 128;
static EMPTY_ARC_STR: LazyLock<Arc<str>> = LazyLock::new(|| Arc::from(""));

const GROUP_APPS: &str = "Apps";
const GROUP_BACKGROUND: &str = "Background processes";

fn empty_arc_str() -> Arc<str> {
    Arc::clone(&EMPTY_ARC_STR)
}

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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessBaseInfo<'a> {
    pid: u32,
    app_name: &'a str,
    process_name: &'a str,
    description: &'a str,
    path: &'a str,
    icon_source: &'a str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessRefreshInfo<'a> {
    pid: u32,
    depth: u8, child_count: u8,
    is_expanded: bool,
    group: &'a str,
    cpu: f32, cpu_ratio: f32,
    ram_mb: u32, ram_ratio: f32,
    net_mbps: u16, net_ratio: f32,
}

pub struct CachedProcess {
    pub pid: u32, pub parent_pid: u32,

    pub group: String,
    pub app_name: String,
    pub path: Arc<str>,
    pub process_name: Arc<str>,
    pub description: Arc<str>,
    pub icon_source: Arc<str>,

    pub creation_time: u64,
    pub prev_kernel_time: u64,
    pub prev_user_time: u64, pub prev_system_time: u64,

    pub cpu: f32, pub cpu_ratio: f32,
    pub ram_mb: f32, pub ram_ratio: f32,
    pub net_mbps: f32, pub net_ratio: f32,
}

impl Default for CachedProcess {
    fn default() -> Self {
        Self {
            pid: u32::MAX,
            parent_pid: 0,

            group: String::from(GROUP_BACKGROUND),
            app_name: String::from(""),
            path: empty_arc_str(),
            process_name: empty_arc_str(),
            description: empty_arc_str(),
            icon_source: empty_arc_str(),

            creation_time: CREATION_TIME_UNKNOWN,
            prev_kernel_time: 0,
            prev_user_time: 0,
            prev_system_time: 0,

            cpu: 0.0,
            cpu_ratio: 0.0,
            ram_mb: 0.0,
            ram_ratio: 0.0,
            net_mbps: 0.0,
            net_ratio: 0.0,
        }
    }
}

impl CachedProcess {
    fn is_same_process(&self, times: Option<ProcessTimes>, process_name: &str) -> bool {
        if self.process_name.as_ref() != process_name {
            return false;
        }
        match times {
            Some(t) => self.creation_time == t.creation,
            None => true,
        }
    }

    fn update_cpu(&mut self, times: ProcessTimes, current_system_time: u64) {
        if self.prev_system_time > 0 {
            let delta_system = current_system_time.saturating_sub(self.prev_system_time);
            if delta_system > 0 {
                let prev_proc = self.prev_kernel_time.saturating_add(self.prev_user_time);
                let curr_proc = times.kernel.saturating_add(times.user);
                let delta_proc = curr_proc.saturating_sub(prev_proc);

                let cpu_pct = (delta_proc as f32 / delta_system as f32) * 100.0;
                self.cpu = cpu_pct.clamp(0.0, 100.0);
                self.cpu_ratio = (self.cpu / 100.0).clamp(0.0, 1.0);
            }
        }

        self.prev_kernel_time = times.kernel;
        self.prev_user_time = times.user;
        self.prev_system_time = current_system_time;
    }

    fn update_memory(&mut self, usage: MemoryUsage) {
        self.ram_mb = usage.ram_mb;
        self.ram_ratio = usage.ram_ratio;
    }

    fn update_group(&mut self, has_visible_window: bool) {
        let target = if has_visible_window {
            GROUP_APPS
        } else {
            GROUP_BACKGROUND
        };

        if self.group != target {
            self.group.clear();
            self.group.push_str(target);
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProcessTreeRow {
    pub pid: u32,
    pub depth: u16,
    pub child_count: usize,
    pub is_expanded: bool,
}

pub struct ExeMetadata {
    pub description: Arc<str>,
    pub icon_source: Arc<str>,
}

struct SnapshotEntry {
    pid: u32, parent_pid: u32,
    process_name: String,
}

#[derive(Clone, Copy)]
struct ProcessTimes {
    creation: u64,
    kernel: u64, user: u64,
}

#[derive(Clone, Copy)]
struct MemoryUsage {
    ram_mb: f32, ram_ratio: f32,
}


enum RefreshSpeed {
    High, Medium, Low,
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
    exe_cache: HashMap<Arc<str>, ExeMetadata>,

    expanded_pids: HashSet<u32>,
    children_by_parent: HashMap<u32, Vec<u32>>,
    visible_rows: Vec<ProcessTreeRow>,

    search_filter: String,
    refresh_speed_ms: u16,
    paused: bool,
    sent_processes: HashMap<u32, (u64, Arc<str>)>,
}

impl Default for Processes {
    fn default() -> Self {
        Self {
            cache: HashMap::with_capacity(INITIAL_PROCESS_CAPACITY),
            exe_cache: HashMap::with_capacity(INITIAL_EXE_CAPACITY),
            expanded_pids: HashSet::new(),
            children_by_parent: HashMap::with_capacity(INITIAL_PROCESS_CAPACITY),
            visible_rows: Vec::with_capacity(INITIAL_PROCESS_CAPACITY),

            search_filter: String::new(),
            refresh_speed_ms: 1000,
            paused: false,
            sent_processes: HashMap::with_capacity(INITIAL_PROCESS_CAPACITY)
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
    language: u16, code_page: u16,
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

struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn init() -> Self {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        Self {
            should_uninit: hr == S_OK || hr == S_FALSE,
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe { CoUninitialize() };
        }
    }
}

struct IconInfoGuard(ICONINFO);

impl Drop for IconInfoGuard {
    fn drop(&mut self) {
        if !self.0.hbmColor.is_invalid() {
            let _ = unsafe { DeleteObject(self.0.hbmColor.into()) };
        }
        if !self.0.hbmMask.is_invalid() {
            let _ = unsafe { DeleteObject(self.0.hbmMask.into()) };
        }
    }
}

struct DcGuard(HDC);

impl Drop for DcGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            let _ = unsafe { DeleteDC(self.0) };
        }
    }
}


fn snapshot_processes() -> Result<OwnedHandle> {
    unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.map(OwnedHandle)
}


fn read_snapshot(capacity_hint: usize) -> Result<Vec<SnapshotEntry>> {
    let snapshot = snapshot_processes()?;

    let mut process_entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };

    unsafe { Process32FirstW(snapshot.get(), &mut process_entry) }?;

    let mut entries = Vec::with_capacity(capacity_hint.max(INITIAL_PROCESS_CAPACITY));
    loop {
        entries.push(SnapshotEntry {
            pid: process_entry.th32ProcessID,
            parent_pid: process_entry.th32ParentProcessID,
            process_name: utf16_slice_to_string(&process_entry.szExeFile),
        });

        match unsafe { Process32NextW(snapshot.get(), &mut process_entry) } {
            Ok(()) => {}
            Err(e) if e.code() == ERROR_NO_MORE_FILES.to_hresult() => break,
            Err(e) => return Err(e),
        }
    }

    Ok(entries)
}

fn is_window_cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    let res = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            std::ptr::addr_of_mut!(cloaked).cast(),
            std::mem::size_of::<u32>() as u32,
        )
    };
    res.is_ok() && cloaked != 0
}

unsafe extern "system" fn enum_visible_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return BOOL::from(true);
    }

    // Fereastră deținută (dialog/popup) => nu e fereastra principală a aplicației
    let has_owner = unsafe { GetWindow(hwnd, GW_OWNER) }
        .map(|owner| !owner.is_invalid())
        .unwrap_or(false);
    if has_owner {
        return BOOL::from(true);
    }

    let ex_style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) };
    let is_tool_window = (ex_style & (WS_EX_TOOLWINDOW.0 as i32)) != 0;
    let is_app_window = (ex_style & (WS_EX_APPWINDOW.0 as i32)) != 0;
    if is_tool_window && !is_app_window {
        return BOOL::from(true);
    }

    if unsafe { GetWindowTextLengthW(hwnd) } == 0 || is_window_cloaked(hwnd) {
        return BOOL::from(true);
    }

    let mut pid: u32 = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid != 0 {
        let pids = unsafe { &mut *(lparam.0 as *mut HashSet<u32>) };
        pids.insert(pid);
    }

    BOOL::from(true)
}

fn collect_visible_window_pids() -> HashSet<u32> {
    let mut pids = HashSet::with_capacity(64);
    let lparam = LPARAM(std::ptr::addr_of_mut!(pids) as isize);
    let _ = unsafe { EnumWindows(Some(enum_visible_windows_proc), lparam) };
    pids
}

fn read_system_time() -> Option<u64> {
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
        return None;
    }

    let total = filetime_to_u64(global_system_kernel_time)
        .saturating_add(filetime_to_u64(global_system_user_time));
    (total > 0).then_some(total)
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
        )
        .or_else(|_| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid))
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

fn is_ignorable_query_error(e: &windows::core::Error) -> bool {
    let code = e.code();
    code == ERROR_ACCESS_DENIED.to_hresult()
        || code == ERROR_GEN_FAILURE.to_hresult()
        || code == ERROR_INVALID_PARAMETER.to_hresult()
        || code == ERROR_INVALID_HANDLE.to_hresult()
        || code == ERROR_PARTIAL_COPY.to_hresult()
}

fn query_image_path(handle: HANDLE) -> Result<Option<Arc<str>>> {
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;

    let res = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR::from_raw(buf.as_mut_ptr()),
            &mut len,
        )
    };

    match res {
        Ok(()) => Ok(Some(Arc::from(String::from_utf16_lossy(
            &buf[..len as usize],
        )))),
        Err(e) if is_ignorable_query_error(&e) => Ok(None),
        Err(e) => Err(e),
    }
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

fn make_top_down_bgra_bmi(width: i32, height: i32) -> Option<BITMAPINFO> {
    let neg_height = height.checked_neg()?;
    let mut bmi = BITMAPINFO::default();
    bmi.bmiHeader = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width,
        biHeight: neg_height,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    Some(bmi)
}

unsafe fn extract_rgba_from_hicon(hicon: HICON) -> Option<(u32, u32, Vec<u8>)> {
    let mut raw_icon_info = ICONINFO::default();
    unsafe { GetIconInfo(hicon, &mut raw_icon_info) }.ok()?;
    let icon_info = IconInfoGuard(raw_icon_info);

    let is_color = !icon_info.0.hbmColor.is_invalid();
    let target_bitmap = if is_color {
        icon_info.0.hbmColor
    } else if !icon_info.0.hbmMask.is_invalid() {
        icon_info.0.hbmMask
    } else {
        return None;
    };

    let mut bitmap = BITMAP::default();
    let written_size = unsafe {
        GetObjectW(
            target_bitmap.into(),
            std::mem::size_of::<BITMAP>() as i32,
            Some(std::ptr::addr_of_mut!(bitmap).cast()),
        )
    };
    if written_size <= 0 {
        return None;
    }

    let width = bitmap.bmWidth;
    let height = if is_color {
        bitmap.bmHeight
    } else {
        bitmap.bmHeight / 2
    };

    if width <= 0 || height <= 0 {
        return None;
    }

    let w_usize = usize::try_from(width).ok()?;
    let h_usize = usize::try_from(height).ok()?;
    let byte_len = w_usize.checked_mul(h_usize)?.checked_mul(4)?;

    let hdc = DcGuard(unsafe { CreateCompatibleDC(None) });
    if hdc.0.is_invalid() {
        return None;
    }

    if !is_color {
        let mask_height = height.checked_mul(2)?;
        let mask_byte_len = byte_len.checked_mul(2)?;
        let mut mask_bgra = vec![0u8; mask_byte_len];
        let mut bmi = make_top_down_bgra_bmi(width, mask_height)?;

        let bits = unsafe {
            GetDIBits(
                hdc.0,
                icon_info.0.hbmMask,
                0,
                mask_height as u32,
                Some(mask_bgra.as_mut_ptr().cast()),
                &mut bmi,
                DIB_RGB_COLORS,
            )
        };
        if bits <= 0 {
            return None;
        }

        let (and_mask, xor_mask) = mask_bgra.split_at(byte_len);
        let mut rgba = vec![0u8; byte_len];

        for ((dst, and_px), xor_px) in rgba
            .as_chunks_mut::<4>().0
            .iter_mut()
            .zip(and_mask.as_chunks::<4>().0)
            .zip(xor_mask.as_chunks::<4>().0)
        {
            let and_bit = and_px[0] != 0;
            let xor_bit = xor_px[0] != 0;
            match (and_bit, xor_bit) {
                (false, false) => dst.copy_from_slice(&[0, 0, 0, 255]),
                (false, true) => dst.copy_from_slice(&[255, 255, 255, 255]),
                (true, false) => dst.copy_from_slice(&[0, 0, 0, 0]),
                (true, true) => dst.copy_from_slice(&[0, 0, 0, 255]),
            }
        }

        return Some((width as u32, height as u32, rgba));
    }

    let mut pixels = vec![0u8; byte_len];
    let mut bmi = make_top_down_bgra_bmi(width, height)?;

    let bits = unsafe {
        GetDIBits(
            hdc.0,
            icon_info.0.hbmColor,
            0,
            height as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut bmi,
            DIB_RGB_COLORS,
        )
    };
    if bits <= 0 {
        return None;
    }

    let has_alpha = pixels.as_chunks::<4>().0.iter().any(|px| px[3] != 0);

    let mask_pixels = if !has_alpha && !icon_info.0.hbmMask.is_invalid() {
        let mut mask_buf = vec![0u8; byte_len];
        let mut mask_bmi = make_top_down_bgra_bmi(width, height)?;
        let mask_bits = unsafe {
            GetDIBits(
                hdc.0,
                icon_info.0.hbmMask,
                0,
                height as u32,
                Some(mask_buf.as_mut_ptr().cast()),
                &mut mask_bmi,
                DIB_RGB_COLORS,
            )
        };
        (mask_bits > 0).then_some(mask_buf)
    } else {
        None
    };

    if let Some(mask) = mask_pixels {
        for (px, mpx) in pixels
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(mask.as_chunks::<4>().0)
        {
            px.swap(0, 2); // BGRA -> RGBA
            px[3] = if mpx[0] == 0 { 255 } else { 0 };
        }
    } else {
        for px in pixels.as_chunks_mut::<4>().0 {
            px.swap(0, 2); // BGRA -> RGBA
            if !has_alpha {
                px[3] = 255;
            }
        }
    }

    Some((width as u32, height as u32, pixels))
}

fn extract_icon_data_url(path_lpcwstr: PCWSTR) -> Option<String> {
    let _com = ComGuard::init();

    let mut file_info = SHFILEINFOW::default();
    let res = unsafe {
        SHGetFileInfoW(
            path_lpcwstr,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut file_info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };

    if res == 0 || file_info.hIcon.is_invalid() {
        return None;
    }

    let rgba = unsafe { extract_rgba_from_hicon(file_info.hIcon) };
    let _ = unsafe { DestroyIcon(file_info.hIcon) };

    rgba.and_then(|(w, h, data)| encode_rgba_to_png_data_url(w, h, &data))
}

fn derive_name(description: &str, process_name: &str) -> String {
    let desc = description.trim();
    let is_valid = !desc.is_empty() && !desc.starts_with("TODO:");

    let name = if is_valid { desc } else { process_name };
    if name.len() > 4 && name[name.len() - 4..].eq_ignore_ascii_case(".exe") {
        name[..name.len() - 4].to_string()
    } else {
        name.to_string()
    }
}


fn resolve_exe_metadata(exe_cache: &mut HashMap<Arc<str>, ExeMetadata>, process: &mut CachedProcess) {
    if let Some(exe_meta) = exe_cache.get(&process.path) {
        process.description = Arc::clone(&exe_meta.description);
        process.icon_source = Arc::clone(&exe_meta.icon_source);
    } else if !process.path.is_empty() {
        let wide_path: Vec<u16> = process
            .path
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let path_lpcwstr = PCWSTR::from_raw(wide_path.as_ptr());

        let description = extract_file_description(path_lpcwstr);
        process.description = if description.is_empty() {
            empty_arc_str()
        } else {
            Arc::from(description)
        };

        if let Some(data_url) = extract_icon_data_url(path_lpcwstr) {
            process.icon_source = Arc::from(data_url);
        }

        exe_cache.insert(
            Arc::clone(&process.path),
            ExeMetadata {
                description: Arc::clone(&process.description),
                icon_source: Arc::clone(&process.icon_source),
            },
        );
    }
}


fn build_cached_process(
    entry: &SnapshotEntry,
    process_handle: Option<&OwnedHandle>,
    times: Option<ProcessTimes>, current_system_time: Option<u64>,
    exe_cache: &mut HashMap<Arc<str>, ExeMetadata>,
    total_phys: u64,
    visible_window_pids: &HashSet<u32>,
) -> CachedProcess {
    let (prev_kernel_time, prev_user_time, prev_system_time) = match (times, current_system_time) {
        (Some(t), Some(sys)) => (t.kernel, t.user, sys),
        _ => (0, 0, 0),
    };

    let mut process_buffer = CachedProcess {
        pid: entry.pid, parent_pid: entry.parent_pid,
        process_name: Arc::from(entry.process_name.as_str()),
        creation_time: times.map_or(CREATION_TIME_UNKNOWN, |t| t.creation),
        prev_kernel_time, prev_user_time, prev_system_time,
        ..Default::default()
    };

    // PID 4 (System) este pseudo-proces de kernel, fără executabil Win32
    if entry.pid != 4 && let Some(handle) = process_handle {
        match query_image_path(handle.get()) {
            Ok(Some(path)) => process_buffer.path = path,
            Ok(None) => {}
            Err(e) => report_error(
                2,
                format!(
                    "Cannot get executable path for process {}: {}",
                    process_buffer.pid,
                    e.message()
                ),
            ),
        }
    }

    resolve_exe_metadata(exe_cache, &mut process_buffer);
    process_buffer.app_name =
        derive_name(&process_buffer.description, &process_buffer.process_name);
    process_buffer.update_group(visible_window_pids.contains(&entry.pid));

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
    current_system_time: Option<u64>,
    total_phys: u64,
    visible_window_pids: &HashSet<u32>,
) {
    if let (Some(times), Some(sys_time)) = (times, current_system_time) {
        cached.update_cpu(times, sys_time);
    }

    if let Some(usage) = process_handle.and_then(|h| read_memory_usage(h.get(), total_phys)) {
        cached.update_memory(usage);
    }

    cached.update_group(visible_window_pids.contains(&cached.pid));
    cached.parent_pid = parent_pid;
}


fn extract_file_description(path_lpcwstr: PCWSTR) -> String {
    let mut dummy_handle: u32 = 0;
    let version_info_size = unsafe { GetFileVersionInfoSizeW(path_lpcwstr, Some(&mut dummy_handle)) };
    if version_info_size == 0 {
        return String::new();
    }

    let mut buffer = vec![0u8; version_info_size as usize];
    let info_ok = unsafe {
        GetFileVersionInfoW(
            path_lpcwstr,
            None,
            version_info_size,
            buffer.as_mut_ptr().cast(),
        )
    }.is_ok();
    if !info_ok {
        return String::new();
    }

    let trans_query: Vec<u16> = "\\VarFileInfo\\Translation\0".encode_utf16().collect();
    let mut trans_ptr: *mut c_void = std::ptr::null_mut();
    let mut trans_bytes: u32 = 0;

    let trans_found = unsafe {
        VerQueryValueW(
            buffer.as_ptr().cast(),
            PCWSTR::from_raw(trans_query.as_ptr()),
            &mut trans_ptr,
            &mut trans_bytes,
        )
    }
    .as_bool();

    let sub_block_str = if trans_found
        && !trans_ptr.is_null()
        && (trans_bytes as usize) >= std::mem::size_of::<LangAndCodePage>()
    {
        let lang_cp = unsafe { *trans_ptr.cast::<LangAndCodePage>() };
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

    let found = unsafe {
        VerQueryValueW(
            buffer.as_ptr().cast(),
            PCWSTR::from_raw(sub_block.as_ptr()),
            &mut value_ptr,
            &mut value_len,
        )
    };

    if found.as_bool() && !value_ptr.is_null() && value_len > 0 {
        let value = unsafe { std::slice::from_raw_parts(value_ptr.cast::<u16>(), value_len as usize) };
        let end = value.iter().position(|&c| c == 0).unwrap_or(value.len());
        String::from_utf16_lossy(&value[..end]).trim().to_string()
    } else {
        String::new()
    }
}

fn is_valid_parent(child: &CachedProcess, parent: &CachedProcess) -> bool {
    if parent.pid == 0 || parent.pid == child.pid {
        return false;
    }

    // Dacă părintele a fost creat după copil, PID-ul lui a fost reciclat
    if parent.creation_time != CREATION_TIME_UNKNOWN
        && child.creation_time != CREATION_TIME_UNKNOWN
        && parent.creation_time > child.creation_time
    {
        return false;
    }

    true
}

fn sort_pids_by_display(pids: &mut [u32], cache: &HashMap<u32, CachedProcess>) {
    pids.sort_unstable_by(|a, b| {
        let pa = &cache[a];
        let pb = &cache[b];

        let group_ord = (pa.group != GROUP_APPS).cmp(&(pb.group != GROUP_APPS));
        group_ord
            .then_with(|| {
                pa.app_name
                    .bytes()
                    .map(|c| c.to_ascii_lowercase())
                    .cmp(pb.app_name.bytes().map(|c| c.to_ascii_lowercase()))
            })
            .then_with(|| a.cmp(b))
    });
}

fn append_subtree(
    pid: u32,
    depth: u16,
    children_by_parent: &HashMap<u32, Vec<u32>>,
    expanded_pids: &HashSet<u32>,
    visible_rows: &mut Vec<ProcessTreeRow>
) {
    let children = children_by_parent.get(&pid).map(Vec::as_slice).unwrap_or(&[]);
    let is_expanded = !children.is_empty() && expanded_pids.contains(&pid);

    visible_rows.push(ProcessTreeRow {
        pid,
        depth,
        child_count: children.len(),
        is_expanded,
    });

    if is_expanded {
        let next_depth = depth.saturating_add(1);
        for &child_pid in children {
            append_subtree(
                child_pid,
                next_depth,
                children_by_parent,
                expanded_pids,
                visible_rows,
            );
        }
    }
}


impl Processes {
    pub fn collect_processes(&mut self) -> Result<()> {
        let entries = read_snapshot(self.cache.len())?;
        let seen_pids: HashSet<u32> = entries.iter().map(|e| e.pid).collect();

        let current_system_time = read_system_time();
        let total_phys = read_total_physical_memory();
        let visible_window_pids = collect_visible_window_pids();

        for entry in &entries {
            let process_handle = open_process(entry.pid);
            let times = process_handle.as_ref().and_then(|h| read_process_times(h.get()));

            match self.cache.entry(entry.pid) {
                Entry::Occupied(mut occ)
                    if occ.get().is_same_process(times, &entry.process_name) =>
                {
                    refresh_cached_process(
                        occ.get_mut(),
                        entry.parent_pid,
                        process_handle.as_ref(),
                        times,
                        current_system_time,
                        total_phys,
                        &visible_window_pids,
                    );
                }
                Entry::Occupied(mut occ) => {
                    // === PID RECICLAT (Cache Miss) ===
                    occ.insert(build_cached_process(
                        entry,
                        process_handle.as_ref(),
                        times,
                        current_system_time,
                        &mut self.exe_cache,
                        total_phys,
                        &visible_window_pids,
                    ));
                }
                Entry::Vacant(vac) => {
                    // === PROCES NOU (Cache Miss) ===
                    vac.insert(build_cached_process(
                        entry,
                        process_handle.as_ref(),
                        times,
                        current_system_time,
                        &mut self.exe_cache,
                        total_phys,
                        &visible_window_pids,
                    ));
                }
            }
        }

        self.cache.retain(|pid, _| seen_pids.contains(pid));
        self.expanded_pids.retain(|pid| seen_pids.contains(pid));

        self.rebuild_hierarchy();

        Ok(())
    }

    pub fn rebuild_hierarchy(&mut self) {
        self.children_by_parent.clear();
        self.visible_rows.clear();

        let mut parent_of: HashMap<u32, u32> = HashMap::with_capacity(self.cache.len());
        for (&pid, proc) in &self.cache {
            if let Some(parent) = self
                .cache
                .get(&proc.parent_pid)
                .filter(|p| is_valid_parent(proc, p))
            {
                parent_of.insert(pid, parent.pid);
            }
        }

        // Rupem eventualele cicluri (procese fără creation_time cu PID-uri reciclate)
        let mut state: HashMap<u32, u8> = HashMap::with_capacity(self.cache.len()); // 1 = visiting, 2 = done
        let all_pids: Vec<u32> = self.cache.keys().copied().collect();
        let mut path = Vec::with_capacity(16);

        for start_pid in all_pids {
            if state.get(&start_pid).copied() == Some(2) {
                continue;
            }
            path.clear();
            let mut curr = start_pid;
            loop {
                match state.get(&curr).copied() {
                    Some(2) => break,
                    Some(1) => {
                        parent_of.remove(&curr);
                        break;
                    }
                    _ => {
                        state.insert(curr, 1);
                        path.push(curr);
                        match parent_of.get(&curr).copied() {
                            Some(next) => curr = next,
                            None => break,
                        }
                    }
                }
            }
            for &pid in &path {
                state.insert(pid, 2);
            }
        }

        let mut roots = Vec::with_capacity(self.cache.len());
        for &pid in self.cache.keys() {
            if let Some(&parent_pid) = parent_of.get(&pid) {
                self.children_by_parent.entry(parent_pid).or_default().push(pid);
            } else {
                roots.push(pid);
            }
        }

        sort_pids_by_display(&mut roots, &self.cache);
        for children in self.children_by_parent.values_mut() {
            sort_pids_by_display(children, &self.cache);
        }

        for root_pid in roots {
            append_subtree(
                root_pid,
                0,
                &self.children_by_parent,
                &self.expanded_pids,
                &mut self.visible_rows,
            );
        }
    }

    pub fn sync_sent_processes(&mut self) -> (Vec<u32>, Vec<u32>) {
        let mut removed = Vec::new();
        let mut added = Vec::new();

        self.sent_processes.retain(|&pid, _| {
            if self.cache.contains_key(&pid) {
                true
            } else {
                removed.push(pid);
                false
            }
        });

        for (&pid, proc) in &self.cache {
            let is_new = self
                .sent_processes
                .get(&pid)
                .is_none_or(|(ct, name)| {
                    *ct != proc.creation_time || name.as_ref() != proc.process_name.as_ref()
                });
            if is_new {
                self.sent_processes
                    .insert(pid, (proc.creation_time, Arc::clone(&proc.process_name)));
                added.push(pid);
            }
        }

        (added, removed)
    }

    pub fn build_rows(&self) -> Vec<ProcessRefreshInfo<'_>> {
        let filter = self.search_filter.trim();

        if filter.is_empty() {
            return self
                .visible_rows
                .iter()
                .filter_map(|row| {
                    self.cache
                        .get(&row.pid)
                        .map(|proc| get_process_refresh_info(proc, row))
                })
                .collect();
        }

        let filter_lower = filter.to_lowercase();
        let mut matching_pids: Vec<u32> = self
            .cache
            .values()
            .filter(|proc| {
                proc.app_name.to_lowercase().contains(&filter_lower)
                    || proc.process_name.to_lowercase().contains(&filter_lower)
                    || proc.pid.to_string().contains(&filter_lower)
            })
            .map(|proc| proc.pid)
            .collect();

        sort_pids_by_display(&mut matching_pids, &self.cache);

        matching_pids
            .into_iter()
            .filter_map(|pid| {
                self.cache.get(&pid).map(|proc| {
                    let flat_row = ProcessTreeRow {
                        pid,
                        depth: 0, child_count: 0,
                        is_expanded: false,
                    };
                    get_process_refresh_info(proc, &flat_row)
                })
            })
            .collect()
    }
}

fn get_process_base_info(proc: &CachedProcess) -> ProcessBaseInfo<'_> {
    ProcessBaseInfo {
        pid: proc.pid,
        app_name: &proc.app_name,
        process_name: &proc.process_name,
        description: &proc.description,
        path: &proc.path,
        icon_source: &proc.icon_source,
    }
}

fn get_process_refresh_info<'a>(
    proc: &'a CachedProcess, row: &ProcessTreeRow,
) -> ProcessRefreshInfo<'a> {
    ProcessRefreshInfo {
        pid: proc.pid,
        depth: row.depth.min(u8::MAX as u16) as u8,
        child_count: row.child_count.min(u8::MAX as usize) as u8,
        is_expanded: row.is_expanded,
        group: &proc.group,
        cpu: proc.cpu, cpu_ratio: proc.cpu_ratio,
        ram_mb: proc.ram_mb.round().max(0.0) as u32, ram_ratio: proc.ram_ratio,
        net_mbps: proc.net_mbps.round().max(0.0) as u16, net_ratio: proc.net_ratio,
    }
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
        if self.paused {
            serde_json::to_string(&ProcessesResponse {
                paused: true,
                added: Vec::new(), removed: Vec::new(),
                rows: Vec::new()
            }).unwrap()
        } else {
            if let Err(e) = self.collect_processes() {
                let default_err = ProcessesResponse {
                    paused: self.paused,
                    added: Vec::new(), removed: Vec::new(),
                    rows: Vec::new()
                };

                report_error(3, e.message());
                return serde_json::to_string(&default_err).unwrap();
            }

            let (added_pids, removed) = self.sync_sent_processes();
            let added: Vec<_> = added_pids
                .iter()
                .filter_map(|pid| self.cache.get(pid).map(get_process_base_info))
                .collect();
            let rows = self.build_rows();

            let final_proc = ProcessesResponse {
                paused: false,
                added, removed,
                rows
            };

            serde_json::to_string(&final_proc).unwrap_or_else(|_| String::from("{}"))
        }
    }

    #[qslot]
    pub fn filter_by_name(&mut self, name: String) -> String {
        self.search_filter = name;

        let filtered_data = ProcessesResponse {
            paused: self.paused,
            added: Vec::new(), removed: Vec::new(),
            rows: self.build_rows()
        };

        serde_json::to_string(&filtered_data).unwrap_or_else(|_| String::from("{}"))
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