#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod platform;
mod telemetry;
mod tray;

use config::{AccentTheme, AppConfig, ChecklistItem, LaunchItem, WidgetInstance, WidgetKind};
use eframe::egui;
use platform::{ensure_single_instance, open_target, set_autostart};
use std::time::{Duration, Instant};
use telemetry::{current_local_parts, format_rate, format_uptime, Telemetry};
use tray::{AppTray, TrayAction};

const BG_CANVAS: egui::Color32 = egui::Color32::from_rgb(13, 15, 14);
const BG_SURFACE: egui::Color32 = egui::Color32::from_rgb(20, 23, 21);
const BG_ELEVATED: egui::Color32 = egui::Color32::from_rgb(28, 32, 29);
const BORDER_HAIR: egui::Color32 = egui::Color32::from_rgb(36, 42, 38);
const TEXT_PRIMARY: egui::Color32 = egui::Color32::from_rgb(237, 241, 237);
const TEXT_MUTED: egui::Color32 = egui::Color32::from_rgb(140, 150, 143);
const DANGER: egui::Color32 = egui::Color32::from_rgb(244, 63, 94);
const GRID_STEP: f32 = 16.0;

fn main() -> eframe::Result {
    if !ensure_single_instance() {
        return Ok(());
    }
    let cfg = AppConfig::load();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).ok();
    let mut vp = egui::ViewportBuilder::default()
        .with_title("Pinboard")
        .with_inner_size([
            cfg.window_width.unwrap_or(1020.0).max(680.0),
            cfg.window_height.unwrap_or(710.0).max(460.0),
        ])
        .with_min_inner_size([680.0, 460.0])
        .with_always_on_top();
    if !cfg.always_on_top {
        vp = vp.with_window_level(egui::WindowLevel::Normal);
    }
    if let (Some(x), Some(y)) = (cfg.window_x, cfg.window_y) {
        if x > -3000.0 && y > -3000.0 && x < 8000.0 && y < 8000.0 {
            vp = vp.with_position([x, y]);
        }
    }
    if cfg.window_maximized {
        vp = vp.with_maximized(true);
    }
    if let Some(ic) = icon {
        vp = vp.with_icon(ic);
    }
    let options = eframe::NativeOptions {
        viewport: vp,
        ..Default::default()
    };

    eframe::run_native(
        "Pinboard",
        options,
        Box::new(move |cc| {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "instrument_sans".to_owned(),
                std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
                    "../assets/InstrumentSans.ttf"
                ))),
            );
            fonts.font_data.insert(
                "geist_mono".to_owned(),
                std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
                    "../assets/GeistMono.ttf"
                ))),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "instrument_sans".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .insert(0, "geist_mono".to_owned());
            cc.egui_ctx.set_fonts(fonts);

            let (ar, ag, ab) = cfg.accent.rgb();
            let accent = egui::Color32::from_rgb(ar, ag, ab);
            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = BG_CANVAS;
            visuals.window_fill = BG_SURFACE;
            visuals.extreme_bg_color = egui::Color32::from_rgb(10, 12, 11);
            visuals.selection.bg_fill = egui::Color32::from_rgba_unmultiplied(ar, ag, ab, 70);
            visuals.selection.stroke = egui::Stroke::new(1.0, accent);
            visuals.widgets.noninteractive.bg_fill = BG_SURFACE;
            visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, BORDER_HAIR);
            visuals.widgets.inactive.bg_fill = BG_ELEVATED;
            visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(38, 44, 40);
            visuals.widgets.active.bg_fill = accent;
            cc.egui_ctx.set_visuals(visuals);
            cc.egui_ctx.set_zoom_factor(cfg.zoom.clamp(0.7, 1.8));

            Ok(Box::new(PinboardApp::new(cfg)))
        }),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PomoMode {
    Focus,
    ShortBreak,
    LongBreak,
}

impl PomoMode {
    fn duration_secs(self) -> f32 {
        match self {
            PomoMode::Focus => 25.0 * 60.0,
            PomoMode::ShortBreak => 5.0 * 60.0,
            PomoMode::LongBreak => 15.0 * 60.0,
        }
    }
}

struct PinboardApp {
    cfg: AppConfig,
    tel: Telemetry,
    tray: Option<AppTray>,
    show_settings: bool,
    show_add_menu: bool,
    hidden_to_tray: bool,
    new_task: String,
    new_launch_label: String,
    new_launch_target: String,
    pomo_mode: PomoMode,
    pomo_remaining: f32,
    pomo_running: bool,
    pomo_last_tick: Instant,
    dirty_config: bool,
    last_save: Instant,
    toast: Option<(String, Instant)>,
}

impl PinboardApp {
    fn new(cfg: AppConfig) -> Self {
        let tray = AppTray::new(cfg.locked);
        Self {
            cfg,
            tel: Telemetry::new(),
            tray,
            show_settings: false,
            show_add_menu: false,
            hidden_to_tray: false,
            new_task: String::new(),
            new_launch_label: String::new(),
            new_launch_target: String::new(),
            pomo_mode: PomoMode::Focus,
            pomo_remaining: PomoMode::Focus.duration_secs(),
            pomo_running: false,
            pomo_last_tick: Instant::now(),
            dirty_config: false,
            last_save: Instant::now(),
            toast: None,
        }
    }

    fn accent(&self) -> egui::Color32 {
        let (r, g, b) = self.cfg.accent.rgb();
        egui::Color32::from_rgb(r, g, b)
    }

    fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn mark_dirty(&mut self) {
        self.dirty_config = true;
    }

    fn flush_save(&mut self, force: bool) {
        if self.dirty_config && (force || self.last_save.elapsed() >= Duration::from_millis(600)) {
            let _ = self.cfg.save();
            self.dirty_config = false;
            self.last_save = Instant::now();
        }
    }

    fn persist_window_state(&mut self, ctx: &egui::Context) {
        ctx.input(|i| {
            let vp = i.viewport();
            let maximized = vp.maximized.unwrap_or(false);
            self.cfg.window_maximized = maximized;
            if !maximized {
                if let Some(rect) = vp.inner_rect {
                    if rect.width() >= 600.0 && rect.height() >= 400.0 {
                        self.cfg.window_width = Some(rect.width());
                        self.cfg.window_height = Some(rect.height());
                    }
                }
                if let Some(outer) = vp.outer_rect {
                    if outer.min.x > -3000.0 && outer.min.y > -3000.0 {
                        self.cfg.window_x = Some(outer.min.x);
                        self.cfg.window_y = Some(outer.min.y);
                    }
                }
            }
        });
        let _ = self.cfg.save();
    }

    fn poll_tray(&mut self, ctx: &egui::Context) {
        let mut actions = Vec::new();
        if let Some(tray) = &self.tray {
            while let Some(a) = tray.poll() {
                actions.push(a);
            }
        }
        for action in actions {
            match action {
                TrayAction::Show => {
                    self.hidden_to_tray = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayAction::ToggleLock => {
                    self.cfg.locked = !self.cfg.locked;
                    if let Some(tray) = &self.tray {
                        tray.set_locked(self.cfg.locked);
                    }
                    self.mark_dirty();
                    self.notify(if self.cfg.locked {
                        "Widgets locked"
                    } else {
                        "Widgets unlocked (drag to move)"
                    });
                }
                TrayAction::ResetLayout => {
                    let notes = self.cfg.notes_text.clone();
                    let checklist = self.cfg.checklist.clone();
                    let launch_items = self.cfg.launch_items.clone();
                    let mut def = AppConfig::default();
                    def.notes_text = notes;
                    def.checklist = checklist;
                    def.launch_items = launch_items;
                    self.cfg = def;
                    self.mark_dirty();
                    self.notify("Reset widget layout");
                }
                TrayAction::Quit => {
                    self.persist_window_state(ctx);
                    std::process::exit(0);
                }
            }
        }
    }

    fn handle_zoom(&mut self, ctx: &egui::Context) {
        let mut delta = 0.0f32;
        let mut reset = false;
        ctx.input(|i| {
            if i.modifiers.ctrl || i.modifiers.mac_cmd {
                if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                    delta += 0.1;
                }
                if i.key_pressed(egui::Key::Minus) {
                    delta -= 0.1;
                }
                if i.key_pressed(egui::Key::Num0) {
                    reset = true;
                }
                if i.smooth_scroll_delta.y.abs() > 0.5 && i.modifiers.ctrl {
                    delta += if i.smooth_scroll_delta.y > 0.0 { 0.08 } else { -0.08 };
                }
            }
        });
        if reset || delta.abs() > 0.001 {
            let next = if reset {
                1.0
            } else {
                (self.cfg.zoom + delta).clamp(0.7, 1.8)
            };
            self.cfg.zoom = (next * 100.0).round() / 100.0;
            ctx.set_zoom_factor(self.cfg.zoom);
            self.mark_dirty();
        }
    }

    fn tick_pomodoro(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.pomo_last_tick).as_secs_f32();
        self.pomo_last_tick = now;
        if self.pomo_running {
            self.pomo_remaining = (self.pomo_remaining - dt).max(0.0);
            if self.pomo_remaining <= 0.0 {
                self.pomo_running = false;
                self.notify("Focus timer complete!");
            }
        }
    }

    fn add_widget(&mut self, kind: WidgetKind) {
        let (w, h) = kind.default_size();
        let offset = (self.cfg.widgets.len() as f32 * 22.0) % 160.0;
        let id = self.cfg.next_id;
        self.cfg.next_id += 1;
        self.cfg.widgets.push(WidgetInstance {
            id,
            kind,
            x: 40.0 + offset,
            y: 40.0 + offset,
            w,
            h,
            visible: true,
            pinned: false,
        });
        self.mark_dirty();
        self.notify(format!("Added {}", kind.label()));
    }
}

impl eframe::App for PinboardApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_tray(&ctx);
        self.handle_zoom(&ctx);
        self.tel.sample(false);
        self.tick_pomodoro();
        self.flush_save(false);

        if ctx.input(|i| i.viewport().close_requested()) {
            self.persist_window_state(&ctx);
            if self.cfg.close_to_tray && self.tray.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                self.hidden_to_tray = true;
            }
        }

        // Light repaint rhythm: 1s idle (clock + sysinfo), 500ms while timer runs
        let ms = if self.hidden_to_tray {
            1000
        } else if self.pomo_running {
            250
        } else {
            500
        };
        ctx.request_repaint_after(Duration::from_millis(ms));

        let accent = self.accent();

        // Top Bar
        egui::Panel::top("pinboard_bar")
            .frame(
                egui::Frame::new()
                    .fill(BG_SURFACE)
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .stroke(egui::Stroke::new(1.0, BORDER_HAIR)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Pinboard")
                            .size(15.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    let visible_n = self.cfg.widgets.iter().filter(|w| w.visible).count();
                    ui.label(
                        egui::RichText::new(format!("{visible_n} widgets"))
                            .family(egui::FontFamily::Monospace)
                            .size(10.5)
                            .color(TEXT_MUTED),
                    );

                    ui.add_space(10.0);
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("+ Add Widget")
                                    .size(11.5)
                                    .strong()
                                    .color(egui::Color32::WHITE),
                            )
                            .fill(accent)
                            .corner_radius(egui::CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        self.show_add_menu = !self.show_add_menu;
                    }

                    let lock_lbl = if self.cfg.locked { "Unlock" } else { "Lock Layout" };
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(lock_lbl)
                                    .size(11.5)
                                    .color(if self.cfg.locked { accent } else { TEXT_PRIMARY }),
                            )
                            .fill(BG_ELEVATED)
                            .corner_radius(egui::CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        self.cfg.locked = !self.cfg.locked;
                        if let Some(tray) = &self.tray {
                            tray.set_locked(self.cfg.locked);
                        }
                        self.mark_dirty();
                    }

                    let top_lbl = if self.cfg.always_on_top { "On Top: On" } else { "On Top" };
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(top_lbl).size(11.5).color(
                                    if self.cfg.always_on_top { accent } else { TEXT_MUTED },
                                ),
                            )
                            .fill(BG_ELEVATED)
                            .corner_radius(egui::CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        self.cfg.always_on_top = !self.cfg.always_on_top;
                        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(
                            if self.cfg.always_on_top {
                                egui::WindowLevel::AlwaysOnTop
                            } else {
                                egui::WindowLevel::Normal
                            },
                        ));
                        self.mark_dirty();
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    egui::RichText::new("Settings")
                                        .size(11.5)
                                        .color(if self.show_settings { accent } else { TEXT_MUTED }),
                                )
                                .fill(BG_ELEVATED)
                                .corner_radius(egui::CornerRadius::same(6)),
                            )
                            .clicked()
                        {
                            self.show_settings = !self.show_settings;
                        }
                        ui.label(
                            egui::RichText::new(format!(
                                "CPU {:>4.1}%  RAM {:.1}/{:.0}G",
                                self.tel.cpu_pct, self.tel.mem_used_gb, self.tel.mem_total_gb
                            ))
                            .family(egui::FontFamily::Monospace)
                            .size(10.5)
                            .color(TEXT_MUTED),
                        );
                    });
                });
            });

        // Toast bar
        if let Some((msg, at)) = &self.toast {
            if at.elapsed() < Duration::from_secs(2) {
                egui::Panel::bottom("pinboard_toast")
                    .frame(
                        egui::Frame::new()
                            .fill(BG_SURFACE)
                            .inner_margin(egui::Margin::symmetric(14, 5))
                            .stroke(egui::Stroke::new(1.0, accent)),
                    )
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(msg).size(11.0).color(accent));
                    });
            } else {
                self.toast = None;
            }
        }

        // Main Free-Form Widget Canvas
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG_CANVAS))
            .show(ui, |ui| {
                // Subtle dot-grid backdrop when unlocked
                if !self.cfg.locked && self.cfg.snap_to_grid {
                    let rect = ui.max_rect();
                    let painter = ui.painter();
                    let dot_col = egui::Color32::from_rgba_unmultiplied(120, 140, 130, 26);
                    let mut y = rect.top() + GRID_STEP;
                    while y < rect.bottom() {
                        let mut x = rect.left() + GRID_STEP;
                        while x < rect.right() {
                            painter.circle_filled(egui::pos2(x, y), 1.0, dot_col);
                            x += GRID_STEP * 2.0;
                        }
                        y += GRID_STEP * 2.0;
                    }
                }
            });

        // Render each visible widget as a crisp floating card inside the board
        let ids: Vec<u32> = self
            .cfg
            .widgets
            .iter()
            .filter(|w| w.visible)
            .map(|w| w.id)
            .collect();

        let mut remove_id: Option<u32> = None;
        let alpha = (self.cfg.card_opacity.clamp(0.5, 1.0) * 255.0) as u8;
        let card_bg = egui::Color32::from_rgba_unmultiplied(20, 24, 22, alpha);

        for id in ids {
            let Some(idx) = self.cfg.widgets.iter().position(|w| w.id == id) else {
                continue;
            };
            let w_meta = self.cfg.widgets[idx].clone();
            let mut win = egui::Window::new(w_meta.kind.label())
                .id(egui::Id::unique(("pb_widget", id)))
                .default_pos([w_meta.x, w_meta.y + 42.0])
                .default_size([w_meta.w, w_meta.h])
                .min_size([220.0, 120.0])
                .collapsible(false)
                .title_bar(!self.cfg.locked)
                .resizable(!self.cfg.locked)
                .movable(!self.cfg.locked)
                .frame(
                    egui::Frame::new()
                        .fill(card_bg)
                        .stroke(egui::Stroke::new(1.0, BORDER_HAIR))
                        .corner_radius(egui::CornerRadius::same(10))
                        .inner_margin(egui::Margin::same(12)),
                );
            if self.cfg.locked {
                win = win.fixed_pos([w_meta.x, w_meta.y + 42.0]).fixed_size([w_meta.w, w_meta.h]);
            }

            let resp = win.show(&ctx, |ui| {
                if !self.cfg.locked {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        if ui
                            .small_button(egui::RichText::new("x").size(10.0).color(TEXT_MUTED))
                            .on_hover_text("Remove widget")
                            .clicked()
                        {
                            remove_id = Some(id);
                        }
                    });
                }
                match w_meta.kind {
                    WidgetKind::Clock => self.render_clock(ui, accent),
                    WidgetKind::SysMon => self.render_sysmon(ui, accent),
                    WidgetKind::Network => self.render_network(ui, accent),
                    WidgetKind::Notes => self.render_notes(ui),
                    WidgetKind::Pomodoro => self.render_pomodoro(ui, accent),
                    WidgetKind::Checklist => self.render_checklist(ui, accent),
                    WidgetKind::Launcher => self.render_launcher(ui, accent),
                    WidgetKind::SysInfo => self.render_sysinfo(ui, accent),
                }
            });

            if let Some(ir) = resp {
                let rect = ir.response.rect;
                if !self.cfg.locked {
                    let mut nx = rect.min.x;
                    let mut ny = (rect.min.y - 42.0).max(0.0);
                    if self.cfg.snap_to_grid {
                        nx = (nx / GRID_STEP).round() * GRID_STEP;
                        ny = (ny / GRID_STEP).round() * GRID_STEP;
                    }
                    let nw = rect.width();
                    let nh = rect.height();
                    let w = &mut self.cfg.widgets[idx];
                    if (w.x - nx).abs() > 1.0
                        || (w.y - ny).abs() > 1.0
                        || (w.w - nw).abs() > 2.0
                        || (w.h - nh).abs() > 2.0
                    {
                        w.x = nx;
                        w.y = ny;
                        w.w = nw;
                        w.h = nh;
                        self.mark_dirty();
                    }
                }
            }
        }

        if let Some(rid) = remove_id {
            self.cfg.widgets.retain(|w| w.id != rid);
            self.mark_dirty();
            self.notify("Removed widget");
        }

        // Add Widget Palette
        if self.show_add_menu {
            let mut open = true;
            let mut to_add: Option<WidgetKind> = None;
            egui::Window::new("Add Widget")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .fixed_size(egui::vec2(320.0, 320.0))
                .show(&ctx, |ui| {
                    for kind in WidgetKind::ALL {
                        if ui
                            .add_sized(
                                [290.0, 28.0],
                                egui::Button::new(egui::RichText::new(kind.label()).size(12.5))
                                    .fill(BG_ELEVATED),
                            )
                            .clicked()
                        {
                            to_add = Some(*kind);
                        }
                        ui.add_space(3.0);
                    }
                });
            if !open {
                self.show_add_menu = false;
            }
            if let Some(k) = to_add {
                self.add_widget(k);
                self.show_add_menu = false;
            }
        }

        // Settings Window
        if self.show_settings {
            let mut open = true;
            egui::Window::new("Pinboard Settings")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .fixed_size(egui::vec2(380.0, 320.0))
                .show(&ctx, |ui| {
                    ui.label(egui::RichText::new("Accent Theme").size(11.5).color(TEXT_MUTED));
                    ui.horizontal(|ui| {
                        for theme in AccentTheme::ALL {
                            let (r, g, b) = theme.rgb();
                            let col = egui::Color32::from_rgb(r, g, b);
                            let selected = self.cfg.accent == *theme;
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(theme.label())
                                            .size(11.0)
                                            .color(if selected { col } else { TEXT_MUTED }),
                                    )
                                    .fill(if selected { col.linear_multiply(0.18) } else { BG_ELEVATED }),
                                )
                                .clicked()
                            {
                                self.cfg.accent = *theme;
                                self.mark_dirty();
                            }
                        }
                    });
                    ui.add_space(8.0);

                    if ui
                        .add(egui::Slider::new(&mut self.cfg.card_opacity, 0.55..=1.0).text("Card opacity"))
                        .changed()
                    {
                        self.mark_dirty();
                    }
                    if ui.checkbox(&mut self.cfg.snap_to_grid, "Snap widgets to 16px grid").changed() {
                        self.mark_dirty();
                    }
                    if ui.checkbox(&mut self.cfg.use_24h, "24-hour clock format").changed() {
                        self.mark_dirty();
                    }
                    if ui
                        .checkbox(&mut self.cfg.close_to_tray, "Minimize to system tray on close")
                        .changed()
                    {
                        self.mark_dirty();
                    }
                    let mut auto = self.cfg.start_with_windows;
                    if ui
                        .checkbox(&mut auto, "Launch Pinboard automatically with Windows")
                        .changed()
                    {
                        match set_autostart(auto) {
                            Ok(()) => {
                                self.cfg.start_with_windows = auto;
                                self.mark_dirty();
                            }
                            Err(e) => self.notify(format!("Autostart error: {e}")),
                        }
                    }

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Reset Layout").clicked() {
                            let notes = self.cfg.notes_text.clone();
                            let cl = self.cfg.checklist.clone();
                            let li = self.cfg.launch_items.clone();
                            let mut def = AppConfig::default();
                            def.notes_text = notes;
                            def.checklist = cl;
                            def.launch_items = li;
                            self.cfg = def;
                            self.mark_dirty();
                            self.notify("Reset to default layout");
                        }
                        if ui.button("Reset Zoom").clicked() {
                            self.cfg.zoom = 1.0;
                            ctx.set_zoom_factor(1.0);
                            self.mark_dirty();
                        }
                    });
                });
            if !open {
                self.show_settings = false;
            }
        }
    }
}

impl PinboardApp {
    fn render_clock(&self, ui: &mut egui::Ui, accent: egui::Color32) {
        let (y, m, d, hh, mm, ss, wd, progress) = current_local_parts(self.cfg.tz_offset_minutes);
        let time_str = if self.cfg.use_24h {
            format!("{hh:02}:{mm:02}:{ss:02}")
        } else {
            let suffix = if hh >= 12 { "PM" } else { "AM" };
            let h12 = if hh % 12 == 0 { 12 } else { hh % 12 };
            format!("{h12:02}:{mm:02}:{ss:02} {suffix}")
        };
        ui.label(
            egui::RichText::new(time_str)
                .family(egui::FontFamily::Monospace)
                .size(28.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.label(
            egui::RichText::new(format!("{wd}  {y}-{m:02}-{d:02}"))
                .size(12.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(format!("Day progress  {:.0}%", progress * 100.0))
                .size(10.5)
                .color(TEXT_MUTED),
        );
        draw_bar(ui, progress, accent, 6.0);
    }

    fn render_sysmon(&self, ui: &mut egui::Ui, accent: egui::Color32) {
        let mem_frac = (self.tel.mem_used_gb / self.tel.mem_total_gb) as f32;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("CPU").size(11.0).color(TEXT_MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{:.1}%", self.tel.cpu_pct))
                        .family(egui::FontFamily::Monospace)
                        .size(12.0)
                        .strong()
                        .color(accent),
                );
            });
        });
        draw_bar(ui, self.tel.cpu_pct / 100.0, accent, 5.0);
        ui.add_space(4.0);
        draw_sparkline(ui, self.tel.cpu_history.iter().copied(), 100.0, accent, 38.0);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("RAM").size(11.0).color(TEXT_MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{:.1} / {:.1} GB",
                        self.tel.mem_used_gb, self.tel.mem_total_gb
                    ))
                    .family(egui::FontFamily::Monospace)
                    .size(11.0)
                    .color(TEXT_PRIMARY),
                );
            });
        });
        draw_bar(ui, mem_frac, egui::Color32::from_rgb(56, 189, 248), 5.0);
    }

    fn render_network(&self, ui: &mut egui::Ui, accent: egui::Color32) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("↓ {}", format_rate(self.tel.rx_bps)))
                    .family(egui::FontFamily::Monospace)
                    .size(13.0)
                    .strong()
                    .color(accent),
            );
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new(format!("↑ {}", format_rate(self.tel.tx_bps)))
                    .family(egui::FontFamily::Monospace)
                    .size(13.0)
                    .strong()
                    .color(egui::Color32::from_rgb(56, 189, 248)),
            );
        });
        ui.add_space(4.0);
        let max_v = self
            .tel
            .net_history
            .iter()
            .copied()
            .fold(10.0f32, f32::max);
        draw_sparkline(ui, self.tel.net_history.iter().copied(), max_v, accent, 42.0);
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(format!(
                "Session: ↓ {:.1} MB   ↑ {:.1} MB",
                self.tel.total_rx_mb, self.tel.total_tx_mb
            ))
            .family(egui::FontFamily::Monospace)
            .size(10.5)
            .color(TEXT_MUTED),
        );
    }

    fn render_notes(&mut self, ui: &mut egui::Ui) {
        if ui
            .add(
                egui::TextEdit::multiline(&mut self.cfg.notes_text)
                    .desired_rows(6)
                    .desired_width(f32::INFINITY)
                    .hint_text("Quick scratchpad notes (auto-saved)..."),
            )
            .changed()
        {
            self.mark_dirty();
        }
    }

    fn render_pomodoro(&mut self, ui: &mut egui::Ui, accent: egui::Color32) {
        let total = self.pomo_mode.duration_secs();
        let mins = (self.pomo_remaining / 60.0).floor() as u32;
        let secs = (self.pomo_remaining % 60.0).floor() as u32;
        ui.horizontal(|ui| {
            for (m, lbl) in [
                (PomoMode::Focus, "25m"),
                (PomoMode::ShortBreak, "5m"),
                (PomoMode::LongBreak, "15m"),
            ] {
                if ui.selectable_label(self.pomo_mode == m, lbl).clicked() {
                    self.pomo_mode = m;
                    self.pomo_remaining = m.duration_secs();
                    self.pomo_running = false;
                }
            }
        });
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(format!("{mins:02}:{secs:02}"))
                .family(egui::FontFamily::Monospace)
                .size(28.0)
                .strong()
                .color(if self.pomo_running { accent } else { TEXT_PRIMARY }),
        );
        draw_bar(ui, 1.0 - (self.pomo_remaining / total), accent, 6.0);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let lbl = if self.pomo_running { "Pause" } else { "Start" };
            if ui
                .add(
                    egui::Button::new(egui::RichText::new(lbl).strong().color(egui::Color32::WHITE))
                        .fill(accent),
                )
                .clicked()
            {
                self.pomo_running = !self.pomo_running;
                self.pomo_last_tick = Instant::now();
            }
            if ui.button("Reset").clicked() {
                self.pomo_running = false;
                self.pomo_remaining = total;
            }
        });
    }

    fn render_checklist(&mut self, ui: &mut egui::Ui, accent: egui::Color32) {
        let done_n = self.cfg.checklist.iter().filter(|c| c.done).count();
        let tot_n = self.cfg.checklist.len();
        ui.label(
            egui::RichText::new(format!("{done_n} / {tot_n} done"))
                .family(egui::FontFamily::Monospace)
                .size(10.5)
                .color(accent),
        );
        ui.add_space(4.0);
        let mut del_idx: Option<usize> = None;
        let mut changed = false;
        egui::ScrollArea::vertical().max_height(110.0).show(ui, |ui| {
            for (i, item) in self.cfg.checklist.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut item.done, &item.text).changed() {
                        changed = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button(egui::RichText::new("x").size(9.5).color(DANGER))
                            .clicked()
                        {
                            del_idx = Some(i);
                        }
                    });
                });
            }
        });
        if let Some(i) = del_idx {
            self.cfg.checklist.remove(i);
            changed = true;
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let enter = ui
                .add(
                    egui::TextEdit::singleline(&mut self.new_task)
                        .hint_text("Add task...")
                        .desired_width(180.0),
                )
                .lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.small_button("Add").clicked() || enter) && !self.new_task.trim().is_empty() {
                self.cfg.checklist.push(ChecklistItem {
                    text: self.new_task.trim().to_string(),
                    done: false,
                });
                self.new_task.clear();
                changed = true;
            }
        });
        if changed {
            self.mark_dirty();
        }
    }

    fn render_launcher(&mut self, ui: &mut egui::Ui, accent: egui::Color32) {
        ui.horizontal_wrapped(|ui| {
            for item in &self.cfg.launch_items {
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new(&item.label).size(11.5).color(TEXT_PRIMARY))
                            .fill(BG_ELEVATED)
                            .stroke(egui::Stroke::new(1.0, accent.linear_multiply(0.35)))
                            .corner_radius(egui::CornerRadius::same(6)),
                    )
                    .clicked()
                {
                    open_target(&item.target);
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.new_launch_label)
                    .hint_text("Label")
                    .desired_width(68.0),
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.new_launch_target)
                    .hint_text("exe / URL / path")
                    .desired_width(120.0),
            );
            if ui.small_button("+").clicked()
                && !self.new_launch_label.trim().is_empty()
                && !self.new_launch_target.trim().is_empty()
            {
                self.cfg.launch_items.push(LaunchItem {
                    label: self.new_launch_label.trim().to_string(),
                    target: self.new_launch_target.trim().to_string(),
                });
                self.new_launch_label.clear();
                self.new_launch_target.clear();
                self.mark_dirty();
            }
        });
    }

    fn render_sysinfo(&self, ui: &mut egui::Ui, accent: egui::Color32) {
        ui.label(
            egui::RichText::new(&self.tel.host_name)
                .size(13.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.label(
            egui::RichText::new(format!(
                "{}  ·  {} cores",
                self.tel.os_name, self.tel.cpu_cores
            ))
            .size(10.5)
            .color(TEXT_MUTED),
        );
        ui.label(
            egui::RichText::new(format!("Uptime: {}", format_uptime(self.tel.uptime_secs)))
                .family(egui::FontFamily::Monospace)
                .size(11.0)
                .color(accent),
        );
        ui.add_space(6.0);
        for d in self.tel.disks_list.iter().take(4) {
            let frac = (d.used_gb / d.total_gb) as f32;
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(&d.mount)
                        .family(egui::FontFamily::Monospace)
                        .size(10.5)
                        .color(TEXT_MUTED),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("{:.0}/{:.0} GB", d.used_gb, d.total_gb))
                            .family(egui::FontFamily::Monospace)
                            .size(10.5)
                            .color(TEXT_PRIMARY),
                    );
                });
            });
            draw_bar(ui, frac, accent, 4.0);
        }
    }
}

fn draw_bar(ui: &mut egui::Ui, fraction: f32, color: egui::Color32, height: f32) {
    let f = fraction.clamp(0.0, 1.0);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(40.0), height),
        egui::Sense::hover(),
    );
    let r = egui::CornerRadius::same((height * 0.5) as u8);
    ui.painter().rect_filled(rect, r, BG_ELEVATED);
    if f > 0.01 {
        let fill_rect = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * f, rect.height()));
        ui.painter().rect_filled(fill_rect, r, color);
    }
}

fn draw_sparkline(
    ui: &mut egui::Ui,
    values: impl Iterator<Item = f32>,
    max_val: f32,
    color: egui::Color32,
    height: f32,
) {
    let pts: Vec<f32> = values.collect();
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(60.0), height),
        egui::Sense::hover(),
    );
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(4), egui::Color32::from_rgb(12, 14, 13));
    if pts.len() < 2 {
        return;
    }
    let denom = max_val.max(1.0);
    let n = (pts.len() - 1) as f32;
    let screen_pts: Vec<egui::Pos2> = pts
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = rect.left() + (i as f32 / n) * rect.width();
            let y = rect.bottom() - (v / denom).clamp(0.0, 1.0) * (rect.height() - 4.0) - 2.0;
            egui::pos2(x, y)
        })
        .collect();
    ui.painter()
        .add(egui::Shape::line(screen_pts, egui::Stroke::new(1.6, color)));
}
