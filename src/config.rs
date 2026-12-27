use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum WidgetKind {
    AnalogClock,
    WorldClock,
    Calendar,
    CpuGauge,
    RamGauge,
    TelemetryChart,
    PomodoroRing,
    Notes,
    Checklist,
    Launcher,
    SysInfo,
}

impl WidgetKind {
    pub const ALL: &'static [WidgetKind] = &[
        WidgetKind::AnalogClock,
        WidgetKind::WorldClock,
        WidgetKind::Calendar,
        WidgetKind::CpuGauge,
        WidgetKind::RamGauge,
        WidgetKind::TelemetryChart,
        WidgetKind::PomodoroRing,
        WidgetKind::Notes,
        WidgetKind::Checklist,
        WidgetKind::Launcher,
        WidgetKind::SysInfo,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            WidgetKind::AnalogClock => "Analog Clock",
            WidgetKind::WorldClock => "World Clock (4 Cities)",
            WidgetKind::Calendar => "Calendar Month",
            WidgetKind::CpuGauge => "CPU Radial Gauge",
            WidgetKind::RamGauge => "RAM Radial Gauge",
            WidgetKind::TelemetryChart => "Live CPU & Net Graph",
            WidgetKind::PomodoroRing => "Focus Timer Ring",
            WidgetKind::Notes => "Sticky Notes",
            WidgetKind::Checklist => "Reminders / Tasks",
            WidgetKind::Launcher => "Quick Launch Dock",
            WidgetKind::SysInfo => "Drives & Uptime",
        }
    }

    pub fn default_size(&self) -> (f32, f32) {
        match self {
            WidgetKind::AnalogClock => (176.0, 176.0),
            WidgetKind::WorldClock => (376.0, 162.0),
            WidgetKind::Calendar => (232.0, 224.0),
            WidgetKind::CpuGauge => (168.0, 168.0),
            WidgetKind::RamGauge => (168.0, 168.0),
            WidgetKind::TelemetryChart => (336.0, 196.0),
            WidgetKind::PomodoroRing => (192.0, 212.0),
            WidgetKind::Notes => (272.0, 212.0),
            WidgetKind::Checklist => (272.0, 224.0),
            WidgetKind::Launcher => (304.0, 132.0),
            WidgetKind::SysInfo => (256.0, 190.0),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetInstance {
    pub id: u32,
    pub kind: WidgetKind,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(default = "default_true")]
    pub visible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChecklistItem {
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LaunchItem {
    pub label: String,
    pub target: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum AccentTheme {
    Emerald,
    Teal,
    Sky,
    Violet,
    Amber,
    Rose,
}

impl AccentTheme {
    pub const ALL: &'static [AccentTheme] = &[
        AccentTheme::Emerald,
        AccentTheme::Teal,
        AccentTheme::Sky,
        AccentTheme::Violet,
        AccentTheme::Amber,
        AccentTheme::Rose,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            AccentTheme::Emerald => "Emerald",
            AccentTheme::Teal => "Teal",
            AccentTheme::Sky => "Sky",
            AccentTheme::Violet => "Violet",
            AccentTheme::Amber => "Amber",
            AccentTheme::Rose => "Rose",
        }
    }

    pub fn rgb(&self) -> (u8, u8, u8) {
        match self {
            AccentTheme::Emerald => (16, 212, 130),
            AccentTheme::Teal => (45, 212, 191),
            AccentTheme::Sky => (56, 189, 248),
            AccentTheme::Violet => (167, 139, 250),
            AccentTheme::Amber => (251, 191, 36),
            AccentTheme::Rose => (251, 113, 133),
        }
    }
}

fn default_true() -> bool { true }
fn default_zoom() -> f32 { 1.0 }
fn default_opacity() -> f32 { 0.84 }
fn default_accent() -> AccentTheme { AccentTheme::Sky }
fn default_tz_offset() -> i32 { 330 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub next_id: u32,
    pub widgets: Vec<WidgetInstance>,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "default_true")]
    pub snap_to_grid: bool,
    #[serde(default)]
    pub always_on_top: bool,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default)]
    pub start_with_windows: bool,
    #[serde(default = "default_opacity")]
    pub card_opacity: f32,
    #[serde(default = "default_accent")]
    pub accent: AccentTheme,
    #[serde(default = "default_zoom")]
    pub zoom: f32,
    #[serde(default = "default_tz_offset")]
    pub tz_offset_minutes: i32,
    #[serde(default)]
    pub notes_text: String,
    #[serde(default)]
    pub checklist: Vec<ChecklistItem>,
    #[serde(default)]
    pub launch_items: Vec<LaunchItem>,
    #[serde(default)]
    pub window_width: Option<f32>,
    #[serde(default)]
    pub window_height: Option<f32>,
    #[serde(default)]
    pub window_x: Option<f32>,
    #[serde(default)]
    pub window_y: Option<f32>,
    #[serde(default)]
    pub window_maximized: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        let mk = |id: u32, kind: WidgetKind, x: f32, y: f32| {
            let (w, h) = kind.default_size();
            WidgetInstance { id, kind, x, y, w, h, visible: true }
        };

        Self {
            next_id: 10,
            widgets: vec![
                mk(1, WidgetKind::Calendar, 32.0, 32.0),
                mk(2, WidgetKind::WorldClock, 280.0, 32.0),
                mk(3, WidgetKind::AnalogClock, 672.0, 32.0),
                mk(4, WidgetKind::CpuGauge, 864.0, 32.0),
                mk(5, WidgetKind::RamGauge, 1048.0, 32.0),
                mk(6, WidgetKind::TelemetryChart, 32.0, 272.0),
                mk(7, WidgetKind::PomodoroRing, 384.0, 212.0),
                mk(8, WidgetKind::Notes, 592.0, 224.0),
                mk(9, WidgetKind::Checklist, 880.0, 224.0),
            ],
            locked: false,
            snap_to_grid: true,
            always_on_top: false,
            close_to_tray: true,
            start_with_windows: false,
            card_opacity: 0.84,
            accent: AccentTheme::Sky,
            zoom: 1.0,
            tz_offset_minutes: 330,
            notes_text: "Design ideas\n- Ship Pinboard v2.0 glass cards\n- Review open PRs in PushPull\n- Keep desktop calm & minimal".into(),
            checklist: vec![
                ChecklistItem { text: "Check PushPull repos & PRs".into(), done: false },
                ChecklistItem { text: "Plan top 2 tasks for today".into(), done: true },
                ChecklistItem { text: "Deep focus 25m block".into(), done: false },
            ],
            launch_items: vec![
                LaunchItem { label: "PushPull".into(), target: "E:\\Projects\\built-apps\\PushPull.exe".into() },
                LaunchItem { label: "Quickey".into(), target: "E:\\Projects\\built-apps\\Quickey.exe".into() },
                LaunchItem { label: "Terminal".into(), target: "wt.exe".into() },
                LaunchItem { label: "VS Code".into(), target: "code.exe".into() },
                LaunchItem { label: "Explorer".into(), target: "E:\\Projects".into() },
                LaunchItem { label: "GitHub".into(), target: "https://github.com".into() },
            ],
            window_width: Some(1240.0),
            window_height: Some(520.0),
            window_x: None,
            window_y: None,
            window_maximized: false,
        }
    }
}

pub fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("pinboard").join("config_v2.json"))
}

impl AppConfig {
    pub fn load() -> Self {
        let Some(p) = config_path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(&p) else {
            let def = Self::default();
            let _ = def.save();
            return def;
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let Some(p) = config_path() else {
            return Err("Config dir unavailable".into());
        };
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = p.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        if p.exists() {
            let _ = fs::remove_file(&p);
        }
        fs::rename(&tmp, &p).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_widgets_have_unique_ids() {
        let cfg = AppConfig::default();
        let mut seen = std::collections::HashSet::new();
        for w in &cfg.widgets {
            assert!(seen.insert(w.id));
        }
    }

    #[test]
    fn accent_rgb_is_valid() {
        for a in AccentTheme::ALL {
            let (r, g, b) = a.rgb();
            assert!(r > 0 || g > 0 || b > 0);
        }
    }
}
