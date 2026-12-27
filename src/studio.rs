use crate::config::{AccentTheme, AppConfig, AppearanceMode, LayerMode, LayoutPreset, SizeVariant, WidgetKind};
use crate::platform::{apply_layer_mode, set_autostart, system_utc_offset_minutes};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, Margin, RichText, Stroke, Vec2};

const BG_CANVAS: Color32 = Color32::from_rgb(15, 16, 15);
const BG_SURFACE: Color32 = Color32::from_rgb(22, 24, 22);
const BG_ELEVATED: Color32 = Color32::from_rgb(45, 50, 45);
const BORDER_HAIRLINE: Color32 = Color32::from_rgb(34, 38, 34);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(237, 241, 237);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(154, 162, 154);
const TEXT_MUTED: Color32 = Color32::from_rgb(108, 116, 108);
const DANGER: Color32 = Color32::from_rgb(244, 63, 94);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioTab {
    Gallery,
    Layout,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalleryCategory {
    All,
    TimeDate,
    System,
    Productivity,
    Living,
}

impl GalleryCategory {
    pub const ALL: &'static [GalleryCategory] = &[
        GalleryCategory::All,
        GalleryCategory::TimeDate,
        GalleryCategory::System,
        GalleryCategory::Productivity,
        GalleryCategory::Living,
    ];

    fn label(self) -> &'static str {
        match self {
            GalleryCategory::All => "All",
            GalleryCategory::TimeDate => "Time & Date",
            GalleryCategory::System => "System",
            GalleryCategory::Productivity => "Productivity",
            GalleryCategory::Living => "Living",
        }
    }

    fn matches(self, kind: WidgetKind) -> bool {
        match self {
            GalleryCategory::All => true,
            GalleryCategory::TimeDate => kind.category() == "Time & Date",
            GalleryCategory::System => kind.category() == "System",
            GalleryCategory::Productivity => kind.category() == "Productivity",
            GalleryCategory::Living => kind.category() == "Living",
        }
    }
}

pub enum StudioOutcome {
    Dirty,
    SyncTray,
    Notify(String),
    ToggleEdit,
    Quit,
}

pub struct StudioState {
    pub open: bool,
    pub tab: StudioTab,
    pub category: GalleryCategory,
    pub autostart_error: Option<String>,
    pub import_buf: String,
    pub show_import: bool,
    pub selected_variants: std::collections::HashMap<WidgetKind, SizeVariant>,
}

impl StudioState {
    pub fn new(open: bool) -> Self {
        Self {
            open,
            tab: StudioTab::Gallery,
            category: GalleryCategory::All,
            autostart_error: None,
            import_buf: String::new(),
            show_import: false,
            selected_variants: std::collections::HashMap::new(),
        }
    }

    fn chosen_variant(&self, kind: WidgetKind) -> SizeVariant {
        self.selected_variants
            .get(&kind)
            .copied()
            .unwrap_or_else(|| kind.default_variant())
    }
}

pub fn render_studio(
    ctx: &egui::Context,
    state: &mut StudioState,
    cfg: &mut AppConfig,
    edit_mode: bool,
    accent: Color32,
    screen_w: f32,
) -> Vec<StudioOutcome> {
    let mut outcomes = Vec::new();
    if !state.open {
        return outcomes;
    }

    let mut is_open = state.open;
    let enabled_count = cfg.widgets.iter().filter(|w| w.enabled).count();

    // Clamp Studio strictly inside the visible viewport (minus margin above taskbar!)
    let vp_rect = ctx.content_rect();
    let studio_w = (vp_rect.width() - 56.0).clamp(480.0, 900.0);
    let studio_h = (vp_rect.height() - 72.0).clamp(360.0, 660.0);
    let inner_w = studio_w - 32.0;

    let frame = egui::Frame::new()
        .fill(BG_CANVAS)
        .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(16))
        .shadow(egui::Shadow {
            offset: [0, 12],
            blur: 32,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, 150),
        });

    egui::Window::new("Pinboard Studio")
        .id(egui::Id::unique("pb_studio_win"))
        .open(&mut is_open)
        .collapsible(false)
        .resizable(false)
        .fixed_size(Vec2::new(studio_w, studio_h))
        .anchor(Align2::CENTER_CENTER, Vec2::new(0.0, -10.0))
        .frame(frame)
        .title_bar(false)
        .show(ctx, |ui| {
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            // Custom crisp header
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Pinboard Studio")
                        .size(16.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(6.0);
                let badge = format!("{enabled_count} active");
                egui::Frame::new()
                    .fill(accent.linear_multiply(0.18))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(7, 2))
                    .show(ui, |ui| {
                        ui.label(RichText::new(badge).size(10.5).strong().color(accent));
                    });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("✕").size(12.0).color(TEXT_SECONDARY))
                                .fill(BG_SURFACE)
                                .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                                .corner_radius(CornerRadius::same(8))
                                .min_size(Vec2::new(28.0, 26.0)),
                        )
                        .on_hover_text("Close Studio (keeps widgets on desktop)")
                        .clicked()
                    {
                        state.open = false;
                    }
                    ui.add_space(4.0);
                    let edit_lbl = if edit_mode { "Done Editing" } else { "Edit Layout" };
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(edit_lbl)
                                    .size(11.5)
                                    .strong()
                                    .color(if edit_mode { BG_CANVAS } else { TEXT_PRIMARY }),
                            )
                            .fill(if edit_mode { accent } else { BG_ELEVATED })
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(88.0, 26.0)),
                        )
                        .on_hover_text("Toggle Edit Layout mode (Ctrl+E)")
                        .clicked()
                    {
                        outcomes.push(StudioOutcome::ToggleEdit);
                    }
                });
            });

            ui.add_space(10.0);

            // Tab bar
            ui.horizontal(|ui| {
                for (tab, label) in [
                    (StudioTab::Gallery, "Widget Gallery"),
                    (StudioTab::Layout, "Active Layout"),
                    (StudioTab::Settings, "Settings"),
                ] {
                    let active = state.tab == tab;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(label)
                                    .size(12.0)
                                    .strong()
                                    .color(if active { accent } else { TEXT_SECONDARY }),
                            )
                            .fill(if active { accent.linear_multiply(0.14) } else { BG_SURFACE })
                            .stroke(Stroke::new(
                                1.0,
                                if active { accent.linear_multiply(0.55) } else { BORDER_HAIRLINE },
                            ))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(112.0, 30.0)),
                        )
                        .clicked()
                    {
                        state.tab = tab;
                    }
                }
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height((studio_h - 126.0).max(200.0))
                .show(ui, |ui| {
                    ui.set_width(inner_w - 10.0);
                    match state.tab {
                        StudioTab::Gallery => {
                            render_gallery_tab(ui, state, cfg, accent, screen_w, &mut outcomes);
                        }
                        StudioTab::Layout => {
                            render_layout_tab(ui, cfg, accent, screen_w, &mut outcomes);
                        }
                        StudioTab::Settings => {
                            render_settings_tab(ui, state, cfg, ctx, accent, &mut outcomes);
                        }
                    }
                });
        });

    if !is_open {
        state.open = false;
    }
    outcomes
}

fn render_gallery_tab(
    ui: &mut egui::Ui,
    state: &mut StudioState,
    cfg: &mut AppConfig,
    accent: Color32,
    screen_w: f32,
    outcomes: &mut Vec<StudioOutcome>,
) {
    // Starter Presets strip
    egui::Frame::new()
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("STARTER PRESETS")
                        .size(10.0)
                        .strong()
                        .color(TEXT_MUTED),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("Click any preset to apply instantly")
                            .size(10.5)
                            .color(TEXT_MUTED),
                    );
                });
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for preset in LayoutPreset::ALL {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(preset.label()).size(11.5).strong().color(TEXT_PRIMARY),
                            )
                            .fill(BG_ELEVATED)
                            .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                            .corner_radius(CornerRadius::same(8))
                            .min_size(Vec2::new(104.0, 28.0)),
                        )
                        .on_hover_text(preset.description())
                        .clicked()
                    {
                        cfg.apply_preset(*preset, screen_w);
                        outcomes.push(StudioOutcome::Dirty);
                        outcomes.push(StudioOutcome::SyncTray);
                        outcomes.push(StudioOutcome::Notify(format!("Applied preset: {}", preset.label())));
                    }
                }
            });
        });

    ui.add_space(10.0);

    // Category filter chips (wrapped so narrow viewports never clip!)
    ui.horizontal_wrapped(|ui| {
        for cat in GalleryCategory::ALL {
            let active = state.category == *cat;
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(cat.label())
                            .size(11.0)
                            .color(if active { BG_CANVAS } else { TEXT_SECONDARY }),
                    )
                    .fill(if active { accent } else { BG_SURFACE })
                    .stroke(Stroke::new(1.0, if active { accent } else { BORDER_HAIRLINE }))
                    .corner_radius(CornerRadius::same(14)),
                )
                .clicked()
            {
                state.category = *cat;
            }
        }
    });

    ui.add_space(8.0);

    // Safe scrollbar-aware column math so cards NEVER push Studio past viewport edges!
    let avail_w = (ui.available_width() - 10.0).max(280.0);
    let cols = if avail_w >= 620.0 { 2 } else { 1 };
    let gap = 10.0;
    let outer_card_w = ((avail_w - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let inner_card_w = (outer_card_w - 26.0).max(160.0);

    let kinds: Vec<WidgetKind> = WidgetKind::ALL
        .iter()
        .copied()
        .filter(|k| state.category.matches(*k))
        .collect();

    for chunk in kinds.chunks(cols) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for &kind in chunk {
                let chosen = state.chosen_variant(kind);
                let enabled_ids: Vec<u32> = cfg
                    .widgets
                    .iter()
                    .filter(|w| w.kind == kind && w.enabled)
                    .map(|w| w.id)
                    .collect();
                let any_id = cfg.widgets.iter().find(|w| w.kind == kind).map(|w| w.id);
                let is_on = !enabled_ids.is_empty();

                egui::Frame::new()
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(
                        1.0,
                        if is_on { accent.linear_multiply(0.55) } else { BORDER_HAIRLINE },
                    ))
                    .corner_radius(CornerRadius::same(12))
                    .inner_margin(Margin::same(12))
                    .show(ui, |ui| {
                        // CRITICAL: Reset layout from parent `horizontal_top` back to `vertical`!
                        ui.vertical(|ui| {
                            ui.set_width(inner_card_w);
                            ui.set_max_width(inner_card_w);

                            // Top header: title left, Enable/Disable right (strictly bounded)
                            ui.horizontal(|ui| {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let toggle_lbl = if is_on { "Disable" } else { "Enable" };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(toggle_lbl)
                                                    .size(10.5)
                                                    .strong()
                                                    .color(if is_on { TEXT_PRIMARY } else { BG_CANVAS }),
                                            )
                                            .fill(if is_on { BG_ELEVATED } else { accent })
                                            .corner_radius(CornerRadius::same(7))
                                            .min_size(Vec2::new(58.0, 22.0)),
                                        )
                                        .clicked()
                                    {
                                        if is_on {
                                            for w in &mut cfg.widgets {
                                                if w.kind == kind {
                                                    w.enabled = false;
                                                }
                                            }
                                            outcomes.push(StudioOutcome::Dirty);
                                            outcomes.push(StudioOutcome::Notify(format!("Disabled {}", kind.label())));
                                        } else if let Some(eid) = any_id {
                                            if let Some(w) = cfg.widgets.iter_mut().find(|w| w.id == eid) {
                                                w.enabled = true;
                                                w.set_variant(chosen);
                                            }
                                            cfg.widgets_hidden = false;
                                            outcomes.push(StudioOutcome::Dirty);
                                            outcomes.push(StudioOutcome::SyncTray);
                                            outcomes.push(StudioOutcome::Notify(format!("Enabled {}", kind.label())));
                                        } else {
                                            let off = (cfg.widgets.len() as f32 * 24.0) % 192.0;
                                            cfg.add_widget(kind, chosen, 48.0 + off, 48.0 + off);
                                            cfg.widgets_hidden = false;
                                            outcomes.push(StudioOutcome::Dirty);
                                            outcomes.push(StudioOutcome::SyncTray);
                                            outcomes.push(StudioOutcome::Notify(format!("Enabled {} ({})", kind.label(), chosen.label())));
                                        }
                                    }
                                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(kind.label())
                                                    .size(13.0)
                                                    .strong()
                                                    .color(TEXT_PRIMARY),
                                            )
                                            .truncate(),
                                        );
                                        if !enabled_ids.is_empty() {
                                            ui.label(
                                                RichText::new(format!("×{}", enabled_ids.len()))
                                                    .family(FontFamily::Monospace)
                                                    .size(10.0)
                                                    .color(accent),
                                            );
                                        }
                                    });
                                });
                            });

                            ui.add_space(4.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(kind.description())
                                        .size(11.0)
                                        .color(TEXT_SECONDARY),
                                )
                                .wrap(),
                            );
                            ui.add_space(8.0);

                            // Size variant selector + "+ Add" instance button
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Size:").size(10.5).color(TEXT_MUTED));
                                for &v in kind.variants() {
                                    let sel = chosen == v;
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(v.label())
                                                    .family(FontFamily::Monospace)
                                                    .size(10.5)
                                                    .strong()
                                                    .color(if sel { accent } else { TEXT_SECONDARY }),
                                            )
                                            .fill(if sel { accent.linear_multiply(0.16) } else { BG_CANVAS })
                                            .stroke(Stroke::new(
                                                1.0,
                                                if sel { accent.linear_multiply(0.6) } else { BORDER_HAIRLINE },
                                            ))
                                            .corner_radius(CornerRadius::same(6))
                                            .min_size(Vec2::new(26.0, 22.0)),
                                        )
                                        .on_hover_text(format!("{}×{} px", v.dimensions().0 as u32, v.dimensions().1 as u32))
                                        .clicked()
                                    {
                                        state.selected_variants.insert(kind, v);
                                    }
                                }
                                if kind.allow_multiple() {
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui
                                            .add(
                                                egui::Button::new(RichText::new("+ Add").size(10.5).color(TEXT_SECONDARY))
                                                    .fill(BG_CANVAS)
                                                    .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                                                    .corner_radius(CornerRadius::same(6))
                                                    .min_size(Vec2::new(46.0, 22.0)),
                                            )
                                            .on_hover_text("Add another independent instance")
                                            .clicked()
                                        {
                                            let off = (cfg.widgets.len() as f32 * 28.0) % 220.0;
                                            cfg.add_widget(kind, chosen, 64.0 + off, 64.0 + off);
                                            cfg.widgets_hidden = false;
                                            outcomes.push(StudioOutcome::Dirty);
                                            outcomes.push(StudioOutcome::SyncTray);
                                            outcomes.push(StudioOutcome::Notify(format!("Added {} ({})", kind.label(), chosen.label())));
                                        }
                                    });
                                }
                            });
                        });
                    });
            }
        });
        ui.add_space(gap);
    }
}

fn render_layout_tab(
    ui: &mut egui::Ui,
    cfg: &mut AppConfig,
    accent: Color32,
    screen_w: f32,
    outcomes: &mut Vec<StudioOutcome>,
) {
    if cfg.widgets.is_empty() {
        egui::Frame::new()
            .fill(BG_SURFACE)
            .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(24))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("No widgets added yet").size(14.0).strong().color(TEXT_PRIMARY));
                    ui.add_space(4.0);
                    ui.label(RichText::new("Switch to Widget Gallery to enable widgets or apply a starter preset.").size(11.5).color(TEXT_SECONDARY));
                });
            });
        return;
    }

    let mut delete_id: Option<u32> = None;
    let mut duplicate_id: Option<u32> = None;
    let mut changed = false;

    ui.horizontal(|ui| {
        if ui
            .checkbox(&mut cfg.widgets_hidden, "Temporarily hide all desktop widgets")
            .changed()
        {
            changed = true;
            outcomes.push(StudioOutcome::SyncTray);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .button(RichText::new("Arrange Grid").size(11.0))
                .on_hover_text("Auto-tile all enabled widgets neatly from top-left")
                .clicked()
            {
                let mut cx = 32.0f32;
                let mut cy = 32.0f32;
                let mut row_h = 0.0f32;
                let max_w = (screen_w - 32.0).max(600.0);
                for w in cfg.widgets.iter_mut().filter(|w| w.enabled) {
                    if cx + w.w > max_w && cx > 32.0 {
                        cx = 32.0;
                        cy += row_h + 16.0;
                        row_h = 0.0;
                    }
                    w.x = cx;
                    w.y = cy;
                    cx += w.w + 16.0;
                    row_h = row_h.max(w.h);
                }
                changed = true;
                outcomes.push(StudioOutcome::Notify("Arranged enabled widgets".into()));
            }
        });
    });

    ui.add_space(6.0);

    for w in &mut cfg.widgets {
        egui::Frame::new()
            .fill(BG_SURFACE)
            .stroke(Stroke::new(
                1.0,
                if w.enabled { BORDER_HAIRLINE } else { Color32::from_rgb(26, 28, 26) },
            ))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut w.enabled, "").changed() {
                        changed = true;
                    }
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(w.kind.label())
                                .size(12.5)
                                .strong()
                                .color(if w.enabled { TEXT_PRIMARY } else { TEXT_MUTED }),
                        );
                        ui.label(
                            RichText::new(format!("{}×{}  at ({:.0}, {:.0})", w.w as u32, w.h as u32, w.x, w.y))
                                .family(FontFamily::Monospace)
                                .size(10.0)
                                .color(TEXT_MUTED),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Delete").size(10.5).color(DANGER))
                                    .fill(BG_CANVAS)
                                    .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                                    .corner_radius(CornerRadius::same(6)),
                            )
                            .clicked()
                        {
                            delete_id = Some(w.id);
                        }
                        if ui.small_button("Duplicate").clicked() {
                            duplicate_id = Some(w.id);
                        }
                        if ui.small_button("Reset Pos").clicked() {
                            w.x = 48.0;
                            w.y = 48.0;
                            changed = true;
                        }
                        for &v in w.kind.variants().iter().rev() {
                            let sel = w.variant == v;
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(v.label())
                                            .family(FontFamily::Monospace)
                                            .size(10.0)
                                            .color(if sel { accent } else { TEXT_SECONDARY }),
                                    )
                                    .fill(if sel { accent.linear_multiply(0.16) } else { BG_CANVAS })
                                    .corner_radius(CornerRadius::same(5))
                                    .min_size(Vec2::new(24.0, 20.0)),
                                )
                                .clicked()
                            {
                                w.set_variant(v);
                                changed = true;
                            }
                        }
                    });
                });
            });
        ui.add_space(5.0);
    }

    if let Some(id) = delete_id {
        cfg.widgets.retain(|w| w.id != id);
        changed = true;
        outcomes.push(StudioOutcome::Notify("Removed widget".into()));
    }
    if let Some(id) = duplicate_id {
        if let Some(orig) = cfg.widgets.iter().find(|w| w.id == id).cloned() {
            let new_id = cfg.next_id;
            cfg.next_id += 1;
            let mut copy = orig;
            copy.id = new_id;
            copy.x += 24.0;
            copy.y += 24.0;
            copy.z_order = new_id as i32;
            cfg.widgets.push(copy);
            changed = true;
            outcomes.push(StudioOutcome::Notify("Duplicated widget".into()));
        }
    }
    if changed {
        outcomes.push(StudioOutcome::Dirty);
    }
}

fn render_settings_tab(
    ui: &mut egui::Ui,
    state: &mut StudioState,
    cfg: &mut AppConfig,
    ctx: &egui::Context,
    accent: Color32,
    outcomes: &mut Vec<StudioOutcome>,
) {
    // Startup & Desktop Behavior
    section_card(ui, "STARTUP & DESKTOP LAYER", |ui| {
        let mut auto = cfg.start_with_windows;
        if ui.checkbox(&mut auto, "Start Pinboard automatically with Windows").changed() {
            match set_autostart(auto, cfg.start_minimized) {
                Ok(()) => {
                    cfg.start_with_windows = auto;
                    state.autostart_error = None;
                    outcomes.push(StudioOutcome::Dirty);
                    outcomes.push(StudioOutcome::Notify(if auto {
                        "Autostart enabled".into()
                    } else {
                        "Autostart disabled".into()
                    }));
                }
                Err(e) => {
                    state.autostart_error = Some(e);
                }
            }
        }
        if let Some(err) = &state.autostart_error {
            ui.label(RichText::new(err).size(10.5).color(DANGER));
        }

        if ui
            .checkbox(&mut cfg.start_minimized, "Start quietly on boot (keep Studio closed)")
            .changed()
        {
            if cfg.start_with_windows {
                let _ = set_autostart(true, cfg.start_minimized);
            }
            outcomes.push(StudioOutcome::Dirty);
        }

        if ui
            .checkbox(&mut cfg.close_to_tray, "Keep widgets running in system tray on close")
            .changed()
        {
            outcomes.push(StudioOutcome::Dirty);
        }

        ui.add_space(6.0);
        ui.label(RichText::new("Desktop Layer Mode").size(11.0).color(TEXT_MUTED));
        ui.horizontal(|ui| {
            for mode in [LayerMode::Desktop, LayerMode::Normal, LayerMode::AlwaysOnTop] {
                let sel = cfg.layer_mode == mode;
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(mode.label())
                                .size(11.0)
                                .color(if sel { accent } else { TEXT_SECONDARY }),
                        )
                        .fill(if sel { accent.linear_multiply(0.16) } else { BG_CANVAS })
                        .stroke(Stroke::new(
                            1.0,
                            if sel { accent.linear_multiply(0.55) } else { BORDER_HAIRLINE },
                        ))
                        .corner_radius(CornerRadius::same(7)),
                    )
                    .clicked()
                {
                    cfg.layer_mode = mode;
                    apply_layer_mode(mode);
                    outcomes.push(StudioOutcome::Dirty);
                }
            }
        });
    });

    ui.add_space(8.0);

    // Appearance & Grid
    section_card(ui, "APPEARANCE & GRID", |ui| {
        ui.label(RichText::new("Accent Color").size(11.0).color(TEXT_MUTED));
        ui.horizontal_wrapped(|ui| {
            for theme in AccentTheme::ALL {
                let (r, g, b) = theme.rgb();
                let col = Color32::from_rgb(r, g, b);
                let selected = cfg.accent == *theme;
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(theme.label())
                                .size(11.0)
                                .color(if selected { col } else { TEXT_SECONDARY }),
                        )
                        .fill(if selected { col.linear_multiply(0.18) } else { BG_CANVAS })
                        .stroke(Stroke::new(1.0, if selected { col } else { BORDER_HAIRLINE }))
                        .corner_radius(CornerRadius::same(8)),
                    )
                    .clicked()
                {
                    cfg.accent = *theme;
                    outcomes.push(StudioOutcome::Dirty);
                }
            }
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Widget Style:").size(11.0).color(TEXT_MUTED));
            for (mode, lbl) in [(AppearanceMode::Color, "Color"), (AppearanceMode::Monochrome, "Monochrome")] {
                if ui.selectable_label(cfg.appearance == mode, lbl).clicked() {
                    cfg.appearance = mode;
                    outcomes.push(StudioOutcome::Dirty);
                }
            }
        });
        if ui.add(egui::Slider::new(&mut cfg.card_opacity, 0.35..=0.98).text("Glass opacity")).changed() {
            outcomes.push(StudioOutcome::Dirty);
        }
        if ui.add(egui::Slider::new(&mut cfg.card_radius, 6.0..=28.0).text("Corner radius")).changed() {
            outcomes.push(StudioOutcome::Dirty);
        }

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.checkbox(&mut cfg.snap_to_grid, "Snap to grid").changed() {
                outcomes.push(StudioOutcome::Dirty);
            }
            for step in [8.0f32, 16.0, 24.0] {
                if ui.selectable_label((cfg.grid_step - step).abs() < 0.5, format!("{step:.0}px")).clicked() {
                    cfg.grid_step = step;
                    cfg.snap_to_grid = true;
                    outcomes.push(StudioOutcome::Dirty);
                }
            }
        });
    });

    ui.add_space(8.0);

    // Timezone & Backup
    section_card(ui, "TIMEZONE & BACKUP", |ui| {
        let sys_off = system_utc_offset_minutes();
        let mut use_sys = cfg.global_tz_offset_minutes.is_none();
        if ui
            .checkbox(
                &mut use_sys,
                format!("Use Windows local timezone (UTC{:+.1})", sys_off as f32 / 60.0),
            )
            .changed()
        {
            cfg.global_tz_offset_minutes = if use_sys { None } else { Some(sys_off) };
            outcomes.push(StudioOutcome::Dirty);
        }
        if let Some(ref mut off) = cfg.global_tz_offset_minutes {
            if ui.add(egui::Slider::new(off, -720..=840).step_by(30.0).text("UTC offset (min)")).changed() {
                outcomes.push(StudioOutcome::Dirty);
            }
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("Copy Backup JSON").clicked() {
                if let Ok(json) = cfg.export_json() {
                    ctx.copy_text(json);
                    outcomes.push(StudioOutcome::Notify("Layout JSON copied to clipboard".into()));
                }
            }
            if ui.button("Import JSON").clicked() {
                state.show_import = !state.show_import;
            }
            if ui.button("Reset Zoom (100%)").clicked() {
                cfg.zoom = 1.0;
                ctx.set_zoom_factor(1.0);
                outcomes.push(StudioOutcome::Dirty);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Quit Pinboard").size(11.0).color(DANGER))
                            .fill(BG_CANVAS)
                            .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
                            .corner_radius(CornerRadius::same(7)),
                    )
                    .clicked()
                {
                    outcomes.push(StudioOutcome::Quit);
                }
            });
        });

        if state.show_import {
            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::multiline(&mut state.import_buf)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY)
                    .hint_text("Paste exported Pinboard JSON here..."),
            );
            if ui.button("Apply Imported Layout").clicked() {
                match AppConfig::import_json(&state.import_buf) {
                    Ok(mut imported) => {
                        imported.start_with_windows = cfg.start_with_windows;
                        *cfg = imported;
                        state.show_import = false;
                        state.import_buf.clear();
                        apply_layer_mode(cfg.layer_mode);
                        outcomes.push(StudioOutcome::Dirty);
                        outcomes.push(StudioOutcome::SyncTray);
                        outcomes.push(StudioOutcome::Notify("Imported layout successfully".into()));
                    }
                    Err(e) => {
                        outcomes.push(StudioOutcome::Notify(e));
                    }
                }
            }
        }

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Pinboard v3.0.0 · Built by").size(10.5).color(TEXT_MUTED));
            ui.hyperlink_to(
                RichText::new("Aakarsh Goyal").size(10.5).color(TEXT_PRIMARY),
                "https://aakarshgoyal.in",
            );
        });
    });
}

fn section_card(ui: &mut egui::Ui, title: &str, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.label(RichText::new(title).size(10.0).strong().color(TEXT_MUTED));
            ui.add_space(6.0);
            add_contents(ui);
        });
}
