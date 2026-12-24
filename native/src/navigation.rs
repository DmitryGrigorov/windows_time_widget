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

/// Один экран в общем окне. Подразделы настроек участвуют в истории переходов.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Day,
    Board,
    Zones,
    Settings(usize),
}

#[derive(Default)]
pub struct Workspace {
    pub open: bool,
    pub raise: bool,
    current: Page,
    planner: Page,
    settings_tab: usize,
    back: Vec<Page>,
    forward: Vec<Page>,
}

impl Workspace {
    pub fn new(settings: Option<usize>, tasks: bool) -> Self {
        let mut ws = Self::default();
        if tasks {
            ws.visit(Page::Day);
        }
        if let Some(tab) = settings {
            ws.visit(Page::Settings(crate::settings::tab_alias(tab)));
        }
        ws
    }

    pub fn page(&self) -> Page {
        self.current
    }

    pub fn in_settings(&self) -> bool {
        matches!(self.current, Page::Settings(_))
    }

    pub fn settings_tab(&self) -> usize {
        self.settings_tab
    }

    pub fn go(&mut self, to: Destination) {
        self.visit(match to {
            Destination::Planner => self.planner,
            Destination::Calendar => Page::Day,
            Destination::Board => Page::Board,
            Destination::Zones => Page::Zones,
            Destination::Settings => Page::Settings(self.settings_tab),
        });
    }

    fn activate(&mut self, page: Page) {
        self.current = page;
        match page {
            Page::Settings(index) => self.settings_tab = index,
            _ => self.planner = page,
        }
    }

    pub fn visit(&mut self, page: Page) {
        if self.open && self.current == page {
            return;
        }
        if self.open {
            if self.back.len() == 64 {
                self.back.remove(0);
            }
            self.back.push(self.current);
        } else {
            self.back.clear();
            self.open = true;
        }
        self.forward.clear();
        self.activate(page);
    }

    fn travel(&mut self, forward: bool) {
        let (from, to) = if forward {
            (&mut self.forward, &mut self.back)
        } else {
            (&mut self.back, &mut self.forward)
        };
        if let Some(page) = from.pop() {
            to.push(self.current);
            self.activate(page);
        }
    }

    pub fn history_buttons(&mut self, ui: &mut Ui, m: &M3) {
        for (next, glyph, key, label) in [
            (false, '\u{E72B}', egui::Key::ArrowLeft, t("Назад")),
            (true, '\u{E72A}', egui::Key::ArrowRight, t("Вперёд")),
        ] {
            let enabled = if next {
                !self.forward.is_empty()
            } else {
                !self.back.is_empty()
            };
            let shortcut = enabled
                && !ui.ctx().egui_wants_keyboard_input()
                && ui.input_mut(|i| i.consume_key(egui::Modifiers::ALT, key));
            let hit = ui
                .add_enabled_ui(enabled, |ui| button(ui, m, glyph, label, true, None))
                .inner;
            if hit || shortcut {
                self.travel(next);
            }
        }
    }
}

/// Подложка Windows размывает всё окно. У кнопок своя прозрачная область без стекла,
/// рамки, фокуса при показе и значка на панели задач.
pub struct Shortcuts {
    pub anchor: egui::Rect,
    pub work: Option<[f32; 4]>,
    pub level: egui::WindowLevel,
    pub pass: bool,
    pub opacity: f32,
    pub scale: f32,
}

impl Shortcuts {
    fn bounds(&self) -> egui::Rect {
        let size = vec2(114.0, 32.0) * self.scale;
        let mut pos = pos2(self.anchor.center().x - size.x / 2.0, self.anchor.bottom() + 2.0);
        if let Some(work) = self.work {
            let above = self.anchor.top() - size.y - 2.0;
            if pos.y + size.y > work[3] {
                if above >= work[1] {
                    pos.y = above;
                } else {
                    // Если панель занимает всю высоту, кнопки помещаются сбоку.
                    pos.x = if self.anchor.right() + size.x + 2.0 <= work[2] {
                        self.anchor.right() + 2.0
                    } else {
                        self.anchor.left() - size.x - 2.0
                    };
                }
            }
            pos = crate::platform::keep_on_screen([pos.x, pos.y], [size.x, size.y], work).into();
        }
        egui::Rect::from_min_size(pos.round(), size)
    }

    pub fn show(&self, ctx: &egui::Context, m: &M3) -> Option<Destination> {
        if ctx.embed_viewports() || self.anchor.width() <= 1.0 {
            return None;
        }
        let bounds = self.bounds();
        let builder = egui::ViewportBuilder::default()
            .with_title("Windows Time Widget · shortcuts")
            .with_active(false)
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_taskbar(false)
            .with_mouse_passthrough(self.pass)
            .with_window_level(self.level)
            .with_position(bounds.min)
            .with_inner_size(bounds.size());
        crate::app::show_child(ctx, egui::ViewportId::from_hash_of("clock-links"), builder, |ui, _| {
            ui.set_opacity(self.opacity);
            shortcuts(ui, m)
        })
        .flatten()
    }
}

pub(crate) fn shortcuts(ui: &mut Ui, m: &M3) -> Option<Destination> {
    let area = ui.available_rect_before_wrap();
    let w = area.width() / 3.0;
    for (i, dest) in [Destination::Planner, Destination::Zones, Destination::Settings]
        .into_iter()
        .enumerate()
    {
        let r = egui::Rect::from_min_size(area.min + vec2(w * i as f32, 0.0), vec2(w, area.height()));
        let resp = ui.interact(r, ui.scope_id().with(dest), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, dest.label()));
        let hover = resp.hovered() || resp.has_focus();
        let p = ui.painter();
        if hover {
            p.circle_filled(r.center(), r.height() * 0.46, m.secondary_container);
        }
        let font = FontId::new(r.height() * 0.52, fonts::icons());
        let color = if hover { m.on_secondary_container } else { m.on_surface };
        // Тонкая контрастная обводка сохраняет читаемость на светлых и тёмных обоях.
        if !hover {
            for (dx, dy) in [(-1., 0.), (1., 0.), (0., -1.), (0., 1.)] {
                p.text(
                    r.center() + vec2(dx, dy),
                    Align2::CENTER_CENTER,
                    dest.glyph(),
                    font.clone(),
                    crate::theme::alpha(m.surface, 0.8),
                );
            }
        }
        p.text(r.center(), Align2::CENTER_CENTER, dest.glyph(), font, color);
        if resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(dest.label())
            .clicked()
        {
            return Some(dest);
        }
    }
    None
}

pub fn title() -> String {
    t("Windows Time Widget — Планировщик и настройки")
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
        None => WidgetInfo::labeled(Role::Button, ui.is_enabled(), &label),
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

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;
    #[test]
    fn shortcuts_follow_the_panel_and_clear_the_work_area_edges() {
        let mut bar = Shortcuts {
            anchor: egui::Rect::from_min_size(pos2(400., 280.), vec2(260., 300.)),
            work: Some([0., 0., 1280., 720.]),
            level: egui::WindowLevel::Normal,
            pass: false,
            opacity: 1.,
            scale: 1.,
        };
        assert!(bar.bounds().top() > bar.anchor.bottom());
        assert_eq!(bar.bounds().center().x, bar.anchor.center().x);
        bar.anchor = bar.anchor.translate(vec2(0., 130.));
        assert!(bar.bounds().bottom() < bar.anchor.top());
        bar.anchor.min.y = 0.;
        assert!(bar.bounds().left() > bar.anchor.right());
        bar.anchor = bar.anchor.translate(vec2(620., 0.));
        assert!(bar.bounds().right() < bar.anchor.left());
    }
}
