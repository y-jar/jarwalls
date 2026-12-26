use egui::{
    Align2, Area, Color32, Context, CornerRadius, FontId, Id, Key, Order, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};

use crate::app::{App, SearchState};
use crate::theme;
use crate::ui::{chip, icon_paint, warm_frame, Icon};
use crate::wallhaven::{Filter, FilterKind, ResolutionFilter};

fn format_count(n: u64) -> String {
    let s = n.to_string();
    let len = s.len();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn draw(app: &mut App, ctx: &Context) {
    if ctx.input(|i| i.key_pressed(Key::Escape)) && app.res_popover_open {
        app.res_popover_open = false;
    }

    let accent = app.accent();
    egui::TopBottomPanel::top("topbar")
        .frame(warm_frame(theme::BG, Stroke::new(1.0_f32, theme::LINE), 8))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(28.0, 28.0), Sense::click());
                if let Some(texture) = app.logo_texture(response.hovered()) {
                    let uv = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
                    ui.painter()
                        .image(texture.id(), rect.shrink(3.0), uv, Color32::WHITE);
                }
                let response = response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("Settings");
                if response.clicked() {
                    app.open_settings();
                }

                let (used, remaining, reset) = app.request_status();
                let low = remaining <= 8;
                let pip_color = if used == 0 {
                    theme::TEXT_FAINT
                } else if low {
                    theme::ACCENT_FALLBACK
                } else {
                    accent
                };
                let text_color = if low {
                    theme::ACCENT_FALLBACK
                } else {
                    theme::TEXT_FAINT
                };
                let (gauge_rect, gauge_resp) =
                    ui.allocate_exact_size(Vec2::new(96.0, 30.0), Sense::hover());
                let painter = ui.painter();
                painter.rect_stroke(
                    gauge_rect,
                    CornerRadius::ZERO,
                    Stroke::new(1.0_f32, theme::LINE),
                    StrokeKind::Inside,
                );
                let pips = 8usize;
                let seg_gap = 2.0_f32;
                let seg_w =
                    (gauge_rect.width() - 8.0 - (pips as f32 - 1.0) * seg_gap) / pips as f32;
                let filled = ((used as f32 / crate::jobs::REQUEST_CAP as f32) * pips as f32)
                    .round() as usize;
                for i in 0..pips {
                    let x = gauge_rect.left() + 4.0 + i as f32 * (seg_w + seg_gap);
                    let seg = Rect::from_min_size(
                        Pos2::new(x, gauge_rect.top() + 4.0),
                        Vec2::new(seg_w, 6.0),
                    );
                    let fill = if i < filled {
                        pip_color
                    } else {
                        theme::SURFACE_SUNKEN
                    };
                    painter.rect_filled(seg, CornerRadius::ZERO, fill);
                }
                painter.text(
                    Pos2::new(gauge_rect.left() + 4.0, gauge_rect.bottom() - 3.0),
                    Align2::LEFT_BOTTOM,
                    format!("{remaining} left · {reset}s"),
                    FontId::monospace(9.5),
                    text_color,
                );
                let _ = gauge_resp.on_hover_ui(|ui| {
                    warm_frame(
                        theme::SURFACE_RAISED,
                        Stroke::new(1.0_f32, theme::LINE_STRONG),
                        10,
                    )
                    .show(ui, |ui| {
                        ui.set_max_width(330.0);
                        ui.label(
                            RichText::new("REQUEST BUDGET")
                                .size(11.0)
                                .color(theme::TEXT)
                                .strong(),
                        );
                        for line in [
                            format!(
                                "{used} of {} requests used this minute (site limit: 45).",
                                crate::jobs::REQUEST_CAP
                            ),
                            "Counted: search pages, detail lookups, tag counts, typing suggestions (wallhaven.cc).".into(),
                            "Not counted: thumbnails, previews, and downloads (other hosts).".into(),
                            "Tag usage counts are cached for 7 days, so repeats cost nothing.".into(),
                            "On a rare 429 the app waits and retries. The counter resets each minute.".into(),
                        ] {
                            ui.label(RichText::new(line).size(11.0).color(theme::TEXT_MUTED));
                        }
                    });
                });

                let showcase_button = ui.add(
                    egui::Button::new(RichText::new("Showcase").size(13.0))
                        .corner_radius(CornerRadius::ZERO),
                );
                if showcase_button.clicked() {
                    app.open_showcase();
                }

                let res_button = ui.add(
                    egui::Button::new(RichText::new("Resolution").size(13.0))
                        .corner_radius(CornerRadius::ZERO),
                );
                app.res_button_rect = Some(res_button.rect);
                if res_button.clicked() {
                    app.res_popover_open = !app.res_popover_open;
                }

                let enter_pressed = ui.input(|i| i.key_pressed(Key::Enter));
                let was_focused = app.search_focused;
                let mut focus = false;
                let search_response =
                    warm_frame(theme::SURFACE_SUNKEN, Stroke::new(1.0_f32, theme::LINE), 4)
                        .show(ui, |ui| {
                            ui.set_min_width(120.0);
                            ui.horizontal(|ui| {
                                icon_paint(ui, Icon::Search, 15.0, theme::TEXT_FAINT);
                                let resp = ui.add(
                                    TextEdit::singleline(&mut app.search_text)
                                        .hint_text("Filter by tag, * for wildcard, - to exclude")
                                        .frame(false)
                                        .desired_width(ui.available_width()),
                                );
                                if app.focus_search_requested {
                                    resp.request_focus();
                                    app.focus_search_requested = false;
                                }
                                focus = resp.has_focus();
                                resp
                            })
                            .inner
                        })
                        .inner;
                app.search_rect = Some(search_response.rect);
                app.search_focused = focus;

                if was_focused || focus {
                    let enter = enter_pressed;
                    if app.suggestions_open {
                        let down = ui.input(|i| i.key_pressed(Key::ArrowDown));
                        let up = ui.input(|i| i.key_pressed(Key::ArrowUp));
                        if down && !app.suggestions.is_empty() {
                            app.suggestion_index =
                                (app.suggestion_index + 1) % app.suggestions.len();
                        }
                        if up && !app.suggestions.is_empty() {
                            app.suggestion_index = app
                                .suggestion_index
                                .checked_sub(1)
                                .unwrap_or(app.suggestions.len() - 1);
                        }
                        if enter {
                            app.accept_search_input();
                        }
                        if ui.input(|i| i.key_pressed(Key::Escape)) {
                            app.suggestions_open = false;
                            app.suggestions.clear();
                        }
                    } else if enter {
                        app.accept_search_input();
                    } else if ui.input(|i| i.key_pressed(Key::Escape)) {
                        app.search_text.clear();
                    }
                }
            });

            if !app.filters.is_empty() || app.resolution.is_some() {
                ui.horizontal_wrapped(|ui| {
                    let mut toggle: Option<usize> = None;
                    let mut remove: Option<usize> = None;
                    for (i, filter) in app.filters.iter().enumerate() {
                        let response = chip(ui, &filter.label(), filter.exclude, accent);
                        if response.clicked() {
                            toggle = Some(i);
                        }
                        let x = ui.add(
                            egui::Button::new("x")
                                .min_size(Vec2::splat(18.0))
                                .corner_radius(CornerRadius::ZERO),
                        );
                        if x.clicked() {
                            remove = Some(i);
                        }
                    }
                    if let Some(resolution) = app.resolution {
                        let label = resolution.label();
                        let response = chip(ui, &label, false, accent);
                        if response.clicked() {
                            app.res_popover_open = true;
                        }
                        if ui
                            .add(
                                egui::Button::new("x")
                                    .min_size(Vec2::splat(18.0))
                                    .corner_radius(CornerRadius::ZERO),
                            )
                            .clicked()
                        {
                            app.set_resolution(None);
                        }
                    }
                    if let Some(i) = remove {
                        app.remove_filter(i);
                    } else if let Some(i) = toggle {
                        app.toggle_filter(i);
                    }
                });
            }

            ui.horizontal(|ui| match &app.search_state {
                SearchState::Idle => {
                    ui.label(
                        RichText::new(format!("{} wallpapers", format_count(app.total)))
                            .size(12.0)
                            .color(theme::TEXT_FAINT),
                    );
                    if app.random_mode {
                        ui.label(
                            RichText::new("random order")
                                .size(12.0)
                                .color(accent),
                        );
                    }
                }
                SearchState::LoadingFirst => {
                    ui.label(
                        RichText::new("Loading...")
                            .size(12.0)
                            .color(theme::TEXT_FAINT),
                    );
                }
                SearchState::LoadingMore => {
                    ui.label(
                        RichText::new("Loading more...")
                            .size(12.0)
                            .color(theme::TEXT_FAINT),
                    );
                }
                SearchState::ErrorFirst(e) => {
                    ui.label(
                        RichText::new(e.clone())
                            .size(12.0)
                            .color(Color32::from_rgb(0xE0, 0x6C, 0x5F)),
                    );
                    if ui
                        .add(egui::Button::new("Retry").corner_radius(CornerRadius::ZERO))
                        .clicked()
                    {
                        app.retry_search();
                    }
                }
                SearchState::ErrorMore(e) => {
                    ui.label(
                        RichText::new(e.clone())
                            .size(12.0)
                            .color(Color32::from_rgb(0xE0, 0x6C, 0x5F)),
                    );
                    if ui
                        .add(egui::Button::new("Retry").corner_radius(CornerRadius::ZERO))
                        .clicked()
                    {
                        app.retry_search();
                    }
                }
            });
        });

    draw_suggestions(app, ctx, accent);
    draw_resolution_popover(app, ctx, accent);
}

fn draw_suggestions(app: &mut App, ctx: &Context, accent: Color32) {
    if !app.suggestions_open || app.suggestions.is_empty() {
        return;
    }
    let Some(base) = app.search_rect else {
        return;
    };
    let pos = base.left_bottom() + Vec2::new(0.0, 2.0);
    let mut selected: Option<String> = None;
    Area::new(Id::new("suggestions"))
        .order(Order::Foreground)
        .interactable(false)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            warm_frame(
                theme::SURFACE_RAISED,
                Stroke::new(1.0_f32, theme::LINE_STRONG),
                4,
            )
            .show(ui, |ui| {
                for (i, suggestion) in app.suggestions.iter().enumerate() {
                    let color = if i == app.suggestion_index {
                        accent
                    } else {
                        theme::TEXT_MUTED
                    };
                    let resp = ui.add(
                        egui::Button::new(RichText::new(&suggestion.name).size(13.0).color(color))
                            .frame(false)
                            .min_size(Vec2::new(260.0, 22.0)),
                    );
                    if resp.clicked() {
                        selected = Some(suggestion.name.clone());
                    }
                }
            });
        });
    if let Some(name) = selected {
        app.add_filter(Filter {
            kind: FilterKind::Tag,
            value: name,
            exclude: false,
        });
        app.search_text.clear();
        app.suggestions.clear();
        app.suggestions_open = false;
    }
}

fn draw_resolution_popover(app: &mut App, ctx: &Context, _accent: Color32) {
    if !app.res_popover_open {
        return;
    }
    let fallback = app
        .search_rect
        .map(|r| r.left_bottom() + Vec2::new(0.0, 2.0))
        .unwrap_or_default();
    let pos = app
        .res_button_rect
        .map(|r| r.left_bottom() + Vec2::new(0.0, 2.0))
        .unwrap_or(fallback);
    let mut close = false;
    Area::new(Id::new("respop"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            warm_frame(
                theme::SURFACE_RAISED,
                Stroke::new(1.0_f32, theme::LINE_STRONG),
                10,
            )
            .show(ui, |ui| {
                ui.label(RichText::new("Resolution").size(13.0).color(theme::TEXT));
                ui.separator();

                let button = |ui: &mut Ui, text: &str| {
                    ui.add(
                        egui::Button::new(RichText::new(text).size(13.0))
                            .corner_radius(CornerRadius::ZERO),
                    )
                };

                if button(ui, "Any").clicked() {
                    app.set_resolution(None);
                    close = true;
                }

                if let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) {
                    let w = monitor.x.round().max(1.0) as u32;
                    let h = monitor.y.round().max(1.0) as u32;
                    if button(ui, &format!("Fits my display (>= {w}x{h})")).clicked() {
                        app.set_resolution(Some(ResolutionFilter {
                            width: w,
                            height: h,
                            exact: false,
                        }));
                        close = true;
                    }
                }

                let presets = [
                    ("1080p", 1920, 1080),
                    ("1440p", 2560, 1440),
                    ("4K", 3840, 2160),
                ];
                for (label, w, h) in presets {
                    if button(ui, &format!("{label} (>= {w}x{h})")).clicked() {
                        app.set_resolution(Some(ResolutionFilter {
                            width: w,
                            height: h,
                            exact: false,
                        }));
                        close = true;
                    }
                }

                ui.separator();
                ui.label(RichText::new("Custom").size(12.0).color(theme::TEXT_FAINT));
                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut app.custom_w)
                            .hint_text("width")
                            .desired_width(64.0)
                            .frame(false),
                    );
                    ui.label("x");
                    ui.add(
                        TextEdit::singleline(&mut app.custom_h)
                            .hint_text("height")
                            .desired_width(64.0)
                            .frame(false),
                    );
                });
                ui.horizontal(|ui| {
                    ui.radio_value(&mut app.custom_exact, false, "At least");
                    ui.radio_value(&mut app.custom_exact, true, "Exactly");
                });
                if let Some(err) = &app.custom_error {
                    ui.label(
                        RichText::new(err)
                            .size(12.0)
                            .color(Color32::from_rgb(0xE0, 0x6C, 0x5F)),
                    );
                }
                if button(ui, "Apply").clicked() {
                    let w = app.custom_w.trim().parse::<u32>().ok();
                    let h = app.custom_h.trim().parse::<u32>().ok();
                    match (w, h) {
                        (Some(w), Some(h))
                            if (1..=30000).contains(&w) && (1..=30000).contains(&h) =>
                        {
                            app.set_resolution(Some(ResolutionFilter {
                                width: w,
                                height: h,
                                exact: app.custom_exact,
                            }));
                            app.custom_error = None;
                            close = true;
                        }
                        _ => {
                            app.custom_error =
                                Some("width and height must be numbers from 1 to 30000".into());
                        }
                    }
                }
            });
        });
    if close {
        app.res_popover_open = false;
    }
}
