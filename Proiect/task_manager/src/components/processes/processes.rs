use qtbridge::qobject;

#[derive(Default, Clone)]
pub struct Process {
    pub pid: u32,
    pub group: String, // "Apps" sau "Background processes"
    pub app_name: String,
    pub path: String,
    pub process_name: String,
    pub description: String,
    pub icon_kind: String,
    pub icon_color: String,
    pub icon_source: String,
    pub expanded: bool,
    pub cpu: f32,
    pub cpu_ratio: f32,
    pub ram_mb: f32,
    pub ram_ratio: f32,
    pub net_mbps: f32,
    pub net_ratio: f32,
    pub children: Vec<Process>,
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

impl Process {
    pub fn to_json(&self) -> String {
        let children_json: Vec<String> = self.children.iter().map(|c| c.to_json()).collect();
        format!(
            concat!(
                "{{",
                "\"pid\":{},",
                "\"appName\":\"{}\",",
                "\"path\":\"{}\",",
                "\"processName\":\"{}\",",
                "\"description\":\"{}\",",
                "\"iconKind\":\"{}\",",
                "\"iconColor\":\"{}\",",
                "\"iconSource\":\"{}\",",
                "\"expanded\":{},",
                "\"cpu\":\"{:.1}\",",
                "\"cpuRatio\":{:.3},",
                "\"ram\":\"{:.1}\",",
                "\"ramRatio\":{:.3},",
                "\"net\":\"{:.2}\",",
                "\"netRatio\":{:.3},",
                "\"children\":[{}]",
                "}}"
            ),
            self.pid,
            escape_json(&self.app_name),
            escape_json(&self.path),
            escape_json(&self.process_name),
            escape_json(&self.description),
            escape_json(&self.icon_kind),
            escape_json(&self.icon_color),
            escape_json(&self.icon_source),
            self.expanded,
            self.cpu, self.cpu_ratio,
            self.ram_mb, self.ram_ratio,
            self.net_mbps, self.net_ratio,
            children_json.join(",")
        )
    }

    fn matches_filter(&self, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }

        self.app_name.to_lowercase().contains(query)
            || self.process_name.to_lowercase().contains(query)
            || self.description.to_lowercase().contains(query)
            || self.pid.to_string().contains(query)
            || self.children.iter().any(|c| c.matches_filter(query))
    }
}

pub struct Processes {
    raw_processes: Vec<Process>,
    search_filter: String,
    refresh_speed_ms: u16,
}

impl Default for Processes {
    fn default() -> Self {
        Self {
            raw_processes: vec![],
            search_filter: String::new(),
            refresh_speed_ms: 1000,
        }
    }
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
        if self.refresh_speed_ms > 0 {
            // Aici vei popula/actualiza `self.raw_processes` din sistem
        }
        self.get_processes_json()
    }

    #[qslot]
    pub fn get_processes_json(&self) -> String {
        let mut apps = Vec::new();
        let mut background = Vec::new();

        for proc in &self.raw_processes {
            if !proc.matches_filter(&self.search_filter) {
                continue;
            }
            if proc.group == "Background processes" {
                background.push(proc.to_json());
            } else {
                apps.push(proc.to_json());
            }
        }

        format!(
            "[{{\"title\":\"Apps\",\"processes\":[{}]}},{{\"title\":\"Background processes\",\"processes\":[{}]}}]",
            apps.join(","),
            background.join(",")
        )
    }

    #[qslot]
    pub fn toggle_expanded(&mut self, pid: u32) -> String {
        if let Some(proc) = self.raw_processes.iter_mut().find(|p| p.pid == pid) {
            proc.expanded = !proc.expanded;
        }
        self.get_processes_json()
    }

    #[qslot]
    pub fn filter_by_name(&mut self, name: String) -> String {
        self.search_filter = name.trim().to_lowercase();
        self.get_processes_json()
    }

    #[qslot]
    pub fn kill_process(&mut self, _pid: u32) {}

    #[qslot]
    pub fn open_process_location(&self, _pid: u32) {}

    #[qslot]
    pub fn search_online(&self, _pid: u32) {}

    #[qslot]
    pub fn open_properties(&mut self, _pid: u32) {}
}