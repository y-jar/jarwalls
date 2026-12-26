use egui::{
    Align2, Color32, Context, CornerRadius, Id, Key, Order, Pos2, RichText, Sense, Stroke,
    TextEdit, Vec2,
};

use crate::app::App;
use crate::preview_cache::CacheMode;
use crate::settings as settings_mod;
use crate::theme;
use crate::ui::{icon_button, warm_frame, Icon};

pub fn draw(app: &mut App, ctx: &Context) {
    if !app.settings_open {
        return;
    }
    let accent = app.accent();

    if ctx.input(|i| i.key_pressed(Key::Escape))
        || (ctx.input(|i| i.key_pressed(Key::Q)) && ctx.memory(|m| m.focused()).is_none())
    {
        app.settings_open = false;
        app.settings_error = None;
        app.settings_missing = false;
        return;
    }

    egui::Area::new(Id::new("settings-backdrop"))
        .order(Order::Middle)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let (_, response) = ui.allocate_exact_size(ctx.content_rect().size(), Sense::click());
            let _ = response;
        });

    egui::Area::new(Id::new("settings-modal"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            warm_frame(
                theme::SURFACE_RAISED,
                Stroke::new(1.0_f32, theme::LINE_STRONG),
                16,
            )
            .show(ui, |ui| {
                ui.set_min_width(460.0);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("SETTINGS")
                            .size(14.0)
                            .color(theme::TEXT)
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, "close-settings", Icon::Close, accent).clicked() {
                            app.settings_open = false;
                            app.settings_error = None;
                            app.settings_missing = false;
                        }
                    });
                });
                ui.separator();

                ui.label(
                    RichText::new("Download directory")
                        .size(12.0)
                        .color(theme::TEXT_MUTED),
                );
                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut app.settings_path)
                            .frame(false)
                            .desired_width(300.0),
                    );
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Browse").size(12.0))
                                .corner_radius(CornerRadius::ZERO),
                        )
                        .clicked()
                    {
                        app.start_folder_picker();
                    }
                });

                ui.separator();

                ui.label(RichText::new("Cache").size(12.0).color(theme::TEXT_MUTED));
                let (bytes, files) = app.cache_usage();
                ui.label(
                    RichText::new(format!(
                        "wallhavenCache: {} in {files} file(s)",
                        human(bytes)
                    ))
                    .size(11.0)
                    .color(theme::TEXT_FAINT),
                );

                ui.horizontal(|ui| {
                    let mode_btn = |ui: &mut egui::Ui, label: &str, active: bool| {
                        let fill = if active {
                            accent
                        } else {
                            theme::SURFACE_RAISED
                        };
                        let stroke = if active {
                            Stroke::new(1.0_f32, accent)
                        } else {
                            Stroke::new(1.0_f32, theme::LINE)
                        };
                        ui.add(
                            egui::Button::new(RichText::new(label).size(12.0))
                                .fill(fill)
                                .stroke(stroke)
                                .corner_radius(CornerRadius::ZERO),
                        )
                    };
                    if mode_btn(ui, "Size", app.settings.cache_mode == CacheMode::Size).clicked() {
                        app.settings.cache_mode = CacheMode::Size;
                    }
                    if mode_btn(ui, "Count", app.settings.cache_mode == CacheMode::Count).clicked()
                    {
                        app.settings.cache_mode = CacheMode::Count;
                    }
                });

                match app.settings.cache_mode {
                    CacheMode::Size => {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Max size (MiB)")
                                    .size(12.0)
                                    .color(theme::TEXT_MUTED),
                            );
                            ui.add(
                                TextEdit::singleline(&mut app.cache_max_mib)
                                    .frame(false)
                                    .desired_width(80.0),
                            );
                        });
                    }
                    CacheMode::Count => {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("Max files")
                                    .size(12.0)
                                    .color(theme::TEXT_MUTED),
                            );
                            ui.add(
                                TextEdit::singleline(&mut app.cache_max_files_str)
                                    .frame(false)
                                    .desired_width(80.0),
                            );
                        });
                    }
                }

                ui.horizontal(|ui| {
                    if icon_button(ui, "clear-cache", Icon::Trash, accent).clicked() {
                        app.clear_cache();
                    }
                    ui.label(
                        RichText::new("Clear cache")
                            .size(12.0)
                            .color(theme::TEXT_MUTED),
                    );
                });

                ui.separator();

                if let Some(warning) = app.settings_warning.clone() {
                    ui.label(RichText::new(warning).size(11.0).color(theme::TEXT_FAINT));
                }
                if let Some(error) = app.settings_error.clone() {
                    ui.label(
                        RichText::new(error)
                            .size(11.5)
                            .color(Color32::from_rgb(0xE0, 0x6C, 0x5F)),
                    );
                }

                ui.horizontal(|ui| {
                    let reset = egui::Button::new(RichText::new("Reset to default").size(12.0))
                        .corner_radius(CornerRadius::ZERO);
                    if ui.add(reset).clicked() {
                        let defaults = settings_mod::Settings::default_download_dir();
                        app.settings.download_dir = defaults.clone();
                        app.settings_path = defaults.display().to_string();
                        app.settings.cache_mode = CacheMode::Size;
                        app.settings.cache_max_bytes = crate::preview_cache::DEFAULT_MAX_BYTES;
                        app.settings.cache_max_files = crate::preview_cache::DEFAULT_MAX_FILES;
                        app.cache_max_mib =
                            format!("{}", app.settings.cache_max_bytes / (1024 * 1024));
                        app.cache_max_files_str = app.settings.cache_max_files.to_string();
                        app.settings_error = None;
                        app.settings_missing = false;
                    }

                    let cancel = egui::Button::new(RichText::new("Cancel").size(12.0))
                        .corner_radius(CornerRadius::ZERO);
                    if ui.add(cancel).clicked() {
                        app.settings_open = false;
                        app.settings_error = None;
                        app.settings_missing = false;
                    }

                    if app.settings_missing {
                        let create = egui::Button::new(RichText::new("Create and save").size(12.0))
                            .corner_radius(CornerRadius::ZERO);
                        if ui.add(create).clicked() {
                            save_path(app, true);
                        }
                    }

                    let save = egui::Button::new(RichText::new("Save").size(12.0).color(theme::BG))
                        .fill(accent)
                        .stroke(Stroke::new(1.0_f32, accent))
                        .corner_radius(CornerRadius::ZERO);
                    if ui.add(save).clicked() {
                        save_path(app, false);
                    }
                });
            });
        });
}

fn save_path(app: &mut App, create: bool) {
    match settings_mod::normalize_dir(&app.settings_path) {
        Ok(path) => {
            if create {
                if let Err(e) = settings_mod::create_dir(&path) {
                    app.settings_error = Some(e);
                    return;
                }
            }
            if !path.exists() {
                app.settings_error =
                    Some("directory does not exist; press Create and save to create it".into());
                app.settings_missing = true;
                return;
            }
            if let Err(e) = settings_mod::check_dir(&path) {
                app.settings_error = Some(e);
                return;
            }
            let bytes = app
                .cache_max_mib
                .trim()
                .parse::<u64>()
                .ok()
                .and_then(|m| m.checked_mul(1024 * 1024));
            let files = app.cache_max_files_str.trim().parse::<u64>().ok();
            match (bytes, files) {
                (Some(b), Some(f)) if b >= 1 && f >= 1 => {
                    app.settings.cache_max_bytes = b;
                    app.settings.cache_max_files = f;
                }
                _ => {
                    app.settings_error = Some("cache limits must be positive whole numbers".into());
                    return;
                }
            }
            app.settings.download_dir = path;
            match app.settings.save() {
                Ok(()) => {
                    app.settings_open = false;
                    app.settings_error = None;
                    app.settings_missing = false;
                    app.toast("settings saved");
                }
                Err(e) => app.settings_error = Some(e),
            }
        }
        Err(e) => app.settings_error = Some(e),
    }
}

fn human(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GiB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
