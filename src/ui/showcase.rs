use egui::{
    Align2, Color32, Context, CornerRadius, Id, Order, Pos2, Rect, RichText, Sense, Stroke,
    StrokeKind, Vec2,
};

use crate::app::{App, ShowcaseLayout};
use crate::theme;
use crate::ui::{icon_button, warm_frame, Icon};

enum Action {
    Source,
    Open,
    Folder,
    CopyPath,
    Remove,
    ConfirmRemove,
}

fn ease(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

fn lerp_rect(a: Rect, b: Rect, t: f32) -> Rect {
    let t = ease(t.clamp(0.0, 1.0));
    Rect::from_min_max(a.min.lerp(b.min, t), a.max.lerp(b.max, t))
}

fn film_rect(pad: f32, gap: f32, cell_w: f32, i: usize, pan_x: f32, vp: Rect) -> Rect {
    let y = vp.top() + 8.0;
    Rect::from_min_size(
        Pos2::new(vp.left() + pad + i as f32 * (cell_w + gap) + pan_x, y),
        Vec2::new(cell_w, (vp.height() - 16.0).max(60.0)),
    )
}

struct GridMetrics {
    pad: f32,
    gap: f32,
    cell_w: f32,
    cell_h: f32,
    cols: usize,
}

fn grid_rect(m: &GridMetrics, i: usize, pan_y: f32, vp: Rect) -> Rect {
    let row = i / m.cols;
    let col = i % m.cols;
    let y = vp.top() + 8.0 + row as f32 * (m.cell_h + m.gap) + pan_y;
    Rect::from_min_size(
        Pos2::new(vp.left() + m.pad + col as f32 * (m.cell_w + m.gap), y),
        Vec2::new(m.cell_w, m.cell_h),
    )
}

pub fn draw(app: &mut App, ctx: &Context) {
    let accent = app.accent();
    egui::CentralPanel::default()
        .frame(warm_frame(theme::BG, Stroke::NONE, 0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if icon_button(ui, "showcase-back", Icon::Back, accent).clicked() {
                    app.close_showcase();
                }
                ui.label(RichText::new("Showcase").size(14.0).color(theme::TEXT).strong());
                if let Some(s) = app.showcase.as_ref() {
                    ui.label(
                        RichText::new(format!("{} wallpapers", s.files.len()))
                            .size(12.0)
                            .color(theme::TEXT_FAINT),
                    );
                    let layout = match s.layout {
                        ShowcaseLayout::Filmstrip => "film",
                        ShowcaseLayout::Grid => "grid",
                    };
                    ui.label(
                        RichText::new(layout)
                            .size(12.0)
                            .color(theme::TEXT_MUTED),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("tab toggles layout - drag or hjkl to pan - right-click for actions - q back")
                            .size(11.0)
                            .color(theme::TEXT_FAINT),
                    );
                });
            });
            ui.separator();

            if app
                .showcase
                .as_ref()
                .map(|s| s.files.is_empty())
                .unwrap_or(true)
            {
                ui.vertical_centered(|ui| {
                    ui.add_space(ui.available_height() * 0.4);
                    ui.label(
                        RichText::new("No wallpapers with -by- in the download directory yet.")
                            .size(14.0)
                            .color(theme::TEXT_MUTED),
                    );
                    ui.label(
                        RichText::new("Download a wallpaper, then press r to rescan.")
                            .size(12.0)
                            .color(theme::TEXT_FAINT),
                    );
                });
                return;
            }

            let vp = ui.available_rect_before_wrap();
            let vw = vp.width().max(60.0);
            let vh = vp.height().max(60.0);
            let pad = 16.0_f32;
            let gap = 12.0_f32;
            let film_cell_w = vh * 1.6;
            let grid_cell_h = vh / 2.2;
            let grid_cell_w = (grid_cell_h * 1.6).min((vw - 2.0 * pad).max(60.0));
            let cols = ((vw - 2.0 * pad + gap) / (grid_cell_w + gap))
                .floor()
                .max(1.0) as usize;
            let grid_metrics = GridMetrics {
                pad,
                gap,
                cell_w: grid_cell_w,
                cell_h: grid_cell_h,
                cols,
            };

            let canvas_response =
                ui.interact(vp, Id::new("showcase-canvas"), Sense::click_and_drag());

            {
                let Some(s) = app.showcase.as_mut() else {
                    return;
                };
                let n = s.files.len();
                s.film_cell_w = film_cell_w;
                s.film_pad = pad;
                s.film_gap = gap;
                s.grid_cell_h = grid_cell_h;
                s.grid_cols = cols;
                s.grid_pad = pad;
                s.grid_gap = gap;
                s.viewport = vp;

                let film_total = pad * 2.0 + n as f32 * (film_cell_w + gap) - gap;
                let min_x = -(film_total - vw).max(0.0);
                let rows = n.div_ceil(cols);
                let grid_total = rows as f32 * (grid_cell_h + gap) - gap + 16.0;
                let min_y = -(grid_total - vh).max(0.0);

                let settled = s.anim >= 1.0;
                if settled && canvas_response.dragged() {
                    let d = canvas_response.drag_delta();
                    match s.layout {
                        ShowcaseLayout::Filmstrip => {
                            s.pan_x = (s.pan_x + d.x).clamp(min_x, 0.0);
                            s.target_x = s.pan_x;
                        }
                        ShowcaseLayout::Grid => {
                            s.pan_y = (s.pan_y + d.y).clamp(min_y, 0.0);
                            s.target_y = s.pan_y;
                        }
                    }
                }

                let pointer = ui.input(|i| i.pointer.interact_pos());
                let hover = ui.input(|i| i.pointer.hover_pos());
                let primary = canvas_response.clicked();
                let secondary = canvas_response.secondary_clicked();

                let painter = ui.painter().with_clip_rect(vp);
                painter.rect_filled(vp, CornerRadius::ZERO, theme::BG);

                s.visible.clear();
                let mut hovered_any = false;
                for i in 0..n {
                    let to_rect = match s.layout {
                        ShowcaseLayout::Filmstrip => {
                            film_rect(pad, gap, film_cell_w, i, s.pan_x, vp)
                        }
                        ShowcaseLayout::Grid => grid_rect(&grid_metrics, i, s.pan_y, vp),
                    };
                    let rect = if settled {
                        to_rect
                    } else {
                        let from_rect = match s.anim_from {
                            ShowcaseLayout::Filmstrip => {
                                film_rect(pad, gap, film_cell_w, i, s.pan_x_from, vp)
                            }
                            ShowcaseLayout::Grid => {
                                grid_rect(&grid_metrics, i, s.pan_y_from, vp)
                            }
                        };
                        lerp_rect(from_rect, to_rect, s.anim)
                    };

                    let key = s.files[i].name.clone();
                    let failed = s.failed.contains(&key);
                    let texture = s.textures.get(&key);
                    let cell_accent = s.accents.get(&key).unwrap_or(accent);

                    painter.rect_filled(rect, CornerRadius::ZERO, theme::PREVIEW_BG);
                    match texture {
                        Some(texture) => {
                            let size = texture.size_vec2();
                            let (tw, th) = (size.x.max(1.0), size.y.max(1.0));
                            let fit = (rect.width() / tw).min(rect.height() / th);
                            let draw = Rect::from_center_size(
                                rect.center(),
                                Vec2::new(tw * fit, th * fit),
                            );
                            let uv = Rect::from_min_max(
                                Pos2::new(0.0, 0.0),
                                Pos2::new(1.0, 1.0),
                            );
                            painter.image(texture.id(), draw, uv, Color32::WHITE);
                        }
                        None => {
                            if failed {
                                painter.text(
                                    rect.center(),
                                    Align2::CENTER_CENTER,
                                    "!",
                                    egui::FontId::monospace(18.0),
                                    theme::TEXT_FAINT,
                                );
                            } else {
                                painter.text(
                                    rect.center(),
                                    Align2::CENTER_CENTER,
                                    "Loading...",
                                    egui::FontId::monospace(12.0),
                                    theme::TEXT_FAINT,
                                );
                            }
                        }
                    }

                    let hovered = hover.map(|p| rect.contains(p)).unwrap_or(false);
                    if hovered && settled {
                        s.hovered_key = Some(key.clone());
                        hovered_any = true;
                    }
                    let selected = settled
                        && s.layout == ShowcaseLayout::Grid
                        && s.grid_sel == Some(i);
                    if hovered || selected {
                        let width = if selected { 2.0_f32 } else { 1.5_f32 };
                        painter.rect(
                            rect,
                            CornerRadius::ZERO,
                            Color32::TRANSPARENT,
                            Stroke::new(width, cell_accent),
                            StrokeKind::Inside,
                        );
                    }
                    if settled
                        && s.layout == ShowcaseLayout::Filmstrip
                        && s.anchor == Some(i)
                    {
                        painter.line_segment(
                            [
                                Pos2::new(rect.left(), rect.bottom() - 1.0),
                                Pos2::new(rect.right(), rect.bottom() - 1.0),
                            ],
                            Stroke::new(2.0_f32, cell_accent),
                        );
                    }

                    let artist = crate::showcase::artist_from_filename(&s.files[i].name)
                        .unwrap_or_else(|| "unknown".to_string());
                    let sourcable = s.files[i].meta.is_some();
                    painter.text(
                        Pos2::new(rect.left() + 6.0, rect.bottom() - 22.0),
                        Align2::LEFT_BOTTOM,
                        &s.files[i].name,
                        egui::FontId::monospace(11.0),
                        theme::TEXT,
                    );
                    let mut job = egui::text::LayoutJob::default();
                    job.append(
                        &format!("by {artist}"),
                        0.0,
                        egui::TextFormat {
                            font_id: egui::FontId::monospace(10.5),
                            color: if sourcable {
                                cell_accent
                            } else {
                                theme::TEXT_FAINT
                            },
                            underline: if sourcable {
                                egui::Stroke::new(1.0_f32, cell_accent)
                            } else {
                                egui::Stroke::NONE
                            },
                            ..Default::default()
                        },
                    );
                    let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
                    let galley_pos = Pos2::new(
                        rect.left() + 6.0,
                        rect.bottom() - 6.0 - galley.size().y,
                    );
                    painter.galley(galley_pos, galley, theme::TEXT_FAINT);

                    if secondary {
                        if let Some(pos) = pointer {
                            if rect.contains(pos) {
                                s.ctx_menu = Some((key.clone(), pos));
                                s.ctx_confirm = None;
                            }
                        }
                    } else if primary && settled {
                        if let Some(pos) = pointer {
                            if rect.contains(pos) {
                                match s.layout {
                                    ShowcaseLayout::Filmstrip => s.anchor = Some(i),
                                    ShowcaseLayout::Grid => s.grid_sel = Some(i),
                                }
                            }
                        }
                    }

                    let on_screen = if settled {
                        rect.intersects(vp)
                    } else {
                        rect.intersects(vp)
                            || match s.anim_from {
                                ShowcaseLayout::Filmstrip => {
                                    film_rect(pad, gap, film_cell_w, i, s.pan_x_from, vp)
                                        .intersects(vp)
                                }
                                ShowcaseLayout::Grid => grid_rect(
                                    &grid_metrics,
                                    i,
                                    s.pan_y_from,
                                    vp,
                                )
                                .intersects(vp)
                            }
                    };
                    if on_screen {
                        s.visible.insert(key);
                    }
                }

                if !hovered_any {
                    s.hovered_key = None;
                }

                if settled && s.layout == ShowcaseLayout::Filmstrip && n > 0 {
                    let nearest = ((vw / 2.0 - s.pan_x - pad - film_cell_w / 2.0)
                        / (film_cell_w + gap))
                        .round()
                        .clamp(0.0, (n - 1) as f32)
                        as usize;
                    s.anchor = Some(nearest);
                }
            }
        });

    draw_menu(app, ctx, accent);
}

fn draw_menu(app: &mut App, ctx: &Context, _accent: Color32) {
    let Some((key, pos)) = app.showcase.as_ref().and_then(|s| s.ctx_menu.clone()) else {
        return;
    };
    let mut close = false;
    egui::Area::new(Id::new("showcase-menu-backdrop"))
        .order(Order::Middle)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let (_, response) = ui.allocate_exact_size(ctx.content_rect().size(), Sense::click());
            if response.clicked() {
                close = true;
            }
        });

    let entry = app.showcase_entry(&key);
    let has_source = entry.as_ref().and_then(|e| e.meta.as_ref()).is_some();
    let path_str = entry
        .as_ref()
        .map(|e| e.path.display().to_string())
        .unwrap_or_default();
    let confirm = app.showcase.as_ref().and_then(|s| s.ctx_confirm.clone());

    let mut action: Option<Action> = None;
    egui::Area::new(Id::new("showcase-menu"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            warm_frame(
                theme::SURFACE_RAISED,
                Stroke::new(1.0_f32, theme::LINE_STRONG),
                8,
            )
            .show(ui, |ui| {
                let button = |ui: &mut egui::Ui, label: &str, enabled: bool| -> bool {
                    let b = egui::Button::new(RichText::new(label).size(12.0))
                        .corner_radius(CornerRadius::ZERO);
                    if enabled {
                        ui.add(b).clicked()
                    } else {
                        ui.add_enabled(false, b).clicked()
                    }
                };
                if button(ui, "View source", has_source) {
                    action = Some(Action::Source);
                }
                if button(ui, "Open in editor", true) {
                    action = Some(Action::Open);
                }
                if button(ui, "Open folder", true) {
                    action = Some(Action::Folder);
                }
                if button(ui, "Copy path", true) {
                    action = Some(Action::CopyPath);
                }
                ui.separator();
                if confirm.as_deref() == Some(key.as_str()) {
                    if button(ui, "Confirm remove", true) {
                        action = Some(Action::Remove);
                    }
                } else if button(ui, "Remove", true) {
                    action = Some(Action::ConfirmRemove);
                }
            });
        });

    if close {
        if let Some(s) = app.showcase.as_mut() {
            s.ctx_menu = None;
            s.ctx_confirm = None;
        }
        return;
    }

    match action {
        Some(Action::Source) => app.showcase_view_source(&key),
        Some(Action::Open) => app.showcase_open_file(&key),
        Some(Action::Folder) => app.showcase_open_folder(),
        Some(Action::CopyPath) => app.copy(&path_str),
        Some(Action::Remove) => app.showcase_remove(&key),
        Some(Action::ConfirmRemove) => {
            if let Some(s) = app.showcase.as_mut() {
                s.ctx_confirm = Some(key.clone());
            }
            app.toast("click Remove again to confirm");
        }
        None => {}
    }
}
