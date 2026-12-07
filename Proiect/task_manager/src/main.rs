use qtbridge::{include_bytes_qml, qobject, QApp};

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