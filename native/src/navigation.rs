//! Общие переходы виджета, планировщика и настроек.
use crate::{fonts, i18n::t, theme::M3};
use egui::{pos2, vec2, Align2, Color32, FontId, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Destination {
    Planner,
    Calendar,
    Board,
    Zones,
    Settings,
}

impl Destination {
    pub fn glyph(self) -> char {
        match self {
            Self::Planner | Self::Calendar => '\u{E787}',
            Self::Board => '\u{E80A}',
            Self::Zones => '\u{E774}',
            Self::Settings => '\u{E713}',
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::Planner => t("Планировщик"),
            Self::Calendar => t("Календарь и задачи"),
            Self::Board => t("Доска"),
            Self::Zones => t("Часовые пояса"),
            Self::Settings => t("Настройки"),
        }
    }
}

/// Иконка рисуется отдельно, чтобы диктор произносил только название действия.
pub fn button(ui: &mut Ui, m: &M3, glyph: char, label: String, compact: bool, selected: Option<bool>) -> bool {
    let active = selected == Some(true);
    let col = if active {
        m.on_secondary_container
    } else if selected.is_none() {
        m.primary
    } else {
        m.on_surface_variant
    };
    let font = if active {
        FontId::new(14.0, fonts::ui_bold())
    } else {
        FontId::proportional(14.0)
    };
    let text = ui.painter().layout_no_wrap(label.clone(), font, col);
    let width = if compact { 36.0 } else { text.size().x + 46.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());
    resp.widget_info(|| match selected {
        Some(on) => WidgetInfo::selected(Role::Tab, true, on, &label),
        None => WidgetInfo::labeled(Role::Button, true, &label),
    });
    let fill = if active {
        m.secondary_container
    } else if resp.hovered() {
        m.surface_container_highest
    } else {
        Color32::TRANSPARENT
    };
    let border = if resp.has_focus() {
        Stroke::new(2.0, m.primary)
    } else if active {
        Stroke::NONE
    } else {
        Stroke::new(1.0, m.outline_variant)
    };
    ui.painter().rect(r, 12, fill, border, StrokeKind::Inside);
    ui.painter().text(
        pos2(if compact { r.center().x } else { r.left() + 19.0 }, r.center().y),
        Align2::CENTER_CENTER,
        glyph,
        FontId::new(16.0, fonts::icons()),
        col,
    );
    if !compact {
        ui.painter()
            .galley(pos2(r.left() + 34.0, r.center().y - text.size().y / 2.0), text, col);
    }
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if compact {
        resp.on_hover_text(label).clicked()
    } else {
        resp.clicked()
    }
}

pub fn theme_switch(ui: &mut Ui, app: &mut crate::app::App, m: &M3) {
    if app.config_blocked {
        return;
    }
    let (glyph, name, mode) = if m.dark {
        ('\u{E706}', t("Включить светлую тему"), "light")
    } else {
        ('\u{E708}', t("Включить тёмную тему"), "dark")
    };
    if button(ui, m, glyph, name, true, None) {
        app.cfg.theme.mode = mode.into();
        ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
    }
}

pub fn focus_window(ui: &Ui, requested: &mut bool) {
    if std::mem::take(requested) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Focus);
    }
}
