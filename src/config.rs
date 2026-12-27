use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum WidgetKind {
    Clock,
    SysMon,
    Network,
    Notes,
    Pomodoro,
    Checklist,
    Launcher,
    SysInfo,
}

impl WidgetKind {
    pub const ALL: &'static [WidgetKind] = &[
        WidgetKind::Clock,
        WidgetKind::SysMon,
        WidgetKind::Network,
        WidgetKind::Notes,
        WidgetKind::Pomodoro,
        WidgetKind::Checklist,
        WidgetKind::Launcher,
        WidgetKind::SysInfo,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            WidgetKind::Clock => "Clock & Day Progress",
            WidgetKind::SysMon => "System Monitor",
            WidgetKind::Network => "Network Speed",
            WidgetKind::Notes => "Quick Notes",
            WidgetKind::Pomodoro => "Focus Timer",
            WidgetKind::Checklist => "Daily Checklist",
            WidgetKind::Launcher => "Quick Launch Dock",
            WidgetKind::SysInfo => "System & Drives",
        }
    }

    pub fn default_size(&self) -> (f32, f32) {
        match self {
            WidgetKind::Clock => (280.0, 152.0),
            WidgetKind::SysMon => (320.0, 200.0),
            WidgetKind::Network => (300.0, 168.0),
            WidgetKind::Notes => (310.0, 220.0),
            WidgetKind::Pomodoro => (260.0, 176.0),
            WidgetKind::Checklist => (300.0, 220.0),
            WidgetKind::Launcher => (300.0, 156.0),
            WidgetKind::SysInfo => (300.0, 190.0),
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
    #[serde(default)]
    pub pinned: bool,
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
    Amber,
    Rose,
}

impl AccentTheme {
    pub const ALL: &'static [AccentTheme] = &[
        AccentTheme::Emerald,
        AccentTheme::Teal,
        AccentTheme::Sky,
        AccentTheme::Amber,
        AccentTheme::Rose,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            AccentTheme::Emerald => "Emerald",
            AccentTheme::Teal => "Teal",
            AccentTheme::Sky => "Sky",
            AccentTheme::Amber => "Amber",
            AccentTheme::Rose => "Rose",
        }
    }

    pub fn rgb(&self) -> (u8, u8, u8) {
        match self {
            AccentTheme::Emerald => (15, 191, 117),
            AccentTheme::Teal => (20, 184, 166),
            AccentTheme::Sky => (56, 189, 248),
            AccentTheme::Amber => (245, 158, 11),
            AccentTheme::Rose => (244, 63, 94),
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_zoom() -> f32 {
    1.0
}

fn default_opacity() -> f32 {
    0.96
}

fn default_accent() -> AccentTheme {
    AccentTheme::Teal
}

fn default_tz_offset() -> i32 {
    330 // IST (+05:30) default local hint; user can change in Clock widget
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub next_id: u32,
    pub widgets: Vec<WidgetInstance>,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "default_true")]
    pub snap_to_grid: bool,
    #[serde(default)]
    pub pin_to_bottom: bool,
    #[serde(default)]
    pub always_on_top: bool,
    #[serde(default)]
    pub compact_toolbar: bool,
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
    pub use_24h: bool,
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
            WidgetInstance {
                id,
                kind,
                x,
                y,
                w,
                h,
                visible: true,
                pinned: false,
            }
        };

        Self {
            next_id: 9,
            widgets: vec![
                mk(1, WidgetKind::Clock, 24.0, 20.0),
                mk(2, WidgetKind::SysMon, 320.0, 20.0),
                mk(3, WidgetKind::Network, 656.0, 20.0),
                mk(4, WidgetKind::Pomodoro, 24.0, 188.0),
                mk(5, WidgetKind::Notes, 300.0, 236.0),
                mk(6, WidgetKind::Checklist, 626.0, 204.0),
                mk(7, WidgetKind::Launcher, 24.0, 380.0),
                mk(8, WidgetKind::SysInfo, 626.0, 440.0),
            ],
            locked: false,
            snap_to_grid: true,
            pin_to_bottom: false,
            always_on_top: false,
            compact_toolbar: false,
            close_to_tray: true,
            start_with_windows: false,
            card_opacity: 0.96,
            accent: AccentTheme::Teal,
            zoom: 1.0,
            tz_offset_minutes: 330,
            use_24h: true,
            notes_text: "- Ship Pinboard v1.0\n- Review open PRs in PushPull\n- Keep desktop clean & fast".into(),
            checklist: vec![
                ChecklistItem { text: "Check PushPull repos & PRs".into(), done: false },
                ChecklistItem { text: "Review today's top priority".into(), done: false },
                ChecklistItem { text: "Run focused 25m Pomodoro block".into(), done: false },
            ],
            launch_items: vec![
                LaunchItem { label: "PushPull".into(), target: "E:\\Projects\\built-apps\\PushPull.exe".into() },
                LaunchItem { label: "Quickey".into(), target: "E:\\Projects\\built-apps\\Quickey.exe".into() },
                LaunchItem { label: "Terminal".into(), target: "wt.exe".into() },
                LaunchItem { label: "VS Code".into(), target: "code.exe".into() },
                LaunchItem { label: "Projects".into(), target: "E:\\Projects".into() },
                LaunchItem { label: "GitHub".into(), target: "https://github.com".into() },
            ],
            window_width: Some(1020.0),
            window_height: Some(710.0),
            window_x: None,
            window_y: None,
            window_maximized: false,
        }
    }
}

pub fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("pinboard").join("config.json"))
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
