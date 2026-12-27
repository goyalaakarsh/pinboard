use eframe::egui::{self, Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, Shape, Stroke, Vec2};
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};

/// Draws a smooth circular arc gauge.
pub fn draw_radial_gauge(
    ui: &mut egui::Ui,
    size: f32,
    fraction: f32,
    stroke_w: f32,
    track_col: Color32,
    fill_col: Color32,
    center_text: &str,
    sub_text: &str,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let painter = ui.painter();
    let center = rect.center();
    let radius = (size - stroke_w) * 0.5;
    let f = fraction.clamp(0.0, 1.0);

    painter.circle_stroke(center, radius, Stroke::new(stroke_w, track_col));

    if f > 0.005 {
        let segments = ((f * 64.0).ceil() as usize).max(4);
        let start = -PI * 0.5;
        let span = f * TAU;
        let pts: Vec<Pos2> = (0..=segments)
            .map(|i| {
                let a = start + span * (i as f32 / segments as f32);
                Pos2::new(center.x + a.cos() * radius, center.y + a.sin() * radius)
            })
            .collect();
        painter.add(Shape::line(pts, Stroke::new(stroke_w, fill_col)));
        let cap_r = stroke_w * 0.5;
        let p0 = Pos2::new(center.x + start.cos() * radius, center.y + start.sin() * radius);
        let end = start + span;
        let p1 = Pos2::new(center.x + end.cos() * radius, center.y + end.sin() * radius);
        painter.circle_filled(p0, cap_r, fill_col);
        painter.circle_filled(p1, cap_r, fill_col);
    }

    painter.text(
        center - Vec2::new(0.0, if sub_text.is_empty() { 0.0 } else { size * 0.055 }),
        Align2::CENTER_CENTER,
        center_text,
        FontId::new((size * 0.24).max(14.0), FontFamily::Proportional),
        Color32::from_rgb(237, 241, 237),
    );
    if !sub_text.is_empty() {
        painter.text(
            center + Vec2::new(0.0, size * 0.16),
            Align2::CENTER_CENTER,
            sub_text,
            FontId::new((size * 0.105).max(9.0), FontFamily::Proportional),
            Color32::from_rgb(154, 162, 154),
        );
    }
}

/// Draws a crisp circular analog clock.
pub fn draw_analog_clock(
    ui: &mut egui::Ui,
    size: f32,
    hour: u32,
    min: u32,
    sec: u32,
    accent: Color32,
    show_seconds: bool,
    dark_face: bool,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let painter = ui.painter();
    let c = rect.center();
    let r = size * 0.47;

    let face_bg = if dark_face {
        Color32::from_rgba_unmultiplied(15, 16, 15, 235)
    } else {
        Color32::from_rgb(245, 247, 246)
    };
    let fg = if dark_face {
        Color32::from_rgb(237, 241, 237)
    } else {
        Color32::from_rgb(20, 24, 22)
    };
    let tick_muted = if dark_face {
        Color32::from_rgba_unmultiplied(255, 255, 255, 55)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 45)
    };

    painter.circle_filled(c, r, face_bg);
    painter.circle_stroke(
        c,
        r,
        Stroke::new(
            1.2,
            if dark_face {
                Color32::from_rgba_unmultiplied(255, 255, 255, 28)
            } else {
                Color32::from_rgba_unmultiplied(0, 0, 0, 18)
            },
        ),
    );

    for i in 0..12 {
        let a = (i as f32 / 12.0) * TAU - PI * 0.5;
        let is_cardinal = i % 3 == 0;
        let inner = r * (if is_cardinal { 0.78 } else { 0.85 });
        let outer = r * 0.93;
        painter.line_segment(
            [
                Pos2::new(c.x + a.cos() * inner, c.y + a.sin() * inner),
                Pos2::new(c.x + a.cos() * outer, c.y + a.sin() * outer),
            ],
            Stroke::new(
                if is_cardinal { (size * 0.016).max(1.8) } else { 1.1 },
                if is_cardinal { fg } else { tick_muted },
            ),
        );
    }

    let h_frac = ((hour % 12) as f32 + min as f32 / 60.0) / 12.0;
    let ha = h_frac * TAU - PI * 0.5;
    painter.line_segment(
        [c, Pos2::new(c.x + ha.cos() * r * 0.50, c.y + ha.sin() * r * 0.50)],
        Stroke::new((size * 0.036).max(2.2), fg),
    );

    let m_frac = (min as f32 + sec as f32 / 60.0) / 60.0;
    let ma = m_frac * TAU - PI * 0.5;
    painter.line_segment(
        [c, Pos2::new(c.x + ma.cos() * r * 0.72, c.y + ma.sin() * r * 0.72)],
        Stroke::new((size * 0.024).max(1.6), fg),
    );

    if show_seconds {
        let s_frac = sec as f32 / 60.0;
        let sa = s_frac * TAU - PI * 0.5;
        painter.line_segment(
            [
                Pos2::new(c.x - sa.cos() * r * 0.14, c.y - sa.sin() * r * 0.14),
                Pos2::new(c.x + sa.cos() * r * 0.80, c.y + sa.sin() * r * 0.80),
            ],
            Stroke::new((size * 0.013).max(1.0), accent),
        );
    }

    painter.circle_filled(c, (size * 0.032).max(2.4), accent);
    painter.circle_filled(c, (size * 0.014).max(1.1), face_bg);
}

/// Draws a smooth glowing area-filled sparkline without cloning the ring buffer.
pub fn draw_area_sparkline(
    ui: &mut egui::Ui,
    values: &VecDeque<f32>,
    max_val: f32,
    color: Color32,
    height: f32,
) {
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(60.0), height),
        egui::Sense::hover(),
    );
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        CornerRadius::same(8),
        Color32::from_rgba_unmultiplied(0, 0, 0, 62),
    );
    if values.len() < 2 {
        return;
    }
    let denom = max_val.max(1.0);
    let n = (values.len() - 1) as f32;
    let pts: Vec<Pos2> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = rect.left() + (i as f32 / n) * rect.width();
            let y = rect.bottom() - (v / denom).clamp(0.0, 1.0) * (rect.height() - 6.0) - 3.0;
            Pos2::new(x, y)
        })
        .collect();

    let fill_col = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 38);
    for w in pts.windows(2) {
        let quad = vec![
            w[0],
            w[1],
            Pos2::new(w[1].x, rect.bottom() - 1.0),
            Pos2::new(w[0].x, rect.bottom() - 1.0),
        ];
        painter.add(Shape::convex_polygon(quad, fill_col, Stroke::NONE));
    }

    painter.add(Shape::line(pts, Stroke::new(1.8, color)));
}

/// Draws a sleek horizontal pill progress bar.
pub fn draw_pill_bar(ui: &mut egui::Ui, fraction: f32, color: Color32, height: f32) {
    let f = fraction.clamp(0.0, 1.0);
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(40.0), height),
        egui::Sense::hover(),
    );
    let r = CornerRadius::same((height * 0.5) as u8);
    ui.painter()
        .rect_filled(rect, r, Color32::from_rgba_unmultiplied(255, 255, 255, 22));
    if f > 0.01 {
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width() * f, rect.height()));
        ui.painter().rect_filled(fill_rect, r, color);
    }
}

/// Draws a crisp battery icon with charge level fill.
pub fn draw_battery_icon(ui: &mut egui::Ui, width: f32, percent: u8, color: Color32, charging: bool) {
    let height = width * 0.48;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width + 5.0, height), egui::Sense::hover());
    let painter = ui.painter();
    let body = Rect::from_min_size(rect.min, Vec2::new(width, height));
    painter.rect_stroke(
        body,
        CornerRadius::same(4),
        Stroke::new(1.5, Color32::from_rgba_unmultiplied(237, 241, 237, 150)),
        egui::StrokeKind::Inside,
    );
    let nub = Rect::from_min_size(
        Pos2::new(body.right() + 1.5, body.center().y - height * 0.2),
        Vec2::new(3.0, height * 0.4),
    );
    painter.rect_filled(nub, CornerRadius::same(1), Color32::from_rgba_unmultiplied(237, 241, 237, 150));

    let pad = 3.0;
    let inner_w = ((body.width() - pad * 2.0) * (percent.min(100) as f32 / 100.0)).max(2.0);
    let fill = Rect::from_min_size(
        Pos2::new(body.left() + pad, body.top() + pad),
        Vec2::new(inner_w, body.height() - pad * 2.0),
    );
    painter.rect_filled(fill, CornerRadius::same(2), color);

    if charging {
        painter.text(
            body.center(),
            Align2::CENTER_CENTER,
            "⚡",
            FontId::new(height * 0.56, FontFamily::Proportional),
            Color32::from_rgb(15, 16, 15),
        );
    }
}

/// Calculates days in month and weekday of the 1st (0=Sun..6=Sat).
pub fn month_calendar_info(year: u32, month: u32) -> (u32, usize) {
    let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap {
                29
            } else {
                28
            }
        }
        _ => 30,
    };
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mut y = year as i32;
    if month < 3 {
        y -= 1;
    }
    let m = month as usize;
    let dow = (y + y / 4 - y / 100 + y / 400 + T[m - 1] + 1).rem_euclid(7) as usize;
    (days_in_month, dow)
}

pub fn shift_month(year: u32, month: u32, delta: i32) -> (u32, u32) {
    let total = year as i32 * 12 + (month as i32 - 1) + delta;
    let ny = total.div_euclid(12).max(1970) as u32;
    let nm = (total.rem_euclid(12) + 1) as u32;
    (ny, nm)
}

pub fn month_name(month: u32) -> &'static str {
    [
        "JANUARY", "FEBRUARY", "MARCH", "APRIL", "MAY", "JUNE",
        "JULY", "AUGUST", "SEPTEMBER", "OCTOBER", "NOVEMBER", "DECEMBER",
    ][(month.clamp(1, 12) - 1) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_leap_year_and_month_shifts() {
        assert_eq!(month_calendar_info(2024, 2).0, 29);
        assert_eq!(month_calendar_info(2025, 2).0, 28);
        assert_eq!(shift_month(2026, 12, 1), (2027, 1));
        assert_eq!(shift_month(2026, 1, -1), (2025, 12));
    }
}
