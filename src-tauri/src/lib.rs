use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::Instant;
use sysinfo::{Disks, Networks, System};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn app_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("pinboard-tauri"))
}

fn write_atomic(path: &Path, content: &str) -> Result<(), String> {
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, content).map_err(|e| e.to_string())?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WindowState {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub x: Option<i32>,
    pub y: Option<i32>,
    #[serde(default)]
    pub maximized: bool,
}

impl WindowState {
    fn load() -> Self {
        let Some(dir) = app_dir() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(dir.join("window.json")) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    fn save(&self) {
        if let Some(dir) = app_dir() {
            let _ = fs::create_dir_all(&dir);
            if let Ok(json) = serde_json::to_string(self) {
                let _ = write_atomic(&dir.join("window.json"), &json);
            }
        }
    }
}

fn save_window_state(win: &WebviewWindow) {
    let maximized = win.is_maximized().unwrap_or(false);
    let mut state = WindowState::load();
    state.maximized = maximized;
    if !maximized && !win.is_minimized().unwrap_or(false) {
        if let Ok(size) = win.inner_size() {
            if size.width >= 600 && size.height >= 400 {
                state.width = Some(size.width);
                state.height = Some(size.height);
            }
        }
        if let Ok(pos) = win.outer_position() {
            if pos.x > -4000 && pos.y > -4000 {
                state.x = Some(pos.x);
                state.y = Some(pos.y);
            }
        }
    }
    state.save();
}

#[derive(Debug, Clone, Serialize)]
pub struct DiskInfo {
    pub mount: String,
    pub used_gb: f64,
    pub total_gb: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct TelemetrySnapshot {
    pub cpu_pct: f32,
    pub mem_used_gb: f64,
    pub mem_total_gb: f64,
    pub rx_bps: f64,
    pub tx_bps: f64,
    pub total_rx_mb: f64,
    pub total_tx_mb: f64,
    pub uptime_secs: u64,
    pub host_name: String,
    pub cpu_history: Vec<f32>,
    pub net_history: Vec<f32>,
    pub disks: Vec<DiskInfo>,
}

struct TelemetryState {
    sys: System,
    networks: Networks,
    disks: Disks,
    last_sample: Instant,
    last_disk: Instant,
    total_rx_mb: f64,
    total_tx_mb: f64,
    cpu_history: VecDeque<f32>,
    net_history: VecDeque<f32>,
    cached_disks: Vec<DiskInfo>,
    host_name: String,
}

impl TelemetryState {
    fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        let networks = Networks::new_with_refreshed_list();
        let disks = Disks::new_with_refreshed_list();
        let host_name = System::host_name().unwrap_or_else(|| "Windows PC".into());
        let mut s = Self {
            sys,
            networks,
            disks,
            last_sample: Instant::now(),
            last_disk: Instant::now(),
            total_rx_mb: 0.0,
            total_tx_mb: 0.0,
            cpu_history: VecDeque::from(vec![0.0; 36]),
            net_history: VecDeque::from(vec![0.0; 36]),
            cached_disks: Vec::new(),
            host_name,
        };
        s.refresh_disks();
        s
    }

    fn refresh_disks(&mut self) {
        self.disks.refresh(false);
        let mut list: Vec<DiskInfo> = self
            .disks
            .list()
            .iter()
            .map(|d| {
                let total = d.total_space() as f64 / 1_073_741_824.0;
                let avail = d.available_space() as f64 / 1_073_741_824.0;
                DiskInfo {
                    mount: d.mount_point().to_string_lossy().into_owned(),
                    used_gb: (total - avail).max(0.0),
                    total_gb: total.max(0.1),
                }
            })
            .filter(|d| d.total_gb > 1.0)
            .collect();
        list.sort_by(|a, b| a.mount.cmp(&b.mount));
        self.cached_disks = list;
        self.last_disk = Instant::now();
    }

    fn sample(&mut self) -> TelemetrySnapshot {
        let dt = self.last_sample.elapsed().as_secs_f64().max(0.2);
        self.last_sample = Instant::now();

        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        let cpu_pct = self.sys.global_cpu_usage().clamp(0.0, 100.0);
        let mem_used_gb = self.sys.used_memory() as f64 / 1_073_741_824.0;
        let mem_total_gb = (self.sys.total_memory() as f64 / 1_073_741_824.0).max(0.1);

        self.networks.refresh(false);
        let (mut rx_delta, mut tx_delta) = (0u64, 0u64);
        for (_, data) in &self.networks {
            rx_delta += data.received();
            tx_delta += data.transmitted();
        }
        let rx_bps = rx_delta as f64 / dt;
        let tx_bps = tx_delta as f64 / dt;
        self.total_rx_mb += rx_delta as f64 / 1_048_576.0;
        self.total_tx_mb += tx_delta as f64 / 1_048_576.0;

        if self.cpu_history.len() >= 36 {
            self.cpu_history.pop_front();
        }
        self.cpu_history.push_back(cpu_pct);

        let net_kb = ((rx_bps + tx_bps) / 1024.0) as f32;
        if self.net_history.len() >= 36 {
            self.net_history.pop_front();
        }
        self.net_history.push_back(net_kb);

        if self.last_disk.elapsed().as_secs() >= 30 {
            self.refresh_disks();
        }

        TelemetrySnapshot {
            cpu_pct,
            mem_used_gb,
            mem_total_gb,
            rx_bps,
            tx_bps,
            total_rx_mb: self.total_rx_mb,
            total_tx_mb: self.total_tx_mb,
            uptime_secs: System::uptime(),
            host_name: self.host_name.clone(),
            cpu_history: self.cpu_history.iter().copied().collect(),
            net_history: self.net_history.iter().copied().collect(),
            disks: self.cached_disks.clone(),
        }
    }
}

#[tauri::command]
fn show_main_window(window: WebviewWindow) {
    let ws = WindowState::load();
    if ws.maximized {
        let _ = window.maximize();
    }
    let _ = window.show();
    let _ = window.set_focus();
}

#[tauri::command]
fn get_telemetry(state: State<Mutex<TelemetryState>>) -> Result<TelemetrySnapshot, String> {
    let mut guard = state.lock().map_err(|_| "telemetry lock poisoned")?;
    Ok(guard.sample())
}

#[tauri::command]
async fn load_config_json() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let Some(dir) = app_dir() else {
            return Ok(None);
        };
        let p = dir.join("config.json");
        if !p.exists() {
            return Ok(None);
        }
        fs::read_to_string(&p).map(Some).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(windows)]
fn apply_desktop_pin(win: &WebviewWindow, click_through: bool) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE, GWL_STYLE,
        HWND_BOTTOM, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_SHOWNOACTIVATE,
        WS_BORDER, WS_CAPTION, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_POPUP,
        WS_THICKFRAME,
    };
    if let Ok(raw) = win.hwnd() {
        let hwnd = HWND(raw.0 as _);
        unsafe {
            // IMPORTANT: Do NOT call SetParent(hwnd, Progman/SHELLDLL_DefView)!
            // Reparenting a WebView2 window into Progman/SHELLDLL_DefView breaks DWM per-pixel
            // alpha transparency on Windows 11, turning the background solid opaque black and
            // drawing a legacy "Pinboard Desktop" title bar & white border.
            // Keep it as a borderless top-level popup at HWND_BOTTOM instead!
            let mut style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            style &= !((WS_CAPTION.0 | WS_THICKFRAME.0 | WS_BORDER.0) as isize);
            style |= WS_POPUP.0 as isize;
            SetWindowLongPtrW(hwnd, GWL_STYLE, style);

            let mut ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            ex |= WS_EX_TOOLWINDOW.0 as isize | WS_EX_NOACTIVATE.0 as isize;
            if click_through {
                ex |= WS_EX_TRANSPARENT.0 as isize;
            } else {
                ex &= !(WS_EX_TRANSPARENT.0 as isize);
            }
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_BOTTOM),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }
}

#[cfg(not(windows))]
fn apply_desktop_pin(_win: &WebviewWindow, _click_through: bool) {}

#[tauri::command]
async fn save_config_json(app: AppHandle, json: String) -> Result<(), String> {
    let json_clone = json.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let dir = app_dir().ok_or("config dir unavailable")?;
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        write_atomic(&dir.join("config.json"), &json_clone)
    })
    .await
    .map_err(|e| e.to_string())??;
    // Live-sync Studio <-> Desktop Overlay in <1ms!
    let _ = app.emit("config-updated", json);
    Ok(())
}

#[tauri::command]
fn set_overlay_visible(app: AppHandle, visible: bool) {
    if let Some(ov) = app.get_webview_window("overlay") {
        if visible {
            let _ = ov.show();
            apply_desktop_pin(&ov, false);
        } else {
            let _ = ov.hide();
        }
    }
}

#[tauri::command]
fn set_overlay_clickthrough(app: AppHandle, pass_through: bool) {
    if let Some(ov) = app.get_webview_window("overlay") {
        apply_desktop_pin(&ov, pass_through);
    }
}

#[tauri::command]
async fn open_target(target: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let t = target.trim().to_string();
        if t.is_empty() {
            return Ok(());
        }
        let mut cmd = Command::new("cmd");
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.args(["/C", "start", "", &t])
            .spawn()
            .map_err(|e| format!("Failed to open {t}: {e}"))?;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Mutex::new(TelemetryState::new()))
        .setup(|app| {
            if let Some(win) = app.get_webview_window("main") {
                let ws = WindowState::load();
                if let (Some(w), Some(h)) = (ws.width, ws.height) {
                    if w >= 800 && h >= 500 {
                        let _ = win.set_size(tauri::PhysicalSize::new(w, h));
                    }
                }
                if let (Some(x), Some(y)) = (ws.x, ws.y) {
                    if x > -4000 && y > -4000 && x < 10000 && y < 10000 {
                        let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
                    }
                }
                let win_evt = win.clone();
                win.on_window_event(move |event| {
                    if matches!(
                        event,
                        tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Destroyed
                    ) {
                        save_window_state(&win_evt);
                    }
                });
            }
            // Pin the transparent desktop overlay to the primary monitor work area at HWND_BOTTOM
            if let Some(ov) = app.get_webview_window("overlay") {
                if let Ok(Some(mon)) = ov.primary_monitor() {
                    let size = mon.size();
                    let pos = mon.position();
                    let _ = ov.set_position(tauri::PhysicalPosition::new(pos.x, pos.y));
                    let _ = ov.set_size(tauri::PhysicalSize::new(size.width, size.height));
                }
                apply_desktop_pin(&ov, false);
            }
            // Fast keep-alive safety guard in case Windows Explorer restarts or shifts z-order
            let handle_ov = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_millis(600));
                if let Some(ov) = handle_ov.get_webview_window("overlay") {
                    if ov.is_visible().unwrap_or(false) {
                        #[cfg(windows)]
                        {
                            use windows::Win32::Foundation::HWND;
                            use windows::Win32::UI::WindowsAndMessaging::{
                                IsIconic, SetWindowPos, ShowWindow, HWND_BOTTOM, SWP_NOACTIVATE,
                                SWP_NOMOVE, SWP_NOSIZE, SW_SHOWNOACTIVATE,
                            };
                            if let Ok(raw) = ov.hwnd() {
                                let h = HWND(raw.0 as _);
                                unsafe {
                                    if IsIconic(h).as_bool() {
                                        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                                    }
                                    let _ = SetWindowPos(
                                        h,
                                        Some(HWND_BOTTOM),
                                        0,
                                        0,
                                        0,
                                        0,
                                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                                    );
                                }
                            }
                        }
                    }
                }
            });
            // Safety fallback: always reveal Studio within 900ms
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(900));
                if let Some(win) = handle.get_webview_window("main") {
                    if !win.is_visible().unwrap_or(true) {
                        if WindowState::load().maximized {
                            let _ = win.maximize();
                        }
                        let _ = win.show();
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            show_main_window,
            get_telemetry,
            load_config_json,
            save_config_json,
            set_overlay_visible,
            set_overlay_clickthrough,
            open_target
        ])
        .run(tauri::generate_context!())
        .expect("error while running Pinboard");
}
