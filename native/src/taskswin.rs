//! Окно «Календарь и задачи»: сетка месяца слева, дела выбранного дня справа, быстрый ввод фразой
//! («завтра 15:00 Созвон !! #работа»), правка, перенос и удаление задач.
use crate::agenda::{self, AgendaItem};
use crate::app::App;
use crate::calendar as cal;
use crate::fonts;
use crate::i18n::{t, tv};
use crate::platform;
use crate::taskparse::parse_task;
use crate::tasks::{self, Note, Repeat};
use crate::theme::{alpha, M3};
use chrono::{Datelike, NaiveDate};
use egui::{pos2, vec2, Align, Align2, Button, Color32, CornerRadius, FontId, Frame, Layout, Margin, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, ViewportBuilder, ViewportId};

#[derive(Default)]
pub struct TasksUi {
    /// Строка быстрого ввода
    input: String,
    /// Задача, которая сейчас правится: (дата хранения, id) и черновик
    editing: Option<(NaiveDate, String, Draft)>,
    focus_input: bool,
    /// Новый пункт чек-листа
    check_input: String,
}

#[derive(Clone, Default)]
struct Draft {
    text: String,
    time: String,
    end_time: String,
    description: String,
    priority: u8,
    tags: String,
    repeat: Option<Repeat>,
}

impl TasksUi {
    pub fn focus(&mut self) {
        self.focus_input = true;
    }
}

const REPEATS: [(Option<Repeat>, &str); 6] = [(None, "Не повторять"), (Some(Repeat::Daily), "Каждый день"), (Some(Repeat::Weekdays), "По будням"), (Some(Repeat::Weekly), "Каждую неделю"), (Some(Repeat::Monthly), "Каждый месяц"), (Some(Repeat::Yearly), "Каждый год")];

fn repeat_label(r: Option<Repeat>) -> String {
    t(REPEATS.iter().find(|(x, _)| *x == r).map(|(_, l)| *l).unwrap_or("Не повторять"))
}

/// «ЧЧ:ММ» из поля ввода или None, если пусто / не время.
fn clean_time(s: &str) -> Option<String> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
}

pub fn show(ctx: &egui::Context, app: &mut App, open: &mut bool) {
    let (rgba, w, h) = platform::icon_rgba(include_bytes!("../assets/icon.png"));
    let builder = ViewportBuilder::default()
        .with_title(t("Календарь — Мировое время"))
        .with_inner_size([860.0, 620.0])
        .with_min_inner_size([640.0, 460.0])
        .with_icon(egui::IconData { rgba, width: w, height: h });
    let mut st = app.take_tasks_ui();
    crate::app::show_child(ctx, ViewportId::from_hash_of("tasks"), builder, |ui, _class| {
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            *open = false;
        }
        window(ui, app, &mut st);
    });
    app.put_tasks_ui(st);
}

fn window(ui: &mut Ui, app: &mut App, st: &mut TasksUi) {
    let m = app.m3().clone();
    Frame::new().fill(m.surface).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        egui::Panel::left("grid").exact_size(330.0).resizable(false).frame(Frame::new().fill(m.surface_container).inner_margin(Margin::same(18))).show(ui, |ui| {
            grid(ui, app, &m);
            ui.add_space(14.0);
            checklist(ui, app, st, &m);
        });
        egui::CentralPanel::default().frame(Frame::new().fill(m.surface).inner_margin(Margin::same(22))).show(ui, |ui| {
            if app.notes_save_failed {
                let p = crate::tasks::path().display().to_string();
                ui.add(egui::Label::new(RichText::new(crate::i18n::tv("Задачи не сохраняются: нет доступа к файлу {p}", &[("p", &p)])).size(13.0).color(m.error)).wrap());
                ui.add_space(8.0);
            }
            day(ui, app, st, &m)
        });
    });
}

/// Сетка месяца: клик по дню выбирает его.
fn grid(ui: &mut Ui, app: &mut App, m: &M3) {
    let en = app.cfg.language == "en";
    let today = chrono::Local::now().date_naive();
    let (year, month) = app.month;
    ui.horizontal(|ui| {
        ui.label(RichText::new(cal::month_title(year, month, en)).size(18.0).family(fonts::ui_bold()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let arrow = |ui: &mut Ui, g: char| ui.add(Button::new(RichText::new(g.to_string()).family(fonts::icons())).frame(false)).clicked();
            if arrow(ui, '\u{E76C}') {
                app.month = cal::add_months(year, month, 1);
            }
            if arrow(ui, '\u{E76B}') {
                app.month = cal::add_months(year, month, -1);
            }
            if ui.add(Button::new(t("Сегодня")).frame(false)).clicked() {
                app.selected = today;
                app.month = (today.year(), today.month());
            }
        });
    });
    ui.add_space(8.0);
    let cell = ((ui.available_width()) / 7.0).floor();
    let (rect, _) = ui.allocate_exact_size(vec2(cell * 7.0, 18.0), Sense::hover());
    for (i, name) in cal::weekday_names(en).iter().enumerate() {
        ui.painter().text(pos2(rect.left() + cell * (i as f32 + 0.5), rect.center().y), Align2::CENTER_CENTER, name, FontId::proportional(12.0), if i >= 5 { m.tertiary } else { m.on_surface_variant });
    }
    let snap = app.snapshot();
    for row in cal::month_matrix(year, month) {
        let (rect, _) = ui.allocate_exact_size(vec2(cell * 7.0, cell), Sense::hover());
        for (i, (day, inside)) in row.iter().enumerate() {
            let r = egui::Rect::from_min_size(pos2(rect.left() + cell * i as f32, rect.top()), vec2(cell, cell));
            let resp = ui.interact(r, ui.scope_id().with(("day", *day)), Sense::click());
            let center = pos2(r.center().x, r.center().y - 3.0);
            let rad = cell * 0.36;
            let is_today = *day == today;
            if is_today {
                ui.painter().circle_filled(center, rad, m.primary);
            } else if *day == app.selected {
                ui.painter().circle_stroke(center, rad, Stroke::new(1.5, m.primary));
            } else if resp.hovered() {
                ui.painter().circle_filled(center, rad, alpha(m.on_surface, 0.06));
            }
            let color = if is_today { m.on_primary } else if i >= 5 { m.tertiary } else { m.on_surface };
            ui.painter().text(center, Align2::CENTER_CENTER, day.day(), FontId::proportional(14.0), alpha(color, if *inside || is_today { 1.0 } else { 0.4 }));
            let dots = agenda::day_dots(&snap, app.cfg.calendar.local_enabled, *day);
            for (k, local) in dots.iter().enumerate() {
                let x = center.x + (k as f32 - (dots.len() as f32 - 1.0) / 2.0) * 6.0;
                ui.painter().circle_filled(pos2(x, r.bottom() - 6.0), 2.0, if *local { m.primary } else { m.tertiary });
            }
            if resp.clicked() {
                app.selected = *day;
                if !inside {
                    app.month = (day.year(), day.month());
                }
            }
        }
    }
}

/// Чек-лист: постоянный список без дат (в виджете — карточка «Чек-лист» в раскладке «Карточки в ряд»).
fn checklist(ui: &mut Ui, app: &mut App, st: &mut TasksUi, m: &M3) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(t("Чек-лист")).size(15.0).family(fonts::ui_bold()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let done = app.cfg.checklist.items.iter().filter(|x| x.done).count();
            if done > 0 && ui.add(Button::new(tv("Удалить выполненные ({n})", &[("n", &done.to_string())])).frame(false)).clicked() {
                app.cfg.checklist.items.retain(|x| !x.done);
            }
        });
    });
    let resp = ui.add(TextEdit::singleline(&mut st.check_input).hint_text(t("Новый пункт — Enter")).desired_width(f32::INFINITY).margin(vec2(10.0, 7.0)));
    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !st.check_input.trim().is_empty() {
        app.cfg.checklist.items.push(crate::config::ChecklistItem { id: format!("ck-{:x}", chrono::Utc::now().timestamp_millis()), text: st.check_input.trim().to_string(), done: false });
        st.check_input.clear();
        resp.request_focus();
    }
    let mut remove = None;
    ScrollArea::vertical().id_salt("checklist").auto_shrink([false, true]).show(ui, |ui| {
        for (i, it) in app.cfg.checklist.items.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut it.done, "");
                let mut text = RichText::new(&it.text).color(alpha(m.on_surface, if it.done { 0.55 } else { 1.0 }));
                if it.done {
                    text = text.strikethrough();
                }
                ui.label(text);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(Button::new(RichText::new('\u{E74D}'.to_string()).family(fonts::icons())).frame(false)).on_hover_text(t("Удалить")).clicked() {
                        remove = Some(i);
                    }
                });
            });
        }
    });
    if let Some(i) = remove {
        app.cfg.checklist.items.remove(i);
    }
}

/// Дела выбранного дня: быстрый ввод, список, правка.
fn day(ui: &mut Ui, app: &mut App, st: &mut TasksUi, m: &M3) {
    let en = app.cfg.language == "en";
    let now = chrono::Local::now().naive_local();
    let today = now.date();
    let selected = app.selected;
    ui.label(RichText::new(cal::relative_days(selected, today, en).to_uppercase()).size(12.0).family(fonts::ui_bold()).color(m.primary));
    ui.label(RichText::new(cal::long_date(selected, en)).size(20.0));
    ui.add_space(10.0);

    // быстрый ввод: дата, время, приоритет и теги распознаются прямо из фразы
    let resp = ui.add(TextEdit::singleline(&mut st.input).hint_text(t("Новая задача: «завтра 15:00 Созвон !! #работа»")).desired_width(f32::INFINITY).margin(vec2(12.0, 10.0)));
    if std::mem::take(&mut st.focus_input) {
        resp.request_focus();
    }
    let parsed = (!st.input.trim().is_empty()).then(|| parse_task(&st.input, selected));
    if let Some(p) = &parsed {
        let mut hint = vec![];
        if p.found_date {
            hint.push(cal::short_date(p.date, en));
        }
        if let Some(time) = &p.time {
            hint.push(match &p.end_time {
                Some(e) => format!("{time}–{e}"),
                None => time.clone(),
            });
        }
        if let Some(pr) = p.priority {
            hint.push("!".repeat(pr as usize));
        }
        hint.extend(p.tags.iter().map(|x| format!("#{x}")));
        if p.repeat.is_some() {
            hint.push(repeat_label(p.repeat));
        }
        if !hint.is_empty() {
            ui.label(RichText::new(tv("Распознано: {x}", &[("x", &hint.join(" · "))])).size(12.0).color(m.on_surface_variant));
        }
    }
    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        if let Some(p) = parsed.filter(|p| !p.title.is_empty()) {
            let note = Note { id: tasks::new_id(), text: p.title, created_at: chrono::Utc::now().timestamp_millis(), time: p.time, end_time: p.end_time, priority: p.priority, tags: (!p.tags.is_empty()).then_some(p.tags), repeat: p.repeat, ..Default::default() };
            tasks::add(&mut app.notes, p.date, note);
            app.notes_changed();
            // задача могла уйти на другой день — показываем его
            app.selected = p.date;
            app.month = (p.date.year(), p.date.month());
            st.input.clear();
            st.focus_input = true;
        }
    }
    ui.add_space(8.0);

    let snap = app.snapshot();
    let local = app.cfg.calendar.local_enabled;
    let mut list: Vec<AgendaItem> = vec![];
    if selected == today {
        list.extend(agenda::overdue_items(&snap, local, today, 30));
    }
    let items = agenda::items_for_day(&snap, local, true, selected);
    list.extend(if selected == today { agenda::order_by_now(items, now) } else { items });

    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if list.is_empty() {
            ui.add_space(20.0);
            ui.label(RichText::new(t("Заметок на этот день нет")).color(m.on_surface_variant));
        }
        for it in &list {
            row(ui, app, st, m, it, selected == today && agenda::is_past(it, now), en);
        }
    });
}

fn row(ui: &mut Ui, app: &mut App, st: &mut TasksUi, m: &M3, it: &AgendaItem, past: bool, en: bool) {
    let key = it.note_id.clone().zip(it.base_date);
    let editing = st.editing.as_ref().is_some_and(|(b, id, _)| Some((id.clone(), *b)) == key);
    Frame::new().fill(m.surface_container_low).corner_radius(CornerRadius::same(12)).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let dim = if it.done || past { 0.5 } else { 1.0 };
        ui.horizontal(|ui| {
            if let Some((id, base)) = &key {
                let mut done = it.done;
                if ui.checkbox(&mut done, "").changed() {
                    tasks::toggle_done(&mut app.notes, *base, id, it.date);
                    app.notes_changed();
                }
            } else {
                let (r, _) = ui.allocate_exact_size(vec2(4.0, 30.0), Sense::hover());
                ui.painter().rect_filled(r, 2, m.tertiary);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let mut title = RichText::new(&it.title).size(15.0).color(alpha(if it.overdue { m.error } else { m.on_surface }, dim));
                if it.done {
                    title = title.strikethrough();
                }
                if it.priority >= 3 {
                    title = title.family(fonts::ui_bold());
                }
                ui.label(title);
                let mut sub = if it.overdue { tv("просрочено · {d}", &[("d", &cal::short_date(it.date, en))]) } else { agenda::time_range(it, app.cfg.format.hour12, en) };
                for tag in &it.tags {
                    sub.push_str(&format!("  #{tag}"));
                }
                if it.repeat.is_some() {
                    sub.push_str(&format!("  ⟳ {}", repeat_label(it.repeat)));
                }
                ui.label(RichText::new(sub).size(12.0).color(alpha(m.on_surface_variant, dim)));
                if !it.description.is_empty() && !editing {
                    ui.label(RichText::new(&it.description).size(12.0).color(alpha(m.on_surface_variant, dim)));
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let icon = |ui: &mut Ui, g: char, tip: &str| ui.add(Button::new(RichText::new(g.to_string()).family(fonts::icons())).frame(false)).on_hover_text(t(tip)).clicked();
                if let Some((id, base)) = &key {
                    if icon(ui, '\u{E74D}', "Удалить") {
                        tasks::remove(&mut app.notes, *base, id);
                        app.notes_changed();
                    }
                    if icon(ui, '\u{E70F}', "Изменить") {
                        st.editing = if editing { None } else { tasks::find_mut(&mut app.notes, *base, id).map(|n| (*base, id.clone(), Draft { text: n.text.clone(), time: n.time.clone().unwrap_or_default(), end_time: n.end_time.clone().unwrap_or_default(), description: n.description.clone().unwrap_or_default(), priority: n.priority.unwrap_or(0), tags: n.tags.clone().unwrap_or_default().join(" "), repeat: n.repeat })) };
                    }
                    if it.overdue && ui.add(Button::new(t("На сегодня"))).clicked() {
                        tasks::move_to(&mut app.notes, *base, id, chrono::Local::now().date_naive());
                        app.notes_changed();
                    }
                }
                if let Some((url, service)) = &it.join {
                    if ui.add(Button::new(RichText::new(tv("Подключиться · {s}", &[("s", service)])).color(m.on_primary_container)).fill(m.primary_container)).clicked() && agenda::is_safe_url(url) {
                        platform::open_url(url);
                    }
                }
            });
        });
        if editing {
            editor(ui, app, st, m);
        }
    });
    ui.add_space(6.0);
}

/// Правка задачи: название, время, приоритет, теги, повтор, описание.
fn editor(ui: &mut Ui, app: &mut App, st: &mut TasksUi, m: &M3) {
    let Some((base, id, d)) = st.editing.as_mut() else { return };
    ui.add_space(6.0);
    ui.add(TextEdit::singleline(&mut d.text).hint_text(t("Название")).desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)));
    ui.horizontal(|ui| {
        ui.label(t("Время"));
        ui.add(TextEdit::singleline(&mut d.time).hint_text("15:00").desired_width(70.0));
        ui.label("–");
        ui.add(TextEdit::singleline(&mut d.end_time).hint_text("16:00").desired_width(70.0));
        ui.add_space(10.0);
        ui.label(t("Приоритет"));
        for (v, label) in [(0u8, "—"), (1, "!"), (2, "!!"), (3, "!!!")] {
            let sel = d.priority == v;
            if ui.add(Button::new(label).fill(if sel { m.secondary_container } else { Color32::TRANSPARENT }).stroke(Stroke::new(1.0, m.outline))).clicked() {
                d.priority = v;
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label(t("Повтор"));
        egui::ComboBox::from_id_salt("repeat").width(190.0).selected_text(repeat_label(d.repeat)).show_ui(ui, |ui| {
            for (r, _) in REPEATS {
                ui.selectable_value(&mut d.repeat, r, repeat_label(r));
            }
        });
        ui.add_space(10.0);
        ui.add(TextEdit::singleline(&mut d.tags).hint_text(t("Теги через пробел")).desired_width(f32::INFINITY));
    });
    ui.add(TextEdit::multiline(&mut d.description).hint_text(t("Описание, ссылка на встречу")).desired_width(f32::INFINITY).desired_rows(2));
    let mut close = false;
    ui.horizontal(|ui| {
        if ui.add(Button::new(RichText::new(t("Сохранить")).color(m.on_primary)).fill(m.primary)).clicked() && !d.text.trim().is_empty() {
            if let Some(n) = tasks::find_mut(&mut app.notes, *base, id) {
                n.text = d.text.trim().to_string();
                n.time = clean_time(&d.time);
                n.end_time = n.time.as_ref().and(clean_time(&d.end_time));
                n.description = (!d.description.trim().is_empty()).then(|| d.description.trim().to_string());
                n.priority = (d.priority > 0).then_some(d.priority);
                let tags: Vec<String> = d.tags.split_whitespace().map(|x| x.trim_start_matches('#').to_string()).filter(|x| !x.is_empty()).collect();
                n.tags = (!tags.is_empty()).then_some(tags);
                n.repeat = d.repeat;
                if n.repeat.is_none() {
                    n.done_on = None;
                }
            }
            app.notes_changed();
            close = true;
        }
        if ui.button(t("Отмена")).clicked() {
            close = true;
        }
    });
    if close {
        st.editing = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_field_cleanup() {
        assert_eq!(clean_time("9:5"), Some("09:05".into()));
        assert_eq!(clean_time(" 15:00 "), Some("15:00".into()));
        assert_eq!(clean_time(""), None);
        assert_eq!(clean_time("25:00"), None);
        assert_eq!(clean_time("полдень"), None);
    }
}
