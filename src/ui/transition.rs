use egui::{Area, Color32, CornerRadius, Id, Order, Pos2, Rect, Stroke, Vec2};

use crate::app::{Transition, TransitionPhase};
use crate::theme;

fn hash01(x: usize, y: usize) -> f32 {
    let v = x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663);
    (v % 1000) as f32 / 1000.0
}

pub fn draw(ctx: &egui::Context, transition: Option<&Transition>, accent: Color32) {
    let Some(transition) = transition else {
        return;
    };
    let rect = ctx.content_rect();
    match transition.phase {
        TransitionPhase::Cover(p) => {
            Area::new(Id::new("wipe-cover"))
                .order(Order::Foreground)
                .fixed_pos(rect.min)
                .show(ctx, |ui| {
                    let painter = ui.painter();
                    painter.rect_filled(rect, CornerRadius::ZERO, theme::BG);
                    let block = 44.0_f32;
                    let mut iy = 0usize;
                    let mut y = rect.top();
                    while y < rect.bottom() {
                        let h = block.min(rect.bottom() - y);
                        let mut ix = 0usize;
                        let mut x = rect.left();
                        while x < rect.right() {
                            let w = block.min(rect.right() - x);
                            if hash01(ix, iy) > p {
                                painter.rect_filled(
                                    Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h)),
                                    CornerRadius::ZERO,
                                    theme::BG,
                                );
                            }
                            x += w;
                            ix += 1;
                        }
                        y += h;
                        iy += 1;
                    }
                });
        }
        TransitionPhase::Hold => {}
        TransitionPhase::Reveal(p) => {
            Area::new(Id::new("wipe-reveal"))
                .order(Order::Foreground)
                .fixed_pos(rect.min)
                .show(ctx, |ui| {
                    let painter = ui.painter();
                    let x = rect.left() + rect.width() * p;
                    let cover = Rect::from_min_max(Pos2::new(x, rect.top()), rect.right_bottom());
                    painter.rect_filled(cover, CornerRadius::ZERO, theme::BG);
                    painter.line_segment(
                        [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                        Stroke::new(1.5_f32, accent),
                    );
                });
        }
    }
}
