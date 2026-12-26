use egui::{
    Align2, Color32, CornerRadius, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui,
    UiBuilder, Vec2,
};

use crate::app::{App, DownloadState};
use crate::filename;
use crate::theme;
use crate::ui::{icon_button, icon_paint, progress, warm_frame, Icon};

pub fn draw(app: &mut App, ctx: &egui::Context) {
    let accent = app.accent();
    egui::CentralPanel::default()
        .frame(warm_frame(theme::BG, Stroke::NONE, 0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if icon_button(ui, "back", Icon::Back, accent).clicked() {
                    app.close_detail();
                }
                if let Some(id) = app.detail_card_id() {
                    ui.label(RichText::new(id).size(13.0).color(theme::TEXT_MUTED));
                }
                let zoom_pct = app
                    .detail
                    .as_ref()
                    .filter(|d| d.zoom > 1.01)
                    .map(|d| (d.zoom * 100.0) as u32);
                if let Some(pct) = zoom_pct {
                    ui.label(
                        RichText::new(format!("{pct}%"))
                            .size(12.0)
                            .color(theme::TEXT_MUTED),
                    );
                }
            });
            ui.separator();

            let avail = ui.available_size();
            let sidebar_w = (avail.x * 0.30).clamp(280.0, 340.0);
            let preview_rect = Rect::from_min_size(
                ui.cursor().min,
                Vec2::new(avail.x - sidebar_w - 12.0, avail.y),
            );
            let sidebar_rect = Rect::from_min_max(
                Pos2::new(preview_rect.right() + 12.0, preview_rect.top()),
                Pos2::new(
                    preview_rect.right() + 12.0 + sidebar_w,
                    preview_rect.bottom(),
                ),
            );

            paint_preview(app, ui, preview_rect, accent);

            let mut sidebar_ui = ui.new_child(
                UiBuilder::new()
                    .max_rect(sidebar_rect)
                    .layout(Layout::top_down(egui::Align::Min)),
            );
            egui::ScrollArea::vertical()
                .id_salt("detail-sidebar")
                .auto_shrink([false, false])
                .show(&mut sidebar_ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 10.0;
                    download_section(app, ui, accent);
                    share_section(app, ui, accent);
                    stats_section(app, ui, accent);
                    tags_section(app, ui, accent);
                });
        });
}

fn paint_preview(app: &mut App, ui: &Ui, rect: Rect, _accent: Color32) {
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::ZERO, theme::PREVIEW_BG);

    let response = ui.interact(rect, ui.id().with("preview-area"), Sense::click_and_drag());
    let scroll = ui.input(|i| i.raw_scroll_delta.y);
    if scroll != 0.0 && ui.rect_contains_pointer(rect) {
        let factor = if scroll > 0.0 { 1.12 } else { 1.0 / 1.12 };
        app.zoom_step(factor);
    }
    if response.dragged() {
        app.pan_by(response.drag_delta());
    }

    let zoom = app.detail.as_ref().map(|d| d.zoom).unwrap_or(1.0);
    let mut pan = app
        .detail
        .as_ref()
        .map(|d| d.pan)
        .unwrap_or(egui::Vec2::ZERO);

    let mut texture = app.detail_preview_texture();
    if texture.is_none() {
        texture = app.detail_thumb_texture();
    }

    match texture {
        Some(texture) => {
            let size = texture.size_vec2();
            let (tw, th) = (size.x.max(1.0), size.y.max(1.0));
            let fit = (rect.width() / tw).min(rect.height() / th);
            let draw_w = tw * fit * zoom;
            let draw_h = th * fit * zoom;

            if draw_w > rect.width() {
                let max_x = draw_w / 2.0 - rect.width() / 2.0 + 40.0;
                pan.x = pan.x.clamp(-max_x, max_x);
            } else {
                pan.x = 0.0;
            }
            if draw_h > rect.height() {
                let max_y = draw_h / 2.0 - rect.height() / 2.0 + 40.0;
                pan.y = pan.y.clamp(-max_y, max_y);
            } else {
                pan.y = 0.0;
            }

            let draw_rect = Rect::from_center_size(rect.center() + pan, Vec2::new(draw_w, draw_h));
            let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
            painter.image(texture.id(), draw_rect, uv, Color32::WHITE);
        }
        None => {
            let message = app
                .detail
                .as_ref()
                .map(|d| {
                    if d.preview_loading {
                        "Loading preview..."
                    } else if let Some(e) = &d.preview_error {
                        e
                    } else {
                        "No preview"
                    }
                })
                .unwrap_or("No preview");
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                message,
                FontId::monospace(13.0),
                theme::TEXT_FAINT,
            );
        }
    }
}

fn section(ui: &mut Ui, icon: Icon, title: &str, _accent: Color32, body: impl FnOnce(&mut Ui)) {
    warm_frame(theme::SURFACE, Stroke::new(1.0_f32, theme::LINE), 12).show(ui, |ui| {
        ui.horizontal(|ui| {
            icon_paint(ui, icon, 13.0, theme::TEXT_FAINT);
            ui.label(
                RichText::new(title)
                    .size(11.0)
                    .color(theme::TEXT_FAINT)
                    .strong(),
            );
            ui.add_space(6.0);
            let (rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width() - 6.0, 1.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, theme::LINE);
        });
        ui.add_space(4.0);
        body(ui);
    });
}

fn download_section(app: &mut App, ui: &mut Ui, accent: Color32) {
    section(ui, Icon::Download, "DOWNLOAD", accent, |ui| {
        let Some(detail) = app.detail.clone() else {
            return;
        };
        let Some(data) = detail.data.clone() else {
            if detail.loading {
                ui.label(
                    RichText::new("Loading metadata...")
                        .size(12.0)
                        .color(theme::TEXT_FAINT),
                );
            } else if let Some(e) = &detail.error {
                ui.label(
                    RichText::new(e.clone())
                        .size(12.0)
                        .color(Color32::from_rgb(0xE0, 0x6C, 0x5F)),
                );
                if ui
                    .add(egui::Button::new("Retry").corner_radius(CornerRadius::ZERO))
                    .clicked()
                {
                    app.retry_detail();
                }
            }
            return;
        };

        let filename = app.planned_filename(&data);
        ui.label(
            RichText::new(filename.clone())
                .size(11.5)
                .color(theme::TEXT_FAINT),
        );
        ui.label(
            RichText::new(app.settings.download_dir.display().to_string())
                .size(11.0)
                .color(theme::TEXT_FAINT),
        );

        let task = app
            .tasks
            .iter()
            .filter(|t| t.wallpaper_id == data.id)
            .max_by_key(|t| t.task_id)
            .cloned();
        match task {
            Some(task) => match &task.state {
                DownloadState::Queued => {
                    ui.label(
                        RichText::new(format!("Queued: {}", task.filename))
                            .size(11.5)
                            .color(theme::TEXT_FAINT),
                    );
                    ui.label(
                        RichText::new(task.dir.display().to_string())
                            .size(11.0)
                            .color(theme::TEXT_FAINT),
                    );
                    if ui
                        .add(egui::Button::new("Cancel").corner_radius(CornerRadius::ZERO))
                        .clicked()
                    {
                        app.cancel_task(task.task_id);
                    }
                }
                DownloadState::Active { done, total } => {
                    ui.label(
                        RichText::new(format!("{} -> {}", task.filename, task.dir.display()))
                            .size(11.0)
                            .color(theme::TEXT_FAINT),
                    );
                    let done = *done;
                    let total = *total;
                    let frac = match total {
                        Some(t) if t > 0 => done as f32 / t as f32,
                        _ => 0.0,
                    };
                    progress(ui, frac, accent);
                    ui.label(
                        RichText::new(format!(
                            "{} of {}",
                            human_size(done),
                            total.map(human_size).unwrap_or_else(|| "?".into())
                        ))
                        .size(11.0)
                        .color(theme::TEXT_MUTED),
                    );
                    if ui
                        .add(egui::Button::new("Cancel").corner_radius(CornerRadius::ZERO))
                        .clicked()
                    {
                        app.cancel_task(task.task_id);
                    }
                }
                DownloadState::Done(path) => {
                    ui.label(
                        RichText::new(format!("Saved: {}", path.display()))
                            .size(11.0)
                            .color(theme::TEXT_MUTED),
                    );
                    if ui
                        .add(egui::Button::new("Download again").corner_radius(CornerRadius::ZERO))
                        .clicked()
                    {
                        app.start_download();
                    }
                }
                DownloadState::Failed(e) => {
                    ui.label(
                        RichText::new(e.clone())
                            .size(11.0)
                            .color(Color32::from_rgb(0xE0, 0x6C, 0x5F)),
                    );
                    if ui
                        .add(egui::Button::new("Retry").corner_radius(CornerRadius::ZERO))
                        .clicked()
                    {
                        app.start_download();
                    }
                }
                DownloadState::Cancelled => {
                    ui.label(
                        RichText::new("Cancelled")
                            .size(12.0)
                            .color(theme::TEXT_FAINT),
                    );
                    if ui
                        .add(egui::Button::new("Download").corner_radius(CornerRadius::ZERO))
                        .clicked()
                    {
                        app.start_download();
                    }
                }
            },
            None => {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Download").color(theme::BG))
                            .fill(accent)
                            .stroke(Stroke::new(1.0_f32, accent))
                            .corner_radius(CornerRadius::ZERO),
                    )
                    .clicked()
                {
                    app.start_download();
                }
            }
        }

        ui.horizontal(|ui| {
            if icon_button(ui, "refresh-preview", Icon::Refresh, accent).clicked() {
                app.refresh_wallpaper();
            }
            ui.label(
                RichText::new("Refresh preview")
                    .size(12.0)
                    .color(theme::TEXT_MUTED),
            );
        });
    });
}

fn share_section(app: &mut App, ui: &mut Ui, accent: Color32) {
    section(ui, Icon::Share, "SHARE", accent, |ui| {
        let Some(detail) = app.detail.clone() else {
            return;
        };
        let Some(data) = detail.data.clone() else {
            ui.label(
                RichText::new("Metadata still loading")
                    .size(11.5)
                    .color(theme::TEXT_FAINT),
            );
            return;
        };
        let page = detail.card.page_url();
        let image = data.original_url.clone();
        let filename = app.planned_filename(&data);

        let actions = [
            ("Copy page link", page.clone()),
            ("Copy image link", image.clone()),
            (
                "Copy wget command",
                crate::shell::wget_command(&image, &filename),
            ),
            (
                "Copy curl command",
                crate::shell::curl_command(&image, &filename),
            ),
        ];
        for (label, text) in actions {
            ui.horizontal(|ui| {
                icon_paint(ui, Icon::Copy, 12.0, theme::TEXT_FAINT);
                let clicked = ui
                    .add(
                        egui::Button::new(RichText::new(label).size(12.0))
                            .corner_radius(CornerRadius::ZERO),
                    )
                    .clicked();
                if clicked {
                    app.copy(&text);
                }
            });
        }
        if let Some(source) = data.source_url.clone() {
            ui.horizontal(|ui| {
                if icon_button(ui, "source", Icon::External, accent).clicked() {
                    app.copy(&source);
                }
                ui.add(
                    egui::Label::new(RichText::new(source).size(10.5).color(theme::TEXT_FAINT))
                        .truncate(),
                );
            });
        }
    });
}

fn stats_section(app: &mut App, ui: &mut Ui, accent: Color32) {
    section(ui, Icon::Stats, "STATS", accent, |ui| {
        let Some(detail) = app.detail.clone() else {
            return;
        };
        let Some(data) = detail.data.clone() else {
            ui.label(
                RichText::new("Metadata still loading")
                    .size(11.5)
                    .color(theme::TEXT_FAINT),
            );
            return;
        };
        let ratio = if data.height > 0 {
            format!("{:.2}:1", data.width as f32 / data.height as f32)
        } else {
            "?".to_string()
        };
        let artist =
            filename::artist_from_tags(&data.tags).unwrap_or_else(|| "unknown".to_string());
        let uploaded = data
            .uploaded
            .as_deref()
            .map(|u| format!("{} UTC", u.replace('T', " ").replace("+00:00", "")))
            .unwrap_or_else(|| "?".to_string());

        egui::Grid::new("stats-grid")
            .num_columns(2)
            .spacing([12.0, 5.0])
            .show(ui, |ui| {
                let row = |ui: &mut Ui, key: &str, value: String| {
                    ui.label(RichText::new(key).size(11.0).color(theme::TEXT_FAINT));
                    ui.label(RichText::new(value).size(11.5).color(theme::TEXT));
                    ui.end_row();
                };
                row(
                    ui,
                    "Resolution",
                    format!("{} x {}", data.width, data.height),
                );
                row(ui, "Ratio", ratio);
                row(ui, "Format", data.format.clone());
                row(ui, "Size", data.size_text.clone());
                row(ui, "Category", data.category.clone());
                row(ui, "Purity", data.purity.clone());
                row(ui, "Uploaded", uploaded);
                row(ui, "Uploader", data.uploader.clone());
                row(ui, "Artist", artist);
                row(ui, "Views", data.views.clone());
                row(ui, "Favorites", data.favorites.clone());
            });
    });
}

fn tags_section(app: &mut App, ui: &mut Ui, accent: Color32) {
    let tags = app
        .detail
        .as_ref()
        .and_then(|d| d.data.as_ref())
        .map(|d| d.tags.clone());
    let Some(tags) = tags else {
        return;
    };
    section(ui, Icon::Search, "TAGS", accent, |ui| {
        ui.horizontal_wrapped(|ui| {
            for tag in tags {
                crate::ui::chip(ui, &tag.name, false, accent);
            }
        });
    });
}

fn human_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
