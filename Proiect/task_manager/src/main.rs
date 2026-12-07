use qtbridge::{include_bytes_qml, qobject, QApp};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetForegroundWindow, LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL,
    IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, WM_SETICON,
};

#[path = "components/processes/processes.rs"]
mod processes;

#[derive(Clone, Deserialize, Serialize)]
struct Settings {
    default_tab: u8,
    refresh_speed_ms: u16,
    group_by_type: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            default_tab: 0,
            refresh_speed_ms: 1000,
            group_by_type: true,
        }
    }
}

fn settings_file_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("Rs-Manager");

    let _ = std::fs::create_dir_all(&base);
    base.join("settings.json")
}

fn read_settings() -> Settings {
    let path = settings_file_path();

    let content = match std::fs::read_to_string(&path) {
        Ok(text) if !text.trim().is_empty() => text,

        Ok(_) => {
            let defaults = Settings::default();
            save_settings(&defaults);
            return defaults;
        }

        Err(_) => {
            let defaults = Settings::default();
            save_settings(&defaults);
            return defaults;
        }
    };

    match serde_json::from_str::<Settings>(&content) {
        Ok(settings) => settings,
        Err(_) => {
            let defaults = Settings::default();
            save_settings(&defaults);
            defaults
        }
    }
}

fn save_settings(settings: &Settings) {
    let path = settings_file_path();
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = std::fs::write(path, json);
    }
}

pub struct AppState {
    active_tab: u8,
    settings: Settings,
}

impl Default for AppState {
    fn default() -> Self {
        let settings = read_settings();

        Self {
            active_tab: settings.default_tab,
            settings,
        }
    }
}

#[qobject(Singleton)]
impl AppState {
    #[qslot]
    fn init_window_icon(&self, is_dark: bool) {
        #[cfg(target_os = "windows")]
        apply_windows_app_icon(!is_dark);
    }

    #[qslot]
    fn set_active_tab(&mut self, index: u8) {
        self.active_tab = index;
    }

    #[qslot]
    fn active_tab(&self) -> u8 {
        self.active_tab
    }

    #[qslot]
    fn set_default_tab(&mut self, index: u8) {
        self.settings.default_tab = index;
        save_settings(&self.settings);
    }

    #[qslot]
    fn default_tab(&self) -> u8 {
        self.settings.default_tab
    }

    #[qslot]
    fn set_refresh_speed_ms(&mut self, ms: u16) {
        self.settings.refresh_speed_ms = ms;
        save_settings(&self.settings);
    }

    #[qslot]
    fn refresh_speed_ms(&self) -> u16 {
        self.settings.refresh_speed_ms
    }

    #[qslot]
    fn set_group_by_type(&mut self, enabled: bool) {
        self.settings.group_by_type = enabled;
        save_settings(&self.settings);
    }

    #[qslot]
    fn group_by_type(&self) -> bool {
        self.settings.group_by_type
    }
}

#[cfg(target_os = "windows")]
fn apply_windows_app_icon(is_dark: bool) {
    unsafe {
        let hinstance = GetModuleHandleW(std::ptr::null());
        let icon_id = (if is_dark { 2usize } else { 1usize }) as *const u16;

        let hicon_big = LoadImageW(hinstance, icon_id, IMAGE_ICON, 32, 32, LR_SHARED);
        let hicon_small = LoadImageW(
            hinstance,
            icon_id,
            IMAGE_ICON,
            16,
            16,
            LR_DEFAULTSIZE | LR_SHARED,
        );

        let title_wide: Vec<u16> = "Rs-Manager\0".encode_utf16().collect();
        let mut hwnd = FindWindowW(std::ptr::null(), title_wide.as_ptr());
        if hwnd.is_null() {
            hwnd = GetForegroundWindow();
        }

        if !hwnd.is_null() {
            if !hicon_big.is_null() {
                SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, hicon_big as isize);
            }
            if !hicon_small.is_null() {
                SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, hicon_small as isize);
            }
        }
    }
}

fn main() {
    include_bytes_qml!("Theme.qml", "app");
    include_bytes_qml!("qmldir", "app");
    include_bytes_qml!("Main.qml", "app");
    include_bytes_qml!("components", "app");

    QApp::new()
        .register::<AppState>()
        .register::<processes::Processes>()
        .load_qml_from_file("qrc:/app/Main.qml")
        .run();
}