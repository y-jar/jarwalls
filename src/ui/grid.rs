use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2,
};

use crate::app::{App, SearchState};
use crate::theme;
use crate::ui::warm_frame;

pub fn draw(app: &mut App, ctx: &egui::Context) {
    let accent = app.accent();
    egui::CentralPanel::default()
        .frame(warm_frame(theme::BG, Stroke::NONE, 0))
        .show(ctx, |ui| {
            match app.search_state.clone() {
                SearchState::ErrorFirst(e) => {
                    ui.vertical_centered(|ui| {
                        ui.add_space(ui.available_height() * 0.4);
                        ui.label(RichText::new(e).size(14.0).color(theme::TEXT_MUTED));
                        if ui
                            .add(egui::Button::new("Retry").corner_radius(CornerRadius::ZERO))
                            .clicked()
                        {
                            app.retry_search();
                        }
                    });
                    return;
                }
                SearchState::Idle if app.cards.is_empty() => {
                    ui.vertical_centered(|ui| {
                        ui.add_space(ui.available_height() * 0.4);
                        ui.label(
                            RichText::new("No wallpapers match these filters.")
                                .size(14.0)
                                .color(theme::TEXT_MUTED),
                        );
                    });
                    return;
                }
                SearchState::LoadingFirst if app.cards.is_empty() => {
                    ui.vertical_centered(|ui| {
                        ui.add_space(ui.available_height() * 0.4);
                        ui.label(
                            RichText::new("Loading...")
                                .size(14.0)
                                .color(theme::TEXT_FAINT),
                        );
                    });
                    return;
                }
                _ => {}
            }

            draw_scroll(app, ui, accent);
        });
}

fn draw_scroll(app: &mut App, ui: &mut egui::Ui, accent: Color32) {
    let avail = ui.available_width();
    let pad = 16.0f32;
    let gutter = 16.0f32;
    let min_five = 5.0 * 260.0 + 4.0 * gutter + 2.0 * pad;
    let cols = if avail >= min_five { 5 } else { 4 };
    let inner_w = (avail - 2.0 * pad - (cols - 1) as f32 * gutter).max(120.0);
    let cell_w = inner_w / cols as f32;
    let cell_h = cell_w * 2.0 / 3.0;
    let row_h = cell_h + gutter;

    let cards = app.cards.len();
    let mut rows = cards.div_ceil(cols);
    let loading_more = matches!(app.search_state, SearchState::LoadingMore);
    if loading_more {
        rows += 1;
    }

    let offset = if app.grid_reset_pending {
        app.grid_reset_pending = false;
        app.grid_scroll = 0.0;
        0.0
    } else {
        app.grid_scroll
    };

    let dim = matches!(app.search_state, SearchState::LoadingFirst);

    app.grid_cols = cols;
    app.grid_row_h = row_h;
    app.grid_viewport_h = ui.available_height();

    let mut clicked_card: Option<(usize, crate::wallhaven::Card)> = None;
    let mut retry_id: Option<String> = None;
    let mut hovered: Option<String> = None;

    app.visible_now.clear();

    let output = egui::ScrollArea::vertical()
        .id_salt("grid")
        .auto_shrink([false, false])
        .vertical_scroll_offset(offset)
        .show_rows(ui, row_h, rows, |ui, range| {
            let range_end = range.end;
            for row in range {
                let (row_rect, _) =
                    ui.allocate_exact_size(Vec2::new(avail - 8.0, row_h), Sense::hover());
                for col in 0..cols {
                    let idx = row * cols + col;
                    let cell_rect = Rect::from_min_size(
                        Pos2::new(
                            row_rect.min.x + pad + col as f32 * (cell_w + gutter),
                            row_rect.min.y,
                        ),
                        Vec2::new(cell_w, cell_h),
                    );
                    if idx >= cards {
                        continue;
                    }
                    let card = app.cards[idx].clone();
                    let id = card.id.clone();
                    app.visible_now.insert(id.clone());

                    let response = ui.interact(
                        cell_rect,
                        ui.id().with(("tile", id.clone())),
                        Sense::click(),
                    );
                    if response.hovered() {
                        hovered = Some(id.clone());
                    }

                    let painter = ui.painter();
                    painter.rect_filled(cell_rect, CornerRadius::ZERO, theme::SURFACE);

                    let texture = app.cache.get(&id);
                    match texture {
                        Some(texture) => {
                            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
                            painter.image(texture.id(), cell_rect, uv, Color32::WHITE);
                        }
                        None => {
                            painter.rect_filled(
                                cell_rect,
                                CornerRadius::ZERO,
                                theme::SURFACE_SUNKEN,
                            );
                            if app.thumb_failed.contains(&id) {
                                painter.text(
                                    cell_rect.center(),
                                    Align2::CENTER_CENTER,
                                    "!",
                                    FontId::monospace(18.0),
                                    theme::TEXT_FAINT,
                                );
                            }
                        }
                    }

                    if response.hovered() {
                        painter.rect(
                            cell_rect,
                            CornerRadius::ZERO,
                            Color32::TRANSPARENT,
                            Stroke::new(1.5_f32, accent),
                            StrokeKind::Inside,
                        );
                    }
                    if app.grid_sel == Some(idx) {
                        painter.rect(
                            cell_rect,
                            CornerRadius::ZERO,
                            Color32::TRANSPARENT,
                            Stroke::new(2.0_f32, accent),
                            StrokeKind::Inside,
                        );
                    }

                    if card.width > 0 {
                        let mut info = format!("{} x {}", card.width, card.height);
                        if card.png {
                            info.push_str("  PNG");
                        }
                        info.push_str("  ");
                        info.push_str(&card.category);
                        painter.text(
                            Pos2::new(cell_rect.left() + 5.0, cell_rect.bottom() - 5.0),
                            Align2::LEFT_BOTTOM,
                            info,
                            FontId::monospace(10.5),
                            theme::TEXT_FAINT,
                        );
                    }

                    if dim {
                        painter.rect_filled(
                            cell_rect,
                            CornerRadius::ZERO,
                            Color32::from_rgba_unmultiplied(26, 24, 23, 130),
                        );
                    }

                    if response.clicked() {
                        if app.thumb_failed.contains(&id) {
                            retry_id = Some(id);
                        } else {
                            clicked_card = Some((idx, card));
                        }
                    }
                }
            }
            if app.has_next && range_end >= rows.saturating_sub(1) {
                app.want_next_page = true;
            }
        });

    app.grid_scroll = output.state.offset.y;
    app.hovered_card = hovered;

    if let Some(id) = retry_id {
        app.retry_thumb(id);
    }
    if let Some((idx, card)) = clicked_card {
        app.grid_sel = Some(idx);
        app.open_detail(card);
    }
    if loading_more {
        app.want_next_page = false;
    }
}
