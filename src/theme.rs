use egui::{Color32, Context, CornerRadius, Stroke, Visuals};

pub const BG: Color32 = Color32::from_rgb(0x1A, 0x18, 0x17);
pub const SURFACE_SUNKEN: Color32 = Color32::from_rgb(0x1F, 0x1C, 0x1A);
pub const SURFACE: Color32 = Color32::from_rgb(0x24, 0x21, 0x1F);
pub const SURFACE_RAISED: Color32 = Color32::from_rgb(0x2B, 0x27, 0x24);
pub const LINE: Color32 = Color32::from_rgb(0x36, 0x30, 0x2B);
pub const LINE_STRONG: Color32 = Color32::from_rgb(0x4A, 0x42, 0x3B);
pub const TEXT: Color32 = Color32::from_rgb(0xE6, 0xE0, 0xD8);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0x9D, 0x95, 0x8B);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(0x71, 0x6A, 0x62);
pub const PREVIEW_BG: Color32 = Color32::from_rgb(0x11, 0x10, 0x0F);
pub const ACCENT_FALLBACK: Color32 = Color32::from_rgb(0xD7, 0x99, 0x21);
#[allow(dead_code)]
pub const ACCENT_FALLBACK_BRIGHT: Color32 = Color32::from_rgb(0xE8, 0xAD, 0x3A);

pub fn install(ctx: &Context) {
    let mut visuals = Visuals::dark();
    visuals.override_text_color = Some(TEXT);
    visuals.panel_fill = BG;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = SURFACE_SUNKEN;
    visuals.faint_bg_color = SURFACE_SUNKEN;
    visuals.code_bg_color = SURFACE_SUNKEN;
    visuals.selection.bg_fill = ACCENT_FALLBACK;
    visuals.selection.stroke = Stroke::NONE;
    visuals.hyperlink_color = ACCENT_FALLBACK;
    visuals.window_corner_radius = CornerRadius::ZERO;
    visuals.menu_corner_radius = CornerRadius::ZERO;
    visuals.window_stroke = Stroke::new(1.0_f32, LINE);

    let style_widget = |w: &mut egui::style::WidgetVisuals| {
        w.corner_radius = CornerRadius::ZERO;
        w.expansion = 0.0;
    };
    visuals.widgets.inactive.bg_fill = SURFACE_RAISED;
    visuals.widgets.inactive.weak_bg_fill = SURFACE_RAISED;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.hovered.bg_fill = SURFACE_RAISED;
    visuals.widgets.hovered.weak_bg_fill = SURFACE_RAISED;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, LINE_STRONG);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.active.bg_fill = SURFACE_SUNKEN;
    visuals.widgets.active.weak_bg_fill = SURFACE_SUNKEN;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, LINE_STRONG);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.open.bg_fill = SURFACE_SUNKEN;
    visuals.widgets.open.weak_bg_fill = SURFACE_SUNKEN;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, LINE_STRONG);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.noninteractive.bg_fill = SURFACE;
    visuals.widgets.noninteractive.weak_bg_fill = SURFACE;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, LINE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_MUTED);
    style_widget(&mut visuals.widgets.inactive);
    style_widget(&mut visuals.widgets.hovered);
    style_widget(&mut visuals.widgets.active);
    style_widget(&mut visuals.widgets.open);
    style_widget(&mut visuals.widgets.noninteractive);

    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 8.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.visuals.dark_mode = true;
        style.visuals.popup_shadow = egui::epaint::Shadow::NONE;
        style.visuals.window_shadow = egui::epaint::Shadow::NONE;
    });
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn rgb_to_oklab(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let r = srgb_to_linear(r);
    let g = srgb_to_linear(g);
    let b = srgb_to_linear(b);
    let l_ = 0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m_ = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s_ = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;
    let l = l_.cbrt();
    let m = m_.cbrt();
    let s = s_.cbrt();
    (
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    )
}

fn oklab_to_rgb(l: f32, a: f32, b: f32) -> (f32, f32, f32) {
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_35 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;
    let r = 4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_93 * s;
    let g = -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s;
    let b = -0.004_196_086 * l - 0.703_418_6 * m + 1.707_614_7 * s;
    (linear_to_srgb(r), linear_to_srgb(g), linear_to_srgb(b))
}

pub fn relative_luminance(color: Color32) -> f32 {
    let r = srgb_to_linear(color.r() as f32 / 255.0);
    let g = srgb_to_linear(color.g() as f32 / 255.0);
    let b = srgb_to_linear(color.b() as f32 / 255.0);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub fn contrast_ratio(a: Color32, b: Color32) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

pub fn ensure_contrast(color: Color32, against: Color32, min_ratio: f32) -> Color32 {
    if contrast_ratio(color, against) >= min_ratio {
        return color;
    }
    let (mut l, a, b) = rgb_to_oklab(
        color.r() as f32 / 255.0,
        color.g() as f32 / 255.0,
        color.b() as f32 / 255.0,
    );
    for _ in 0..64 {
        l = (l + 0.03).min(0.95);
        let (r, g, b) = oklab_to_rgb(l, a, b);
        let c = Color32::from_rgb(
            (r.clamp(0.0, 1.0) * 255.0).round() as u8,
            (g.clamp(0.0, 1.0) * 255.0).round() as u8,
            (b.clamp(0.0, 1.0) * 255.0).round() as u8,
        );
        if contrast_ratio(c, against) >= min_ratio {
            return c;
        }
    }
    color
}

#[derive(Clone, Copy)]
struct Lab {
    l: f32,
    a: f32,
    b: f32,
}

fn downsample(rgba: &[u8], width: usize, height: usize, max_dim: usize) -> Vec<(u8, u8, u8)> {
    if width == 0 || height == 0 {
        return Vec::new();
    }
    let scale = (max_dim as f32 / width.max(height) as f32).min(1.0);
    let dw = (width as f32 * scale).max(1.0) as usize;
    let dh = (height as f32 * scale).max(1.0) as usize;
    let mut out = Vec::with_capacity(dw * dh);
    for y in 0..dh {
        let y0 = y * height / dh;
        let y1 = ((y + 1) * height / dh).max(y0 + 1);
        for x in 0..dw {
            let x0 = x * width / dw;
            let x1 = ((x + 1) * width / dw).max(x0 + 1);
            let (mut sr, mut sg, mut sb, mut n) = (0u64, 0u64, 0u64, 0u64);
            for yy in y0..y1 {
                for xx in x0..x1 {
                    let i = (yy * width + xx) * 4;
                    if i + 3 < rgba.len() {
                        sr += rgba[i] as u64;
                        sg += rgba[i + 1] as u64;
                        sb += rgba[i + 2] as u64;
                        n += 1;
                    }
                }
            }
            let (Some(r), Some(g), Some(b)) =
                (sr.checked_div(n), sg.checked_div(n), sb.checked_div(n))
            else {
                continue;
            };
            out.push((r as u8, g as u8, b as u8));
        }
    }
    out
}

fn kmeans_four(points: &[Lab]) -> Vec<(Lab, usize)> {
    let k = 4.min(points.len()).max(1);
    let mut centers: Vec<Lab> = vec![points[0]];
    while centers.len() < k {
        let mut best: (usize, f32) = (0, -1.0);
        for (i, p) in points.iter().enumerate() {
            let d = centers
                .iter()
                .map(|c| (c.l - p.l).powi(2) + (c.a - p.a).powi(2) + (c.b - p.b).powi(2))
                .fold(f32::MAX, f32::min);
            if d > best.1 {
                best = (i, d);
            }
        }
        centers.push(points[best.0]);
    }
    let mut assign = vec![0usize; points.len()];
    for _ in 0..8 {
        for (i, p) in points.iter().enumerate() {
            let mut best = (usize::MAX, f32::MAX);
            for (ci, c) in centers.iter().enumerate() {
                let d = (c.l - p.l).powi(2) + (c.a - p.a).powi(2) + (c.b - p.b).powi(2);
                if d < best.1 {
                    best = (ci, d);
                }
            }
            assign[i] = best.0;
        }
        for (ci, center) in centers.iter_mut().enumerate() {
            let (mut sl, mut sa, mut sb, mut n) = (0.0, 0.0, 0.0, 0usize);
            for (i, p) in points.iter().enumerate() {
                if assign[i] == ci {
                    sl += p.l;
                    sa += p.a;
                    sb += p.b;
                    n += 1;
                }
            }
            if n > 0 {
                *center = Lab {
                    l: sl / n as f32,
                    a: sa / n as f32,
                    b: sb / n as f32,
                };
            }
        }
    }
    let mut counts = vec![0usize; k];
    for &a in &assign {
        counts[a] += 1;
    }
    centers.into_iter().zip(counts).collect()
}

pub fn extract_accent(rgba: &[u8], width: usize, height: usize) -> Color32 {
    let sample = downsample(rgba, width, height, 64);
    let usable: Vec<Lab> = sample
        .iter()
        .filter_map(|&(r, g, b)| {
            let (l, a, b) = rgb_to_oklab(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
            let chroma = (a * a + b * b).sqrt();
            if l < 0.06 || l > 0.95 || chroma < 0.02 {
                None
            } else {
                Some(Lab { l, a, b })
            }
        })
        .collect();
    if usable.is_empty() {
        return ACCENT_FALLBACK;
    }
    let total = usable.len() as f32;
    let clusters = kmeans_four(&usable);
    let mut best: Option<(f32, Lab)> = None;
    for (center, count) in clusters {
        let chroma = (center.a * center.a + center.b * center.b).sqrt();
        let share = count as f32 / total;
        let score = chroma.powf(1.4) * share.sqrt();
        if best.map(|(s, _)| score > s).unwrap_or(true) {
            best = Some((score, center));
        }
    }
    let (_, lab) = best.unwrap_or((
        0.0,
        Lab {
            l: 0.6,
            a: 0.0,
            b: 0.1,
        },
    ));
    let (r, g, b) = oklab_to_rgb(lab.l, lab.a, lab.b);
    let color = Color32::from_rgb(
        (r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (b.clamp(0.0, 1.0) * 255.0).round() as u8,
    );
    ensure_contrast(color, BG, 4.5)
}

#[derive(Clone, Copy, Debug)]
pub struct AccentState {
    current: [f32; 3],
    target: [f32; 3],
}

impl AccentState {
    pub fn new() -> Self {
        let target = [
            ACCENT_FALLBACK.r() as f32 / 255.0,
            ACCENT_FALLBACK.g() as f32 / 255.0,
            ACCENT_FALLBACK.b() as f32 / 255.0,
        ];
        Self {
            current: target,
            target,
        }
    }

    pub fn set_target(&mut self, color: Color32) {
        self.target = [
            color.r() as f32 / 255.0,
            color.g() as f32 / 255.0,
            color.b() as f32 / 255.0,
        ];
    }

    pub fn tick(&mut self, dt: f32) {
        let k = (dt / 0.16).clamp(0.0, 1.0);
        for i in 0..3 {
            self.current[i] += (self.target[i] - self.current[i]) * k;
        }
    }

    pub fn color(&self) -> Color32 {
        Color32::from_rgb(
            (self.current[0] * 255.0).round() as u8,
            (self.current[1] * 255.0).round() as u8,
            (self.current[2] * 255.0).round() as u8,
        )
    }

    #[allow(dead_code)]
    pub fn bright(&self) -> Color32 {
        let c = self.color();
        let mix = |v: u8| ((v as u32 * 8 + 255) / 9) as u8;
        Color32::from_rgb(mix(c.r()), mix(c.g()), mix(c.b()))
    }

    pub fn animating(&self) -> bool {
        (0..3).any(|i| (self.current[i] - self.target[i]).abs() > 0.004)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(rgba: &mut [u8], w: usize, h: usize, r: u8, g: u8, b: u8) {
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                rgba[i] = r;
                rgba[i + 1] = g;
                rgba[i + 2] = b;
                rgba[i + 3] = 255;
            }
        }
    }

    #[test]
    fn contrast_extremes() {
        let ratio = contrast_ratio(Color32::WHITE, Color32::BLACK);
        assert!((ratio - 21.0).abs() < 0.1);
        assert!((contrast_ratio(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 0.001);
    }

    #[test]
    fn oklab_round_trip() {
        let (l, a, b) = rgb_to_oklab(0.5, 0.3, 0.8);
        let (r, g, b) = oklab_to_rgb(l, a, b);
        assert!((r - 0.5).abs() < 0.02);
        assert!((g - 0.3).abs() < 0.02);
        assert!((b - 0.8).abs() < 0.02);
    }

    #[test]
    fn accent_from_saturated_image() {
        let (w, h) = (32, 32);
        let mut rgba = vec![0u8; w * h * 4];
        solid(&mut rgba, w, h, 210, 60, 40);
        let accent = extract_accent(&rgba, w, h);
        assert!(contrast_ratio(accent, BG) >= 4.5);
        assert_ne!(accent, ACCENT_FALLBACK);
    }

    #[test]
    fn accent_falls_back_on_grayscale() {
        let (w, h) = (32, 32);
        let mut rgba = vec![0u8; w * h * 4];
        solid(&mut rgba, w, h, 120, 120, 120);
        let accent = extract_accent(&rgba, w, h);
        assert_eq!(accent, ACCENT_FALLBACK);
    }

    #[test]
    fn ensure_contrast_lightens_dark_colors() {
        let dark = Color32::from_rgb(30, 30, 60);
        let fixed = ensure_contrast(dark, BG, 4.5);
        assert!(contrast_ratio(fixed, BG) >= 4.5);
    }

    #[test]
    fn accent_state_animates_to_target() {
        let mut state = AccentState::new();
        state.set_target(Color32::from_rgb(200, 40, 40));
        for _ in 0..40 {
            state.tick(0.05);
        }
        assert!(!state.animating());
        let c = state.color();
        assert!(c.r() > 190 && c.g() < 60);
    }
}
