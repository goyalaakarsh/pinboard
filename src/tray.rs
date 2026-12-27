use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum TrayAction {
    Show,
    ToggleLock,
    ResetLayout,
    Quit,
}

pub struct AppTray {
    _tray: TrayIcon,
    lock_item: CheckMenuItem,
    id_show: tray_icon::menu::MenuId,
    id_lock: tray_icon::menu::MenuId,
    id_reset: tray_icon::menu::MenuId,
    id_quit: tray_icon::menu::MenuId,
}

impl AppTray {
    pub fn new(initial_locked: bool) -> Option<Self> {
        let menu = Menu::new();
        let show = MenuItem::new("Open Pinboard", true, None);
        let lock_item = CheckMenuItem::new("Lock Widget Layout", true, initial_locked, None);
        let reset = MenuItem::new("Reset Default Layout", true, None);
        let quit = MenuItem::new("Quit Pinboard", true, None);

        let id_show = show.id().clone();
        let id_lock = lock_item.id().clone();
        let id_reset = reset.id().clone();
        let id_quit = quit.id().clone();

        let _ = menu.append(&show);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&lock_item);
        let _ = menu.append(&reset);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit);

        let icon = load_icon().ok()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Pinboard Desktop Widgets")
            .with_icon(icon)
            .build()
            .ok()?;

        Some(Self {
            _tray: tray,
            lock_item,
            id_show,
            id_lock,
            id_reset,
            id_quit,
        })
    }

    pub fn set_locked(&self, locked: bool) {
        self.lock_item.set_checked(locked);
    }

    pub fn poll(&self) -> Option<TrayAction> {
        if let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == self.id_show {
                return Some(TrayAction::Show);
            } else if event.id == self.id_lock {
                return Some(TrayAction::ToggleLock);
            } else if event.id == self.id_reset {
                return Some(TrayAction::ResetLayout);
            } else if event.id == self.id_quit {
                return Some(TrayAction::Quit);
            }
        }
        if let Ok(ev) = TrayIconEvent::receiver().try_recv() {
            if matches!(
                ev,
                TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    ..
                } | TrayIconEvent::DoubleClick { .. }
            ) {
                return Some(TrayAction::Show);
            }
        }
        None
    }
}

fn load_icon() -> Result<Icon, String> {
    let png_bytes = include_bytes!("../assets/icon.png");
    let img = image::load_from_memory(png_bytes)
        .map_err(|e| format!("decode icon.png: {e}"))?
        .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    let (w, h) = img.dimensions();
    Icon::from_rgba(img.into_raw(), w, h).map_err(|e| format!("tray icon: {e}"))
}
