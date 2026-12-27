#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod inspector;
mod media;
mod platform;
mod studio;
mod telemetry;
mod tray;
mod weather;
mod widgets;

use config::{
    AppConfig, AppearanceMode, ChecklistItem, LaunchItem, LayerMode, NoteTint, PomoMode,
    SizeVariant, WidgetKind,
};
use inspector::{render_inspector, InspectorState};
use media::{MediaCmd, MediaService};
use weather::{format_temp, wmo_icon, wmo_label, WeatherEntry, WeatherService};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontFamily, FontId, Margin, Pos2, Rect, RichText, Sense,
    Stroke, Vec2,
};
use platform::{
    apply_layer_mode, clamp_widget_to_rect, ensure_single_instance, get_monitors,
    get_virtual_bounds, init_overlay_hwnd, is_autostart_enabled, open_target,
    play_completion_chime, show_windows_toast, spawn_hit_test_watcher, system_utc_offset_minutes,
    take_session_ending, HitRegions, MonitorRect, SharedHitRegions,
};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use studio::{render_studio, StudioOutcome, StudioState};
use telemetry::{
    current_local_parts, format_duration_hm, format_rate, format_relative_offset, format_uptime,
    unix_now_secs, Telemetry,
};
use tray::{AppTray, TrayAction};
use widgets::{
    draw_analog_clock, draw_area_sparkline, draw_battery_icon, draw_pill_bar, draw_radial_gauge,
    month_calendar_info, month_name, shift_month,
};

const TEXT_PRIMARY: Color32 = Color32::from_rgb(237, 241, 237);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(154, 162, 154);
const TEXT_MUTED: Color32 = Color32::from_rgb(108, 116, 108);
const DANGER: Color32 = Color32::from_rgb(244, 63, 94);

fn main() -> eframe::Result {
    let Some(_guard) = ensure_single_instance() else {
        return Ok(());
    };
    let start_background = std::env::args().any(|a| a == "--background");
    let (mut cfg, boot_notice) = AppConfig::load();
    cfg.start_with_windows = is_autostart_enabled();

    let open_studio_on_boot = !start_background && (!cfg.studio_seen || cfg.widgets.is_empty());
    if !cfg.studio_seen {
        cfg.studio_seen = true;
        let _ = cfg.save();
    }

    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).ok();
    let mut vp = egui::ViewportBuilder::default()
        .with_title("Pinboard")
        .with_decorations(false)
        .with_transparent(true)
        .with_maximized(true)
        .with_inner_size([1280.0, 720.0]);
    if cfg.layer_mode == LayerMode::AlwaysOnTop {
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
            visuals.window_fill = Color32::from_rgb(15, 16, 15);
            visuals.window_stroke = Stroke::new(1.0, Color32::from_rgb(34, 38, 34));
            visuals.window_corner_radius = CornerRadius::same(16);
            visuals.extreme_bg_color = Color32::from_rgba_unmultiplied(0, 0, 0, 72);
            cc.egui_ctx.set_visuals(visuals);
            cc.egui_ctx.set_zoom_factor(cfg.zoom.clamp(0.7, 1.8));

            Ok(Box::new(PinboardApp::new(cfg, open_studio_on_boot, boot_notice)))
        }),
    )
}

struct PinboardApp {
    cfg: AppConfig,
    tel: Telemetry,
    wx: WeatherService,
    media: MediaService,
    tray: Option<AppTray>,
    studio: StudioState,
    inspector: InspectorState,
    hit_shared: SharedHitRegions,
    edit_mode: bool,
    hwnd_ready: bool,
    last_widget_rects: Vec<Rect>,
    guide_x: Option<f32>,
    guide_y: Option<f32>,
    virtual_bounds: MonitorRect,
    new_task_buf: HashMap<u32, String>,
    new_launch_label: HashMap<u32, String>,
    new_launch_target: HashMap<u32, String>,
    calendar_offsets: HashMap<u32, i32>,
    pomo_last_tick: Instant,
    dirty_config: bool,
    last_save: Instant,
    toast: Option<(String, Instant)>,
    local_tz_offset: i32,
    last_tz_check: Instant,
    last_layer_reassert: Instant,
    primary_bounds: (f32, f32),
}

impl PinboardApp {
    fn new(mut cfg: AppConfig, open_studio: bool, boot_notice: Option<String>) -> Self {
        let tray = AppTray::new(false, cfg.locked, cfg.widgets_hidden);
        let now = unix_now_secs();
        // Resume persisted running focus timers accurately after restart/shutdown
        for w in &mut cfg.widgets {
            if w.kind == WidgetKind::PomodoroRing && w.data.pomo_running {
                if let Some(target) = w.data.pomo_target_epoch {
                    if now >= target {
                        w.data.pomo_remaining_secs = 0.0;
                        w.data.pomo_running = false;
                        w.data.pomo_target_epoch = None;
                    } else {
                        w.data.pomo_remaining_secs = (target - now) as f32;
                    }
                }
            }
        }
        let monitors = get_monitors();
        let virtual_bounds = get_virtual_bounds(&monitors);
        let primary_bounds = monitors
            .first()
            .map(|m| (m.w, m.h))
            .unwrap_or((1920.0, 1080.0));
        let hit_shared: SharedHitRegions = Arc::new(Mutex::new(HitRegions::default()));
        spawn_hit_test_watcher(Arc::clone(&hit_shared));
        let toast = boot_notice.map(|m| (m, Instant::now()));
        Self {
            cfg,
            tel: Telemetry::new(),
            wx: WeatherService::new(),
            media: MediaService::new(),
            tray,
            studio: StudioState::new(open_studio),
            inspector: InspectorState::new(),
            hit_shared,
            edit_mode: false,
            hwnd_ready: false,
            last_widget_rects: Vec::new(),
            guide_x: None,
            guide_y: None,
            virtual_bounds,
            new_task_buf: HashMap::new(),
            new_launch_label: HashMap::new(),
            new_launch_target: HashMap::new(),
            calendar_offsets: HashMap::new(),
            pomo_last_tick: Instant::now(),
            dirty_config: false,
            last_save: Instant::now(),
            toast,
            local_tz_offset: system_utc_offset_minutes(),
            last_tz_check: Instant::now(),
            last_layer_reassert: Instant::now(),
            primary_bounds,
        }
    }

    fn effective_tz(&self, widget_override: Option<i32>) -> i32 {
        widget_override
            .or(self.cfg.global_tz_offset_minutes)
            .unwrap_or(self.local_tz_offset)
    }

    fn accent(&self) -> Color32 {
        if self.cfg.appearance == AppearanceMode::Monochrome {
            return Color32::from_rgb(222, 228, 224);
        }
        let (r, g, b) = self.cfg.accent.rgb();
        Color32::from_rgb(r, g, b)
    }

    fn glass_frame(&self, note_tint: Option<NoteTint>, editing: bool) -> egui::Frame {
        let alpha = (self.cfg.card_opacity.clamp(0.35, 0.98) * 255.0) as u8;
        let bg = if let (Some(tint), AppearanceMode::Color) = (note_tint, self.cfg.appearance) {
            let (r, g, b) = tint.bg_rgb();
            Color32::from_rgba_unmultiplied(r, g, b, alpha)
        } else {
            Color32::from_rgba_unmultiplied(15, 16, 15, alpha)
        };
        let border = if editing {
            self.accent().linear_multiply(0.75)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 26)
        };
        let radius = self.cfg.card_radius.clamp(4.0, 32.0) as u8;
        egui::Frame::new()
            .fill(bg)
            .stroke(Stroke::new(if editing { 1.5 } else { 1.0 }, border))
            .corner_radius(CornerRadius::same(radius))
            .inner_margin(Margin::same(14))
            .shadow(egui::Shadow {
                offset: [0, 8],
                blur: 22,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 92),
            })
    }

    fn mark_dirty(&mut self) {
        self.dirty_config = true;
    }

    fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn sync_tray(&self) {
        if let Some(tray) = &self.tray {
            tray.sync_state(self.edit_mode, self.cfg.locked, self.cfg.widgets_hidden);
        }
    }

    fn flush_save(&mut self, force: bool) {
        if self.dirty_config && (force || self.last_save.elapsed() >= Duration::from_millis(350)) {
            if let Err(e) = self.cfg.save() {
                self.notify(format!("Save error: {e}"));
            }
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
                TrayAction::OpenStudio => {
                    self.studio.open = true;
                    if let Ok(mut g) = self.hit_shared.lock() {
                        g.force_interactive = true;
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                TrayAction::ToggleEdit => {
                    self.edit_mode = !self.edit_mode;
                    if self.edit_mode {
                        self.cfg.widgets_hidden = false;
                        if let Ok(mut g) = self.hit_shared.lock() {
                            g.force_interactive = true;
                        }
                    }
                    self.sync_tray();
                }
                TrayAction::ToggleLock => {
                    self.cfg.locked = !self.cfg.locked;
                    if self.cfg.locked {
                        self.edit_mode = false;
                    }
                    self.mark_dirty();
                    self.sync_tray();
                }
                TrayAction::ToggleHidden => {
                    self.cfg.widgets_hidden = !self.cfg.widgets_hidden;
                    self.mark_dirty();
                    self.sync_tray();
                }
                TrayAction::Quit => {
                    self.flush_save(true);
                    std::process::exit(0);
                }
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let mut zoom_delta = 0.0f32;
        let mut zoom_reset = false;
        let mut toggle_edit = false;
        let mut toggle_studio = false;
        ctx.input(|i| {
            if i.modifiers.ctrl || i.modifiers.mac_cmd {
                if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) {
                    zoom_delta += 0.1;
                }
                if i.key_pressed(egui::Key::Minus) {
                    zoom_delta -= 0.1;
                }
                if i.key_pressed(egui::Key::Num0) {
                    zoom_reset = true;
                }
                if i.smooth_scroll_delta.y.abs() > 0.5 && i.modifiers.ctrl {
                    zoom_delta += if i.smooth_scroll_delta.y > 0.0 { 0.08 } else { -0.08 };
                }
                if i.key_pressed(egui::Key::E) {
                    toggle_edit = true;
                }
                if i.key_pressed(egui::Key::M) {
                    toggle_studio = true;
                }
            }
        });
        if toggle_edit {
            self.edit_mode = !self.edit_mode;
            self.sync_tray();
        }
        if toggle_studio {
            self.studio.open = !self.studio.open;
        }
        if zoom_reset || zoom_delta.abs() > 0.001 {
            let next = if zoom_reset {
                1.0
            } else {
                (self.cfg.zoom + zoom_delta).clamp(0.7, 1.8)
            };
            self.cfg.zoom = (next * 100.0).round() / 100.0;
            ctx.set_zoom_factor(self.cfg.zoom);
            self.mark_dirty();
        }
    }

    fn tick_pomodoros(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.pomo_last_tick).as_secs_f32().min(5.0);
        self.pomo_last_tick = now;
        let mut finished = false;
        let mut sound = false;
        for w in &mut self.cfg.widgets {
            if w.kind == WidgetKind::PomodoroRing && w.data.pomo_running {
                w.data.pomo_remaining_secs = (w.data.pomo_remaining_secs - dt).max(0.0);
                if w.data.pomo_remaining_secs <= 0.0 {
                    w.data.pomo_running = false;
                    w.data.pomo_target_epoch = None;
                    finished = true;
                    sound = w.data.pomo_sound;
                    self.dirty_config = true;
                }
            }
        }
        if finished {
            if sound {
                play_completion_chime();
                show_windows_toast("Pinboard Focus Timer", "Session complete! Time for a break.");
            }
            self.notify("Focus session complete!");
        }
    }

    fn update_click_through(&self, ctx: &egui::Context) {
        let force = self.edit_mode || self.studio.open || self.inspector.widget_id.is_some();
        if let Ok(mut g) = self.hit_shared.lock() {
            g.force_interactive = force;
            // Use physical pixels_per_point so 125%/150% DPI scaling matches Win32 GetCursorPos!
            g.zoom = ctx.pixels_per_point().max(0.5);
            g.rects.clear();
            for r in &self.last_widget_rects {
                g.rects.push((r.left(), r.top(), r.right(), r.bottom()));
            }
        }
    }
}

impl eframe::App for PinboardApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.hwnd_ready {
            init_overlay_hwnd(self.cfg.layer_mode);
            self.hwnd_ready = true;
        }

        // Flush immediately on Windows shutdown / restart (WM_QUERYENDSESSION)
        if take_session_ending() {
            self.flush_save(true);
        }

        self.poll_tray(&ctx);
        self.handle_shortcuts(&ctx);

        // Refresh timezone offset occasionally (catches DST switches automatically)
        if self.last_tz_check.elapsed().as_secs() >= 60 {
            self.local_tz_offset = system_utc_offset_minutes();
            self.last_tz_check = Instant::now();
        }

        // Periodically keep Desktop layer behind normal apps (resilient to Win+D)
        if self.cfg.layer_mode == LayerMode::Desktop
            && !self.studio.open
            && !self.edit_mode
            && self.last_layer_reassert.elapsed().as_secs() >= 2
        {
            apply_layer_mode(LayerMode::Desktop);
            self.last_layer_reassert = Instant::now();
        }

        let need_sys = self.cfg.has_any_enabled_kind(|k| k.needs_system_telemetry());
        let need_net = self.cfg.has_any_enabled_kind(|k| k.needs_network_telemetry());
        let need_disk = self.cfg.has_any_enabled_kind(|k| k.needs_disk_telemetry());
        let need_bat = self.cfg.has_any_enabled_kind(|k| k.needs_battery());
        self.tel.sample_selective(need_sys, need_net, need_disk, need_bat);
        self.tick_pomodoros();
        self.flush_save(false);

        if ctx.input(|i| i.viewport().close_requested()) {
            self.flush_save(true);
            if self.cfg.close_to_tray && self.tray.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.studio.open = false;
                self.edit_mode = false;
                self.inspector.widget_id = None;
                if let Ok(mut g) = self.hit_shared.lock() {
                    g.force_interactive = false;
                }
            }
        }

        let screen_rect = ctx.content_rect();
        let bounds_w = screen_rect.width().max(640.0);
        let bounds_h = screen_rect.height().max(480.0);
        self.primary_bounds = (bounds_w, bounds_h);

        let accent = self.accent();
        let any_pomo_running = self
            .cfg
            .widgets
            .iter()
            .any(|w| w.enabled && w.kind == WidgetKind::PomodoroRing && w.data.pomo_running);

        let repaint_ms = if self.edit_mode || self.studio.open {
            16 // Silky smooth 60 FPS interaction while dragging widgets or using Studio
        } else if any_pomo_running {
            250
        } else if self.cfg.widgets_hidden || !self.cfg.widgets.iter().any(|w| w.enabled) {
            1000
        } else {
            500
        };
        ctx.request_repaint_after(Duration::from_millis(repaint_ms));

        // Subtle snap-to-grid overlay while in Edit Layout mode
        if self.edit_mode {
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Background,
                egui::Id::unique("pb_grid"),
            ));
            painter.rect_filled(screen_rect, CornerRadius::ZERO, Color32::from_rgba_unmultiplied(0, 0, 0, 58));
            if self.cfg.snap_to_grid {
                let step = self.cfg.grid_step.max(8.0);
                let dot_col = Color32::from_rgba_unmultiplied(237, 241, 237, 26);
                let mut gx = step;
                while gx < screen_rect.right() {
                    let mut gy = step;
                    while gy < screen_rect.bottom() {
                        painter.circle_filled(Pos2::new(gx, gy), 1.0, dot_col);
                        gy += step;
                    }
                    gx += step;
                }
            }
        }

        // Render enabled widgets
        self.last_widget_rects.clear();
        self.guide_x = None;
        self.guide_y = None;
        let mut disable_id: Option<u32> = None;
        let mut remove_id: Option<u32> = None;
        let mut inspect_id: Option<u32> = None;
        let mut set_variant_cmd: Option<(u32, SizeVariant)> = None;

        if !self.cfg.widgets_hidden {
            let ids: Vec<u32> = self
                .cfg
                .widgets
                .iter()
                .filter(|w| w.enabled)
                .map(|w| w.id)
                .collect();

            for id in ids {
                let Some(idx) = self.cfg.widgets.iter().position(|w| w.id == id) else {
                    continue;
                };
                // Keep widget safely inside virtual multi-monitor bounds
                let (cx, cy) = {
                    let w = &self.cfg.widgets[idx];
                    clamp_widget_to_rect(w.x, w.y, w.w, w.h, self.virtual_bounds)
                };
                if (cx - self.cfg.widgets[idx].x).abs() > 0.5 || (cy - self.cfg.widgets[idx].y).abs() > 0.5 {
                    self.cfg.widgets[idx].x = cx;
                    self.cfg.widgets[idx].y = cy;
                }

                let meta_pos = Pos2::new(self.cfg.widgets[idx].x, self.cfg.widgets[idx].y);
                let meta_w = self.cfg.widgets[idx].w;
                let meta_h = self.cfg.widgets[idx].h;
                let meta_kind = self.cfg.widgets[idx].kind;
                let meta_variant = self.cfg.widgets[idx].variant;
                let note_tint = if meta_kind == WidgetKind::Notes {
                    Some(self.cfg.widgets[idx].data.note_tint)
                } else {
                    None
                };

                let area_resp = egui::Area::new(egui::Id::unique(("pb_card", id)))
                    .fixed_pos(meta_pos)
                    .order(egui::Order::Middle)
                    .show(&ctx, |ui| {
                        self.glass_frame(note_tint, self.edit_mode).show(ui, |ui| {
                            let inner_w = (meta_w - 30.0).max(110.0);
                            let inner_h = (meta_h - 30.0).max(80.0);
                            ui.set_min_size(Vec2::new(inner_w, inner_h));
                            ui.set_max_size(Vec2::new(inner_w, inner_h));

                            match meta_kind {
                                WidgetKind::DigitalClock => self.render_digital_clock(ui, idx, accent, inner_w, inner_h),
                                WidgetKind::AnalogClock => self.render_analog_clock(ui, idx, accent, inner_w, inner_h),
                                WidgetKind::WorldClock => self.render_world_clock(ui, idx, accent, inner_w),
                                WidgetKind::Calendar => self.render_calendar(ui, idx, accent, meta_variant, inner_w, inner_h),
                                WidgetKind::CpuGauge => self.render_cpu_gauge(ui, accent, inner_w, inner_h),
                                WidgetKind::RamGauge => self.render_ram_gauge(ui, inner_w, inner_h),
                                WidgetKind::SystemCompact => self.render_system_compact(ui, accent),
                                WidgetKind::TelemetryChart => self.render_telemetry_chart(ui, accent, inner_h),
                                WidgetKind::PomodoroRing => self.render_pomodoro_ring(ui, idx, accent, inner_w, inner_h),
                                WidgetKind::Notes => self.render_notes(ui, idx, inner_h),
                                WidgetKind::Checklist => self.render_checklist(ui, idx, accent, inner_w, inner_h),
                                WidgetKind::Launcher => self.render_launcher(ui, idx, accent),
                                WidgetKind::SysInfo => self.render_sysinfo(ui, accent, inner_h),
                                WidgetKind::Battery => self.render_battery(ui, accent, meta_variant),
                                WidgetKind::Weather => self.render_weather(ui, idx, accent, meta_variant, inner_h),
                                WidgetKind::MediaPlayer => self.render_media(ui, accent, meta_variant),
                            }
                        });
                    });

                let card_rect = area_resp.response.rect;
                self.last_widget_rects.push(card_rect);

                // In Edit Layout mode: drag anywhere on card + outside toolbar + corner resize handle
                if self.edit_mode {
                    let toolbar_pos = Pos2::new(card_rect.left(), (card_rect.top() - 28.0).max(4.0));
                    let tb_resp = egui::Area::new(egui::Id::unique(("pb_tb", id)))
                        .fixed_pos(toolbar_pos)
                        .order(egui::Order::Foreground)
                        .show(&ctx, |ui| {
                            egui::Frame::new()
                                .fill(Color32::from_rgba_unmultiplied(15, 16, 15, 240))
                                .stroke(Stroke::new(1.0, accent.linear_multiply(0.55)))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(6, 2))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        for &v in meta_kind.variants() {
                                            let sel = meta_variant == v;
                                            if ui
                                                .add(
                                                    egui::Button::new(
                                                        RichText::new(v.label())
                                                            .family(FontFamily::Monospace)
                                                            .size(10.0)
                                                            .color(if sel { Color32::BLACK } else { TEXT_SECONDARY }),
                                                    )
                                                    .fill(if sel { accent } else { Color32::TRANSPARENT })
                                                    .corner_radius(CornerRadius::same(4))
                                                    .min_size(Vec2::new(20.0, 18.0)),
                                                )
                                                .clicked()
                                            {
                                                set_variant_cmd = Some((id, v));
                                            }
                                        }
                                        ui.separator();
                                        if ui
                                            .small_button(RichText::new("⚙").size(11.0).color(accent))
                                            .on_hover_text("Widget settings / inspector")
                                            .clicked()
                                        {
                                            inspect_id = Some(id);
                                        }
                                        if ui
                                            .small_button(RichText::new("Hide").size(10.0).color(TEXT_SECONDARY))
                                            .on_hover_text("Disable widget (keeps position & data)")
                                            .clicked()
                                        {
                                            disable_id = Some(id);
                                        }
                                        if ui
                                            .small_button(RichText::new("×").size(12.0).color(DANGER))
                                            .on_hover_text("Delete widget")
                                            .clicked()
                                        {
                                            remove_id = Some(id);
                                        }
                                    });
                                });
                        });
                    self.last_widget_rects.push(tb_resp.response.rect);

                    // Corner resize grip (bottom-right)
                    let grip_rect = Rect::from_min_size(
                        Pos2::new(card_rect.right() - 18.0, card_rect.bottom() - 18.0),
                        Vec2::splat(18.0),
                    );
                    let grip_resp = ui.interact(
                        grip_rect,
                        egui::Id::unique(("pb_resize", id)),
                        Sense::drag(),
                    );
                    let painter = ctx.layer_painter(egui::LayerId::new(
                        egui::Order::Foreground,
                        egui::Id::unique(("pb_grip_draw", id)),
                    ));
                    painter.line_segment(
                        [Pos2::new(card_rect.right() - 12.0, card_rect.bottom() - 4.0), Pos2::new(card_rect.right() - 4.0, card_rect.bottom() - 12.0)],
                        Stroke::new(1.8, accent),
                    );
                    painter.line_segment(
                        [Pos2::new(card_rect.right() - 7.0, card_rect.bottom() - 4.0), Pos2::new(card_rect.right() - 4.0, card_rect.bottom() - 7.0)],
                        Stroke::new(1.8, accent),
                    );

                    if grip_resp.dragged() {
                        let d = grip_resp.drag_delta();
                        let (min_w, min_h) = meta_kind.min_size();
                        let w = &mut self.cfg.widgets[idx];
                        w.w = (w.w + d.x).clamp(min_w, bounds_w);
                        w.h = (w.h + d.y).clamp(min_h, bounds_h);
                        self.mark_dirty();
                    } else if grip_resp.drag_stopped() {
                        if self.cfg.snap_to_grid {
                            let step = self.cfg.grid_step.max(8.0);
                            let (min_w, min_h) = meta_kind.min_size();
                            let w = &mut self.cfg.widgets[idx];
                            w.w = ((w.w / step).round() * step).max(min_w);
                            w.h = ((w.h / step).round() * step).max(min_h);
                        }
                        self.mark_dirty();
                        self.flush_save(true);
                    } else {
                        // Drag anywhere else on card
                        let drag_resp = ui.interact(
                            card_rect,
                            egui::Id::unique(("pb_drag", id)),
                            Sense::drag(),
                        );
                        if drag_resp.dragged() {
                            let delta = drag_resp.drag_delta();
                            let w_size = (self.cfg.widgets[idx].w, self.cfg.widgets[idx].h);
                            let (mut nx, mut ny) = clamp_widget_to_rect(
                                self.cfg.widgets[idx].x + delta.x,
                                self.cfg.widgets[idx].y + delta.y,
                                w_size.0,
                                w_size.1,
                                self.virtual_bounds,
                            );
                            // Figma-style magnetic smart alignment guides (6px threshold)
                            const SNAP: f32 = 6.0;
                            let mut gx: Option<f32> = None;
                            let mut gy: Option<f32> = None;
                            for other in self.cfg.widgets.iter().filter(|o| o.enabled && o.id != id) {
                                let oxs = [other.x, other.x + other.w * 0.5, other.x + other.w];
                                let oys = [other.y, other.y + other.h * 0.5, other.y + other.h];
                                for &ox in &oxs {
                                    if (nx - ox).abs() < SNAP { nx = ox; gx = Some(ox); }
                                    else if (nx + w_size.0 - ox).abs() < SNAP { nx = ox - w_size.0; gx = Some(ox); }
                                }
                                for &oy in &oys {
                                    if (ny - oy).abs() < SNAP { ny = oy; gy = Some(oy); }
                                    else if (ny + w_size.1 - oy).abs() < SNAP { ny = oy - w_size.1; gy = Some(oy); }
                                }
                            }
                            self.guide_x = gx;
                            self.guide_y = gy;
                            self.cfg.widgets[idx].x = nx;
                            self.cfg.widgets[idx].y = ny;
                            self.mark_dirty();
                        } else if drag_resp.drag_stopped() {
                            if self.cfg.snap_to_grid {
                                let step = self.cfg.grid_step.max(8.0);
                                let w = &mut self.cfg.widgets[idx];
                                let sx = (w.x / step).round() * step;
                                let sy = (w.y / step).round() * step;
                                let (nx, ny) = clamp_widget_to_rect(sx, sy, w.w, w.h, self.virtual_bounds);
                                w.x = nx;
                                w.y = ny;
                            }
                            self.mark_dirty();
                            self.flush_save(true);
                        }
                    }
                }
            }
        }

        // Draw active smart alignment guide lines
        if self.edit_mode && (self.guide_x.is_some() || self.guide_y.is_some()) {
            let gp = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("pb_smart_guides"),
            ));
            let guide_stroke = Stroke::new(1.0, accent.linear_multiply(0.9));
            if let Some(x) = self.guide_x {
                gp.line_segment([Pos2::new(x, screen_rect.top()), Pos2::new(x, screen_rect.bottom())], guide_stroke);
            }
            if let Some(y) = self.guide_y {
                gp.line_segment([Pos2::new(screen_rect.left(), y), Pos2::new(screen_rect.right(), y)], guide_stroke);
            }
        }

        if let Some(iid) = inspect_id {
            if let Some(w) = self.cfg.widgets.iter().find(|w| w.id == iid) {
                self.inspector.open_for(w);
            }
        }
        let insp_res = render_inspector(&ctx, &mut self.inspector, &mut self.cfg.widgets, accent);
        if insp_res.dirty {
            self.mark_dirty();
        }
        if let Some(wid) = insp_res.force_weather_for {
            if let Some(w) = self.cfg.widgets.iter().find(|w| w.id == wid) {
                let _ = self.wx.get_or_fetch(&w.data.weather_city, true);
            }
        }

        if let Some((sid, v)) = set_variant_cmd {
            if let Some(w) = self.cfg.widgets.iter_mut().find(|w| w.id == sid) {
                w.set_variant(v);
                self.mark_dirty();
                self.flush_save(true);
            }
        }
        if let Some(did) = disable_id {
            if let Some(w) = self.cfg.widgets.iter_mut().find(|w| w.id == did) {
                w.enabled = false;
                self.mark_dirty();
                self.flush_save(true);
                self.notify("Widget disabled — re-enable anytime in Studio");
            }
        }
        if let Some(rid) = remove_id {
            self.cfg.widgets.retain(|w| w.id != rid);
            self.mark_dirty();
            self.flush_save(true);
        }

        // Bottom-right subtle control bar (visible while editing or when Studio is open)
        if self.edit_mode {
            let pill_resp = egui::Area::new(egui::Id::unique("pb_edit_bar"))
                .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -24.0))
                .order(egui::Order::Foreground)
                .show(&ctx, |ui| {
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(15, 16, 15, 240))
                        .stroke(Stroke::new(1.0, accent))
                        .corner_radius(CornerRadius::same(18))
                        .inner_margin(Margin::symmetric(14, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new("Edit Layout")
                                        .size(12.0)
                                        .strong()
                                        .color(accent),
                                );
                                ui.label(
                                    RichText::new("Drag to move · Drag corner to resize")
                                        .size(11.0)
                                        .color(TEXT_SECONDARY),
                                );
                                ui.add_space(6.0);
                                if ui.button("Open Studio").clicked() {
                                    self.studio.open = true;
                                }
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Done")
                                                .size(11.5)
                                                .strong()
                                                .color(Color32::from_rgb(15, 16, 15)),
                                        )
                                        .fill(accent)
                                        .corner_radius(CornerRadius::same(10)),
                                    )
                                    .clicked()
                                {
                                    self.edit_mode = false;
                                    self.sync_tray();
                                    self.flush_save(true);
                                }
                            });
                        });
                });
            self.last_widget_rects.push(pill_resp.response.rect);
        }

        // Pinboard Studio modal
        let outcomes = render_studio(
            &ctx,
            &mut self.studio,
            &mut self.cfg,
            self.edit_mode,
            accent,
            bounds_w,
        );
        for o in outcomes {
            match o {
                StudioOutcome::Dirty => self.mark_dirty(),
                StudioOutcome::SyncTray => self.sync_tray(),
                StudioOutcome::Notify(m) => self.notify(m),
                StudioOutcome::ToggleEdit => {
                    self.edit_mode = !self.edit_mode;
                    if self.edit_mode {
                        self.studio.open = false;
                        self.cfg.widgets_hidden = false;
                    }
                    self.sync_tray();
                }
                StudioOutcome::Quit => {
                    self.flush_save(true);
                    std::process::exit(0);
                }
            }
        }

        // Toast notification
        if let Some((msg, at)) = &self.toast {
            if at.elapsed() < Duration::from_secs(2) {
                egui::Area::new(egui::Id::unique("pb_toast"))
                    .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 22.0))
                    .order(egui::Order::Foreground)
                    .show(&ctx, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgba_unmultiplied(15, 16, 15, 240))
                            .stroke(Stroke::new(1.0, accent))
                            .corner_radius(CornerRadius::same(14))
                            .inner_margin(Margin::symmetric(14, 6))
                            .show(ui, |ui| {
                                ui.label(RichText::new(msg).size(11.5).color(accent));
                            });
                    });
            } else {
                self.toast = None;
            }
        }

        self.update_click_through(&ctx);
    }
}

impl PinboardApp {
    fn render_digital_clock(&mut self, ui: &mut egui::Ui, idx: usize, accent: Color32, inner_w: f32, inner_h: f32) {
        let tz = self.effective_tz(self.cfg.widgets[idx].data.tz_override_minutes);
        let (y, m, d, hh, mm, ss, wd, prog) = current_local_parts(tz);
        let clock_24h = self.cfg.widgets[idx].data.clock_24h;
        let show_sec = self.cfg.widgets[idx].data.show_seconds;

        let (disp_h, suffix) = if clock_24h {
            (hh, "")
        } else if hh == 0 {
            (12, " AM")
        } else if hh < 12 {
            (hh, " AM")
        } else if hh == 12 {
            (12, " PM")
        } else {
            (hh - 12, " PM")
        };

        let time_str = if show_sec {
            format!("{disp_h:02}:{mm:02}:{ss:02}")
        } else {
            format!("{disp_h:02}:{mm:02}")
        };
        let font_sz = (inner_w * (if show_sec { 0.19 } else { 0.25 })).clamp(26.0, 56.0);

        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{wd}, {} {d} {y}", &month_name(m)[..3]))
                        .size(11.0)
                        .strong()
                        .color(TEXT_SECONDARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .small_button(RichText::new(if clock_24h { "24h" } else { "12h" }).size(9.5).color(TEXT_MUTED))
                        .on_hover_text("Switch 12h / 24h")
                        .clicked()
                    {
                        self.cfg.widgets[idx].data.clock_24h = !clock_24h;
                        self.mark_dirty();
                    }
                    if ui
                        .small_button(RichText::new(if show_sec { ":s" } else { "s" }).size(9.5).color(TEXT_MUTED))
                        .on_hover_text("Toggle seconds")
                        .clicked()
                    {
                        self.cfg.widgets[idx].data.show_seconds = !show_sec;
                        self.mark_dirty();
                    }
                });
            });
            ui.add_space((inner_h * 0.12).clamp(4.0, 18.0));
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(time_str)
                        .family(FontFamily::Monospace)
                        .size(font_sz)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                if !suffix.is_empty() {
                    ui.label(
                        RichText::new(suffix.trim())
                            .size((font_sz * 0.30).max(11.0))
                            .strong()
                            .color(accent),
                    );
                }
            });
            ui.add_space(6.0);
            draw_pill_bar(ui, prog, accent, 5.0);
            ui.add_space(2.0);
            ui.label(
                RichText::new(format!("{:.0}% of day complete", prog * 100.0))
                    .family(FontFamily::Monospace)
                    .size(9.5)
                    .color(TEXT_MUTED),
            );
        });
    }

    fn render_analog_clock(&self, ui: &mut egui::Ui, idx: usize, accent: Color32, inner_w: f32, inner_h: f32) {
        let tz = self.effective_tz(self.cfg.widgets[idx].data.tz_override_minutes);
        let (_, _, _, hh, mm, ss, _, _) = current_local_parts(tz);
        let dial_size = inner_w.min(inner_h).max(96.0) - 4.0;
        let w = &self.cfg.widgets[idx];
        ui.vertical_centered(|ui| {
            draw_analog_clock(ui, dial_size, hh, mm, ss, accent, w.data.show_seconds, w.data.dark_face);
        });
    }

    fn render_world_clock(&self, ui: &mut egui::Ui, idx: usize, accent: Color32, inner_w: f32) {
        let local_off = self.effective_tz(None);
        let cities = &self.cfg.widgets[idx].data.cities;
        ui.label(RichText::new("WORLD CLOCK").size(10.0).strong().color(TEXT_MUTED));
        ui.add_space(6.0);
        let cols = cities.len().max(1).min(if inner_w > 300.0 { 4 } else { 2 });
        let dial = ((inner_w - 24.0) / cols as f32).clamp(44.0, 80.0) - 10.0;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            for city in cities {
                let (_, _, _, hh, mm, ss, _, _) = current_local_parts(city.offset_minutes);
                let rel = format_relative_offset(city.offset_minutes, local_off);
                ui.vertical_centered(|ui| {
                    draw_analog_clock(ui, dial, hh, mm, ss, accent, false, true);
                    ui.add_space(2.0);
                    ui.label(RichText::new(&city.name).size(10.5).strong().color(TEXT_PRIMARY));
                    ui.label(
                        RichText::new(format!("{hh:02}:{mm:02} · {rel}"))
                            .family(FontFamily::Monospace)
                            .size(9.0)
                            .color(TEXT_MUTED),
                    );
                });
            }
        });
    }

    fn render_calendar(
        &mut self,
        ui: &mut egui::Ui,
        idx: usize,
        accent: Color32,
        variant: SizeVariant,
        inner_w: f32,
        inner_h: f32,
    ) {
        let tz = self.effective_tz(self.cfg.widgets[idx].data.tz_override_minutes);
        let (cy, cm, today, _, _, _, wd, _) = current_local_parts(tz);

        if variant == SizeVariant::S {
            ui.vertical_centered(|ui| {
                ui.add_space((inner_h * 0.1).max(4.0));
                ui.label(RichText::new(wd.to_uppercase()).size(11.0).strong().color(accent));
                ui.label(RichText::new(format!("{today}")).size((inner_h * 0.42).clamp(32.0, 56.0)).strong().color(TEXT_PRIMARY));
                ui.label(RichText::new(format!("{} {cy}", &month_name(cm)[..3])).size(11.0).color(TEXT_SECONDARY));
            });
            return;
        }

        let offset = *self.calendar_offsets.get(&self.cfg.widgets[idx].id).unwrap_or(&0);
        let (y, m) = shift_month(cy, cm, offset);
        let monday_start = self.cfg.widgets[idx].data.calendar_monday_start;
        let (days_in_month, raw_start_dow) = month_calendar_info(y, m);
        let start_dow = if monday_start {
            (raw_start_dow + 6) % 7
        } else {
            raw_start_dow
        };

        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} {y}", month_name(m))).size(11.0).strong().color(accent));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let wid = self.cfg.widgets[idx].id;
                if ui.small_button(">").clicked() {
                    self.calendar_offsets.insert(wid, offset + 1);
                }
                if offset != 0 && ui.small_button("•").on_hover_text("Today").clicked() {
                    self.calendar_offsets.insert(wid, 0);
                }
                if ui.small_button("<").clicked() {
                    self.calendar_offsets.insert(wid, offset - 1);
                }
                if ui
                    .small_button(RichText::new(if monday_start { "M" } else { "S" }).size(9.0).color(TEXT_MUTED))
                    .on_hover_text("Toggle week start (Sun / Mon)")
                    .clicked()
                {
                    self.cfg.widgets[idx].data.calendar_monday_start = !monday_start;
                    self.mark_dirty();
                }
            });
        });
        ui.add_space(6.0);

        let cell_w = ((inner_w - 14.0) / 7.0).clamp(22.0, 52.0);
        let cell_h = ((inner_h - 56.0) / 6.0).clamp(18.0, 42.0);
        let headers = if monday_start {
            ["M", "T", "W", "T", "F", "S", "S"]
        } else {
            ["S", "M", "T", "W", "T", "F", "S"]
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for d in headers {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(cell_w, 16.0), Sense::hover());
                ui.painter().text(rect.center(), Align2::CENTER_CENTER, d, FontId::new(10.0, FontFamily::Proportional), TEXT_MUTED);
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
                    let is_today = offset == 0 && day == today;
                    if is_today {
                        ui.painter().circle_filled(rect.center(), (cell_h * 0.44).min(14.0), accent);
                    }
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        format!("{day}"),
                        FontId::new(11.0, FontFamily::Proportional),
                        if is_today { Color32::from_rgb(15, 16, 15) } else { TEXT_PRIMARY },
                    );
                    day += 1;
                }
            });
        }
    }

    fn render_cpu_gauge(&self, ui: &mut egui::Ui, accent: Color32, inner_w: f32, inner_h: f32) {
        let size = inner_w.min(inner_h).clamp(100.0, 220.0) - 6.0;
        ui.vertical_centered(|ui| {
            draw_radial_gauge(
                ui,
                size,
                self.tel.cpu_pct / 100.0,
                (size * 0.085).clamp(8.0, 14.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                accent,
                &format!("{:.0}%", self.tel.cpu_pct),
                "CPU",
            );
        });
    }

    fn render_ram_gauge(&self, ui: &mut egui::Ui, inner_w: f32, inner_h: f32) {
        let size = inner_w.min(inner_h).clamp(100.0, 220.0) - 6.0;
        let frac = (self.tel.mem_used_gb / self.tel.mem_total_gb) as f32;
        let col = if self.cfg.appearance == AppearanceMode::Monochrome {
            Color32::from_rgb(200, 206, 202)
        } else {
            Color32::from_rgb(167, 139, 250)
        };
        ui.vertical_centered(|ui| {
            draw_radial_gauge(
                ui,
                size,
                frac,
                (size * 0.085).clamp(8.0, 14.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                col,
                &format!("{:.1}G", self.tel.mem_used_gb),
                &format!("of {:.0}G RAM", self.tel.mem_total_gb),
            );
        });
    }

    fn render_system_compact(&self, ui: &mut egui::Ui, accent: Color32) {
        ui.label(RichText::new("SYSTEM TRIO").size(10.0).strong().color(TEXT_MUTED));
        ui.add_space(6.0);

        let ram_frac = (self.tel.mem_used_gb / self.tel.mem_total_gb) as f32;
        let (disk_lbl, disk_frac) = self
            .tel
            .disks_list
            .first()
            .map(|d| (format!("{} {:.0}/{:.0}G", d.mount, d.used_gb, d.total_gb), (d.used_gb / d.total_gb) as f32))
            .unwrap_or_else(|| ("Disk —".into(), 0.0));

        let ram_col = if self.cfg.appearance == AppearanceMode::Monochrome { accent } else { Color32::from_rgb(167, 139, 250) };
        let dsk_col = if self.cfg.appearance == AppearanceMode::Monochrome { accent } else { Color32::from_rgb(56, 189, 248) };

        for (name, val, frac, col) in [
            ("CPU", format!("{:.0}%", self.tel.cpu_pct), self.tel.cpu_pct / 100.0, accent),
            ("RAM", format!("{:.1} / {:.0}G", self.tel.mem_used_gb, self.tel.mem_total_gb), ram_frac, ram_col),
            ("DISK", disk_lbl, disk_frac, dsk_col),
        ] {
            ui.horizontal(|ui| {
                ui.label(RichText::new(name).size(10.5).strong().color(TEXT_SECONDARY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(val).family(FontFamily::Monospace).size(10.5).color(TEXT_PRIMARY));
                });
            });
            draw_pill_bar(ui, frac, col, 6.0);
            ui.add_space(6.0);
        }
    }

    fn render_telemetry_chart(&self, ui: &mut egui::Ui, accent: Color32, inner_h: f32) {
        let show_ram = inner_h >= 220.0;
        let chart_h = if show_ram {
            ((inner_h - 90.0) / 3.0).clamp(36.0, 72.0)
        } else {
            ((inner_h - 56.0) / 2.0).clamp(32.0, 60.0)
        };
        let ram_col = if self.cfg.appearance == AppearanceMode::Monochrome { accent } else { Color32::from_rgb(167, 139, 250) };
        let net_col = if self.cfg.appearance == AppearanceMode::Monochrome { accent } else { Color32::from_rgb(16, 212, 130) };

        ui.horizontal(|ui| {
            ui.label(RichText::new("CPU").size(10.0).strong().color(TEXT_MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("{:.0}%", self.tel.cpu_pct)).family(FontFamily::Monospace).size(10.5).color(accent));
            });
        });
        draw_area_sparkline(ui, &self.tel.cpu_history, 100.0, accent, chart_h);
        ui.add_space(6.0);

        if show_ram {
            ui.horizontal(|ui| {
                ui.label(RichText::new("RAM").size(10.0).strong().color(TEXT_MUTED));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("{:.1}/{:.0}G", self.tel.mem_used_gb, self.tel.mem_total_gb))
                            .family(FontFamily::Monospace)
                            .size(10.5)
                            .color(ram_col),
                    );
                });
            });
            draw_area_sparkline(ui, &self.tel.ram_history, 100.0, ram_col, chart_h);
            ui.add_space(6.0);
        }

        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("↓ {}", format_rate(self.tel.rx_bps))).family(FontFamily::Monospace).size(10.5).color(net_col));
            ui.add_space(8.0);
            ui.label(RichText::new(format!("↑ {}", format_rate(self.tel.tx_bps))).family(FontFamily::Monospace).size(10.5).color(ram_col));
        });
        let max_n = self.tel.net_history.iter().copied().fold(10.0f32, f32::max);
        draw_area_sparkline(ui, &self.tel.net_history, max_n, net_col, chart_h);
    }

    fn render_pomodoro_ring(&mut self, ui: &mut egui::Ui, idx: usize, accent: Color32, inner_w: f32, inner_h: f32) {
        let mode = self.cfg.widgets[idx].data.pomo_mode;
        let rem = self.cfg.widgets[idx].data.pomo_remaining_secs;
        let running = self.cfg.widgets[idx].data.pomo_running;
        let total = self.cfg.widgets[idx].data.pomo_duration_secs(mode);
        let focus_m = self.cfg.widgets[idx].data.pomo_focus_mins;
        let short_m = self.cfg.widgets[idx].data.pomo_short_mins;
        let long_m = self.cfg.widgets[idx].data.pomo_long_mins;
        let mins = (rem / 60.0).floor() as u32;
        let secs = (rem % 60.0).floor() as u32;
        let ring = (inner_w.min(inner_h) - 56.0).clamp(72.0, 140.0);

        ui.vertical_centered(|ui| {
            draw_radial_gauge(
                ui,
                ring,
                1.0 - (rem / total),
                (ring * 0.08).clamp(6.0, 10.0),
                Color32::from_rgba_unmultiplied(255, 255, 255, 24),
                accent,
                &format!("{mins:02}:{secs:02}"),
                if running { mode.label() } else { "READY" },
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (m, lbl) in [
                    (PomoMode::Focus, format!("{focus_m}m")),
                    (PomoMode::ShortBreak, format!("{short_m}m")),
                    (PomoMode::LongBreak, format!("{long_m}m")),
                ] {
                    if ui.selectable_label(mode == m, lbl).clicked() {
                        let d = &mut self.cfg.widgets[idx].data;
                        d.pomo_mode = m;
                        d.pomo_remaining_secs = d.pomo_duration_secs(m);
                        d.pomo_running = false;
                        d.pomo_target_epoch = None;
                        self.mark_dirty();
                    }
                }
            });
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(if running { "Pause" } else { "Start" })
                                .size(11.0)
                                .strong()
                                .color(Color32::from_rgb(15, 16, 15)),
                        )
                        .fill(accent)
                        .corner_radius(CornerRadius::same(10)),
                    )
                    .clicked()
                {
                    let d = &mut self.cfg.widgets[idx].data;
                    d.pomo_running = !running;
                    d.pomo_target_epoch = if d.pomo_running {
                        Some(unix_now_secs() + d.pomo_remaining_secs.ceil() as u64)
                    } else {
                        None
                    };
                    self.pomo_last_tick = Instant::now();
                    self.mark_dirty();
                }
                if ui.small_button("Reset").clicked() {
                    let d = &mut self.cfg.widgets[idx].data;
                    d.pomo_running = false;
                    d.pomo_remaining_secs = total;
                    d.pomo_target_epoch = None;
                    self.mark_dirty();
                }
            });
        });
    }

    fn render_notes(&mut self, ui: &mut egui::Ui, idx: usize, inner_h: f32) {
        let tint = self.cfg.widgets[idx].data.note_tint;
        let label_col = if self.cfg.appearance == AppearanceMode::Monochrome {
            TEXT_SECONDARY
        } else {
            let (r, g, b) = tint.title_rgb();
            Color32::from_rgb(r, g, b)
        };
        let heading = if self.cfg.widgets[idx].data.title.trim().is_empty() {
            "NOTES"
        } else {
            self.cfg.widgets[idx].data.title.trim()
        };
        ui.label(RichText::new(heading.to_uppercase()).size(10.0).strong().color(label_col));
        ui.add_space(4.0);
        let rows = ((inner_h - 32.0) / 18.0).clamp(3.0, 22.0) as usize;
        if ui
            .add(
                egui::TextEdit::multiline(&mut self.cfg.widgets[idx].data.notes_text)
                    .frame(egui::Frame::NONE)
                    .desired_rows(rows)
                    .desired_width(f32::INFINITY)
                    .hint_text("Type quick notes..."),
            )
            .changed()
        {
            self.mark_dirty();
        }
    }

    fn render_checklist(&mut self, ui: &mut egui::Ui, idx: usize, accent: Color32, inner_w: f32, inner_h: f32) {
        let wid = self.cfg.widgets[idx].id;
        let done_n = self.cfg.widgets[idx].data.checklist.iter().filter(|c| c.done).count();
        let tot_n = self.cfg.widgets[idx].data.checklist.len();
        let mut changed = false;

        ui.horizontal(|ui| {
            ui.label(RichText::new("TASKS").size(10.0).strong().color(accent));
            ui.label(
                RichText::new(format!("{done_n}/{tot_n}"))
                    .family(FontFamily::Monospace)
                    .size(10.0)
                    .color(TEXT_MUTED),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if done_n > 0
                    && ui
                        .small_button(RichText::new("Clear done").size(9.5).color(TEXT_MUTED))
                        .clicked()
                {
                    self.cfg.widgets[idx].data.checklist.retain(|c| !c.done);
                    changed = true;
                }
            });
        });
        ui.add_space(4.0);

        let mut del_idx: Option<usize> = None;
        let max_scroll = (inner_h - 60.0).max(48.0);
        egui::ScrollArea::vertical().max_height(max_scroll).show(ui, |ui| {
            for (i, item) in self.cfg.widgets[idx].data.checklist.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut item.done, "").changed() {
                        changed = true;
                    }
                    let txt = if item.done {
                        RichText::new(&item.text).size(11.5).strikethrough().color(TEXT_MUTED)
                    } else {
                        RichText::new(&item.text).size(11.5).color(TEXT_PRIMARY)
                    };
                    ui.add(egui::Label::new(txt).wrap());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button(RichText::new("×").color(TEXT_MUTED)).clicked() {
                            del_idx = Some(i);
                        }
                    });
                });
            }
        });
        if let Some(i) = del_idx {
            self.cfg.widgets[idx].data.checklist.remove(i);
            changed = true;
        }
        ui.add_space(4.0);
        let buf = self.new_task_buf.entry(wid).or_default();
        ui.horizontal(|ui| {
            let enter = ui
                .add(
                    egui::TextEdit::singleline(buf)
                        .hint_text("Add task...")
                        .desired_width((inner_w - 36.0).max(80.0)),
                )
                .lost_focus()
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ui.small_button("+").clicked() || enter) && !buf.trim().is_empty() {
                self.cfg.widgets[idx].data.checklist.push(ChecklistItem {
                    text: buf.trim().to_string(),
                    done: false,
                });
                buf.clear();
                changed = true;
            }
        });
        if changed {
            self.mark_dirty();
        }
    }

    fn render_launcher(&mut self, ui: &mut egui::Ui, idx: usize, accent: Color32) {
        let wid = self.cfg.widgets[idx].id;
        let mut del_idx: Option<usize> = None;
        ui.label(RichText::new("QUICK LAUNCH").size(10.0).strong().color(TEXT_MUTED));
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            for (i, item) in self.cfg.widgets[idx].data.launch_items.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if ui
                        .add(
                            egui::Button::new(RichText::new(&item.label).size(11.0).color(TEXT_PRIMARY))
                                .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 16))
                                .stroke(Stroke::new(1.0, accent.linear_multiply(0.38)))
                                .corner_radius(CornerRadius::same(10))
                                .min_size(Vec2::new(66.0, 26.0)),
                        )
                        .on_hover_text(&item.target)
                        .clicked()
                    {
                        open_target(&item.target);
                    }
                    if self.edit_mode
                        && ui
                            .small_button(RichText::new("×").size(10.0).color(DANGER))
                            .on_hover_text("Remove shortcut")
                            .clicked()
                    {
                        del_idx = Some(i);
                    }
                });
            }
        });
        if let Some(i) = del_idx {
            self.cfg.widgets[idx].data.launch_items.remove(i);
            self.mark_dirty();
        }
        if self.edit_mode {
            ui.add_space(6.0);
            let mut added = false;
            let lbl = self.new_launch_label.entry(wid).or_default();
            let tgt = self.new_launch_target.entry(wid).or_default();
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(lbl).hint_text("Name").desired_width(68.0));
                ui.add(egui::TextEdit::singleline(tgt).hint_text("exe / folder / URL").desired_width(136.0));
                if ui.small_button("+").clicked() && !lbl.trim().is_empty() && !tgt.trim().is_empty() {
                    self.cfg.widgets[idx].data.launch_items.push(LaunchItem {
                        label: lbl.trim().to_string(),
                        target: tgt.trim().to_string(),
                    });
                    lbl.clear();
                    tgt.clear();
                    added = true;
                }
            });
            if added {
                self.mark_dirty();
            }
        }
    }

    fn render_sysinfo(&self, ui: &mut egui::Ui, accent: Color32, inner_h: f32) {
        ui.label(RichText::new("SYSTEM").size(10.0).strong().color(TEXT_MUTED));
        ui.label(RichText::new(&self.tel.host_name).size(13.5).strong().color(TEXT_PRIMARY));
        ui.label(
            RichText::new(format!("Uptime  {}", format_uptime(self.tel.uptime_secs)))
                .family(FontFamily::Monospace)
                .size(10.5)
                .color(accent),
        );
        ui.add_space(6.0);
        egui::ScrollArea::vertical()
            .max_height((inner_h - 62.0).max(56.0))
            .show(ui, |ui| {
                for d in &self.tel.disks_list {
                    let frac = (d.used_gb / d.total_gb) as f32;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&d.mount).family(FontFamily::Monospace).size(10.5).color(TEXT_SECONDARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{:.0}/{:.0}G", d.used_gb, d.total_gb))
                                    .family(FontFamily::Monospace)
                                    .size(10.0)
                                    .color(TEXT_MUTED),
                            );
                        });
                    });
                    draw_pill_bar(ui, frac, accent, 5.0);
                    ui.add_space(4.0);
                }
            });
    }

    fn render_battery(&self, ui: &mut egui::Ui, accent: Color32, variant: SizeVariant) {
        let bat = self.tel.battery;
        ui.label(RichText::new("POWER").size(10.0).strong().color(TEXT_MUTED));
        ui.add_space(8.0);
        if !bat.present {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("AC").size(28.0).strong().color(accent));
                ui.label(RichText::new("Desktop Power").size(11.0).color(TEXT_SECONDARY));
            });
            return;
        }
        let col = if bat.percent <= 20 && !bat.charging {
            DANGER
        } else {
            accent
        };
        let status = if bat.charging {
            "Charging"
        } else if bat.on_ac {
            "Plugged in"
        } else {
            "On battery"
        };
        if variant == SizeVariant::S {
            ui.vertical_centered(|ui| {
                draw_battery_icon(ui, 62.0, bat.percent, col, bat.charging);
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("{}%", bat.percent))
                        .family(FontFamily::Monospace)
                        .size(26.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.label(RichText::new(status).size(10.5).color(TEXT_SECONDARY));
            });
        } else {
            ui.horizontal(|ui| {
                draw_battery_icon(ui, 78.0, bat.percent, col, bat.charging);
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(format!("{}%", bat.percent))
                            .family(FontFamily::Monospace)
                            .size(30.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    let extra = bat
                        .secs_remaining
                        .map(|s| format!("{status} · {} left", format_duration_hm(s)))
                        .unwrap_or_else(|| status.to_string());
                    ui.label(RichText::new(extra).size(11.0).color(TEXT_SECONDARY));
                });
            });
        }
    }

    fn render_weather(
        &mut self,
        ui: &mut egui::Ui,
        idx: usize,
        accent: Color32,
        variant: SizeVariant,
        inner_h: f32,
    ) {
        let mut force_refresh = false;
        let city = self.cfg.widgets[idx].data.weather_city.clone();
        let use_f = self.cfg.widgets[idx].data.weather_fahrenheit;

        ui.horizontal(|ui| {
            ui.label(RichText::new("WEATHER").size(10.0).strong().color(TEXT_MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button(RichText::new("↻").size(10.5).color(TEXT_MUTED))
                    .on_hover_text("Refresh weather")
                    .clicked()
                {
                    force_refresh = true;
                }
                if ui
                    .small_button(RichText::new(if use_f { "°F" } else { "°C" }).size(9.5).color(TEXT_MUTED))
                    .on_hover_text("Toggle °C / °F")
                    .clicked()
                {
                    self.cfg.widgets[idx].data.weather_fahrenheit = !use_f;
                    self.mark_dirty();
                }
            });
        });

        let entry = self.wx.get_or_fetch(&city, force_refresh);
        ui.add_space(6.0);
        match entry {
            WeatherEntry::Loading => {
                ui.vertical_centered(|ui| {
                    ui.add_space((inner_h * 0.2).max(8.0));
                    ui.label(RichText::new("Loading forecast...").size(11.5).color(TEXT_SECONDARY));
                });
            }
            WeatherEntry::Error { msg: err, .. } => {
                ui.label(RichText::new(err).size(11.0).color(DANGER));
                ui.label(RichText::new("Edit Layout → ⚙ to change city").size(9.5).color(TEXT_MUTED));
            }
            WeatherEntry::Ready(snap) => {
                let icon = wmo_icon(snap.code, snap.is_day);
                let label = wmo_label(snap.code);
                if variant == SizeVariant::S {
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(icon).size(26.0));
                        ui.label(
                            RichText::new(format_temp(snap.temp_c, use_f))
                                .family(FontFamily::Monospace)
                                .size(28.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.label(RichText::new(&snap.city_display).size(10.0).color(TEXT_SECONDARY));
                    });
                } else {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(icon).size(32.0));
                        ui.add_space(6.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(format_temp(snap.temp_c, use_f))
                                    .family(FontFamily::Monospace)
                                    .size(30.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.label(RichText::new(format!("{label} · {}", snap.city_display)).size(11.0).color(TEXT_SECONDARY));
                        });
                    });
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!(
                            "Feels {}  ·  Humidity {}%  ·  Wind {:.0} km/h",
                            format_temp(snap.feels_like_c, use_f),
                            snap.humidity,
                            snap.wind_kmh
                        ))
                        .family(FontFamily::Monospace)
                        .size(9.5)
                        .color(TEXT_MUTED),
                    );
                    if variant == SizeVariant::L && !snap.daily.is_empty() {
                        ui.add_space(10.0);
                        ui.separator();
                        ui.add_space(6.0);
                        ui.label(RichText::new("4-DAY FORECAST").size(9.5).strong().color(accent));
                        ui.add_space(4.0);
                        for d in &snap.daily {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&d.date).family(FontFamily::Monospace).size(10.5).color(TEXT_SECONDARY));
                                ui.add_space(12.0);
                                ui.label(RichText::new(wmo_icon(d.code, true)).size(13.0));
                                ui.add_space(8.0);
                                ui.label(RichText::new(wmo_label(d.code)).size(10.5).color(TEXT_MUTED));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{} / {}",
                                            format_temp(d.temp_max_c, use_f),
                                            format_temp(d.temp_min_c, use_f)
                                        ))
                                        .family(FontFamily::Monospace)
                                        .size(10.5)
                                        .color(TEXT_PRIMARY),
                                    );
                                });
                            });
                            ui.add_space(4.0);
                        }
                    }
                }
            }
        }
    }

    fn render_media(&mut self, ui: &mut egui::Ui, accent: Color32, variant: SizeVariant) {
        let snap = self.media.snapshot(!self.cfg.widgets_hidden);
        ui.horizontal(|ui| {
            ui.label(RichText::new("NOW PLAYING").size(10.0).strong().color(TEXT_MUTED));
            if variant != SizeVariant::S && !snap.app_id.is_empty() {
                let short_app = snap.app_id.split('!').next().unwrap_or(&snap.app_id);
                let short_app = short_app.trim_end_matches(".exe");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(short_app).size(9.5).color(accent));
                });
            }
        });
        ui.add_space(4.0);
        if !snap.active {
            ui.label(RichText::new("Nothing playing").size(13.0).strong().color(TEXT_SECONDARY));
            if variant != SizeVariant::S {
                ui.label(RichText::new("Play music or video in any app with Windows media controls").size(10.0).color(TEXT_MUTED));
            }
            return;
        }
        let title = if snap.title.is_empty() { "Untitled" } else { &snap.title };
        ui.add(egui::Label::new(RichText::new(title).size(if variant == SizeVariant::S { 12.0 } else { 14.0 }).strong().color(TEXT_PRIMARY)).truncate());
        if !snap.artist.is_empty() {
            ui.add(egui::Label::new(RichText::new(&snap.artist).size(10.5).color(TEXT_SECONDARY)).truncate());
        }
        if snap.dur_secs > 1.0 {
            ui.add_space(6.0);
            let frac = (snap.pos_secs / snap.dur_secs).clamp(0.0, 1.0);
            draw_pill_bar(ui, frac, accent, 4.0);
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let prev_w = if variant == SizeVariant::S { 32.0 } else { 40.0 };
            let play_w = if variant == SizeVariant::S { 54.0 } else { 82.0 };
            if ui
                .add(
                    egui::Button::new(RichText::new("⏮").size(12.5).color(TEXT_PRIMARY))
                        .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 16))
                        .corner_radius(CornerRadius::same(10))
                        .min_size(Vec2::new(prev_w, 26.0)),
                )
                .on_hover_text("Previous")
                .clicked()
            {
                self.media.send_command(MediaCmd::Prev);
            }
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(if variant == SizeVariant::S {
                            if snap.playing { "⏸" } else { "▶" }
                        } else if snap.playing {
                            "⏸ Pause"
                        } else {
                            "▶ Play"
                        })
                        .size(11.5)
                        .strong()
                        .color(Color32::from_rgb(15, 16, 15)),
                    )
                    .fill(accent)
                    .corner_radius(CornerRadius::same(10))
                    .min_size(Vec2::new(play_w, 26.0)),
                )
                .clicked()
            {
                self.media.send_command(MediaCmd::PlayPause);
            }
            if ui
                .add(
                    egui::Button::new(RichText::new("⏭").size(12.5).color(TEXT_PRIMARY))
                        .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 16))
                        .corner_radius(CornerRadius::same(10))
                        .min_size(Vec2::new(prev_w, 26.0)),
                )
                .on_hover_text("Next")
                .clicked()
            {
                self.media.send_command(MediaCmd::Next);
            }
        });
    }
}
