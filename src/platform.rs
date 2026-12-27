use crate::config::LayerMode;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

static SESSION_ENDING: AtomicBool = AtomicBool::new(false);
static ORIG_WNDPROC: AtomicIsize = AtomicIsize::new(0);
static OVERLAY_HWND: AtomicIsize = AtomicIsize::new(0);
static CLICK_THROUGH_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Shared widget hit regions for the dedicated 32ms Win32 click-through watcher thread.
#[derive(Clone, Default)]
pub struct HitRegions {
    pub rects: Vec<(f32, f32, f32, f32)>, // (min_x, min_y, max_x, max_y) in logical pixels
    pub zoom: f32,
    pub force_interactive: bool,
}

pub type SharedHitRegions = Arc<Mutex<HitRegions>>;

/// Spawns a tiny ~0%-CPU thread polling `GetCursorPos` every 32ms so hovering onto
/// any widget disables `WS_EX_TRANSPARENT` instantaneously with zero OpenGL redraws!
pub fn spawn_hit_test_watcher(shared: SharedHitRegions) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(32));
            if OVERLAY_HWND.load(Ordering::SeqCst) == 0 {
                continue;
            }
            let (should_passthrough, over_empty) = {
                let Ok(g) = shared.lock() else {
                    continue;
                };
                if g.force_interactive {
                    (false, false)
                } else if g.rects.is_empty() {
                    (true, true)
                } else if let Some((cx, cy)) = get_cursor_pos_screen() {
                    let zoom = g.zoom.max(0.1);
                    let px = cx / zoom;
                    let py = cy / zoom;
                    let hit = g.rects.iter().any(|(x0, y0, x1, y1)| {
                        px >= *x0 - 4.0 && px <= *x1 + 4.0 && py >= *y0 - 4.0 && py <= *y1 + 4.0
                    });
                    (!hit, !hit)
                } else {
                    continue;
                }
            };
            let _ = over_empty;
            set_click_through(should_passthrough);
        }
    });
}

/// Native Windows Open File Dialog via STA PowerShell with `CREATE_NO_WINDOW`.
pub fn pick_file_dialog_async(on_result: impl FnOnce(Option<String>) + Send + 'static) {
    std::thread::spawn(move || {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let script = r#"
Add-Type -AssemblyName System.Windows.Forms
$dlg = New-Object System.Windows.Forms.OpenFileDialog
$dlg.Title = 'Select app or file for Quick Launch'
$dlg.Filter = 'All files (*.*)|*.*|Programs (*.exe;*.lnk;*.bat)|*.exe;*.lnk;*.bat'
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $dlg.FileName }
"#;
            let out = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-STA", "-Command", script])
                .creation_flags(0x0800_0000)
                .output();
            let picked = out
                .ok()
                .and_then(|o| String::from_utf8(o.stdout).ok())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            on_result(picked);
        }
        #[cfg(not(windows))]
        on_result(None);
    });
}

/// Shows a lightweight Windows toast notification via silent PowerShell (WinRT Toast).
pub fn show_windows_toast(title: &str, body: &str) {
    let t = title.replace('\'', "''");
    let b = body.replace('\'', "''");
    std::thread::spawn(move || {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let script = format!(
                "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null;\
                 $xml = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02);\
                 $texts = $xml.GetElementsByTagName('text');\
                 $texts.Item(0).AppendChild($xml.CreateTextNode('{t}')) | Out-Null;\
                 $texts.Item(1).AppendChild($xml.CreateTextNode('{b}')) | Out-Null;\
                 $toast = [Windows.UI.Notifications.ToastNotification]::new($xml);\
                 [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Pinboard').Show($toast);"
            );
            let _ = std::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                .creation_flags(0x0800_0000)
                .output();
        }
    });
}

#[cfg(windows)]
fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Holds the single-instance mutex handle for the lifetime of the process.
pub struct InstanceGuard {
    #[cfg(windows)]
    _handle: windows::Win32::Foundation::HANDLE,
}

pub fn ensure_single_instance() -> Option<InstanceGuard> {
    #[cfg(windows)]
    unsafe {
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
        use windows::Win32::System::Threading::CreateMutexW;
        let name = to_wide("Local\\Pinboard_SingleInstance_v2");
        match CreateMutexW(None, false, PCWSTR(name.as_ptr())) {
            Ok(h) => {
                if GetLastError() == ERROR_ALREADY_EXISTS {
                    let _ = windows::Win32::Foundation::CloseHandle(h);
                    None
                } else {
                    Some(InstanceGuard { _handle: h })
                }
            }
            Err(_) => None,
        }
    }
    #[cfg(not(windows))]
    Some(InstanceGuard {})
}

pub fn open_target(target: &str) {
    let t = target.trim().to_string();
    if t.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        #[cfg(windows)]
        unsafe {
            use windows::core::PCWSTR;
            use windows::Win32::UI::Shell::ShellExecuteW;
            use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
            let verb = to_wide("open");
            let file = to_wide(&t);
            let _ = ShellExecuteW(
                None,
                PCWSTR(verb.as_ptr()),
                PCWSTR(file.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
        }
    });
}

#[cfg(windows)]
pub fn is_autostart_enabled() -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    };
    let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let value_name = to_wide("Pinboard");
    let mut hkey = HKEY::default();
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let exists = RegQueryValueExW(
            hkey,
            PCWSTR(value_name.as_ptr()),
            None,
            None,
            None,
            None,
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        exists
    }
}

#[cfg(not(windows))]
pub fn is_autostart_enabled() -> bool {
    false
}

#[cfg(windows)]
pub fn set_autostart(enabled: bool, start_minimized: bool) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_SZ,
    };
    let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let value_name = to_wide("Pinboard");
    let mut hkey = HKEY::default();
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            Some(0),
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return Err("Could not open Windows Run registry key".into());
        }
        let result = if enabled {
            let exe = std::env::current_exe()
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .into_owned();
            let val = if start_minimized {
                format!("\"{exe}\" --background")
            } else {
                format!("\"{exe}\"")
            };
            let data = to_wide(&val);
            let bytes = std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2);
            RegSetValueExW(hkey, PCWSTR(value_name.as_ptr()), Some(0), REG_SZ, Some(bytes))
                .ok()
                .map_err(|e| format!("Failed to write Run key: {e}"))
        } else {
            let _ = RegDeleteValueW(hkey, PCWSTR(value_name.as_ptr()));
            Ok(())
        };
        let _ = RegCloseKey(hkey);
        result
    }
}

#[cfg(not(windows))]
pub fn set_autostart(_enabled: bool, _start_minimized: bool) -> Result<(), String> {
    Ok(())
}

#[derive(Debug, Clone, Copy)]
pub struct MonitorRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Computes the union bounding box of all connected monitors so dual-monitor setups work.
pub fn get_virtual_bounds(monitors: &[MonitorRect]) -> MonitorRect {
    let Some(first) = monitors.first() else {
        return MonitorRect { x: 0.0, y: 0.0, w: 1920.0, h: 1080.0 };
    };
    let mut min_x = first.x;
    let mut min_y = first.y;
    let mut max_x = first.x + first.w;
    let mut max_y = first.y + first.h;
    for m in &monitors[1..] {
        min_x = min_x.min(m.x);
        min_y = min_y.min(m.y);
        max_x = max_x.max(m.x + m.w);
        max_y = max_y.max(m.y + m.h);
    }
    MonitorRect {
        x: min_x,
        y: min_y,
        w: (max_x - min_x).max(640.0),
        h: (max_y - min_y).max(480.0),
    }
}

pub fn clamp_widget_to_rect(x: f32, y: f32, w: f32, h: f32, b: MonitorRect) -> (f32, f32) {
    let max_x = (b.x + b.w - w.min(b.w)).max(b.x);
    let max_y = (b.y + b.h - h.min(b.h)).max(b.y);
    (x.clamp(b.x, max_x), y.clamp(b.y, max_y))
}

#[cfg(windows)]
pub fn get_monitors() -> Vec<MonitorRect> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};

    unsafe extern "system" fn callback(
        hmon: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        unsafe {
            let out = &mut *(data.0 as *mut Vec<MonitorRect>);
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut info).as_bool() {
                let r = info.rcWork;
                out.push(MonitorRect {
                    x: r.left as f32,
                    y: r.top as f32,
                    w: (r.right - r.left) as f32,
                    h: (r.bottom - r.top) as f32,
                });
            }
        }
        BOOL(1)
    }

    let mut monitors: Vec<MonitorRect> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(callback),
            LPARAM(&mut monitors as *mut Vec<MonitorRect> as isize),
        );
    }
    if monitors.is_empty() {
        monitors.push(MonitorRect { x: 0.0, y: 0.0, w: 1920.0, h: 1080.0 });
    }
    monitors
}

#[cfg(not(windows))]
pub fn get_monitors() -> Vec<MonitorRect> {
    vec![MonitorRect { x: 0.0, y: 0.0, w: 1920.0, h: 1080.0 }]
}

#[allow(dead_code)]
pub fn clamp_widget_to_bounds(x: f32, y: f32, w: f32, h: f32, bounds_w: f32, bounds_h: f32) -> (f32, f32) {
    let max_x = (bounds_w - w.min(bounds_w)).max(0.0);
    let max_y = (bounds_h - h.min(bounds_h)).max(0.0);
    (x.clamp(0.0, max_x), y.clamp(0.0, max_y))
}

#[derive(Debug, Clone, Copy, Default)]
pub struct BatterySnapshot {
    pub present: bool,
    pub percent: u8,
    pub charging: bool,
    pub on_ac: bool,
    pub secs_remaining: Option<u32>,
}

#[cfg(windows)]
pub fn read_battery() -> BatterySnapshot {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut s).is_err() {
            return BatterySnapshot::default();
        }
    }
    let no_battery = (s.BatteryFlag & 128) != 0 || s.BatteryLifePercent == 255;
    if no_battery {
        return BatterySnapshot {
            present: false,
            on_ac: s.ACLineStatus == 1,
            ..Default::default()
        };
    }
    BatterySnapshot {
        present: true,
        percent: s.BatteryLifePercent.min(100),
        charging: (s.BatteryFlag & 8) != 0,
        on_ac: s.ACLineStatus == 1,
        secs_remaining: if s.BatteryLifeTime != u32::MAX {
            Some(s.BatteryLifeTime)
        } else {
            None
        },
    }
}

#[cfg(not(windows))]
pub fn read_battery() -> BatterySnapshot {
    BatterySnapshot::default()
}

/// Returns the system local UTC offset in minutes.
pub fn system_utc_offset_minutes() -> i32 {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
        let mut tzi = TIME_ZONE_INFORMATION::default();
        let state = GetTimeZoneInformation(&mut tzi);
        // Bias is minutes west of UTC: local = UTC - bias
        let extra = if state == 2 { tzi.DaylightBias } else { tzi.StandardBias };
        return -(tzi.Bias + extra);
    }
    #[cfg(not(windows))]
    0
}

pub fn play_completion_chime() {
    std::thread::spawn(|| {
        #[cfg(windows)]
        unsafe {
            #[link(name = "user32")]
            unsafe extern "system" {
                fn MessageBeep(u_type: u32) -> i32;
            }
            // MB_ICONASTERISK = 0x40
            let _ = MessageBeep(0x40);
        }
    });
}

pub fn take_session_ending() -> bool {
    SESSION_ENDING.swap(false, Ordering::SeqCst)
}

#[cfg(windows)]
unsafe extern "system" fn overlay_wndproc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{CallWindowProcW, WM_ENDSESSION, WM_QUERYENDSESSION};
    if msg == WM_QUERYENDSESSION || msg == WM_ENDSESSION {
        SESSION_ENDING.store(true, Ordering::SeqCst);
    }
    let orig = ORIG_WNDPROC.load(Ordering::SeqCst);
    unsafe {
        if orig != 0 {
            let proc_fn = std::mem::transmute(orig);
            CallWindowProcW(Some(proc_fn), hwnd, msg, wparam, lparam)
        } else {
            windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}

/// Finds our overlay window by title and applies tool-window, no-activate, and shutdown hook.
#[cfg(windows)]
pub fn init_overlay_hwnd(layer: LayerMode) {
    use windows::core::PCWSTR;
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, GWLP_WNDPROC,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };
    if OVERLAY_HWND.load(Ordering::SeqCst) != 0 {
        return;
    }
    let title = to_wide("Pinboard");
    unsafe {
        let Ok(hwnd) = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) else {
            return;
        };
        if hwnd.0.is_null() {
            return;
        }
        OVERLAY_HWND.store(hwnd.0 as isize, Ordering::SeqCst);

        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let next = ex | (WS_EX_TOOLWINDOW.0 as isize) | (WS_EX_NOACTIVATE.0 as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);

        let prev = GetWindowLongPtrW(hwnd, GWLP_WNDPROC);
        if prev != 0 && prev != overlay_wndproc as *const () as isize {
            ORIG_WNDPROC.store(prev, Ordering::SeqCst);
            SetWindowLongPtrW(hwnd, GWLP_WNDPROC, overlay_wndproc as *const () as isize);
        }
        apply_layer_mode(layer);
    }
}

#[cfg(not(windows))]
pub fn init_overlay_hwnd(_layer: LayerMode) {}

#[cfg(windows)]
pub fn apply_layer_mode(mode: LayerMode) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        SetWindowPos, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    };
    let raw = OVERLAY_HWND.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    let hwnd = HWND(raw as *mut core::ffi::c_void);
    let insert_after = match mode {
        LayerMode::Desktop => HWND_BOTTOM,
        LayerMode::Normal => HWND_NOTOPMOST,
        LayerMode::AlwaysOnTop => HWND_TOPMOST,
    };
    unsafe {
        let _ = SetWindowPos(hwnd, Some(insert_after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

#[cfg(not(windows))]
pub fn apply_layer_mode(_mode: LayerMode) {}

/// Dynamically toggles WS_EX_TRANSPARENT so empty wallpaper clicks pass right through to desktop icons!
#[cfg(windows)]
pub fn set_click_through(enable: bool) {
    let was = CLICK_THROUGH_ACTIVE.load(Ordering::SeqCst);
    if was == enable {
        return;
    }
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_LAYERED, WS_EX_TRANSPARENT,
    };
    let raw = OVERLAY_HWND.load(Ordering::SeqCst);
    if raw == 0 {
        return;
    }
    let hwnd = HWND(raw as *mut core::ffi::c_void);
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let next = if enable {
            ex | (WS_EX_LAYERED.0 as isize) | (WS_EX_TRANSPARENT.0 as isize)
        } else {
            ex & !(WS_EX_TRANSPARENT.0 as isize)
        };
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
        CLICK_THROUGH_ACTIVE.store(enable, Ordering::SeqCst);
    }
}

#[cfg(not(windows))]
pub fn set_click_through(_enable: bool) {}

/// Current global cursor position in client-logical pixels (scaled by `zoom`).
#[cfg(windows)]
pub fn get_cursor_pos_screen() -> Option<(f32, f32)> {
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::Graphics::Gdi::ScreenToClient;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut pt = POINT::default();
    unsafe {
        if GetCursorPos(&mut pt).is_err() {
            return None;
        }
        let raw = OVERLAY_HWND.load(Ordering::SeqCst);
        if raw != 0 {
            let hwnd = HWND(raw as *mut core::ffi::c_void);
            let _ = ScreenToClient(hwnd, &mut pt);
        }
    }
    Some((pt.x as f32, pt.y as f32))
}

#[cfg(not(windows))]
pub fn get_cursor_pos_screen() -> Option<(f32, f32)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_bounds_and_clamping_handle_dual_monitors() {
        let mons = vec![
            MonitorRect { x: 0.0, y: 0.0, w: 1920.0, h: 1080.0 },
            MonitorRect { x: 1920.0, y: 0.0, w: 1920.0, h: 1080.0 },
        ];
        let vb = get_virtual_bounds(&mons);
        assert_eq!(vb.w, 3840.0);
        assert_eq!(clamp_widget_to_rect(2200.0, 100.0, 352.0, 168.0, vb), (2200.0, 100.0));
        assert_eq!(clamp_widget_to_rect(9999.0, 9999.0, 352.0, 168.0, vb), (3488.0, 912.0));
    }
}
