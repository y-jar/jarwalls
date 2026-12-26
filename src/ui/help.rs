use egui::{Align2, Color32, Context, Id, Order, Pos2, RichText, Sense, Stroke, Vec2};

use crate::theme;
use crate::ui::{icon_button, warm_frame, Icon};

const ROWS: &[(&str, &str, &str, &str)] = &[
    (
        "h j k l",
        "move the tile selection",
        "pan the zoomed preview",
        "prev/next image or move selection",
    ),
    ("Enter", "focus the search input", "", ""),
    ("/", "focus the search input", "", ""),
    ("Space", "open the selected tile", "", ""),
    ("g / G", "jump to top / bottom", "", "jump to start / end"),
    ("s", "open the showcase", "", ""),
    ("d", "", "download", ""),
    (
        "r",
        "toggle random order",
        "refresh the preview",
        "rescan the folder",
    ),
    ("c", "copy page link of the selection", "copy page link", ""),
    ("q", "close the app", "back to the grid", "back to the grid"),
    ("Tab", "", "", "toggle filmstrip / grid"),
    ("Ctrl+K / Shift+K / +", "", "zoom in", ""),
    ("Ctrl+J / Shift+J / -", "", "zoom out", ""),
    ("0", "", "reset zoom", ""),
    ("Mouse wheel", "", "zoom while over the preview", ""),
    ("Mouse drag", "", "pan while zoomed", "pan"),
    ("Right-click", "", "", "actions for an image"),
    (
        "Esc / Backspace",
        "",
        "back to the grid",
        "back to the grid",
    ),
    (
        "Ctrl+/ / Shift+?",
        "toggle this help",
        "toggle this help",
        "toggle this help",
    ),
];

pub fn draw(ctx: &Context, accent: Color32, open: &mut bool) {
    if !*open {
        return;
    }

    egui::Area::new(Id::new("help-backdrop"))
        .order(Order::Middle)
        .fixed_pos(Pos2::ZERO)
        .show(ctx, |ui| {
            let (_, response) = ui.allocate_exact_size(ctx.content_rect().size(), Sense::click());
            if response.clicked() {
                *open = false;
            }
        });

    egui::Area::new(Id::new("help-modal"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .show(ctx, |ui| {
            warm_frame(
                theme::SURFACE_RAISED,
                Stroke::new(1.0_f32, theme::LINE_STRONG),
                16,
            )
            .show(ui, |ui| {
                ui.set_min_width(560.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("KEYBINDS")
                            .size(14.0)
                            .color(theme::TEXT)
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, "close-help", Icon::Close, accent).clicked() {
                            *open = false;
                        }
                    });
                });
                ui.separator();

                egui::Grid::new("help-grid")
                    .num_columns(4)
                    .spacing([18.0, 4.0])
                    .striped(false)
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new("Key")
                                .size(11.0)
                                .color(theme::TEXT_FAINT)
                                .strong(),
                        );
                        ui.label(
                            RichText::new("Grid")
                                .size(11.0)
                                .color(theme::TEXT_FAINT)
                                .strong(),
                        );
                        ui.label(
                            RichText::new("Detail")
                                .size(11.0)
                                .color(theme::TEXT_FAINT)
                                .strong(),
                        );
                        ui.label(
                            RichText::new("Showcase")
                                .size(11.0)
                                .color(theme::TEXT_FAINT)
                                .strong(),
                        );
                        ui.end_row();
                        for (key, grid, detail, showcase) in ROWS {
                            ui.label(RichText::new(*key).size(12.0).color(accent));
                            ui.label(RichText::new(*grid).size(12.0).color(theme::TEXT_MUTED));
                            ui.label(RichText::new(*detail).size(12.0).color(theme::TEXT_MUTED));
                            ui.label(RichText::new(*showcase).size(12.0).color(theme::TEXT_MUTED));
                            ui.end_row();
                        }
                    });

                ui.separator();
                ui.label(
                    RichText::new("q or Escape closes this panel")
                        .size(11.0)
                        .color(theme::TEXT_FAINT),
                );
            });
        });
}
