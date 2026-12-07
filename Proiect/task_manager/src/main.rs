use qtbridge::{include_bytes_qml, qobject, QApp};

use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetForegroundWindow, LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL,
    IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, WM_SETICON,
};

#[path = "components/processes/processes.rs"]
mod processes;

#[derive(Default)]
pub struct AppState {
    active_tab: u8,
    default_tab: u8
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
        self.default_tab = index;
    }

    #[qslot]
    fn default_tab(&self) -> u8 {
        self.default_tab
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
            icon_id, IMAGE_ICON,
            16, 16,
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