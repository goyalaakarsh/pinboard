use crate::config::{LaunchItem, NoteTint, PomoMode, WidgetInstance, WidgetKind, WorldCity};
use crate::platform::pick_file_dialog_async;
use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, Margin, RichText, Stroke, Vec2};
use std::sync::{Arc, Mutex};

const BG_CANVAS: Color32 = Color32::from_rgb(15, 16, 15);
const BG_SURFACE: Color32 = Color32::from_rgb(22, 24, 22);
const BORDER_HAIRLINE: Color32 = Color32::from_rgb(34, 38, 34);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(154, 162, 154);
const TEXT_MUTED: Color32 = Color32::from_rgb(108, 116, 108);
const DANGER: Color32 = Color32::from_rgb(244, 63, 94);

pub struct InspectorState {
    pub widget_id: Option<u32>,
    pub new_city_name: String,
    pub new_city_offset_hours: f32,
    pub weather_draft: String,
    pub weather_draft_for: Option<u32>,
    pub picked_file: Arc<Mutex<Option<(u32, String)>>>,
}

impl InspectorState {
    pub fn new() -> Self {
        Self {
            widget_id: None,
            new_city_name: String::new(),
            new_city_offset_hours: 0.0,
            weather_draft: String::new(),
            weather_draft_for: None,
            picked_file: Arc::new(Mutex::new(None)),
        }
    }

    pub fn open_for(&mut self, w: &WidgetInstance) {
        self.widget_id = Some(w.id);
        self.weather_draft = w.data.weather_city.clone();
        self.weather_draft_for = Some(w.id);
    }
}

pub struct InspectorResult {
    pub dirty: bool,
    pub force_weather_for: Option<u32>,
}

pub fn render_inspector(
    ctx: &egui::Context,
    state: &mut InspectorState,
    widgets: &mut [WidgetInstance],
    accent: Color32,
) -> InspectorResult {
    let mut res = InspectorResult {
        dirty: false,
        force_weather_for: None,
    };

    // Consume async file picker result if available
    if let Ok(mut slot) = state.picked_file.lock() {
        if let Some((wid, path)) = slot.take() {
            if let Some(w) = widgets.iter_mut().find(|w| w.id == wid) {
                let stem = std::path::Path::new(&path)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("App")
                    .to_string();
                w.data.launch_items.push(LaunchItem {
                    label: stem,
                    target: path,
                });
                res.dirty = true;
            }
        }
    }

    let Some(target_id) = state.widget_id else {
        return res;
    };
    let Some(w) = widgets.iter_mut().find(|w| w.id == target_id) else {
        state.widget_id = None;
        return res;
    };

    let mut is_open = true;
    let frame = egui::Frame::new()
        .fill(BG_CANVAS)
        .stroke(Stroke::new(1.0, accent.linear_multiply(0.55)))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(14))
        .shadow(egui::Shadow {
            offset: [0, 10],
            blur: 28,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, 150),
        });

    egui::Window::new(format!("{} Settings", w.kind.label()))
        .id(egui::Id::unique("pb_inspector_win"))
        .open(&mut is_open)
        .collapsible(false)
        .resizable(false)
        .default_width(340.0)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .frame(frame)
        .show(ctx, |ui| {
            // Common optional title field for Notes
            match w.kind {
                WidgetKind::Notes => {
                    ui.label(RichText::new("CARD TITLE").size(10.0).strong().color(TEXT_MUTED));
                    if ui
                        .add(
                            egui::TextEdit::singleline(&mut w.data.title)
                                .hint_text("NOTES")
                                .desired_width(f32::INFINITY),
                        )
                        .changed()
                    {
                        res.dirty = true;
                    }
                    ui.add_space(8.0);
                    ui.label(RichText::new("TINT COLOR").size(10.0).strong().color(TEXT_MUTED));
                    ui.horizontal_wrapped(|ui| {
                        for tint in NoteTint::ALL {
                            let (r, g, b) = tint.title_rgb();
                            let col = Color32::from_rgb(r, g, b);
                            let sel = w.data.note_tint == *tint;
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(tint.label())
                                            .size(10.5)
                                            .color(if sel { col } else { TEXT_SECONDARY }),
                                    )
                                    .fill(if sel { col.linear_multiply(0.18) } else { BG_SURFACE })
                                    .stroke(Stroke::new(1.0, if sel { col } else { BORDER_HAIRLINE }))
                                    .corner_radius(CornerRadius::same(7)),
                                )
                                .clicked()
                            {
                                w.data.note_tint = *tint;
                                res.dirty = true;
                            }
                        }
                    });
                }
                WidgetKind::WorldClock => {
                    ui.label(RichText::new("CITIES").size(10.0).strong().color(TEXT_MUTED));
                    let mut del_idx: Option<usize> = None;
                    let mut swap: Option<(usize, usize)> = None;
                    let len = w.data.cities.len();
                    for (i, c) in w.data.cities.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            if ui.add(egui::TextEdit::singleline(&mut c.name).desired_width(92.0)).changed() {
                                res.dirty = true;
                            }
                            ui.label(
                                RichText::new(format!("UTC{:+.1}", c.offset_minutes as f32 / 60.0))
                                    .family(FontFamily::Monospace)
                                    .size(10.0)
                                    .color(TEXT_MUTED),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button(RichText::new("×").color(DANGER)).clicked() {
                                    del_idx = Some(i);
                                }
                                if i + 1 < len && ui.small_button("↓").clicked() {
                                    swap = Some((i, i + 1));
                                }
                                if i > 0 && ui.small_button("↑").clicked() {
                                    swap = Some((i, i - 1));
                                }
                            });
                        });
                    }
                    if let Some((a, b)) = swap {
                        w.data.cities.swap(a, b);
                        res.dirty = true;
                    }
                    if let Some(i) = del_idx {
                        w.data.cities.remove(i);
                        res.dirty = true;
                    }
                    ui.add_space(6.0);
                    ui.separator();
                    ui.label(RichText::new("ADD CITY").size(10.0).strong().color(TEXT_MUTED));
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.new_city_name)
                                .hint_text("e.g. San Francisco")
                                .desired_width(130.0),
                        );
                        ui.add(
                            egui::Slider::new(&mut state.new_city_offset_hours, -12.0..=14.0)
                                .step_by(0.5)
                                .text("UTC"),
                        );
                    });
                    if ui.button("+ Add City").clicked() && !state.new_city_name.trim().is_empty() {
                        let off = (state.new_city_offset_hours * 60.0).round() as i32;
                        w.data.cities.push(WorldCity {
                            name: state.new_city_name.trim().to_string(),
                            tz_code: format!("UTC{:+.1}", state.new_city_offset_hours),
                            offset_minutes: off,
                        });
                        state.new_city_name.clear();
                        res.dirty = true;
                    }
                }
                WidgetKind::Checklist => {
                    ui.label(RichText::new("EDIT TASKS").size(10.0).strong().color(TEXT_MUTED));
                    let mut del_idx: Option<usize> = None;
                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                        for (i, item) in w.data.checklist.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                if ui.checkbox(&mut item.done, "").changed() {
                                    res.dirty = true;
                                }
                                if ui
                                    .add(egui::TextEdit::singleline(&mut item.text).desired_width(210.0))
                                    .changed()
                                {
                                    res.dirty = true;
                                }
                                if ui.small_button(RichText::new("×").color(DANGER)).clicked() {
                                    del_idx = Some(i);
                                }
                            });
                        }
                    });
                    if let Some(i) = del_idx {
                        w.data.checklist.remove(i);
                        res.dirty = true;
                    }
                    if ui.small_button("Clear completed").clicked() {
                        w.data.checklist.retain(|c| !c.done);
                        res.dirty = true;
                    }
                }
                WidgetKind::Launcher => {
                    ui.label(RichText::new("SHORTCUTS").size(10.0).strong().color(TEXT_MUTED));
                    let mut del_idx: Option<usize> = None;
                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                        for (i, item) in w.data.launch_items.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                if ui.add(egui::TextEdit::singleline(&mut item.label).desired_width(82.0)).changed() {
                                    res.dirty = true;
                                }
                                if ui.add(egui::TextEdit::singleline(&mut item.target).desired_width(170.0)).changed() {
                                    res.dirty = true;
                                }
                                if ui.small_button(RichText::new("×").color(DANGER)).clicked() {
                                    del_idx = Some(i);
                                }
                            });
                        }
                    });
                    if let Some(i) = del_idx {
                        w.data.launch_items.remove(i);
                        res.dirty = true;
                    }
                    ui.add_space(6.0);
                    let wid = w.id;
                    let slot = Arc::clone(&state.picked_file);
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Browse App / File…").size(11.5).color(Color32::from_rgb(15, 16, 15)))
                                .fill(accent)
                                .corner_radius(CornerRadius::same(8)),
                        )
                        .clicked()
                    {
                        pick_file_dialog_async(move |picked| {
                            if let Some(path) = picked {
                                if let Ok(mut g) = slot.lock() {
                                    *g = Some((wid, path));
                                }
                            }
                        });
                    }
                }
                WidgetKind::PomodoroRing => {
                    ui.label(RichText::new("TIMER DURATIONS (MINUTES)").size(10.0).strong().color(TEXT_MUTED));
                    let mut changed = false;
                    changed |= ui.add(egui::Slider::new(&mut w.data.pomo_focus_mins, 1..=120).text("Focus")).changed();
                    changed |= ui.add(egui::Slider::new(&mut w.data.pomo_short_mins, 1..=30).text("Short break")).changed();
                    changed |= ui.add(egui::Slider::new(&mut w.data.pomo_long_mins, 5..=60).text("Long break")).changed();
                    if changed {
                        if !w.data.pomo_running {
                            w.data.pomo_remaining_secs = w.data.pomo_duration_secs(w.data.pomo_mode);
                        }
                        res.dirty = true;
                    }
                    if ui.checkbox(&mut w.data.pomo_sound, "Play chime & Windows toast when done").changed() {
                        res.dirty = true;
                    }
                    if ui.small_button("Reset to 25 / 5 / 15").clicked() {
                        w.data.pomo_focus_mins = 25;
                        w.data.pomo_short_mins = 5;
                        w.data.pomo_long_mins = 15;
                        if !w.data.pomo_running {
                            w.data.pomo_remaining_secs = w.data.pomo_duration_secs(PomoMode::Focus);
                        }
                        res.dirty = true;
                    }
                }
                WidgetKind::DigitalClock => {
                    if ui.checkbox(&mut w.data.clock_24h, "24-hour format").changed() {
                        res.dirty = true;
                    }
                    if ui.checkbox(&mut w.data.show_seconds, "Show seconds").changed() {
                        res.dirty = true;
                    }
                }
                WidgetKind::AnalogClock => {
                    if ui.checkbox(&mut w.data.show_seconds, "Show second hand").changed() {
                        res.dirty = true;
                    }
                    if ui.checkbox(&mut w.data.dark_face, "Dark clock face").changed() {
                        res.dirty = true;
                    }
                }
                WidgetKind::Calendar => {
                    if ui.checkbox(&mut w.data.calendar_monday_start, "Start week on Monday").changed() {
                        res.dirty = true;
                    }
                }
                WidgetKind::Weather => {
                    if state.weather_draft_for != Some(w.id) {
                        state.weather_draft = w.data.weather_city.clone();
                        state.weather_draft_for = Some(w.id);
                    }
                    ui.label(RichText::new("LOCATION").size(10.0).strong().color(TEXT_MUTED));
                    ui.horizontal(|ui| {
                        let enter = ui
                            .add(
                                egui::TextEdit::singleline(&mut state.weather_draft)
                                    .hint_text("City name...")
                                    .desired_width(180.0),
                            )
                            .lost_focus()
                            && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        let apply = ui
                            .add(
                                egui::Button::new(RichText::new("Apply").size(11.0).color(Color32::from_rgb(15, 16, 15)))
                                    .fill(accent)
                                    .corner_radius(CornerRadius::same(7)),
                            )
                            .clicked();
                        if (apply || enter)
                            && !state.weather_draft.trim().is_empty()
                            && state.weather_draft.trim() != w.data.weather_city.trim()
                        {
                            w.data.weather_city = state.weather_draft.trim().to_string();
                            res.dirty = true;
                            res.force_weather_for = Some(w.id);
                        }
                    });
                    if ui.checkbox(&mut w.data.weather_fahrenheit, "Use Fahrenheit (°F)").changed() {
                        res.dirty = true;
                    }
                }
                _ => {
                    ui.label(
                        RichText::new("Resize via corner handle or switch S / M / L / XL variants on the toolbar.")
                            .size(11.0)
                            .color(TEXT_SECONDARY),
                    );
                }
            }
        });

    if !is_open {
        state.widget_id = None;
    }
    res
}
