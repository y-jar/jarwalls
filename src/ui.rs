pub mod detail;
pub mod grid;
pub mod help;
pub mod settings;
pub mod showcase;
pub mod top_bar;
pub mod transition;

use std::time::Instant;

use egui::{
    Align2, Color32, CornerRadius, CursorIcon, Frame, Id, Margin, Order, Painter, Pos2, Rect,
    Response, Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::theme;

pub fn warm_frame(fill: Color32, stroke: Stroke, margin: i8) -> Frame {
    Frame::NONE
        .fill(fill)
        .stroke(stroke)
        .inner_margin(Margin::same(margin))
        .corner_radius(CornerRadius::ZERO)
}

pub fn chip(ui: &mut Ui, label: &str, excluded: bool, accent: Color32) -> Response {
    let text = if excluded {
        format!("- {label}")
    } else {
        label.to_string()
    };
    let fill = if excluded {
        theme::SURFACE_SUNKEN
    } else {
        theme::SURFACE_RAISED
    };
    let stroke = Stroke::new(1.0_f32, if excluded { theme::LINE } else { accent });
    let button = egui::Button::new(egui::RichText::new(text).size(13.0))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::ZERO);
    ui.add(button)
}

#[derive(Clone, Copy)]
pub enum Icon {
    Back,
    Close,
    Download,
    Copy,
    Share,
    Stats,
    Search,
    External,
    Trash,
    Refresh,
}

pub fn icon_button(ui: &mut Ui, id: &str, icon: Icon, accent: Color32) -> Response {
    ui.push_id(id, |ui| {
        let size = Vec2::splat(30.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let color = if response.hovered() {
            accent
        } else {
            theme::TEXT_MUTED
        };
        let painter = ui.painter();
        if response.hovered() {
            painter.rect(
                rect,
                CornerRadius::ZERO,
                theme::SURFACE_RAISED,
                Stroke::new(1.0_f32, theme::LINE),
                StrokeKind::Inside,
            );
        }
        paint_icon(painter, icon, rect, color);
        response.on_hover_cursor(CursorIcon::PointingHand)
    })
    .inner
}

pub fn icon_paint(ui: &mut Ui, icon: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon(ui.painter(), icon, rect, color);
}

fn paint_icon(painter: &Painter, icon: Icon, rect: Rect, color: Color32) {
    let stroke = Stroke::new(1.6_f32, color);
    let c = rect.center();
    match icon {
        Icon::Back => {
            let y = c.y;
            let lx = rect.left() + 8.0;
            let rx = rect.right() - 8.0;
            painter.line_segment([Pos2::new(rx, y), Pos2::new(lx, y)], stroke);
            painter.line_segment([Pos2::new(lx, y), Pos2::new(lx + 6.0, y - 5.0)], stroke);
            painter.line_segment([Pos2::new(lx, y), Pos2::new(lx + 6.0, y + 5.0)], stroke);
        }
        Icon::Close => {
            let d = 5.0;
            painter.line_segment(
                [
                    Pos2::new(rect.left() + d, rect.top() + d),
                    Pos2::new(rect.right() - d, rect.bottom() - d),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(rect.right() - d, rect.top() + d),
                    Pos2::new(rect.left() + d, rect.bottom() - d),
                ],
                stroke,
            );
        }
        Icon::Download => {
            let top = rect.top() + 7.0;
            let bottom = rect.bottom() - 8.0;
            painter.line_segment([Pos2::new(c.x, top), Pos2::new(c.x, bottom - 4.0)], stroke);
            painter.line_segment(
                [
                    Pos2::new(c.x, bottom - 4.0),
                    Pos2::new(c.x - 5.0, bottom - 9.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x, bottom - 4.0),
                    Pos2::new(c.x + 5.0, bottom - 9.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(rect.left() + 7.0, bottom),
                    Pos2::new(rect.right() - 7.0, bottom),
                ],
                stroke,
            );
        }
        Icon::Copy => {
            let a = Rect::from_min_max(
                Pos2::new(rect.left() + 8.0, rect.top() + 9.0),
                Pos2::new(rect.left() + 18.0, rect.top() + 19.0),
            );
            let b = Rect::from_min_max(
                Pos2::new(rect.left() + 11.0, rect.top() + 6.0),
                Pos2::new(rect.left() + 21.0, rect.top() + 16.0),
            );
            painter.rect_stroke(a, CornerRadius::ZERO, stroke, StrokeKind::Inside);
            painter.rect_stroke(b, CornerRadius::ZERO, stroke, StrokeKind::Inside);
        }
        Icon::Share => {
            let p1 = Pos2::new(rect.left() + 9.0, rect.top() + 13.0);
            let p2 = Pos2::new(rect.right() - 9.0, rect.top() + 9.0);
            let p3 = Pos2::new(rect.right() - 9.0, rect.bottom() - 9.0);
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p1, p3], stroke);
            painter.circle_filled(p1, 2.6, color);
            painter.circle_filled(p2, 2.6, color);
            painter.circle_filled(p3, 2.6, color);
        }
        Icon::Stats => {
            let y0 = rect.bottom() - 7.0;
            let xs = [rect.left() + 8.0, rect.left() + 14.0, rect.left() + 20.0];
            let hs = [8.0, 14.0, 11.0];
            for (x, h) in xs.iter().zip(hs.iter()) {
                painter.rect_filled(
                    Rect::from_min_max(Pos2::new(*x, y0 - h), Pos2::new(*x + 3.5, y0)),
                    CornerRadius::ZERO,
                    color,
                );
            }
        }
        Icon::Search => {
            let r = rect.width().min(rect.height()) * 0.26;
            let center = Pos2::new(c.x - 2.0, c.y - 2.0);
            painter.circle(center, r, Color32::TRANSPARENT, stroke);
            let d = r * 0.75;
            painter.line_segment(
                [
                    Pos2::new(center.x + d, center.y + d),
                    Pos2::new(rect.right() - 7.0, rect.bottom() - 7.0),
                ],
                stroke,
            );
        }
        Icon::External => {
            let inner = rect.shrink(7.0);
            painter.rect_stroke(inner, CornerRadius::ZERO, stroke, StrokeKind::Inside);
            painter.line_segment(
                [
                    inner.left_top(),
                    Pos2::new(inner.left() + 6.0, inner.top() + 6.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    inner.left_top(),
                    Pos2::new(inner.right() - 6.0, inner.top() + 6.0),
                ],
                stroke,
            );
        }
        Icon::Trash => {
            let body = Rect::from_min_max(
                Pos2::new(rect.left() + 8.0, rect.top() + 11.0),
                Pos2::new(rect.right() - 8.0, rect.bottom() - 6.0),
            );
            painter.rect_stroke(body, CornerRadius::ZERO, stroke, StrokeKind::Inside);
            painter.line_segment(
                [
                    Pos2::new(rect.left() + 6.0, rect.top() + 8.0),
                    Pos2::new(rect.right() - 6.0, rect.top() + 8.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - 3.0, rect.top() + 5.0),
                    Pos2::new(c.x + 3.0, rect.top() + 5.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    Pos2::new(body.left() + 4.0, body.center().y),
                    Pos2::new(body.right() - 4.0, body.center().y),
                ],
                Stroke::new(1.2_f32, color),
            );
        }
        Icon::Refresh => {
            let radius = rect.width().min(rect.height()) * 0.30;
            let start_angle = -0.5_f32;
            let end_angle = start_angle + std::f32::consts::TAU * 0.72;
            let steps = 22;
            let mut points = Vec::with_capacity(steps + 1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                let a = start_angle + (end_angle - start_angle) * t;
                points.push(Pos2::new(c.x + radius * a.cos(), c.y + radius * a.sin()));
            }
            for w in points.windows(2) {
                painter.line_segment([w[0], w[1]], stroke);
            }
            let tip = *points.last().unwrap();
            let dx = tip.x - c.x;
            let dy = tip.y - c.y;
            let len = (dx * dx + dy * dy).sqrt().max(0.001);
            let dir = Pos2::new(dx / len, dy / len);
            let perp = Pos2::new(-dir.y, dir.x);
            painter.line_segment(
                [
                    tip,
                    Pos2::new(
                        tip.x - dir.x * 7.0 + perp.x * 4.0,
                        tip.y - dir.y * 7.0 + perp.y * 4.0,
                    ),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    tip,
                    Pos2::new(
                        tip.x - dir.x * 7.0 - perp.x * 4.0,
                        tip.y - dir.y * 7.0 - perp.y * 4.0,
                    ),
                ],
                stroke,
            );
        }
    }
}

pub fn progress(ui: &mut Ui, frac: f32, accent: Color32) {
    let frac = frac.clamp(0.0, 1.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::ZERO, theme::SURFACE_SUNKEN);
    let mut fill = rect;
    fill.set_width(rect.width() * frac);
    painter.rect_filled(fill, CornerRadius::ZERO, accent);
}

pub fn toasts(ctx: &egui::Context, toasts: &[(String, Instant)]) {
    if toasts.is_empty() {
        return;
    }
    egui::Area::new(Id::new("toasts"))
        .order(Order::Foreground)
        .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-16.0, -16.0))
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                for (msg, _) in toasts.iter().rev().take(3) {
                    warm_frame(
                        theme::SURFACE_RAISED,
                        Stroke::new(1.0_f32, theme::LINE_STRONG),
                        8,
                    )
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(msg).size(12.5).color(theme::TEXT));
                    });
                }
            });
        });
}
