//! Пресеты подложки: фон за виджетом размыт всегда («стекло»), отличается только плотность подкраски.
//! Просто прозрачных пресетов нет — решение пользователя: прозрачные виджеты сливаются с фоном.
use crate::config::AppConfig;

pub struct GlassPreset {
    #[cfg_attr(not(test), allow(dead_code))]
    pub id: &'static str,
    /// Название и пояснение — русские строки, они же ключи перевода
    pub label: &'static str,
    pub hint: &'static str,
    pub bg_opacity: f32,
}

pub const GLASS_PRESETS: &[GlassPreset] = &[
    GlassPreset { id: "light", label: "Лёгкое стекло", hint: "Почти без подкраски: фон за виджетом размыт", bg_opacity: 15.0 },
    GlassPreset { id: "glass", label: "Стекло", hint: "Матовое стекло: обои и окна за виджетом размыты", bg_opacity: 35.0 },
    GlassPreset { id: "dense", label: "Плотное стекло", hint: "Заметная подкраска — текст читается на любом фоне", bg_opacity: 65.0 },
    GlassPreset { id: "solid", label: "Сплошной", hint: "Непрозрачная подложка", bg_opacity: 100.0 },
];

impl GlassPreset {
    pub fn apply(&self, cfg: &mut AppConfig) {
        cfg.theme.bg_opacity = self.bg_opacity;
        cfg.theme.text_opacity = 100.0;
        cfg.theme.backdrop = true;
    }

    pub fn active(&self, cfg: &AppConfig) -> bool {
        cfg.theme.bg_opacity == self.bg_opacity
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn presets_apply_and_highlight_one() {
        let mut cfg = AppConfig::default();
        for p in GLASS_PRESETS {
            cfg.theme.text_opacity = 40.0;
            p.apply(&mut cfg);
            assert_eq!(cfg.theme.bg_opacity, p.bg_opacity);
            assert_eq!(cfg.theme.text_opacity, 100.0);
            assert!(cfg.theme.backdrop, "стекло включено всегда");
            assert_eq!(GLASS_PRESETS.iter().filter(|x| x.active(&cfg)).map(|x| x.id).collect::<Vec<_>>(), vec![p.id]);
        }
        // ручная правка снимает выделение
        cfg.theme.bg_opacity = 42.0;
        assert!(GLASS_PRESETS.iter().all(|x| !x.active(&cfg)));
    }
}
