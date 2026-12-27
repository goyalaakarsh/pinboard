use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const CONFIG_VERSION: u32 = 3;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum SizeVariant {
    S,
    M,
    L,
    XL,
}

impl SizeVariant {
    pub fn label(self) -> &'static str {
        match self {
            SizeVariant::S => "S",
            SizeVariant::M => "M",
            SizeVariant::L => "L",
            SizeVariant::XL => "XL",
        }
    }

    pub fn dimensions(self) -> (f32, f32) {
        // 1U = 168px, gutter = 16px
        match self {
            SizeVariant::S => (168.0, 168.0),
            SizeVariant::M => (352.0, 168.0),
            SizeVariant::L => (352.0, 352.0),
            SizeVariant::XL => (536.0, 352.0),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum WidgetKind {
    DigitalClock,
    AnalogClock,
    WorldClock,
    Calendar,
    CpuGauge,
    RamGauge,
    SystemCompact,
    TelemetryChart,
    PomodoroRing,
    Notes,
    Checklist,
    Launcher,
    SysInfo,
    Battery,
    Weather,
    MediaPlayer,
}

impl WidgetKind {
    pub const ALL: &'static [WidgetKind] = &[
        WidgetKind::DigitalClock,
        WidgetKind::AnalogClock,
        WidgetKind::WorldClock,
        WidgetKind::Calendar,
        WidgetKind::CpuGauge,
        WidgetKind::RamGauge,
        WidgetKind::SystemCompact,
        WidgetKind::TelemetryChart,
        WidgetKind::PomodoroRing,
        WidgetKind::Notes,
        WidgetKind::Checklist,
        WidgetKind::Launcher,
        WidgetKind::SysInfo,
        WidgetKind::Battery,
        WidgetKind::Weather,
        WidgetKind::MediaPlayer,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WidgetKind::DigitalClock => "Digital Clock",
            WidgetKind::AnalogClock => "Analog Clock",
            WidgetKind::WorldClock => "World Clock",
            WidgetKind::Calendar => "Calendar",
            WidgetKind::CpuGauge => "CPU Gauge",
            WidgetKind::RamGauge => "RAM Gauge",
            WidgetKind::SystemCompact => "System Trio",
            WidgetKind::TelemetryChart => "Live Telemetry",
            WidgetKind::PomodoroRing => "Focus Timer",
            WidgetKind::Notes => "Sticky Notes",
            WidgetKind::Checklist => "Tasks & Reminders",
            WidgetKind::Launcher => "Quick Launch",
            WidgetKind::SysInfo => "Drives & Uptime",
            WidgetKind::Battery => "Battery & Power",
            WidgetKind::Weather => "Weather",
            WidgetKind::MediaPlayer => "Now Playing",
        }
    }

    pub fn category(self) -> &'static str {
        match self {
            WidgetKind::DigitalClock | WidgetKind::AnalogClock | WidgetKind::WorldClock | WidgetKind::Calendar => "Time & Date",
            WidgetKind::CpuGauge | WidgetKind::RamGauge | WidgetKind::SystemCompact | WidgetKind::TelemetryChart | WidgetKind::SysInfo | WidgetKind::Battery => "System",
            WidgetKind::PomodoroRing | WidgetKind::Notes | WidgetKind::Checklist | WidgetKind::Launcher => "Productivity",
            WidgetKind::Weather | WidgetKind::MediaPlayer => "Living",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            WidgetKind::DigitalClock => "Crisp 12h/24h time, date & day progress bar",
            WidgetKind::AnalogClock => "Minimalist dial clock with optional seconds",
            WidgetKind::WorldClock => "Track multiple cities with DST-aware offsets",
            WidgetKind::Calendar => "Today tile, week strip, or full navigable month",
            WidgetKind::CpuGauge => "Live CPU utilization radial ring",
            WidgetKind::RamGauge => "Live memory usage radial ring",
            WidgetKind::SystemCompact => "CPU, RAM & primary disk bars in one card",
            WidgetKind::TelemetryChart => "Live CPU, RAM & network speed sparklines",
            WidgetKind::PomodoroRing => "Focus timer with chime & restart persistence",
            WidgetKind::Notes => "Independent auto-saved note card",
            WidgetKind::Checklist => "Independent tasks with edit & Clear Done",
            WidgetKind::Launcher => "Custom app, folder & URL shortcut dock",
            WidgetKind::SysInfo => "Hostname, uptime & all connected drives",
            WidgetKind::Battery => "Laptop charge level, status & power source",
            WidgetKind::Weather => "Live Open-Meteo forecast (no key, °C/°F)",
            WidgetKind::MediaPlayer => "Windows media controls (Play/Pause/Skip)",
        }
    }

    pub fn variants(self) -> &'static [SizeVariant] {
        match self {
            WidgetKind::DigitalClock => &[SizeVariant::S, SizeVariant::M],
            WidgetKind::AnalogClock => &[SizeVariant::S, SizeVariant::L],
            WidgetKind::WorldClock => &[SizeVariant::M, SizeVariant::L],
            WidgetKind::Calendar => &[SizeVariant::S, SizeVariant::M, SizeVariant::L],
            WidgetKind::CpuGauge => &[SizeVariant::S, SizeVariant::M],
            WidgetKind::RamGauge => &[SizeVariant::S, SizeVariant::M],
            WidgetKind::SystemCompact => &[SizeVariant::M, SizeVariant::L],
            WidgetKind::TelemetryChart => &[SizeVariant::M, SizeVariant::L, SizeVariant::XL],
            WidgetKind::PomodoroRing => &[SizeVariant::S, SizeVariant::M],
            WidgetKind::Notes => &[SizeVariant::S, SizeVariant::M, SizeVariant::L],
            WidgetKind::Checklist => &[SizeVariant::M, SizeVariant::L],
            WidgetKind::Launcher => &[SizeVariant::M, SizeVariant::L],
            WidgetKind::SysInfo => &[SizeVariant::M, SizeVariant::L],
            WidgetKind::Battery => &[SizeVariant::S, SizeVariant::M],
            WidgetKind::Weather => &[SizeVariant::S, SizeVariant::M, SizeVariant::L],
            WidgetKind::MediaPlayer => &[SizeVariant::S, SizeVariant::M],
        }
    }

    pub fn default_variant(self) -> SizeVariant {
        match self {
            WidgetKind::Calendar | WidgetKind::Checklist => SizeVariant::L,
            WidgetKind::DigitalClock
            | WidgetKind::WorldClock
            | WidgetKind::SystemCompact
            | WidgetKind::TelemetryChart
            | WidgetKind::Notes
            | WidgetKind::Launcher
            | WidgetKind::SysInfo
            | WidgetKind::Weather
            | WidgetKind::MediaPlayer => SizeVariant::M,
            _ => SizeVariant::S,
        }
    }

    pub fn min_size(self) -> (f32, f32) {
        match self {
            WidgetKind::WorldClock | WidgetKind::TelemetryChart | WidgetKind::SystemCompact => (240.0, 136.0),
            WidgetKind::Launcher => (220.0, 116.0),
            WidgetKind::Checklist | WidgetKind::SysInfo => (220.0, 148.0),
            _ => (144.0, 144.0),
        }
    }

    pub fn needs_system_telemetry(self) -> bool {
        matches!(
            self,
            WidgetKind::CpuGauge
                | WidgetKind::RamGauge
                | WidgetKind::SystemCompact
                | WidgetKind::TelemetryChart
                | WidgetKind::SysInfo
        )
    }

    pub fn needs_network_telemetry(self) -> bool {
        matches!(self, WidgetKind::TelemetryChart)
    }

    pub fn needs_disk_telemetry(self) -> bool {
        matches!(self, WidgetKind::SystemCompact | WidgetKind::SysInfo)
    }

    pub fn needs_battery(self) -> bool {
        matches!(self, WidgetKind::Battery)
    }

    pub fn allow_multiple(self) -> bool {
        true
    }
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldCity {
    pub name: String,
    pub tz_code: String,
    pub offset_minutes: i32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum PomoMode {
    Focus,
    ShortBreak,
    LongBreak,
}

impl PomoMode {
    pub fn duration_secs(self) -> f32 {
        match self {
            PomoMode::Focus => 25.0 * 60.0,
            PomoMode::ShortBreak => 5.0 * 60.0,
            PomoMode::LongBreak => 15.0 * 60.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PomoMode::Focus => "FOCUS",
            PomoMode::ShortBreak => "BREAK",
            PomoMode::LongBreak => "LONG BREAK",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum NoteTint {
    Amber,
    Obsidian,
    Emerald,
    Sky,
    Violet,
    Rose,
}

impl NoteTint {
    pub const ALL: &'static [NoteTint] = &[
        NoteTint::Amber,
        NoteTint::Obsidian,
        NoteTint::Emerald,
        NoteTint::Sky,
        NoteTint::Violet,
        NoteTint::Rose,
    ];

    pub fn label(self) -> &'static str {
        match self {
            NoteTint::Amber => "Amber",
            NoteTint::Obsidian => "Obsidian",
            NoteTint::Emerald => "Emerald",
            NoteTint::Sky => "Sky",
            NoteTint::Violet => "Violet",
            NoteTint::Rose => "Rose",
        }
    }

    pub fn bg_rgb(self) -> (u8, u8, u8) {
        match self {
            NoteTint::Amber => (30, 25, 16),
            NoteTint::Obsidian => (15, 16, 15),
            NoteTint::Emerald => (14, 28, 22),
            NoteTint::Sky => (14, 24, 32),
            NoteTint::Violet => (24, 18, 32),
            NoteTint::Rose => (30, 18, 22),
        }
    }

    pub fn title_rgb(self) -> (u8, u8, u8) {
        match self {
            NoteTint::Amber => (251, 191, 36),
            NoteTint::Obsidian => (154, 162, 154),
            NoteTint::Emerald => (16, 212, 130),
            NoteTint::Sky => (56, 189, 248),
            NoteTint::Violet => (167, 139, 250),
            NoteTint::Rose => (251, 113, 133),
        }
    }
}

fn default_note_tint() -> NoteTint { NoteTint::Amber }
fn default_pomo_focus() -> u32 { 25 }
fn default_pomo_short() -> u32 { 5 }
fn default_pomo_long() -> u32 { 15 }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetData {
    pub title: String,
    pub notes_text: String,
    #[serde(default = "default_note_tint")]
    pub note_tint: NoteTint,
    pub checklist: Vec<ChecklistItem>,
    pub launch_items: Vec<LaunchItem>,
    pub cities: Vec<WorldCity>,
    pub clock_24h: bool,
    pub show_seconds: bool,
    pub dark_face: bool,
    pub calendar_monday_start: bool,
    pub pomo_mode: PomoMode,
    pub pomo_remaining_secs: f32,
    pub pomo_running: bool,
    /// Unix epoch seconds when running timer was last updated (survives restart!)
    pub pomo_target_epoch: Option<u64>,
    pub pomo_sound: bool,
    #[serde(default = "default_pomo_focus")]
    pub pomo_focus_mins: u32,
    #[serde(default = "default_pomo_short")]
    pub pomo_short_mins: u32,
    #[serde(default = "default_pomo_long")]
    pub pomo_long_mins: u32,
    pub tz_override_minutes: Option<i32>,
    pub weather_city: String,
    pub weather_fahrenheit: bool,
}

impl Default for WidgetData {
    fn default() -> Self {
        Self {
            title: String::new(),
            notes_text: String::new(),
            note_tint: default_note_tint(),
            checklist: Vec::new(),
            launch_items: Vec::new(),
            cities: default_cities(),
            clock_24h: false,
            show_seconds: true,
            dark_face: true,
            calendar_monday_start: false,
            pomo_mode: PomoMode::Focus,
            pomo_remaining_secs: PomoMode::Focus.duration_secs(),
            pomo_running: false,
            pomo_target_epoch: None,
            pomo_sound: true,
            pomo_focus_mins: default_pomo_focus(),
            pomo_short_mins: default_pomo_short(),
            pomo_long_mins: default_pomo_long(),
            tz_override_minutes: None,
            weather_city: "Bengaluru".into(),
            weather_fahrenheit: false,
        }
    }
}

impl WidgetData {
    pub fn pomo_duration_secs(&self, mode: PomoMode) -> f32 {
        let mins = match mode {
            PomoMode::Focus => self.pomo_focus_mins.clamp(1, 180),
            PomoMode::ShortBreak => self.pomo_short_mins.clamp(1, 60),
            PomoMode::LongBreak => self.pomo_long_mins.clamp(1, 90),
        };
        mins as f32 * 60.0
    }
}

pub fn default_cities() -> Vec<WorldCity> {
    vec![
        WorldCity { name: "India".into(), tz_code: "IST".into(), offset_minutes: 330 },
        WorldCity { name: "London".into(), tz_code: "GMT".into(), offset_minutes: 0 },
        WorldCity { name: "New York".into(), tz_code: "EST".into(), offset_minutes: -300 },
        WorldCity { name: "Tokyo".into(), tz_code: "JST".into(), offset_minutes: 540 },
    ]
}

pub fn default_launch_items() -> Vec<LaunchItem> {
    vec![
        LaunchItem { label: "PushPull".into(), target: "E:\\Projects\\built-apps\\PushPull.exe".into() },
        LaunchItem { label: "Quickey".into(), target: "E:\\Projects\\built-apps\\Quickey.exe".into() },
        LaunchItem { label: "Terminal".into(), target: "wt.exe".into() },
        LaunchItem { label: "VS Code".into(), target: "code.exe".into() },
        LaunchItem { label: "Explorer".into(), target: "E:\\Projects".into() },
        LaunchItem { label: "GitHub".into(), target: "https://github.com".into() },
    ]
}

impl WidgetData {
    pub fn for_kind(kind: WidgetKind) -> Self {
        let mut d = Self::default();
        match kind {
            WidgetKind::Notes => {
                d.notes_text = "Write a quick note...".into();
            }
            WidgetKind::Checklist => {
                d.checklist = vec![
                    ChecklistItem { text: "Review today's top priority".into(), done: false },
                ];
            }
            WidgetKind::Launcher => {
                d.launch_items = default_launch_items();
            }
            _ => {}
        }
        d
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetInstance {
    pub id: u32,
    pub kind: WidgetKind,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    #[serde(default = "default_variant_m")]
    pub variant: SizeVariant,
    #[serde(default)]
    pub z_order: i32,
    #[serde(default)]
    pub data: WidgetData,
}

impl WidgetInstance {
    pub fn new(id: u32, kind: WidgetKind, x: f32, y: f32, variant: SizeVariant, enabled: bool) -> Self {
        let (w, h) = variant.dimensions();
        Self {
            id,
            kind,
            enabled,
            x,
            y,
            w,
            h,
            variant,
            z_order: id as i32,
            data: WidgetData::for_kind(kind),
        }
    }

    pub fn set_variant(&mut self, variant: SizeVariant) {
        self.variant = variant;
        let (w, h) = variant.dimensions();
        self.w = w;
        self.h = h;
    }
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

    pub fn label(self) -> &'static str {
        match self {
            AccentTheme::Emerald => "Emerald",
            AccentTheme::Teal => "Teal",
            AccentTheme::Sky => "Sky",
            AccentTheme::Violet => "Violet",
            AccentTheme::Amber => "Amber",
            AccentTheme::Rose => "Rose",
        }
    }

    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            AccentTheme::Emerald => (5, 168, 100),
            AccentTheme::Teal => (45, 212, 191),
            AccentTheme::Sky => (56, 189, 248),
            AccentTheme::Violet => (167, 139, 250),
            AccentTheme::Amber => (251, 191, 36),
            AccentTheme::Rose => (251, 113, 133),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum LayerMode {
    Desktop,
    Normal,
    AlwaysOnTop,
}

impl LayerMode {
    pub fn label(self) -> &'static str {
        match self {
            LayerMode::Desktop => "Desktop (Behind Apps)",
            LayerMode::Normal => "Normal Window",
            LayerMode::AlwaysOnTop => "Always on Top",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum AppearanceMode {
    Color,
    Monochrome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutPreset {
    Empty,
    Minimal,
    DevDesk,
    Focus,
}

impl LayoutPreset {
    pub const ALL: &'static [LayoutPreset] = &[
        LayoutPreset::Minimal,
        LayoutPreset::DevDesk,
        LayoutPreset::Focus,
        LayoutPreset::Empty,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LayoutPreset::Empty => "Empty Canvas",
            LayoutPreset::Minimal => "Minimal",
            LayoutPreset::DevDesk => "Dev Desk",
            LayoutPreset::Focus => "Focus Mode",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            LayoutPreset::Empty => "Start completely clean & enable widgets one by one",
            LayoutPreset::Minimal => "Digital Clock (M) + Tasks (L)",
            LayoutPreset::DevDesk => "Digital Clock + System Trio + Live Telemetry + Notes",
            LayoutPreset::Focus => "Analog Clock + Focus Timer + Notes + Tasks",
        }
    }
}

fn default_true() -> bool { true }
fn default_variant_m() -> SizeVariant { SizeVariant::M }
fn default_version() -> u32 { CONFIG_VERSION }
fn default_grid() -> f32 { 16.0 }
fn default_opacity() -> f32 { 0.86 }
fn default_zoom() -> f32 { 1.0 }
fn default_accent() -> AccentTheme { AccentTheme::Emerald }
fn default_layer() -> LayerMode { LayerMode::Desktop }
fn default_appearance() -> AppearanceMode { AppearanceMode::Color }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    #[serde(default = "default_version")]
    pub version: u32,
    pub next_id: u32,
    pub widgets: Vec<WidgetInstance>,
    pub widgets_hidden: bool,
    pub locked: bool,
    pub snap_to_grid: bool,
    pub grid_step: f32,
    pub layer_mode: LayerMode,
    pub appearance: AppearanceMode,
    pub close_to_tray: bool,
    pub start_with_windows: bool,
    pub start_minimized: bool,
    pub card_opacity: f32,
    pub card_radius: f32,
    pub accent: AccentTheme,
    pub zoom: f32,
    /// Optional global timezone override (minutes from UTC). None = system local time!
    pub global_tz_offset_minutes: Option<i32>,
    pub studio_seen: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            next_id: 1,
            // Calm, opt-in first launch: 0 widgets pinned until user enables them!
            widgets: Vec::new(),
            widgets_hidden: false,
            locked: false,
            snap_to_grid: true,
            grid_step: default_grid(),
            layer_mode: default_layer(),
            appearance: default_appearance(),
            close_to_tray: true,
            start_with_windows: false,
            start_minimized: true,
            card_opacity: default_opacity(),
            card_radius: 20.0,
            accent: default_accent(),
            zoom: default_zoom(),
            global_tz_offset_minutes: None,
            studio_seen: false,
        }
    }
}

impl AppConfig {
    pub fn apply_preset(&mut self, preset: LayoutPreset, screen_w: f32) {
        self.widgets.clear();
        self.next_id = 1;
        let right = (screen_w - 384.0).max(32.0);
        match preset {
            LayoutPreset::Empty => {}
            LayoutPreset::Minimal => {
                self.push_preset_widget(WidgetKind::DigitalClock, right, 32.0, SizeVariant::M);
                self.push_preset_widget(WidgetKind::Checklist, right, 216.0, SizeVariant::L);
            }
            LayoutPreset::DevDesk => {
                self.push_preset_widget(WidgetKind::DigitalClock, 32.0, 32.0, SizeVariant::M);
                self.push_preset_widget(WidgetKind::SystemCompact, 400.0, 32.0, SizeVariant::M);
                self.push_preset_widget(WidgetKind::TelemetryChart, 32.0, 216.0, SizeVariant::M);
                self.push_preset_widget(WidgetKind::Notes, 400.0, 216.0, SizeVariant::M);
            }
            LayoutPreset::Focus => {
                self.push_preset_widget(WidgetKind::AnalogClock, 32.0, 32.0, SizeVariant::S);
                self.push_preset_widget(WidgetKind::PomodoroRing, 216.0, 32.0, SizeVariant::S);
                self.push_preset_widget(WidgetKind::Notes, 32.0, 216.0, SizeVariant::M);
                self.push_preset_widget(WidgetKind::Checklist, 400.0, 32.0, SizeVariant::L);
            }
        }
        self.widgets_hidden = false;
    }

    fn push_preset_widget(&mut self, kind: WidgetKind, x: f32, y: f32, variant: SizeVariant) {
        let id = self.next_id;
        self.next_id += 1;
        self.widgets.push(WidgetInstance::new(id, kind, x, y, variant, true));
    }

    pub fn add_widget(&mut self, kind: WidgetKind, variant: SizeVariant, x: f32, y: f32) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.widgets.push(WidgetInstance::new(id, kind, x, y, variant, true));
        id
    }

    pub fn has_any_enabled_kind(&self, pred: impl Fn(WidgetKind) -> bool) -> bool {
        !self.widgets_hidden && self.widgets.iter().any(|w| w.enabled && pred(w.kind))
    }

    pub fn load() -> (Self, Option<String>) {
        let Some(p) = config_path() else {
            return (Self::default(), None);
        };
        if p.exists() {
            match fs::read_to_string(&p) {
                Ok(raw) => match serde_json::from_str::<AppConfig>(&raw) {
                    Ok(mut cfg) => {
                        cfg.version = CONFIG_VERSION;
                        cfg.grid_step = cfg.grid_step.max(1.0);
                        cfg.card_opacity = cfg.card_opacity.clamp(0.35, 0.98);
                        cfg.zoom = cfg.zoom.clamp(0.7, 1.8);
                        return (cfg, None);
                    }
                    Err(e) => {
                        // Never silently wipe corrupt user data — quarantine it!
                        let ts = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .map(|d| d.as_secs())
                            .unwrap_or(0);
                        let corrupt = p.with_extension(format!("corrupt.{ts}.json"));
                        let _ = fs::rename(&p, &corrupt);
                        // Try loading .bak fallback if available
                        let bak = p.with_extension("json.bak");
                        if let Ok(bak_raw) = fs::read_to_string(&bak) {
                            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&bak_raw) {
                                return (cfg, Some("Recovered layout from backup after config error".into()));
                            }
                        }
                        return (Self::default(), Some(format!("Config corrupt ({e}); backed up to .corrupt")));
                    }
                },
                Err(e) => {
                    return (Self::default(), Some(format!("Could not read config: {e}")));
                }
            }
        }

        // Migrate v2 config if present (preserves user's notes, tasks, launcher & appearance)
        if let Some(v2_path) = v2_config_path() {
            if let Ok(raw) = fs::read_to_string(&v2_path) {
                if let Ok(cfg) = migrate_from_v2_json(&raw) {
                    let _ = cfg.save();
                    return (cfg, Some("Migrated your data from Pinboard v1 — enable the widgets you want!".into()));
                }
            }
        }

        let def = Self::default();
        let _ = def.save();
        (def, None)
    }

    pub fn save(&self) -> Result<(), String> {
        let Some(p) = config_path() else {
            return Err("Config dir unavailable".into());
        };
        write_atomic_with_backup(&p, self)
    }

    pub fn export_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn import_json(raw: &str) -> Result<Self, String> {
        let mut cfg: AppConfig = serde_json::from_str(raw).map_err(|e| format!("Invalid JSON: {e}"))?;
        cfg.version = CONFIG_VERSION;
        cfg.card_opacity = cfg.card_opacity.clamp(0.35, 0.98);
        cfg.zoom = cfg.zoom.clamp(0.7, 1.8);
        Ok(cfg)
    }
}

pub fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("pinboard").join("config_v3.json"))
}

pub fn v2_config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("pinboard").join("config_v2.json"))
}

fn write_atomic_with_backup(path: &Path, cfg: &AppConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    let bak = path.with_extension("json.bak");
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(&tmp, json.as_bytes()).map_err(|e| e.to_string())?;

    // Save previous valid config as .bak
    if path.exists() {
        let _ = fs::copy(path, &bak);
    }

    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH};
        let src: Vec<u16> = tmp.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
        let dst: Vec<u16> = path.to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            MoveFileExW(
                PCWSTR(src.as_ptr()),
                PCWSTR(dst.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
            .map_err(|e| format!("Atomic replace failed: {e}"))?;
        }
        Ok(())
    }

    #[cfg(not(windows))]
    {
        fs::rename(&tmp, path).map_err(|e| e.to_string())
    }
}

fn migrate_from_v2_json(raw: &str) -> Result<AppConfig, String> {
    let v: serde_json::Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let mut cfg = AppConfig::default();

    if let Some(op) = v.get("card_opacity").and_then(|x| x.as_f64()) {
        cfg.card_opacity = (op as f32).clamp(0.35, 0.98);
    }
    if let Some(snap) = v.get("snap_to_grid").and_then(|x| x.as_bool()) {
        cfg.snap_to_grid = snap;
    }
    if let Some(tray) = v.get("close_to_tray").and_then(|x| x.as_bool()) {
        cfg.close_to_tray = tray;
    }
    if let Some(auto) = v.get("start_with_windows").and_then(|x| x.as_bool()) {
        cfg.start_with_windows = auto;
    }
    if let Some(zoom) = v.get("zoom").and_then(|x| x.as_f64()) {
        cfg.zoom = (zoom as f32).clamp(0.7, 1.8);
    }
    if let Some(top) = v.get("always_on_top").and_then(|x| x.as_bool()) {
        if top {
            cfg.layer_mode = LayerMode::AlwaysOnTop;
        }
    }

    let old_notes = v.get("notes_text").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let old_checklist: Vec<ChecklistItem> = v
        .get("checklist")
        .and_then(|x| serde_json::from_value(x.clone()).ok())
        .unwrap_or_default();
    let old_launch: Vec<LaunchItem> = v
        .get("launch_items")
        .and_then(|x| serde_json::from_value(x.clone()).ok())
        .unwrap_or_default();

    // Preserve user data into disabled-by-default v3 widgets so nothing is lost
    // AND the desktop is calm until the user enables what they want.
    if let Some(arr) = v.get("widgets").and_then(|x| x.as_array()) {
        let mut next_id = 1u32;
        for item in arr {
            let kind_str = item.get("kind").and_then(|x| x.as_str()).unwrap_or("");
            let kind = match kind_str {
                "AnalogClock" => WidgetKind::AnalogClock,
                "WorldClock" => WidgetKind::WorldClock,
                "Calendar" => WidgetKind::Calendar,
                "CpuGauge" => WidgetKind::CpuGauge,
                "RamGauge" => WidgetKind::RamGauge,
                "TelemetryChart" => WidgetKind::TelemetryChart,
                "PomodoroRing" => WidgetKind::PomodoroRing,
                "Notes" => WidgetKind::Notes,
                "Checklist" => WidgetKind::Checklist,
                "Launcher" => WidgetKind::Launcher,
                "SysInfo" => WidgetKind::SysInfo,
                _ => continue,
            };
            let x = item.get("x").and_then(|v| v.as_f64()).unwrap_or(32.0) as f32;
            let y = item.get("y").and_then(|v| v.as_f64()).unwrap_or(32.0) as f32;
            let mut w = WidgetInstance::new(next_id, kind, x, y, kind.default_variant(), false);
            next_id += 1;
            match kind {
                WidgetKind::Notes if !old_notes.is_empty() => w.data.notes_text = old_notes.clone(),
                WidgetKind::Checklist if !old_checklist.is_empty() => w.data.checklist = old_checklist.clone(),
                WidgetKind::Launcher if !old_launch.is_empty() => w.data.launch_items = old_launch.clone(),
                _ => {}
            }
            cfg.widgets.push(w);
        }
        cfg.next_id = next_id;
    }

    Ok(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_opt_in_empty() {
        let cfg = AppConfig::default();
        assert!(cfg.widgets.is_empty());
        assert_eq!(cfg.layer_mode, LayerMode::Desktop);
        assert_eq!(cfg.accent, AccentTheme::Emerald);
    }

    #[test]
    fn presets_produce_unique_ids_and_valid_sizes() {
        for preset in LayoutPreset::ALL {
            let mut cfg = AppConfig::default();
            cfg.apply_preset(*preset, 1920.0);
            let mut seen = std::collections::HashSet::new();
            for w in &cfg.widgets {
                assert!(seen.insert(w.id));
                assert!(w.w >= 140.0 && w.h >= 110.0);
                assert!(w.enabled);
            }
        }
    }

    #[test]
    fn v2_migration_preserves_data_and_disables_wall() {
        let raw = r#"{
            "card_opacity": 0.72,
            "notes_text": "Hello v2",
            "checklist": [{"text": "Ship v2", "done": true}],
            "widgets": [
                {"id": 1, "kind": "Notes", "x": 100.0, "y": 120.0, "w": 272.0, "h": 212.0, "visible": true},
                {"id": 2, "kind": "Checklist", "x": 400.0, "y": 120.0, "w": 272.0, "h": 224.0, "visible": true}
            ]
        }"#;
        let cfg = migrate_from_v2_json(raw).unwrap();
        assert!((cfg.card_opacity - 0.72).abs() < 0.001);
        assert_eq!(cfg.widgets.len(), 2);
        assert!(cfg.widgets.iter().all(|w| !w.enabled));
        assert_eq!(cfg.widgets[0].data.notes_text, "Hello v2");
        assert_eq!(cfg.widgets[1].data.checklist.len(), 1);
    }

    #[test]
    fn export_import_round_trip() {
        let mut cfg = AppConfig::default();
        cfg.apply_preset(LayoutPreset::DevDesk, 1920.0);
        let json = cfg.export_json().unwrap();
        let restored = AppConfig::import_json(&json).unwrap();
        assert_eq!(restored.widgets.len(), cfg.widgets.len());
    }
}
