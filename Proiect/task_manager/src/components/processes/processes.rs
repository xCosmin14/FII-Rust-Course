// region: Imports
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::os::raw::c_void;
use std::sync::{Arc, LazyLock, Mutex};

use qtbridge::qobject;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};

use serde::Serialize;
use windows::core::{w, HSTRING, BOOL, PCWSTR, PWSTR, Result};

use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED,
};
use windows::Win32::Foundation::{
    CloseHandle, FILETIME, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM,
    ERROR_ACCESS_DENIED, ERROR_GEN_FAILURE, ERROR_INVALID_HANDLE,
    ERROR_INVALID_PARAMETER, ERROR_NO_MORE_FILES, ERROR_PARTIAL_COPY, S_FALSE, S_OK,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, GetSystemTimes, OpenProcess, QueryFullProcessImageNameW,
    TerminateProcess, WaitForSingleObject, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    PROCESS_VM_READ,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, EnumWindows, GW_OWNER, GWL_EXSTYLE, GetIconInfo, GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowThreadProcessId, HICON, ICONINFO, IsWindowVisible, PostMessageW, SW_HIDE, WM_CLOSE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW,
    PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
};

use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    FILE_FLAGS_AND_ATTRIBUTES,
};

use windows::Win32::UI::Shell::{
    SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, ShellExecuteW,
    ILCreateFromPathW, SHOpenFolderAndSelectItems, ILFree
};

use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW,
    BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC,
};
// endregion

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessesResponse<'a> {
    paused: bool,

    total_cpu: f32,
    total_ram_mb: f64,
    total_net_mbps: f32,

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
const NET_REFERENCE_MBPS: f32 = 100.0;
static EMPTY_ARC_STR: LazyLock<Arc<str>> = LazyLock::new(|| Arc::from(""));

const GROUP_APPS: &str = "Apps";
const GROUP_BACKGROUND: &str = "Background processes";

const SYSTEM_PROCESS_INFORMATION_CLASS: i32 = 5;
const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004_u32 as i32;


pub fn terminate_elevated_fallback(pid: u32) -> bool {
    // /F = forțat, /T = include și procesele copil
    let params = HSTRING::from(format!("/F /T /PID {pid}"));
    let res = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            w!("taskkill.exe"),
            PCWSTR::from_raw(params.as_ptr()),
            None,
            SW_HIDE,
        )
    };
    // În Win32, o valoare > 32 înseamnă succes; 5 = utilizatorul a refuzat UAC
    (res.0 as isize) > 32
}


pub fn is_system_process(proc: &CachedProcess) -> bool {
    if proc.pid <= 4 || proc.path.is_empty() {
        return true;
    }

    let win_dir = std::env::var("SystemRoot")
        .or_else(|_| std::env::var("WINDIR"))
        .unwrap_or_else(|_| String::from(r"C:\Windows"));
    let win_dir = win_dir.trim_end_matches(['\\', '/']).to_ascii_lowercase();
    let path_lower = proc.path.to_ascii_lowercase();

    path_lower.starts_with(&win_dir)
        && matches!(
            path_lower.as_bytes().get(win_dir.len()),
            Some(b'\\') | Some(b'/')
        )
}

pub fn percent_encode_query(input: &str) -> String {
    use std::fmt::Write as _;

    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => {
                let _ = write!(&mut out, "%{b:02X}");
            }
        }
    }
    out
}


#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtQuerySystemInformation(
        system_information_class: i32,
        system_information: *mut c_void,
        system_information_length: u32,
        return_length: *mut u32,
    ) -> i32;
}

#[repr(C)]
struct UnicodeString {
    length: u16,
    maximum_length: u16,
    buffer: *mut u16,
}

#[repr(C)]
#[allow(dead_code)]
struct SystemProcessInformation {
    next_entry_offset: u32,
    number_of_threads: u32,
    working_set_private_size: i64, // Private Working Set în bytes
    hard_fault_count: u32,
    number_of_threads_high_watermark: u32,
    cycle_time: u64,
    create_time: i64,
    user_time: i64,
    kernel_time: i64,
    image_name: UnicodeString,
    base_priority: i32,
    unique_process_id: usize,
    inherited_from_unique_process_id: usize,
    handle_count: u32,
    session_id: u32,
    unique_process_key: usize,
    peak_virtual_size: usize,
    virtual_size: usize,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    pagefile_usage: usize,
    peak_pagefile_usage: usize,
    private_page_count: usize,
    read_operation_count: i64,
    write_operation_count: i64,
    other_operation_count: i64,
    read_transfer_count: i64,
    write_transfer_count: i64,
    other_transfer_count: i64,
}

fn read_system_process_metrics() -> HashMap<u32, SystemProcMetrics> {
    const BYTES_PER_MB: f32 = 1024.0 * 1024.0;
    const INITIAL_BYTES: usize = 256 * 1024;
    const EXTRA_HEADROOM: usize = 64 * 1024;
    const MAX_RETRIES: usize = 8;

    // `Vec<u64>` garantează alinierea la 8 bytes cerută de structură
    let mut buf: Vec<u64> = vec![0; INITIAL_BYTES.div_ceil(8)];
    let mut return_length: u32 = 0;

    let mut status = STATUS_INFO_LENGTH_MISMATCH;
    for _ in 0..MAX_RETRIES {
        let buf_bytes = buf.len() * std::mem::size_of::<u64>();
        let Ok(len_u32) = u32::try_from(buf_bytes) else {
            return HashMap::new();
        };

        status = unsafe {
            NtQuerySystemInformation(
                SYSTEM_PROCESS_INFORMATION_CLASS,
                buf.as_mut_ptr().cast(),
                len_u32,
                &mut return_length,
            )
        };

        if status != STATUS_INFO_LENGTH_MISMATCH {
            break;
        }

        let needed_bytes = (return_length as usize)
            .max(buf_bytes.saturating_mul(2))
            .saturating_add(EXTRA_HEADROOM);
        buf.resize(needed_bytes.div_ceil(8), 0);
    }

    if status < 0 {
        return HashMap::new();
    }

    let buf_bytes = buf.len() * std::mem::size_of::<u64>();
    let bytes_used = if return_length > 0 && (return_length as usize) <= buf_bytes {
        return_length as usize
    } else {
        buf_bytes
    };

    let base = buf.as_ptr().cast::<u8>();
    let entry_size = std::mem::size_of::<SystemProcessInformation>();
    let entry_align = std::mem::align_of::<SystemProcessInformation>();
    let mut map = HashMap::with_capacity(INITIAL_PROCESS_CAPACITY);
    let mut offset = 0usize;

    while offset + entry_size <= bytes_used {
        let entry = unsafe { &*(base.add(offset).cast::<SystemProcessInformation>()) };
        let pid = entry.unique_process_id as u32;

        if pid != 0 {
            let ram_mb = (entry.working_set_private_size.max(0) as f32) / BYTES_PER_MB;
            let times = ProcessTimes {
                creation: entry.create_time.max(0) as u64,
                kernel: entry.kernel_time.max(0) as u64,
                user: entry.user_time.max(0) as u64,
            };
            map.insert(pid, SystemProcMetrics { ram_mb, times });
        }

        if entry.next_entry_offset == 0 {
            break;
        }

        let step = entry.next_entry_offset as usize;
        if step % entry_align != 0 {
            break;
        }
        match offset.checked_add(step) {
            Some(next) if next > offset && next <= bytes_used => offset = next,
            _ => break,
        }
    }

    map
}


#[derive(Clone, Copy)]
struct SystemProcMetrics {
    ram_mb: f32,
    times: ProcessTimes,
}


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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortColumn {
    Name, ProcessName,
    Pid,
    Path,
    Description,
    Cpu, Ram, Net,
}

#[derive(Clone, Copy)]
struct PhysicalMemory {
    total_bytes: u64, used_bytes: u64,
}

#[derive(Clone, Copy)]
struct SystemTimes {
    idle: u64, total: u64,
}

impl SortColumn {
    fn from_label(label: &str) -> Option<Self> {
        match label.trim().to_ascii_lowercase().as_str() {
            "name" | "appname" | "app_name" => Some(Self::Name),
            "processname" | "process_name" => Some(Self::ProcessName),
            "pid" => Some(Self::Pid),
            "path" => Some(Self::Path),
            "description" => Some(Self::Description),
            "cpu" => Some(Self::Cpu),
            "ram" | "rammb" | "ram_mb" | "memory" => Some(Self::Ram),
            "net" | "netmbps" | "net_mbps" | "network" => Some(Self::Net),
            _ => None,
        }
    }

    fn default_ascending(self) -> bool {
        !matches!(self, Self::Cpu | Self::Ram | Self::Net)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessBaseInfo<'a> {
    pid: u32,
    app_name: &'a str, process_name: &'a str,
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
    ram_mb: f32, ram_ratio: f32,
    net_mbps: u16, net_ratio: f32,
}

pub struct CachedProcess {
    pub pid: u32, pub parent_pid: u32,

    pub group: String,
    pub app_name: String, pub process_name: Arc<str>,
    pub path: Arc<str>,
    pub description: Arc<str>,
    pub icon_source: Arc<str>,

    pub creation_time: u64,
    pub prev_kernel_time: u64,
    pub prev_user_time: u64, pub prev_system_time: u64,

    pub cpu: f32, pub ram_mb: f32, pub net_mbps: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SubtreeMetrics {
    pub cpu: f32,
    pub ram_mb: f32,
    pub net_mbps: f32,
}

impl SubtreeMetrics {
    fn from_proc(p: &CachedProcess) -> Self {
        Self {
            cpu: p.cpu,
            ram_mb: p.ram_mb,
            net_mbps: p.net_mbps,
        }
    }

    fn add_assign(&mut self, other: Self) {
        self.cpu += other.cpu;
        self.ram_mb += other.ram_mb;
        self.net_mbps += other.net_mbps;
    }

    fn clamped(mut self) -> Self {
        self.cpu = self.cpu.clamp(0.0, 100.0);
        self.ram_mb = self.ram_mb.max(0.0);
        self.net_mbps = self.net_mbps.max(0.0);
        self
    }
}

impl Default for CachedProcess {
    fn default() -> Self {
        Self {
            pid: u32::MAX, parent_pid: 0,

            group: String::from(GROUP_BACKGROUND),
            app_name: String::from(""),
            path: empty_arc_str(),
            process_name: empty_arc_str(),
            description: empty_arc_str(),
            icon_source: empty_arc_str(),

            creation_time: CREATION_TIME_UNKNOWN,
            prev_kernel_time: 0,
            prev_user_time: 0, prev_system_time: 0,

            cpu: 0.0, ram_mb: 0.0, net_mbps: 0.0,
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

                self.cpu = ((delta_proc as f32 / delta_system as f32) * 100.0).clamp(0.0, 100.0);
            }
        }

        self.prev_kernel_time = times.kernel;
        self.prev_user_time = times.user;
        self.prev_system_time = current_system_time;
    }

    fn update_memory(&mut self, ram_mb: f32) {
        self.ram_mb = ram_mb;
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
    subtree_totals: HashMap<u32, SubtreeMetrics>,
    visible_rows: Vec<ProcessTreeRow>,
    roots: Vec<u32>,

    search_filter: String,
    sort_column: SortColumn,
    sort_order: bool, // false = asc, true = desc
    refresh_speed_ms: u16,
    paused: bool,
    prev_system_times: Option<SystemTimes>,

    total_cpu: f32,
    total_ram_mb: f64,
    total_phys_mb: f64,
    total_net: f32,

    process_close_error: bool,
    process_handle_open_error: bool
}

impl Default for Processes {
    fn default() -> Self {
        Self {
            cache: HashMap::with_capacity(INITIAL_PROCESS_CAPACITY),
            exe_cache: HashMap::with_capacity(INITIAL_EXE_CAPACITY),
            expanded_pids: HashSet::new(),
            children_by_parent: HashMap::with_capacity(INITIAL_PROCESS_CAPACITY),
            subtree_totals: HashMap::with_capacity(INITIAL_PROCESS_CAPACITY),
            visible_rows: Vec::with_capacity(INITIAL_PROCESS_CAPACITY),
            roots: Vec::with_capacity(64),

            search_filter: String::new(),
            sort_column: SortColumn::ProcessName,
            sort_order: false,
            refresh_speed_ms: 1000,
            paused: false,

            prev_system_times: None,
            total_cpu: 0.0,
            total_ram_mb: 0.0, total_phys_mb: 0.0,
            total_net: 0.0,

            process_close_error: false,
            process_handle_open_error: false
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

fn is_main_app_window(hwnd: HWND) -> bool {
    if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
        return false;
    }

    let has_owner = unsafe { GetWindow(hwnd, GW_OWNER) }
        .map(|owner| !owner.is_invalid())
        .unwrap_or(false);
    if has_owner {
        return false;
    }

    let ex_style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) };
    let is_tool_window = (ex_style & (WS_EX_TOOLWINDOW.0 as i32)) != 0;
    let is_app_window = (ex_style & (WS_EX_APPWINDOW.0 as i32)) != 0;
    if is_tool_window && !is_app_window {
        return false;
    }

    (unsafe { GetWindowTextLengthW(hwnd) }) > 0 && !is_window_cloaked(hwnd)
}

unsafe extern "system" fn enum_visible_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if !is_main_app_window(hwnd) {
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

struct WindowCollector {
    target_pid: u32,
    hwnds: Vec<HWND>,
}

unsafe extern "system" fn enum_process_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    if !is_main_app_window(hwnd) {
        return BOOL::from(true);
    }

    let mut pid: u32 = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };

    let collector = unsafe { &mut *(lparam.0 as *mut WindowCollector) };
    if pid == collector.target_pid {
        collector.hwnds.push(hwnd);
    }

    BOOL::from(true)
}

fn collect_process_windows(target_pid: u32) -> Vec<HWND> {
    let mut collector = WindowCollector {
        target_pid,
        hwnds: Vec::new(),
    };
    let lparam = LPARAM(std::ptr::addr_of_mut!(collector) as isize);
    let _ = unsafe { EnumWindows(Some(enum_process_windows_proc), lparam) };
    collector.hwnds
}

fn collect_visible_window_pids() -> HashSet<u32> {
    let mut pids = HashSet::with_capacity(64);
    let lparam = LPARAM(std::ptr::addr_of_mut!(pids) as isize);
    let _ = unsafe { EnumWindows(Some(enum_visible_windows_proc), lparam) };
    pids
}


fn read_system_time() -> Option<SystemTimes> {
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

    let idle = filetime_to_u64(global_system_idle_time);
    let total = filetime_to_u64(global_system_kernel_time)
        .saturating_add(filetime_to_u64(global_system_user_time));
    (total > 0).then_some(SystemTimes { idle, total })
}

fn read_physical_memory() -> Option<PhysicalMemory> {
    let mut memory_status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };

    if unsafe { GlobalMemoryStatusEx(&mut memory_status) }.is_err() {
        report_error(4, String::from("Can't read global RAM usage"));
        return None;
    }

    let total_bytes = memory_status.ullTotalPhys;
    let used_bytes = total_bytes.saturating_sub(memory_status.ullAvailPhys);

    Some(PhysicalMemory {total_bytes, used_bytes})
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
            &mut creation, &mut exit,
            &mut kernel, &mut user,
        )
    }
    .ok()?;

    Some(ProcessTimes {
        creation: filetime_to_u64(creation),
        kernel: filetime_to_u64(kernel),
        user: filetime_to_u64(user),
    })
}

fn read_memory_usage(handle: HANDLE) -> Option<f32> {
    const BYTES_PER_MB: f32 = 1024.0 * 1024.0;

    // 1. Private Working Set (exclude paginile partajate, aliniat cu Task Manager)
    let cb_ex2 = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
    let mut counters_ex2 = PROCESS_MEMORY_COUNTERS_EX2 {
        cb: cb_ex2,
        ..Default::default()
    };

    let ok_ex2 = unsafe {
        GetProcessMemoryInfo(
            handle,
            std::ptr::addr_of_mut!(counters_ex2).cast::<PROCESS_MEMORY_COUNTERS>(),
            cb_ex2,
        )
    }
    .is_ok();

    if ok_ex2 {
        return Some(counters_ex2.PrivateWorkingSetSize as f32 / BYTES_PER_MB);
    }

    // 2. Fallback pe WorkingSetSize pentru versiuni mai vechi de Windows
    let cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb,
        ..Default::default()
    };

    unsafe { GetProcessMemoryInfo(handle, &mut counters, cb) }.ok()?;
    Some(counters.WorkingSetSize as f32 / BYTES_PER_MB)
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
        biWidth: width, biHeight: neg_height,
        biPlanes: 1,
        biBitCount: 32, biCompression: BI_RGB.0,
        ..BITMAPINFOHEADER::default()
    };
    Some(bmi)
}

fn compute_subtree(
    pid: u32,
    cache: &HashMap<u32, CachedProcess>,
    children_by_parent: &HashMap<u32, Vec<u32>>,
    totals: &mut HashMap<u32, SubtreeMetrics>,
) -> SubtreeMetrics {
    let mut acc = cache
        .get(&pid)
        .map(SubtreeMetrics::from_proc)
        .unwrap_or_default();

    if let Some(children) = children_by_parent.get(&pid) {
        for &child_pid in children {
            acc.add_assign(compute_subtree(child_pid, cache, children_by_parent, totals));
        }
    }

    let total = acc.clamped();
    totals.insert(pid, total);
    total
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
    match name
        .len()
        .checked_sub(4)
        .filter(|&i| i > 0)
        .and_then(|i| name.get(i..).map(|ext| (i, ext)))
    {
        Some((i, ext)) if ext.eq_ignore_ascii_case(".exe") => name[..i].to_string(),
        _ => name.to_string(),
    }
}

fn resolve_exe_metadata(
    exe_cache: &mut HashMap<Arc<str>, ExeMetadata>,
    process: &mut CachedProcess,
) {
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
    times: Option<ProcessTimes>,
    ram_mb: Option<f32>,
    current_system_time: Option<u64>,
    exe_cache: &mut HashMap<Arc<str>, ExeMetadata>,
    visible_window_pids: &HashSet<u32>,
) -> CachedProcess {
    let (prev_kernel_time, prev_user_time, prev_system_time) = match (times, current_system_time) {
        (Some(t), Some(sys)) => (t.kernel, t.user, sys),
        _ => (0, 0, 0),
    };

    let mut process_buffer = CachedProcess {
        pid: entry.pid,
        parent_pid: entry.parent_pid,
        process_name: Arc::from(entry.process_name.as_str()),
        creation_time: times.map_or(CREATION_TIME_UNKNOWN, |t| t.creation),
        prev_kernel_time,
        prev_user_time,
        prev_system_time,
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

    if let Some(ram_mb) = ram_mb {
        process_buffer.update_memory(ram_mb);
    }

    process_buffer
}

fn refresh_cached_process(
    cached: &mut CachedProcess,
    parent_pid: u32,
    times: Option<ProcessTimes>,
    ram_mb: Option<f32>,
    current_system_time: Option<u64>,
    visible_window_pids: &HashSet<u32>,
) {
    if let (Some(times), Some(sys_time)) = (times, current_system_time) {
        cached.update_cpu(times, sys_time);
    }

    if let Some(ram_mb) = ram_mb {
        cached.update_memory(ram_mb);
    }

    cached.update_group(visible_window_pids.contains(&cached.pid));
    cached.parent_pid = parent_pid;
}

fn extract_file_description(path_lpcwstr: PCWSTR) -> String {
    let mut dummy_handle: u32 = 0;
    let version_info_size =
        unsafe { GetFileVersionInfoSizeW(path_lpcwstr, Some(&mut dummy_handle)) };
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
    }
    .is_ok();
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
        let value =
            unsafe { std::slice::from_raw_parts(value_ptr.cast::<u16>(), value_len as usize) };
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

fn cmp_ascii_ignore_case(a: &str, b: &str) -> Ordering {
    a.bytes()
        .map(|c| c.to_ascii_lowercase())
        .cmp(b.bytes().map(|c| c.to_ascii_lowercase()))
}

fn sort_pids_by_display(
    pids: &mut [u32],
    cache: &HashMap<u32, CachedProcess>,
    totals: Option<&HashMap<u32, SubtreeMetrics>>,
    column: SortColumn,
    order: bool,
) {
    pids.sort_unstable_by(|a, b| {
        let pa = &cache[a];
        let pb = &cache[b];

        let group_ord = (pa.group != GROUP_APPS).cmp(&(pb.group != GROUP_APPS));

        let col_ord = match column {
            SortColumn::Name => cmp_ascii_ignore_case(&pa.app_name, &pb.app_name),
            SortColumn::ProcessName => cmp_ascii_ignore_case(&pa.process_name, &pb.process_name),
            SortColumn::Pid => pa.pid.cmp(&pb.pid),
            SortColumn::Path => cmp_ascii_ignore_case(&pa.path, &pb.path),
            SortColumn::Description => cmp_ascii_ignore_case(&pa.description, &pb.description),
            SortColumn::Cpu => {
                let ca = totals.and_then(|t| t.get(a)).map_or(pa.cpu, |m| m.cpu);
                let cb = totals.and_then(|t| t.get(b)).map_or(pb.cpu, |m| m.cpu);
                ca.total_cmp(&cb)
            }
            SortColumn::Ram => {
                let ra = totals.and_then(|t| t.get(a)).map_or(pa.ram_mb, |m| m.ram_mb);
                let rb = totals.and_then(|t| t.get(b)).map_or(pb.ram_mb, |m| m.ram_mb);
                ra.total_cmp(&rb)
            }
            SortColumn::Net => {
                let na = totals
                    .and_then(|t| t.get(a))
                    .map_or(pa.net_mbps, |m| m.net_mbps);
                let nb = totals
                    .and_then(|t| t.get(b))
                    .map_or(pb.net_mbps, |m| m.net_mbps);
                na.total_cmp(&nb)
            }
        };
        let col_ord = if order { col_ord.reverse() } else { col_ord };

        group_ord
            .then(col_ord)
            .then_with(|| cmp_ascii_ignore_case(&pa.app_name, &pb.app_name))
            .then_with(|| a.cmp(b))
    });
}

fn append_subtree(
    pid: u32,
    depth: u16,
    children_by_parent: &HashMap<u32, Vec<u32>>,
    expanded_pids: &HashSet<u32>,
    visible_rows: &mut Vec<ProcessTreeRow>,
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
    fn update_total_cpu(&mut self, current: SystemTimes) {
        if let Some(prev) = self.prev_system_times {
            let delta_total = current.total.saturating_sub(prev.total);
            if delta_total > 0 {
                let delta_idle = current.idle.saturating_sub(prev.idle);
                let delta_busy = delta_total.saturating_sub(delta_idle);
                let cpu_pct = (delta_busy as f64 / delta_total as f64) * 100.0;
                self.total_cpu = cpu_pct.clamp(0.0, 100.0) as f32;
            }
        }

        self.prev_system_times = Some(current);
    }

    pub fn collect_processes(&mut self) -> Result<(Vec<u32>, Vec<u32>)> {
        let entries = read_snapshot(self.cache.len())?;
        let seen_pids: HashSet<u32> = entries.iter().map(|e| e.pid).collect();

        let system_times = read_system_time();
        if let Some(curr) = system_times {
            self.update_total_cpu(curr);
        }
        let current_system_time = system_times.map(|t| t.total);

        if let Some(mem) = read_physical_memory() {
            self.set_total_ram_mb(mem.used_bytes as f64 / (1024.0 * 1024.0));
            self.total_phys_mb = mem.total_bytes as f64 / (1024.0 * 1024.0);
        }

        let visible_window_pids = collect_visible_window_pids();

        let sys_metrics = read_system_process_metrics();

        let mut added = Vec::new();
        for entry in &entries {
            let sys_entry = sys_metrics.get(&entry.pid).copied();

            // Handle-ul rămâne necesar doar la Cache Miss (pentru path/icon/description)
            // sau ca fallback dacă `sys_entry` lipsește
            let process_handle = if sys_entry.is_none() || !self.cache.contains_key(&entry.pid) {
                open_process(entry.pid)
            } else {
                None
            };

            let times = sys_entry
                .map(|m| m.times)
                .or_else(|| process_handle.as_ref().and_then(|h| read_process_times(h.get())));
            let ram_mb = sys_entry
                .map(|m| m.ram_mb)
                .or_else(|| process_handle.as_ref().and_then(|h| read_memory_usage(h.get())));

            if let Some(cached) = self
                .cache
                .get_mut(&entry.pid)
                .filter(|c| c.is_same_process(times, &entry.process_name))
            {
                refresh_cached_process(
                    cached,
                    entry.parent_pid,
                    times,
                    ram_mb,
                    current_system_time,
                    &visible_window_pids,
                );
            } else {
                let process_handle = process_handle.or_else(|| open_process(entry.pid));
                let process_buffer = build_cached_process(
                    entry,
                    process_handle.as_ref(),
                    times,
                    ram_mb,
                    current_system_time,
                    &mut self.exe_cache,
                    &visible_window_pids,
                );
                self.cache.insert(entry.pid, process_buffer);
                added.push(entry.pid);
            }
        }

        let mut removed = Vec::new();
        self.cache.retain(|&pid, _| {
            let alive = seen_pids.contains(&pid);
            if !alive {
                removed.push(pid);
            }
            alive
        });
        self.expanded_pids.retain(|pid| seen_pids.contains(pid));

        self.rebuild_hierarchy();

        Ok((added, removed))
    }

    pub fn rebuild_hierarchy(&mut self) {
        self.roots.clear();
        self.children_by_parent.clear();

        let mut parent_of: HashMap<u32, u32> = HashMap::with_capacity(self.cache.len());
        for (&pid, proc) in &self.cache {
            if let Some(parent) = self
                .cache
                .get(&proc.parent_pid)
                .filter(|p| is_valid_parent(proc, p))
                .filter(|p| {
                    !p.process_name.eq_ignore_ascii_case("explorer.exe")
                        || proc.process_name.eq_ignore_ascii_case("explorer.exe")
                })
            {
                parent_of.insert(pid, parent.pid);
            }
        }

        for &pid in self.cache.keys() {
            let mut curr = pid;
            for _ in 0..self.cache.len() {
                match parent_of.get(&curr) {
                    Some(&next) => curr = next,
                    None => break,
                }
                if curr == pid {
                    parent_of.remove(&pid);
                    break;
                }
            }
        }

        for &pid in self.cache.keys() {
            if let Some(&parent_pid) = parent_of.get(&pid) {
                self.children_by_parent
                    .entry(parent_pid)
                    .or_default()
                    .push(pid);
            } else {
                self.roots.push(pid);
            }
        }

        self.subtree_totals.clear();
        for &root_pid in &self.roots {
            compute_subtree(
                root_pid,
                &self.cache,
                &self.children_by_parent,
                &mut self.subtree_totals,
            );
        }

        self.sort_hierarchy();
    }

    pub fn sort_hierarchy(&mut self) {
        sort_pids_by_display(
            &mut self.roots,
            &self.cache,
            Some(&self.subtree_totals),
            self.sort_column,
            self.sort_order,
        );
        for children in self.children_by_parent.values_mut() {
            sort_pids_by_display(
                children,
                &self.cache,
                Some(&self.subtree_totals),
                self.sort_column,
                self.sort_order,
            );
        }

        self.rebuild_visible_rows();
    }

    fn collect_subtree_pids(&self, root_pid: u32) -> Vec<u32> {
        let mut pids = Vec::new();
        let mut stack = vec![root_pid];
        let mut visited = HashSet::new();

        while let Some(curr) = stack.pop() {
            if !visited.insert(curr) {
                continue;
            }
            pids.push(curr);
            if let Some(children) = self.children_by_parent.get(&curr) {
                stack.extend(children.iter().copied());
            }
        }

        pids
    }

    pub fn rebuild_visible_rows(&mut self) {
        self.visible_rows.clear();
        for &root_pid in &self.roots {
            append_subtree(
                root_pid,
                0,
                &self.children_by_parent,
                &self.expanded_pids,
                &mut self.visible_rows,
            );
        }
    }

    fn rows_only_response(&self) -> String {
        let response = ProcessesResponse {
            paused: self.paused,

            total_cpu: self.total_cpu,
            total_ram_mb: self.total_ram_mb,
            total_net_mbps: self.total_net,

            added: Vec::new(),
            removed: Vec::new(),
            rows: self.build_rows(),
        };
        serde_json::to_string(&response).unwrap_or_else(|_| String::from("{}"))
    }

    pub fn build_rows(&self) -> Vec<ProcessRefreshInfo<'_>> {
        let filter = self.search_filter.trim();

        if filter.is_empty() {
            return self
                .visible_rows
                .iter()
                .filter_map(|row| {
                    self.cache.get(&row.pid).map(|proc| {
                        let totals = (row.child_count > 0)
                            .then(|| self.subtree_totals.get(&row.pid))
                            .flatten();
                        get_process_refresh_info(proc, row, totals, self.total_phys_mb)
                    })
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

        sort_pids_by_display(
            &mut matching_pids,
            &self.cache,
            None,
            self.sort_column,
            self.sort_order,
        );

        matching_pids
            .into_iter()
            .filter_map(|pid| {
                self.cache.get(&pid).map(|proc| {
                    let flat_row = ProcessTreeRow {
                        pid,
                        depth: 0,
                        child_count: 0,
                        is_expanded: false,
                    };
                    get_process_refresh_info(proc, &flat_row, None, self.total_phys_mb)
                })
            })
            .collect()
    }

    fn terminate_single_process(&mut self, pid: u32) {
        if pid == 0 || pid == 4 || pid == std::process::id() {
            return;
        }

        let handle = match unsafe { OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid) } {
            Ok(h) => OwnedHandle(h),
            Err(e) if e.code() == ERROR_INVALID_PARAMETER.to_hresult() => {
                return;
            }
            Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => {
                report_error(5, format!("Access denied when opening PID {pid}"));
                self.process_handle_open_error = true;
                return;
            }
            Err(e) => {
                report_error(5, format!("Cannot open PID {pid}: {}", e.message()));
                self.process_handle_open_error = true;
                return;
            }
        };

        let hwnds = collect_process_windows(pid);
        if !hwnds.is_empty() {
            let mut sent_any = false;
            for hwnd in hwnds {
                if unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok() {
                    sent_any = true;
                }
            }

            if sent_any && unsafe { WaitForSingleObject(handle.get(), 1000) } == WAIT_OBJECT_0 {
                return;
            }
        }

        if let Err(e) = unsafe { TerminateProcess(handle.get(), 1) } {
            let msg = if e.code() == ERROR_ACCESS_DENIED.to_hresult() {
                format!("Access denied when terminating PID {pid}")
            } else {
                format!("Cannot terminate PID {pid}: {}", e.message())
            };
            report_error(5, msg);
            self.process_close_error = true;
        }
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
    proc: &'a CachedProcess,
    row: &ProcessTreeRow,
    totals: Option<&SubtreeMetrics>,
    total_phys_mb: f64,
) -> ProcessRefreshInfo<'a> {
    let m = totals
        .copied()
        .unwrap_or_else(|| SubtreeMetrics::from_proc(proc));

    let cpu = m.cpu.clamp(0.0, 100.0);
    let cpu_ratio = (cpu / 100.0).clamp(0.0, 1.0);
    // Calculat din MB / total_phys_mb înainte de conversia la GB pentru afișare
    let ram_ratio = if total_phys_mb > 0.0 {
        (m.ram_mb as f64 / total_phys_mb).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let net_ratio = (m.net_mbps / NET_REFERENCE_MBPS).clamp(0.0, 1.0);

    ProcessRefreshInfo {
        pid: proc.pid,
        depth: row.depth.min(u8::MAX as u16) as u8,
        child_count: row.child_count.min(u8::MAX as usize) as u8,
        is_expanded: row.is_expanded,
        group: &proc.group,
        cpu,
        cpu_ratio,
        ram_mb: (m.ram_mb * 10.0).round() / 10.0,
        ram_ratio,
        net_mbps: m.net_mbps.round().max(0.0) as u16,
        net_ratio,
    }
}

#[qobject(Singleton)]
impl Processes {
    fn set_total_ram_mb(&mut self, amt: f64) {
        self.total_ram_mb = amt;
    }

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

                total_cpu: self.total_cpu,
                total_ram_mb: self.total_ram_mb,
                total_net_mbps: self.total_net,

                added: Vec::new(),
                removed: Vec::new(),
                rows: Vec::new(),
            })
            .unwrap()
        } else {
            let (added_pids, removed) = match self.collect_processes() {
                Ok(changes) => changes,
                Err(e) => {
                    let default_err = ProcessesResponse {
                        paused: self.paused,

                        total_cpu: self.total_cpu,
                        total_ram_mb: self.total_ram_mb,
                        total_net_mbps: self.total_net,

                        added: Vec::new(),
                        removed: Vec::new(),
                        rows: Vec::new(),
                    };

                    report_error(3, e.message());
                    return serde_json::to_string(&default_err).unwrap();
                }
            };
            let added: Vec<_> = added_pids
                .iter()
                .filter_map(|pid| self.cache.get(pid).map(get_process_base_info))
                .collect();
            let rows = self.build_rows();

            let final_proc = ProcessesResponse {
                paused: false,

                total_cpu: self.total_cpu,
                total_ram_mb: self.total_ram_mb,
                total_net_mbps: self.total_net,

                added,
                removed,
                rows,
            };

            serde_json::to_string(&final_proc).unwrap_or_else(|_| String::from("{}"))
        }
    }

    #[qslot]
    pub fn toggle_expand(&mut self, pid: u32) -> String {
        if self.search_filter.trim().is_empty() && self.children_by_parent.contains_key(&pid) {
            if !self.expanded_pids.remove(&pid) {
                self.expanded_pids.insert(pid);
            }
            self.rebuild_visible_rows();
        }

        self.rows_only_response()
    }

    #[qslot]
    pub fn filter_by_name(&mut self, name: String) -> String {
        self.search_filter = name;
        self.rows_only_response()
    }

    #[qslot]
    pub fn sort_by(&mut self, column_label: String) -> String {
        if let Some(column) = SortColumn::from_label(&column_label) {
            if self.sort_column == column {
                self.sort_order = !self.sort_order;
            } else {
                self.sort_column = column;
                self.sort_order = !column.default_ascending();
            }
            self.sort_hierarchy();
        }

        self.rows_only_response()
    }

    #[qslot]
    pub fn kill_process(&mut self, pid: u32) {
        self.process_handle_open_error = false;
        self.process_close_error = false;
        
        terminate_elevated_fallback(pid);

        for target_pid in self.collect_subtree_pids(pid) {
            self.terminate_single_process(target_pid);
        }
    }

    #[qslot]
    pub fn open_process_location(&self, pid: u32) {
        let Some(proc) = self.cache.get(&pid) else {
            return;
        };
        if proc.path.is_empty() {
            return;
        }

        let _cg = ComGuard::init();

        let path = proc.path.to_string();

        std::thread::spawn(move || {
            let _cg = ComGuard::init();

            let wide_path: Vec<u16> = path
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            let path_ptr = PCWSTR::from_raw(wide_path.as_ptr());

            unsafe {
                let pidl = ILCreateFromPathW(path_ptr);
                if pidl.is_null() {
                    report_error(
                        5,
                        format!("Cannot resolve shell item for path: {path}"),
                    );
                    return;
                }

                if let Err(e) = SHOpenFolderAndSelectItems(pidl, None, 0) {
                    report_error(
                        5,
                        format!("Cannot open Explorer for {path}: {}", e.message()),
                    );
                }

                ILFree(Some(pidl));
            }
        });
    }

    #[qslot]
    pub fn search_online(&self, pid: u32) {
        let Some(proc) = self.cache.get(&pid) else {
            return;
        };

        let target_name = if !proc.process_name.is_empty() {
        proc.process_name.as_ref()
        } else if !proc.app_name.is_empty() {
            proc.app_name.as_str()
        } else {
            return;
        };

        let query = if is_system_process(proc) {
            format!("[win32] {target_name}")
        } else {
            target_name.to_string()
        };

        let url = format!(
            "https://www.google.com/search?q={}",
            percent_encode_query(&query)
        );

        std::thread::spawn(move || {
        if let Err(e) = open::that(&url) {
            report_error(7, format!("Can't search for '{query}': {e}"));
        }
    });
    }

    #[qslot]
    pub fn open_properties(&mut self, pid: u32) {
        todo!()
    }
}