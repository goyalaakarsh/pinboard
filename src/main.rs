#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod platform;
mod telemetry;
mod tray;
mod widgets;

use config::{AccentTheme, AppConfig, ChecklistItem, LaunchItem, WidgetInstance, WidgetKind};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, FontId, Margin, Pos2, Sense, Stroke, Vec2};
use platform::{ensure_single_instance, open_target, set_autostart};
use std::time::{Duration, Instant};
use telemetry::{current_local_parts, format_rate, format_uptime, Telemetry};
use tray::{AppTray, TrayAction};
use widgets::{
    draw_analog_clock, draw_area_sparkline, draw_pill_bar, draw_radial_gauge,
    month_calendar_info, month_name,
};

const TEXT_PRIMARY: Color32 = Color32::from_rgb(244, 247, 248);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(174, 186, 194);
const TEXT_MUTED: Color32 = Color32::from_rgb(122, 134, 144);
const GRID_STEP: f32 = 16.0;

fn main() -> eframe::Result {
    if !ensure_single_instance() {
        return Ok(());
    }
    let cfg = AppConfig::load();
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).ok();
    let mut vp = egui::ViewportBuilder::default()
        .with_title("Pinboard")
        .with_decorations(false)
        .with_transparent(true)
        .with_maximized(true)
        .with_inner_size([1280.0, 720.0]);
    if cfg.always_on_top {
        vp = vp.with_always_on_top();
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
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "instrument_sans".to_owned());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .insert(0, "geist_mono".to_owned());
            cc.egui_ctx.set_fonts(fonts);

            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = Color32::TRANSPARENT;
            visuals.window_fill = Color32::from_rgba_unmultiplied(16, 20, 24, 220);
            visuals.window_stroke = Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 28));
            visuals.window_corner_radius = CornerRadius::same(18);
            visuals.extreme_bg_color = Color32::from_rgba_unmultiplied(0, 0, 0, 60);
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
    edit_open: bool,
    show_add: bool,
    show_settings: bool,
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
            edit_open: false,
            show_add: false,
            show_settings: false,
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

    fn accent(&self) -> Color32 {
        let (r, g, b) = self.cfg.accent.rgb();
        Color32::from_rgb(r, g, b)
    }

    fn glass_frame(&self, warm_tint: bool) -> egui::Frame {
        let alpha = (self.cfg.card_opacity.clamp(0.45, 0.98) * 255.0) as u8;
        let bg = if warm_tint {
            Color32::from_rgba_unmultiplied(28, 25, 20, alpha)
        } else {
            Color32::from_rgba_unmultiplied(15, 19, 24, alpha)
        };
        egui::Frame::new()
            .fill(bg)
            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 28)))
            .corner_radius(CornerRadius::same(22))
            .inner_margin(Margin::same(16))
            .shadow(egui::Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 95),
            })
    }

    fn mark_dirty(&mut self) {
        self.dirty_config = true;
    }

    fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn flush_save(&mut self, force: bool) {
        if self.dirty_config && (force || self.last_save.elapsed() >= Duration::from_millis(500)) {
            let _ = self.cfg.save();
            self.dirty_config = false;
            self.last_save = Instant::now();
        }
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
                }
                TrayAction::ResetLayout => {
                    let notes = self.cfg.notes_text.clone();
                    let cl = self.cfg.checklist.clone();
                    let li = self.cfg.launch_items.clone();
                    let mut def = AppConfig::default();
                    def.notes_text = notes;
                    def.checklist = cl;
                    def.launch_items = li;
                    self.cfg = def;
                    self.mark_dirty();
                }
                TrayAction::Quit => {
                    self.flush_save(true);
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
            let next = if reset { 1.0 } else { (self.cfg.zoom + delta).clamp(0.7, 1.8) };
            self.cfg.zoom = (next * 100.0).round() / 100.0;
            ctx.set_zoom_factor(self.cfg.zoom);
            self.mark_dirty();
        }
    }

    fn add_widget(&mut self, kind: WidgetKind) {
        let (w, h) = kind.default_size();
        let off = (self.cfg.widgets.len() as f32 * 24.0) % 180.0;
        let id = self.cfg.next_id;
        self.cfg.next_id += 1;
        self.cfg.widgets.push(WidgetInstance {
            id,
            kind,
            x: 80.0 + off,
            y: 80.0 + off,
            w,
            h,
            visible: true,
        });
        self.mark_dirty();
        self.notify(format!("Added {}", kind.label()));
    }

    fn tick_pomodoro(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.pomo_last_tick).as_secs_f32();
        self.pomo_last_tick = now;
        if self.pomo_running {
            self.pomo_remaining = (self.pomo_remaining - dt).max(0.0);
            if self.pomo_remaining <= 0.0 {
                self.pomo_running = false;
                self.notify("Focus session complete!");
            }
        }
    }
}

impl eframe::App for PinboardApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0] // True transparent desktop overlay!
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_tray(&ctx);
        self.handle_zoom(&ctx);
        self.tel.sample(false);
        self.tick_pomodoro();
        self.flush_save(false);

        if ctx.input(|i| i.viewport().close_requested()) {
            self.flush_save(true);
            if self.cfg.close_to_tray && self.tray.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                self.hidden_to_tray = true;
            }
        }

        let ms = if self.hidden_to_tray {
            1000
        } else if self.pomo_running {
            250
        } else {
            500
        };
        ctx.request_repaint_after(Duration::from_millis(ms));

        let accent = self.accent();
        let ids: Vec<u32> = self
            .cfg
            .widgets
            .iter()
            .filter(|w| w.visible)
            .map(|w| w.id)
            .collect();
        let mut remove_id: Option<u32> = None;

        for id in ids {
            let Some(idx) = self.cfg.widgets.iter().position(|w| w.id == id) else {
                continue;
            };
            let meta = self.cfg.widgets[idx].clone();
            let area = egui::Area::new(egui::Id::unique(("pb_card", id)))
                .fixed_pos(Pos2::new(meta.x, meta.y))
                .order(egui::Order::Middle);

            let area_resp = area.show(&ctx, |ui| {
                let is_notes = meta.kind == WidgetKind::Notes;
                self.glass_frame(is_notes).show(ui, |ui| {
                    let inner_w = (meta.w - 32.0).max(120.0);
                    let inner_h = (meta.h - 32.0).max(80.0);
                    ui.set_min_size(Vec2::new(inner_w, inner_h));
                    ui.set_max_size(Vec2::new(inner_w, inner_h));

                    // Hover remove badge only while editing
                    if self.edit_open {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                            if ui
                                .small_button(
                                    egui::RichText::new("×")
                                        .size(13.0)
                                        .strong()
                                        .color(Color32::from_rgb(251, 113, 133)),
                                )
                                .on_hover_text("Remove widget")
                                .clicked()
                            {
                                remove_id = Some(id);
                            }
                        });
                    }

                    match meta.kind {
                        WidgetKind::AnalogClock => self.render_analog_clock(ui, accent),
                        WidgetKind::WorldClock => self.render_world_clock(ui, accent),
                        WidgetKind::Calendar => self.render_calendar(ui, accent),
                        WidgetKind::CpuGauge => self.render_cpu_gauge(ui, accent),
                        WidgetKind::RamGauge => self.render_ram_gauge(ui),
                        WidgetKind::TelemetryChart => self.render_telemetry_chart(ui, accent),
                        WidgetKind::PomodoroRing => self.render_pomodoro_ring(ui, accent),
                        WidgetKind::Notes => self.render_notes(ui),
                        WidgetKind::Checklist => self.render_checklist(ui, accent),
                        WidgetKind::Launcher => self.render_launcher(ui, accent),
                        WidgetKind::SysInfo => self.render_sysinfo(ui, accent),
                    }
                });
            });

            // Smooth drag-anywhere when unlocked
            if !self.cfg.locked {
                let drag_resp = ui.interact(
                    area_resp.response.rect,
                    egui::Id::unique(("pb_drag", id)),
                    Sense::drag(),
                );
                if drag_resp.dragged() {
                    let delta = drag_resp.drag_delta();
                    let w = &mut self.cfg.widgets[idx];
                    w.x = (w.x + delta.x).max(0.0);
                    w.y = (w.y + delta.y).max(0.0);
                    self.mark_dirty();
                } else if drag_resp.drag_stopped() && self.cfg.snap_to_grid {
                    let w = &mut self.cfg.widgets[idx];
                    w.x = (w.x / GRID_STEP).round() * GRID_STEP;
                    w.y = (w.y / GRID_STEP).round() * GRID_STEP;
                    self.mark_dirty();
                }
            }
        }

        if let Some(rid) = remove_id {
            self.cfg.widgets.retain(|w| w.id != rid);
            self.mark_dirty();
        }

        // Bottom-Right Floating "Edit Widgets" Pill (macOS Sonoma style!)
        egui::Area::new(egui::Id::unique("pb_edit_pill"))
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-22.0, -22.0))
            .order(egui::Order::Foreground)
            .show(&ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.edit_open {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(15, 19, 24, 232))
                            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 34)))
                            .corner_radius(CornerRadius::same(20))
                            .inner_margin(Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                egui::RichText::new("+ Widget")
                                                    .size(11.5)
                                                    .strong()
                                                    .color(Color32::WHITE),
                                            )
                                            .fill(accent)
                                            .corner_radius(CornerRadius::same(14)),
                                        )
                                        .clicked()
                                    {
                                        self.show_add = !self.show_add;
                                    }
                                    if ui
                                        .button(if self.cfg.locked { "Unlock" } else { "Lock" })
                                        .clicked()
                                    {
                                        self.cfg.locked = !self.cfg.locked;
                                        self.mark_dirty();
                                    }
                                    if ui
                                        .button(if self.cfg.always_on_top { "Top: On" } else { "Top" })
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
                                    if ui.button("Settings").clicked() {
                                        self.show_settings = !self.show_settings;
                                    }
                                    if ui.button("Hide").clicked() {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                                        self.hidden_to_tray = true;
                                    }
                                    if ui.button("Quit").clicked() {
                                        self.flush_save(true);
                                        std::process::exit(0);
                                    }
                                });
                            });
                    }

                    let pill = egui::Button::new(
                        egui::RichText::new(if self.edit_open { "Done" } else { "Edit Widgets" })
                            .size(11.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    )
                    .fill(Color32::from_rgba_unmultiplied(20, 25, 32, 220))
                    .stroke(Stroke::new(
                        1.0,
                        Color32::from_rgba_unmultiplied(255, 255, 255, 38),
                    ))
                    .corner_radius(CornerRadius::same(18))
                    .min_size(Vec2::new(92.0, 30.0));
                    if ui.add(pill).clicked() {
                        self.edit_open = !self.edit_open;
                        if !self.edit_open {
                            self.show_add = false;
                            self.show_settings = false;
                        }
                    }
                });
            });

        // Toast pill
        if let Some((msg, at)) = &self.toast {
            if at.elapsed() < Duration::from_secs(2) {
                egui::Area::new(egui::Id::unique("pb_toast"))
                    .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -24.0))
                    .order(egui::Order::Foreground)
                    .show(&ctx, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(15, 19, 24, 235))
                            .stroke(Stroke::new(1.0, accent))
                            .corner_radius(CornerRadius::same(16))
                            .inner_margin(Margin::symmetric(14, 6))
                            .show(ui, |ui| {
                                ui.label(egui::RichText::new(msg).size(11.5).color(accent));
                            });
                    });
            } else {
                self.toast = None;
            }
        }

        // Add Widget Palette
        if self.show_add {
            let mut open = true;
            let mut to_add: Option<WidgetKind> = None;
            egui::Window::new("Add Widget")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(300.0, 360.0))
                .show(&ctx, |ui| {
                    for kind in WidgetKind::ALL {
                        if ui
                            .add_sized(
                                [270.0, 28.0],
                                egui::Button::new(egui::RichText::new(kind.label()).size(12.5))
                                    .fill(Color32::from_rgba_unmultiplied(36, 44, 52, 220))
                                    .corner_radius(CornerRadius::same(10)),
                            )
                            .clicked()
                        {
                            to_add = Some(*kind);
                        }
                        ui.add_space(3.0);
                    }
                });
            if !open {
                self.show_add = false;
            }
            if let Some(k) = to_add {
                self.add_widget(k);
                self.show_add = false;
            }
        }

        // Settings Window
        if self.show_settings {
            let mut open = true;
            egui::Window::new("Pinboard Settings")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(380.0, 290.0))
                .show(&ctx, |ui| {
                    ui.label(egui::RichText::new("Accent Color").size(11.5).color(TEXT_MUTED));
                    ui.horizontal_wrapped(|ui| {
                        for theme in AccentTheme::ALL {
                            let (r, g, b) = theme.rgb();
                            let col = Color32::from_rgb(r, g, b);
                            let selected = self.cfg.accent == *theme;
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(theme.label())
                                            .size(11.0)
                                            .color(if selected { col } else { TEXT_SECONDARY }),
                                    )
                                    .fill(if selected {
                                        col.linear_multiply(0.22)
                                    } else {
                                        Color32::from_rgba_unmultiplied(36, 44, 52, 200)
                                    })
                                    .corner_radius(CornerRadius::same(10)),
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
                        .add(egui::Slider::new(&mut self.cfg.card_opacity, 0.45..=0.98).text("Glass opacity"))
                        .changed()
                    {
                        self.mark_dirty();
                    }
                    if ui.checkbox(&mut self.cfg.snap_to_grid, "Snap to 16px grid").changed() {
                        self.mark_dirty();
                    }
                    if ui.checkbox(&mut self.cfg.close_to_tray, "Hide to tray on close").changed() {
                        self.mark_dirty();
                    }
                    let mut auto = self.cfg.start_with_windows;
                    if ui.checkbox(&mut auto, "Start with Windows").changed() {
                        if set_autostart(auto).is_ok() {
                            self.cfg.start_with_windows = auto;
                            self.mark_dirty();
                        }
                    }
                    ui.add_space(8.0);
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
    fn render_analog_clock(&self, ui: &mut egui::Ui, accent: Color32) {
        let (_, _, _, hh, mm, ss, _, _) = current_local_parts(self.cfg.tz_offset_minutes);
        ui.vertical_centered(|ui| {
            draw_analog_clock(ui, 134.0, hh, mm, ss, accent, true, true);
        });
    }

    fn render_world_clock(&self, ui: &mut egui::Ui, accent: Color32) {
        ui.label(
            egui::RichText::new("WORLD CLOCK")
                .size(10.0)
                .strong()
                .color(TEXT_MUTED),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for (city, offset, sub) in [
                ("India", 330, "IST"),
                ("London", 0, "UTC"),
                ("New York", -300, "-5h30"),
                ("Tokyo", 540, "+3h30"),
            ] {
                let (_, _, _, hh, mm, ss, _, _) = current_local_parts(offset);
                ui.vertical_centered(|ui| {
                    draw_analog_clock(ui, 68.0, hh, mm, ss, accent, false, true);
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new(city).size(11.0).strong().color(TEXT_PRIMARY));
                    ui.label(
                        egui::RichText::new(format!("{hh:02}:{mm:02} {sub}"))
                            .family(FontFamily::Monospace)
                            .size(9.5)
                            .color(TEXT_MUTED),
                    );
                });
                ui.add_space(6.0);
            }
        });
    }

    fn render_calendar(&self, ui: &mut egui::Ui, accent: Color32) {
        let (y, m, today, _, _, _, wd, _) = current_local_parts(self.cfg.tz_offset_minutes);
        let (days_in_month, start_dow) = month_calendar_info(y, m);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(month_name(m))
                    .size(11.0)
                    .strong()
                    .color(accent),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{wd} {today}"))
                        .size(10.5)
                        .color(TEXT_MUTED),
                );
            });
        });
        ui.add_space(6.0);

        let cell_w = 27.0;
        let cell_h = 24.0;
        // Weekday header
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for d in ["S", "M", "T", "W", "T", "F", "S"] {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(cell_w, 16.0), Sense::hover());
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    d,
                    FontId::new(10.0, FontFamily::Proportional),
                    TEXT_MUTED,
                );
            }
        });
        let mut day = 1u32;
        for row in 0..6 {
            if day > days_in_month {
                break;
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for col in 0..7 {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(cell_w, cell_h), Sense::hover());
                    if (row == 0 && col < start_dow) || day > days_in_month {
                        continue;
                    }
                    let is_today = day == today;
                    if is_today {
                        ui.painter().circle_filled(rect.center(), 11.0, accent);
                    }
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        format!("{day}"),
                        FontId::new(11.0, FontFamily::Proportional),
                        if is_today {
                            Color32::from_rgb(12, 16, 20)
                        } else {
                            TEXT_PRIMARY
                        },
                    );
                    day += 1;
                }
            });
        }
    }

    fn render_cpu_gauge(&self, ui: &mut egui::Ui, accent: Color32) {
        ui.vertical_centered(|ui| {
            draw_radial_gauge(
                ui,
                128.0,
                self.tel.cpu_pct / 100.0,
                11.0,
                Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                accent,
                &format!("{:.0}%", self.tel.cpu_pct),
                "CPU",
            );
        });
    }

    fn render_ram_gauge(&self, ui: &mut egui::Ui) {
        let frac = (self.tel.mem_used_gb / self.tel.mem_total_gb) as f32;
        ui.vertical_centered(|ui| {
            draw_radial_gauge(
                ui,
                128.0,
                frac,
                11.0,
                Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                Color32::from_rgb(167, 139, 250),
                &format!("{:.1}G", self.tel.mem_used_gb),
                &format!("of {:.0}G RAM", self.tel.mem_total_gb),
            );
        });
    }

    fn render_telemetry_chart(&self, ui: &mut egui::Ui, accent: Color32) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("SYSTEM STATS").size(10.0).strong().color(TEXT_MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("CPU {:.0}%", self.tel.cpu_pct))
                        .family(FontFamily::Monospace)
                        .size(11.0)
                        .color(accent),
                );
            });
        });
        let cpu_vals: Vec<f32> = self.tel.cpu_history.iter().copied().collect();
        draw_area_sparkline(ui, &cpu_vals, 100.0, accent, 52.0);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!("↓ {}", format_rate(self.tel.rx_bps)))
                    .family(FontFamily::Monospace)
                    .size(11.0)
                    .color(Color32::from_rgb(16, 212, 130)),
            );
            ui.add_space(10.0);
            ui.label(
                egui::RichText::new(format!("↑ {}", format_rate(self.tel.tx_bps)))
                    .family(FontFamily::Monospace)
                    .size(11.0)
                    .color(Color32::from_rgb(167, 139, 250)),
            );
        });
        let net_vals: Vec<f32> = self.tel.net_history.iter().copied().collect();
        let max_n = net_vals.iter().copied().fold(10.0f32, f32::max);
        draw_area_sparkline(ui, &net_vals, max_n, Color32::from_rgb(16, 212, 130), 46.0);
    }

    fn render_pomodoro_ring(&mut self, ui: &mut egui::Ui, accent: Color32) {
        let total = self.pomo_mode.duration_secs();
        let mins = (self.pomo_remaining / 60.0).floor() as u32;
        let secs = (self.pomo_remaining % 60.0).floor() as u32;
        ui.vertical_centered(|ui| {
            draw_radial_gauge(
                ui,
                118.0,
                1.0 - (self.pomo_remaining / total),
                9.5,
                Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                accent,
                &format!("{mins:02}:{secs:02}"),
                if self.pomo_running { "FOCUS" } else { "READY" },
            );
            ui.add_space(6.0);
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
            ui.horizontal(|ui| {
                let lbl = if self.pomo_running { "Pause" } else { "Start" };
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new(lbl).strong().color(Color32::BLACK))
                            .fill(accent)
                            .corner_radius(CornerRadius::same(12)),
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
        });
    }

    fn render_notes(&mut self, ui: &mut egui::Ui) {
        ui.label(
            egui::RichText::new("NOTES")
                .size(10.0)
                .strong()
                .color(Color32::from_rgb(251, 191, 36)),
        );
        ui.add_space(4.0);
        if ui
            .add(
                egui::TextEdit::multiline(&mut self.cfg.notes_text)
                    .frame(egui::Frame::NONE)
                    .desired_rows(7)
                    .desired_width(f32::INFINITY)
                    .hint_text("Type quick notes..."),
            )
            .changed()
        {
            self.mark_dirty();
        }
    }

    fn render_checklist(&mut self, ui: &mut egui::Ui, accent: Color32) {
        let done_n = self.cfg.checklist.iter().filter(|c| c.done).count();
        let tot_n = self.cfg.checklist.len();
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("TASKS").size(10.0).strong().color(accent));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{done_n}/{tot_n}"))
                        .family(FontFamily::Monospace)
                        .size(10.5)
                        .color(TEXT_MUTED),
                );
            });
        });
        ui.add_space(4.0);
        let mut del_idx: Option<usize> = None;
        let mut changed = false;
        egui::ScrollArea::vertical().max_height(126.0).show(ui, |ui| {
            for (i, item) in self.cfg.checklist.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut item.done, &item.text).changed() {
                        changed = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .small_button(egui::RichText::new("×").color(TEXT_MUTED))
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
                        .desired_width(178.0),
                )
                .lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.small_button("+").clicked() || enter) && !self.new_task.trim().is_empty() {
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

    fn render_launcher(&mut self, ui: &mut egui::Ui, accent: Color32) {
        ui.label(egui::RichText::new("QUICK LAUNCH").size(10.0).strong().color(TEXT_MUTED));
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for item in &self.cfg.launch_items {
                if ui
                    .add(
                        egui::Button::new(egui::RichText::new(&item.label).size(11.5).color(TEXT_PRIMARY))
                            .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 18))
                            .stroke(Stroke::new(1.0, accent.linear_multiply(0.4)))
                            .corner_radius(CornerRadius::same(12))
                            .min_size(Vec2::new(76.0, 28.0)),
                    )
                    .clicked()
                {
                    open_target(&item.target);
                }
            }
        });
        if self.edit_open {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.new_launch_label).hint_text("Name").desired_width(68.0));
                ui.add(egui::TextEdit::singleline(&mut self.new_launch_target).hint_text("exe / URL").desired_width(130.0));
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
    }

    fn render_sysinfo(&self, ui: &mut egui::Ui, accent: Color32) {
        ui.label(egui::RichText::new("SYSTEM").size(10.0).strong().color(TEXT_MUTED));
        ui.label(egui::RichText::new(&self.tel.host_name).size(14.0).strong().color(TEXT_PRIMARY));
        ui.label(
            egui::RichText::new(format!("Uptime  {}", format_uptime(self.tel.uptime_secs)))
                .family(FontFamily::Monospace)
                .size(11.0)
                .color(accent),
        );
        ui.add_space(6.0);
        for d in self.tel.disks_list.iter().take(4) {
            let frac = (d.used_gb / d.total_gb) as f32;
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&d.mount).family(FontFamily::Monospace).size(10.5).color(TEXT_SECONDARY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("{:.0}/{:.0}G", d.used_gb, d.total_gb))
                            .family(FontFamily::Monospace)
                            .size(10.0)
                            .color(TEXT_MUTED),
                    );
                });
            });
            draw_pill_bar(ui, frac, accent, 5.0);
        }
    }
}
