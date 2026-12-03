//! Material You (M3) Dynamic Color: из одного seed-цвета SchemeTonalSpot строит роли M3 —
//! те же, что давала `@material/material-color-utilities` в версии на Electron.
use egui::{Color32, CornerRadius, Stroke, Visuals};
use material_colors::color::Rgb;
use material_colors::dynamic_color::{DynamicScheme, MaterialDynamicColors as C, Variant};
use std::str::FromStr;

#[derive(Clone, Debug, PartialEq)]
pub struct M3 {
    pub dark: bool,
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    pub tertiary: Color32,
    pub tertiary_container: Color32,
    pub on_tertiary_container: Color32,
    pub surface: Color32,
    pub surface_container_low: Color32,
    pub surface_container: Color32,
    pub surface_container_high: Color32,
    pub surface_container_highest: Color32,
    pub on_surface: Color32,
    pub on_surface_variant: Color32,
    pub outline: Color32,
    pub outline_variant: Color32,
    pub inverse_surface: Color32,
    pub inverse_on_surface: Color32,
    pub error: Color32,
}

fn c(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.red, rgb.green, rgb.blue)
}

pub fn parse_hex(hex: &str) -> Option<Color32> {
    let h = hex.trim().strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    // по цифре: `from_str_radix` пропустил бы знак («#+12345»)
    let n = h.chars().try_fold(0u32, |n, c| Some(n * 16 + c.to_digit(16)?))?;
    Some(Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
}

impl M3 {
    pub fn build(seed: &str, dark: bool) -> Self {
        let seed = Rgb::from_str(seed).unwrap_or_else(|_| Rgb::new(0x3F, 0x51, 0xB5));
        let s = DynamicScheme::by_variant(seed, &Variant::TonalSpot, dark, None);
        let g = |col| c(s.get_rgb(col));
        Self {
            dark,
            primary: g(C::primary()),
            on_primary: g(C::on_primary()),
            primary_container: g(C::primary_container()),
            on_primary_container: g(C::on_primary_container()),
            secondary_container: g(C::secondary_container()),
            on_secondary_container: g(C::on_secondary_container()),
            tertiary: g(C::tertiary()),
            tertiary_container: g(C::tertiary_container()),
            on_tertiary_container: g(C::on_tertiary_container()),
            surface: g(C::surface()),
            surface_container_low: g(C::surface_container_low()),
            surface_container: g(C::surface_container()),
            surface_container_high: g(C::surface_container_high()),
            surface_container_highest: g(C::surface_container_highest()),
            on_surface: g(C::on_surface()),
            on_surface_variant: g(C::on_surface_variant()),
            outline: g(C::outline()),
            outline_variant: g(C::outline_variant()),
            inverse_surface: g(C::inverse_surface()),
            inverse_on_surface: g(C::inverse_on_surface()),
            error: g(C::error()),
        }
    }
}

pub fn to_hex(c: Color32) -> String {
    format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
}

/// Готовые цвета темы — те же, что в версии на Electron.
pub const SEED_PRESETS: &[(&str, &str)] = &[("Indigo", "#3F51B5"), ("Teal", "#009688"), ("Deep Purple", "#673AB7"), ("Orange", "#FF9800"), ("Rose", "#E91E63")];

/// Стиль egui для окна настроек в духе M3: скругления, тональные поверхности, акцент primary.
pub fn apply_settings_style(ctx: &egui::Context, m: &M3) {
    let mut v = if m.dark { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = m.surface;
    v.window_fill = m.surface_container_high;
    v.extreme_bg_color = m.surface_container_highest;
    v.faint_bg_color = m.surface_container_low;
    v.code_bg_color = m.surface_container;
    v.override_text_color = Some(m.on_surface);
    v.hyperlink_color = m.primary;
    v.selection.bg_fill = alpha(m.primary, 0.35);
    v.selection.stroke = Stroke::new(1.0, m.primary);
    v.window_corner_radius = CornerRadius::same(16);
    v.menu_corner_radius = CornerRadius::same(12);
    v.window_stroke = Stroke::new(1.0, m.outline_variant);
    v.slider_trailing_fill = true;

    let w = &mut v.widgets;
    let r = CornerRadius::same(10);
    w.noninteractive.bg_fill = m.surface_container_low;
    w.noninteractive.weak_bg_fill = m.surface_container_low;
    w.noninteractive.bg_stroke = Stroke::new(1.0, m.outline_variant);
    w.noninteractive.fg_stroke = Stroke::new(1.0, m.on_surface_variant);
    w.noninteractive.corner_radius = r;
    for (st, bg, stroke) in [
        (&mut w.inactive, m.surface_container_highest, m.outline_variant),
        (&mut w.hovered, alpha(m.primary, 0.14), m.outline),
        (&mut w.active, alpha(m.primary, 0.24), m.primary),
        (&mut w.open, m.secondary_container, m.outline),
    ] {
        st.bg_fill = bg;
        st.weak_bg_fill = bg;
        st.bg_stroke = Stroke::new(1.0, stroke);
        st.fg_stroke = Stroke::new(1.5, m.on_surface);
        st.corner_radius = r;
        st.expansion = 0.0;
    }
    ctx.all_styles_mut(|s| {
        s.visuals = v.clone();
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(14.0, 6.0);
        s.spacing.interact_size.y = 32.0;
        s.spacing.slider_width = 260.0;
        s.spacing.combo_width = 180.0;
    });
}

pub fn alpha(c: Color32, a: f32) -> Color32 {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, (a.clamp(0.0, 1.0) * 255.0).round() as u8)
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn hex_parsing() {
        assert_eq!(parse_hex("#3F51B5"), Some(Color32::from_rgb(0x3F, 0x51, 0xB5)));
        assert_eq!(parse_hex(" #009688 "), Some(Color32::from_rgb(0x00, 0x96, 0x88)));
        assert_eq!(parse_hex("3F51B5"), None);
        assert_eq!(parse_hex("#3F5"), None);
        assert_eq!(parse_hex("red"), None);
        assert_eq!(parse_hex("#GG0000"), None);
        assert_eq!(parse_hex("#+12345"), None);
    }

    #[test]
    fn scheme_depends_on_seed_and_mode() {
        let dark = M3::build("#3F51B5", true);
        let light = M3::build("#3F51B5", false);
        let teal = M3::build("#009688", true);
        assert_ne!(dark.surface, light.surface);
        assert_ne!(dark.primary, teal.primary);
        // тёмная тема: поверхность тёмная, текст светлый
        assert!(dark.surface.r() < 60 && dark.on_surface.r() > 180);
        assert!(light.surface.r() > 200 && light.on_surface.r() < 80);
        // нечитаемый цвет — Indigo по умолчанию
        assert_eq!(M3::build("не цвет", true), M3::build("#3F51B5", true));
    }

    #[test]
    fn hex_round_trip_and_alpha() {
        for (_, hex) in SEED_PRESETS {
            assert_eq!(to_hex(parse_hex(hex).unwrap()), *hex);
        }
        assert_eq!(to_hex(Color32::from_rgb(1, 2, 255)), "#0102FF");
        let c = Color32::from_rgb(200, 100, 50);
        let [r, g, b, a] = alpha(c, 0.5).to_srgba_unmultiplied();
        assert_eq!(a, 128);
        assert!(r.abs_diff(200) <= 2 && g.abs_diff(100) <= 2 && b.abs_diff(50) <= 2, "цвет тот же");
        assert_eq!(alpha(c, 2.0).a(), 255, "больше 1 — непрозрачный");
        assert_eq!(alpha(c, -1.0).a(), 0);
    }

    #[test]
    fn settings_style_follows_the_scheme() {
        for dark in [true, false] {
            let m = M3::build("#009688", dark);
            let ctx = egui::Context::default();
            apply_settings_style(&ctx, &m);
            let s = ctx.global_style();
            let v = &s.visuals;
            assert_eq!(v.dark_mode, dark);
            assert_eq!(v.panel_fill, m.surface);
            assert_eq!(v.window_fill, m.surface_container_high);
            assert_eq!(v.override_text_color, Some(m.on_surface));
            assert_eq!(v.selection.stroke.color, m.primary);
            assert_eq!(v.widgets.inactive.bg_fill, m.surface_container_highest);
            assert_eq!(v.widgets.active.bg_stroke.color, m.primary);
            assert_eq!(v.widgets.open.bg_fill, m.secondary_container);
            assert_eq!(v.widgets.hovered.expansion, 0.0, "кнопки не «прыгают» при наведении");
            assert_eq!(s.spacing.interact_size.y, 32.0);
        }
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod palette_tests {
    use super::M3;

    /// Палитра зависит только от цвета и темы: построенная после другой — та же, что построенная первой
    /// (у пользователя окна настроек оставались в старом цвете, а виджет менялся).
    #[test]
    fn palette_depends_only_on_seed() {
        let magenta = M3::build("#D900FF", true);
        let orange = M3::build("#FF9800", true);
        let again = M3::build("#D900FF", true);
        assert_eq!(magenta.primary, again.primary);
        assert_eq!(magenta.surface, again.surface);
        assert_ne!(magenta.primary, orange.primary);
        let p = magenta.primary;
        assert!(p.b() > p.g(), "пурпурная палитра не должна быть оранжевой: {p:?}");
        let lower = M3::build("#cf00ff", true);
        let upper = M3::build("#CF00FF", true);
        assert_eq!(lower.primary, upper.primary, "регистр букв не влияет");
    }
}
