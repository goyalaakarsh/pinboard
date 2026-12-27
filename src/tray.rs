use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum TrayAction {
    OpenStudio,
    ToggleEdit,
    ToggleLock,
    ToggleHidden,
    Quit,
}

pub struct AppTray {
    _tray: TrayIcon,
    edit_item: CheckMenuItem,
    lock_item: CheckMenuItem,
    hidden_item: CheckMenuItem,
    id_studio: tray_icon::menu::MenuId,
    id_edit: tray_icon::menu::MenuId,
    id_lock: tray_icon::menu::MenuId,
    id_hidden: tray_icon::menu::MenuId,
    id_quit: tray_icon::menu::MenuId,
}

impl AppTray {
    pub fn new(initial_edit: bool, initial_locked: bool, initial_hidden: bool) -> Option<Self> {
        let menu = Menu::new();
        let studio = MenuItem::new("Open Pinboard Studio", true, None);
        let edit_item = CheckMenuItem::new("Edit Layout (Move / Resize)", true, initial_edit, None);
        let lock_item = CheckMenuItem::new("Lock Widgets", true, initial_locked, None);
        let hidden_item = CheckMenuItem::new("Hide All Widgets", true, initial_hidden, None);
        let quit = MenuItem::new("Quit Pinboard", true, None);

        let id_studio = studio.id().clone();
        let id_edit = edit_item.id().clone();
        let id_lock = lock_item.id().clone();
        let id_hidden = hidden_item.id().clone();
        let id_quit = quit.id().clone();

        let _ = menu.append(&studio);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&edit_item);
        let _ = menu.append(&lock_item);
        let _ = menu.append(&hidden_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit);

        let icon = load_icon().ok()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Pinboard — Desktop Widgets Studio")
            .with_icon(icon)
            .build()
            .ok()?;

        Some(Self {
            _tray: tray,
            edit_item,
            lock_item,
            hidden_item,
            id_studio,
            id_edit,
            id_lock,
            id_hidden,
            id_quit,
        })
    }

    pub fn sync_state(&self, edit: bool, locked: bool, hidden: bool) {
        self.edit_item.set_checked(edit);
        self.lock_item.set_checked(locked);
        self.hidden_item.set_checked(hidden);
    }

    pub fn poll(&self) -> Option<TrayAction> {
        if let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == self.id_studio {
                return Some(TrayAction::OpenStudio);
            } else if event.id == self.id_edit {
                return Some(TrayAction::ToggleEdit);
            } else if event.id == self.id_lock {
                return Some(TrayAction::ToggleLock);
            } else if event.id == self.id_hidden {
                return Some(TrayAction::ToggleHidden);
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
                return Some(TrayAction::OpenStudio);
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
