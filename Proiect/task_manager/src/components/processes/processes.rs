use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use qtbridge::qobject;

use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, QueryFullProcessImageNameW,
    GetSystemTimes, 
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ
};
use windows::core::{Result, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE, FILETIME};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};

use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::Storage::FileSystem::GetFileVersionInfoW;
use windows::Win32::UI::Shell::ExtractIconExW;


pub struct ProcessError {
    code: u8,
    message: String
}
/*Coduri
    1 - nu se pot afla global system times
    2 - nu se poate afla calea executabilului
    3 - nu se pot afla process times
    4 - nu se poate citi RAM total
*/

static ERRORS: Mutex<Vec<ProcessError>> = Mutex::new(Vec::new());


#[derive(Debug)]
pub struct CachedProcess {
    pub pid: u32, /*x*/
    pub parent_pid: u32, /*x*/
    
    pub group: String,
    pub app_name: String,
    pub path: String,
    pub process_name: String,
    pub description: String,
    pub icon_source: String,
    
    pub creation_time: u64,
    pub prev_kernel_time: u64,
    pub prev_user_time: u64,

    pub cpu: f32,
    pub cpu_ratio: f32,
    pub ram_mb: f32,
    pub ram_ratio: f32,
    pub net_mbps: f32,
    pub net_ratio: f32,
}

impl Default for CachedProcess {
    fn default() -> Self {
        Self {
            pid: u32::MAX,
            parent_pid: 0,
            
            group: String::from("Background"),
            app_name: String::from(""),
            path: String::from(""),
            process_name: String::from(""),
            description: String::from(""),
            icon_source: String::from(""),
            
            creation_time: 0,
            prev_kernel_time: 0,
            prev_user_time: 0,
            
            cpu: 0.0,
            cpu_ratio: 0.0,
            ram_mb: 0.0,
            ram_ratio: 0.0,
            net_mbps: 0.0,
            net_ratio: 0.0
        }
    }
}

pub struct ExeMetadata {
    pub description: String,
    pub icon_source: String,
}

pub struct Processes {
    cache: HashMap<u32, CachedProcess>,       
    exe_cache: HashMap<String, ExeMetadata>,  
    expanded_pids: HashSet<u32>,              
    prev_system_time: u64,                    

    search_filter: String,
    refresh_speed_ms: u16,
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


fn snapshot_processes() -> Result<HANDLE> {
    unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }
}

impl Processes {
    pub fn collect_processes(&mut self) -> Result<()> {
        let total_processes: HANDLE = snapshot_processes()?;
        let mut seen_pids: HashSet<u32> = HashSet::new();

        let mut global_system_idle_time = FILETIME::default();
        let mut global_system_user_time = FILETIME::default();
        let mut global_system_kernel_time = FILETIME::default();

        let mut memory_status = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };

        let mut current_system_time = 0u64;
        unsafe {
            if GetSystemTimes(
                Some(&mut global_system_idle_time),
                Some(&mut global_system_kernel_time),
                Some(&mut global_system_user_time),
            ).is_ok() {
                current_system_time =
                    filetime_to_u64(global_system_kernel_time) + filetime_to_u64(global_system_user_time);
            }
        }
        
        unsafe {
            if GlobalMemoryStatusEx(&mut memory_status).is_err() {
                ERRORS.lock().unwrap().push(ProcessError { 
                    code: 4, message: String::from("Can't read global RAM usage") 
                });
            }
        }

        let mut process_entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };

        unsafe {
            if Process32FirstW(total_processes, &mut process_entry).is_ok() {
                loop {
                    let pid = process_entry.th32ProcessID;
                    let parent_pid = process_entry.th32ParentProcessID;
                    seen_pids.insert(pid);

                    let mut current_creation_time = 0u64;
                    let mut current_kernel_time = 0u64;
                    let mut current_user_time = 0u64;
                    let mut process_handle: Option<HANDLE> = None;

                    if pid != 0 {
                        if let Ok(handle) = OpenProcess(
                            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
                            false,
                            pid,
                        )
                        .or_else(|_| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)) {
                            let mut creation = FILETIME::default();
                            let mut exit = FILETIME::default();
                            let mut kernel = FILETIME::default();
                            let mut user = FILETIME::default();

                            if GetProcessTimes(
                                handle,
                                &mut creation,
                                &mut exit,
                                &mut kernel,
                                &mut user,
                            ).is_ok() {
                                current_creation_time = filetime_to_u64(creation);
                                current_kernel_time = filetime_to_u64(kernel);
                                current_user_time = filetime_to_u64(user);
                            }

                            process_handle = Some(handle);
                        }
                    }

                    if let Some(cached) = self
                    .cache
                    .get_mut(&pid)
                    .filter(|c| c.creation_time == current_creation_time)
                    {
                        let delta_system = current_system_time.saturating_sub(self.prev_system_time);
                        if delta_system > 0 && self.prev_system_time > 0 {
                            let prev_proc = cached.prev_kernel_time + cached.prev_user_time;
                            let curr_proc = current_kernel_time + current_user_time;
                            let delta_proc = curr_proc.saturating_sub(prev_proc);
                            
                            let cpu_pct = (delta_proc as f32 / delta_system as f32) * 100.0;
                            cached.cpu = cpu_pct.clamp(0.0, 100.0);
                            cached.cpu_ratio = (cached.cpu / 100.0).clamp(0.0, 1.0);
                        }
                        cached.prev_kernel_time = current_kernel_time;
                        cached.prev_user_time = current_user_time;

                        if let  Some(handle) = process_handle {
                            let mut process_mem_counters = PROCESS_MEMORY_COUNTERS {
                                cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                                ..Default::default()
                            };

                            if GetProcessMemoryInfo(
                                handle, 
                                &mut process_mem_counters, 
                                process_mem_counters.cb
                            ).is_ok() {
                                cached.ram_mb = (process_mem_counters.WorkingSetSize as f32) / (1024.0 * 1024.0); 
                                cached.ram_ratio = if memory_status.ullTotalPhys > 0 {
                                    ((process_mem_counters.WorkingSetSize as f64 / memory_status.ullTotalPhys as f64) as f32).clamp(0.0, 1.0)
                                } else {
                                    0.0
                                }
                            }
                        }
                        
                        cached.parent_pid = parent_pid;
                    } else {
                        // === PROCES NOU SAU PID RECICLAT (Cache Miss) ===

                        let mut process_buffer = CachedProcess {
                            pid, parent_pid,
                            process_name: utf16_slice_to_string(&process_entry.szExeFile),
                            creation_time: current_creation_time,
                            prev_kernel_time: current_kernel_time, prev_user_time: current_user_time,
                            ..Default::default()
                        };

                        if let Some(handle) = process_handle {
                            let mut buf = [0u16; 1024];
                            let mut len = buf.len() as u32;

                            if QueryFullProcessImageNameW(
                                handle,
                                PROCESS_NAME_WIN32,
                                PWSTR::from_raw(buf.as_mut_ptr()),
                                &mut len,
                            ) .is_ok() {
                                process_buffer.path = String::from_utf16_lossy(&buf[..len as usize]);
                            } else {
                                ERRORS.lock().unwrap().push(ProcessError {
                                    code: 2, message: format!("Cannot get executable path for process {}", process_buffer.pid)
                                });
                            }
                        }

                        if let Some(exe_meta) = self.exe_cache.get(&process_buffer.path) {
                            process_buffer.description = exe_meta.description.clone();
                            process_buffer.icon_source = exe_meta.icon_source.clone();
                        } else if !process_buffer.path.is_empty() {
                            // === EXECUTABIL NOU (nu este în `self.exe_cache`) ===

                            // 1. Extrage descrierea (FileDescription) din .exe
                            //    (GetFileVersionInfoSizeW -> GetFileVersionInfoW -> VerQueryValueW)
                            // 2. Extrage iconița din .exe (SHGetFileInfoW / ExtractIconExW),
                            //    convertește HICON în format afișabil în QML (icon_source) + DestroyIcon
                            // 3. Inserează noua intrare ExeMetadata în `self.exe_cache` cu cheia `process_buffer.path`
                        }

                        // 4. Setează process_buffer.app_name (din description dacă nu e gol,
                        //    altfel din process_name fără extensia ".exe")
                        // 5. Clasifică process_buffer.group ("Apps" dacă are fereastră principală vizibilă,
                        //    altfel "Background processes")
                        if let  Some(handle) = process_handle {
                            let mut process_mem_counters = PROCESS_MEMORY_COUNTERS {
                                cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
                                ..Default::default()
                            };

                            if GetProcessMemoryInfo(
                                handle, 
                                &mut process_mem_counters, 
                                process_mem_counters.cb
                            ).is_ok() {
                                process_buffer.ram_mb = (process_mem_counters.WorkingSetSize as f32) / (1024.0 * 1024.0); 
                                process_buffer.ram_ratio = if memory_status.ullTotalPhys > 0 {
                                    ((process_mem_counters.WorkingSetSize as f64 / memory_status.ullTotalPhys as f64) as f32).clamp(0.0, 1.0)
                                } else {
                                    0.0
                                }
                            }
                        }
                        self.cache.insert(pid, process_buffer);
                    }

                    if let Some(handle) = process_handle {
                        let _ = CloseHandle(handle);
                    }

                    if Process32NextW(total_processes, &mut process_entry).is_err() {
                        break;
                    }
                }
            }

            CloseHandle(total_processes)?;
        }

        self.cache.retain(|pid, _| seen_pids.contains(pid));
        self.expanded_pids.retain(|pid| seen_pids.contains(pid));

        self.prev_system_time = current_system_time;

        // 3. Reconstruiește ierarhia părinte-copil după `parent_pid`, aplică `self.expanded_pids` și `self.search_filter`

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
        self.refresh_speed_ms = match speed_label.as_str() {
            "High" => 400,
            "Medium" => 1000,
            "Low" => 3000,
            "Paused" => 0,
            _ => 1000,
        };
    }

    #[qslot]
    pub fn refresh_speed_ms(&self) -> u16 {
        self.refresh_speed_ms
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