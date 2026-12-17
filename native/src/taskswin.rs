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
    /// Последнее удаление — его можно отменить кнопкой «Отменить» (пока не удалили что-то ещё или не закрыли полосу)
    undo: Option<Undo>,
    deleting: Option<(String, NaiveDate)>,
}

/// Что удалено и откуда — для «Отменить».
#[derive(Clone, Debug, PartialEq)]
enum Undo {
    /// Задача и дата, под которой она хранилась
    Task(NaiveDate, crate::tasks::Note),
    Occurrence(NaiveDate, String, String),
    /// Пункты чек-листа с их местами в списке (по возрастанию)
    Checks(Vec<(usize, crate::config::ChecklistItem)>),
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

/// Кнопка-значок. Имя для экранного диктора — подсказка («Удалить»), а не символ шрифта значков.
fn icon_button(ui: &mut Ui, g: char, tip: &str) -> bool {
    let tip = t(tip);
    let resp = ui.add(Button::new(RichText::new(g.to_string()).family(fonts::icons())).frame(false));
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));
    resp.on_hover_text(tip).clicked()
}

/// Время окончания годится, только если есть начало и конец позже него.
fn end_after(start: Option<&str>, end: Option<String>) -> Option<String> {
    end.filter(|e| start.is_some_and(|s| e.as_str() > s))
}

/// Вернуть удалённое на место.
fn restore(app: &mut App, undo: Undo) {
    match undo {
        Undo::Task(base, note) => {
            tasks::add(&mut app.notes, base, note);
            app.notes_changed();
        }
        Undo::Occurrence(base, id, key) => {
            if let Some(n) = tasks::find_mut(&mut app.notes, base, &id) {
                n.excluded_dates.retain(|date| date != &key);
                app.notes_changed();
            }
        }
        Undo::Checks(list) => {
            for (i, item) in list {
                let i = i.min(app.cfg.checklist.items.len());
                app.cfg.checklist.items.insert(i, item);
            }
        }
    }
}

/// Полоса «Задача удалена · Отменить».
fn undo_bar(ui: &mut Ui, app: &mut App, st: &mut TasksUi, m: &M3) {
    let Some(undo) = st.undo.clone() else { return };
    let text = match &undo {
        Undo::Task(..) | Undo::Occurrence(..) => t("Задача удалена"),
        Undo::Checks(list) if list.len() == 1 => t("Пункт удалён"),
        Undo::Checks(list) => tv("Удалено пунктов: {n}", &[("n", &list.len().to_string())]),
    };
    Frame::new().fill(m.inverse_surface).corner_radius(8).inner_margin(Margin::symmetric(12, 6)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(text).color(m.inverse_on_surface));
            if ui.add(Button::new(RichText::new(t("Отменить")).color(m.inverse_on_surface).family(fonts::ui_bold())).frame(false)).clicked() {
                restore(app, undo);
                st.undo = None;
            }
            let close = t("Закрыть");
            let resp = ui.add(Button::new(RichText::new("✕").color(m.inverse_on_surface)).frame(false));
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &close));
            if resp.clicked() {
                st.undo = None;
            }
        });
    });
    ui.add_space(8.0);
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
        .with_title(t("Календарь — Windows Time Widget"))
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

pub(crate) fn notes_warning(ui: &mut Ui, app: &mut App, m: &M3) {
    ui.colored_label(m.error, t("Не удалось прочитать notes.json. Запись задач приостановлена, исходный файл сохранён."));
    if ui.button(t("Загрузить задачи повторно")).clicked() {
        app.notes_retry_error = app.retry_notes().err();
    }
    if let Some(e) = &app.notes_retry_error {
        ui.colored_label(m.error, e);
    }
    ui.add_space(8.0);
}

fn window(ui: &mut Ui, app: &mut App, st: &mut TasksUi) {
    let m = app.m3().clone();
    Frame::new().fill(m.surface).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        egui::Panel::left("grid").exact_size(330.0).resizable(false).frame(Frame::new().fill(m.surface_container).inner_margin(Margin::same(18))).show(ui, |ui| {
            grid(ui, app, &m);
            ui.add_space(14.0);
            if app.config_blocked {
                ui.colored_label(m.error, t("Чек-лист недоступен. Повторите загрузку в настройках."));
            } else {
                checklist(ui, app, st, &m);
            }
        });
        egui::CentralPanel::default().frame(Frame::new().fill(m.surface).inner_margin(Margin::same(22))).show(ui, |ui| {
            if app.notes_blocked {
                notes_warning(ui, app, &m);
                return;
            }
            if app.notes_save_failed {
                let p = app.data_dir().join("notes.json").display().to_string();
                ui.add(egui::Label::new(RichText::new(crate::i18n::tv("Задачи не сохраняются: нет доступа к файлу {p}", &[("p", &p)])).size(13.0).color(m.error)).wrap());
                ui.add_space(8.0);
            }
            undo_bar(ui, app, st, &m);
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
            // имя для экранного диктора (и для проверок): полная дата дня
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, *day == app.selected, cal::long_date(*day, en)));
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
            let dots = agenda::day_dots(&snap, true, *day);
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
                let gone = app.cfg.checklist.items.iter().cloned().enumerate().filter(|(_, x)| x.done).collect();
                app.cfg.checklist.items.retain(|x| !x.done);
                st.undo = Some(Undo::Checks(gone));
            }
        });
    });
    let resp = ui.add(TextEdit::singleline(&mut st.check_input).hint_text(t("Новый пункт — Enter")).desired_width(f32::INFINITY).margin(vec2(10.0, 7.0)));
    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !st.check_input.trim().is_empty() {
        let id = crate::config::unique_id("ck", &|x| app.cfg.checklist.items.iter().any(|c| c.id == x));
        app.cfg.checklist.items.push(crate::config::ChecklistItem { id, text: st.check_input.trim().to_string(), done: false });
        st.check_input.clear();
        resp.request_focus();
    }
    let mut remove = None;
    ScrollArea::vertical().id_salt("checklist").auto_shrink([false, true]).show(ui, |ui| {
        for (i, it) in app.cfg.checklist.items.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                let text = it.text.clone();
                ui.checkbox(&mut it.done, "").widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, it.done, &text));
                let mut text = RichText::new(&it.text).color(alpha(m.on_surface, if it.done { 0.55 } else { 1.0 }));
                if it.done {
                    text = text.strikethrough();
                }
                ui.label(text);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, '\u{E74D}', "Удалить") {
                        remove = Some(i);
                    }
                });
            });
        }
    });
    if let Some(i) = remove {
        let item = app.cfg.checklist.items.remove(i);
        st.undo = Some(Undo::Checks(vec![(i, item)]));
    }
}

/// Дела выбранного дня: быстрый ввод, список, правка.
fn day(ui: &mut Ui, app: &mut App, st: &mut TasksUi, m: &M3) {
    let en = app.cfg.language == "en";
    let now = chrono::Local::now().naive_local();
    let today = now.date();
    let selected = app.selected;
    if st.deleting.as_ref().is_some_and(|(_, day)| *day != selected) {
        st.deleting = None;
    }
    ui.label(RichText::new(cal::relative_days(selected, today, en).to_uppercase()).size(12.0).family(fonts::ui_bold()).color(m.primary));
    ui.label(RichText::new(cal::long_date(selected, en)).size(20.0));
    ui.add_space(10.0);

    // быстрый ввод: дата, время, приоритет и теги распознаются прямо из фразы
    if !app.cfg.calendar.local_enabled {
        ui.label(RichText::new(t("Локальные задачи видны только здесь. Напоминания о них выключены.")).size(12.0).color(m.on_surface_variant));
    }
    let (resp, add) = ui.horizontal(|ui| {
        let width = (ui.available_width() - 44.0 - ui.spacing().item_spacing.x).max(80.0);
        let field = ui.add_sized([width, 38.0], TextEdit::singleline(&mut st.input)
            .hint_text(t("Новая задача: «завтра 15:00 Созвон !! #работа»")).margin(vec2(10.0, 8.0)));
        let tip = t("Добавить задачу (Enter)");
        let button = ui.add_enabled(!st.input.trim().is_empty(), Button::new(RichText::new("+").size(20.0).color(m.on_primary))
            .min_size(vec2(40.0, 38.0)).fill(m.primary));
        button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));
        (field, button.on_hover_text(tip).clicked())
    }).inner;
    if std::mem::take(&mut st.focus_input) {
        resp.request_focus();
    }
    // Явные даты («завтра», «через неделю») считаем от сегодняшнего дня.
    let parsed = (!st.input.trim().is_empty()).then(|| {
        let mut task = parse_task(&st.input, today);
        if !task.found_date {
            task.date = selected;
        }
        task
    });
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
        // фраза — только дата и время: задача не создастся, пока нет названия (раньше Enter молча ничего не делал)
        if p.title.is_empty() {
            ui.label(RichText::new(t("Допишите, что нужно сделать")).size(12.0).color(m.error));
        }
    }
    if add || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) {
        if let Some(p) = parsed.filter(|p| !p.title.is_empty()) {
            let note = Note { id: tasks::new_id(), text: p.title, created_at: chrono::Utc::now().timestamp_millis(), time: p.time, end_time: p.end_time, priority: p.priority, tags: (!p.tags.is_empty()).then_some(p.tags), repeat: p.repeat, ..Default::default() };
            tasks::add(&mut app.notes, p.date, note);
            app.notes_changed();
            // задача могла уйти на другой день — показываем его
            app.selected = p.date;
            app.month = (p.date.year(), p.date.month());
            st.input.clear();
        }
        // поле остаётся в фокусе: можно сразу вводить следующую задачу или дописать название
        st.focus_input = true;
    }
    ui.add_space(8.0);

    let snap = app.snapshot();
    // Переключатель виджета не должен скрывать задачи в самом редакторе.
    let local = true;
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
                let resp = ui.checkbox(&mut done, "");
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, done, &it.title));
                if resp.changed() {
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
                let icon = icon_button;
                if let Some((id, base)) = &key {
                    if icon(ui, '\u{E74D}', "Удалить") {
                        if it.repeat.is_some() {
                            st.deleting = Some((id.clone(), it.date));
                        } else {
                            delete_task(app, st, *base, id);
                        }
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
                        app.os.open_url(url);
                    }
                }
            });
        });
        if let Some((id, base)) = &key {
            if st.deleting.as_ref().is_some_and(|(target, day)| target == id && *day == it.date) {
                ui.label(t("Удалить повторяющуюся задачу?"));
                ui.horizontal_wrapped(|ui| {
                    if ui.button(t("Только в этот день")).clicked() {
                        if let Some(n) = tasks::find_mut(&mut app.notes, *base, id) {
                            let date = tasks::date_key(it.date);
                            n.excluded_dates.push(date.clone());
                            st.undo = Some(Undo::Occurrence(*base, id.clone(), date));
                            app.notes_changed();
                        }
                        st.deleting = None;
                    }
                    if ui.button(RichText::new(t("Удалить серию")).color(m.error)).clicked() {
                        delete_task(app, st, *base, id);
                    }
                    if ui.button(t("Отмена")).clicked() {
                        st.deleting = None;
                    }
                });
                return;
            }
        }
        if editing {
            editor(ui, app, st, m);
        }
    });
    ui.add_space(6.0);
}

fn delete_task(app: &mut App, st: &mut TasksUi, base: NaiveDate, id: &str) {
    st.deleting = None;
    st.undo = tasks::find_mut(&mut app.notes, base, id).map(|n| Undo::Task(base, n.clone()));
    tasks::remove(&mut app.notes, base, id);
    app.notes_changed();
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
    // окончание раньше начала — подсказка, и сохранить нельзя, пока не исправят (раньше такое время сохранялось)
    let (start, end) = (clean_time(&d.time), clean_time(&d.end_time));
    // без начала задача — на весь день, окончание тогда просто не сохраняется
    let invalid_time = (!d.time.trim().is_empty() && start.is_none())
        || (!d.end_time.trim().is_empty() && end.is_none());
    let bad_end = matches!((&start, &end), (Some(a), Some(b)) if b <= a);
    if invalid_time {
        ui.label(RichText::new(t("Введите время от 00:00 до 23:59")).size(12.0).color(m.error));
    } else if bad_end {
        ui.label(RichText::new(t("Окончание должно быть позже начала")).size(12.0).color(m.error));
    }
    let mut close = false;
    ui.horizontal(|ui| {
        // без названия сохранять нечего — кнопка недоступна (раньше нажатие молча ничего не делало)
        if ui.add_enabled(!d.text.trim().is_empty() && !bad_end && !invalid_time, Button::new(RichText::new(t("Сохранить")).color(m.on_primary)).fill(m.primary)).clicked() {
            // задача могла исчезнуть, пока открыт редактор, — тогда сохранять нечего
            if let Some(n) = tasks::find_mut(&mut app.notes, *base, id) {
                n.text = d.text.trim().to_string();
                n.time = start;
                n.end_time = end_after(n.time.as_deref(), end);
                n.description = (!d.description.trim().is_empty()).then(|| d.description.trim().to_string());
                n.priority = (d.priority > 0).then_some(d.priority);
                let tags: Vec<String> = d.tags.split_whitespace().map(|x| x.trim_start_matches('#').to_string()).filter(|x| !x.is_empty()).collect();
                n.tags = (!tags.is_empty()).then_some(tags);
                n.repeat = d.repeat;
                if n.repeat.is_none() {
                    n.done_on = None;
                    n.excluded_dates.clear();
                }
                app.notes_changed();
            }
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
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn time_field_cleanup() {
        assert_eq!(clean_time("9:5"), Some("09:05".into()));
        assert_eq!(clean_time(" 15:00 "), Some("15:00".into()));
        assert_eq!(clean_time(""), None);
        assert_eq!(clean_time("25:00"), None);
        assert_eq!(clean_time("полдень"), None);
        assert_eq!(clean_time("ab:10"), None);
        assert_eq!(clean_time("10:xx"), None);
    }
}


#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod ui_tests {
    use super::*;
    use crate::app::testkit;
    use egui::accesskit::Role;
    use egui_kittest::kittest::{by, NodeT, Queryable};
    use egui_kittest::Harness;

    fn harness(app: App) -> Harness<'static, App> {
        testkit::harness(app, [1000.0, 800.0], |ui, app| {
            let mut open = true;
            show(ui.ctx(), app, &mut open);
            app.tasks_open_flag_for_test(open);
        })
    }

    /// Поле ввода по подсказке.
    fn input<'a>(h: &'a Harness<'static, App>, hint: &str) -> egui_kittest::Node<'a> {
        let hint = hint.to_string();
        h.get(by().role(Role::TextInput).predicate(move |n| n.placeholder() == Some(hint.as_str())))
    }

    fn type_into(h: &mut Harness<'static, App>, hint: &str, text: &str) {
        input(h, hint).focus();
        h.run();
        input(h, hint).type_text(text);
        h.run();
    }

    fn today() -> NaiveDate {
        chrono::Local::now().date_naive()
    }

    fn note(text: &str) -> Note {
        Note { id: tasks::new_id(), text: text.into(), ..Default::default() }
    }

    fn notes(h: &Harness<'static, App>, day: NaiveDate) -> Vec<Note> {
        h.state().notes.get(&tasks::date_key(day)).cloned().unwrap_or_default()
    }

    const QUICK: &str = "Новая задача: «завтра 15:00 Созвон !! #работа»";

    #[test]
    fn quick_add_parses_the_phrase_and_shows_the_day() {
        let (mut app, _k) = testkit::app("tasks-quick");
        app.open_tasks(today());
        let mut h = harness(app);
        type_into(&mut h, QUICK, "завтра 15:00-16:00 Созвон !! #работа каждую неделю");
        assert!(h.query_by_label_contains("Распознано:").is_some(), "подсказка, что распознано");
        h.key_press(egui::Key::Enter);
        h.run();
        let tomorrow = today().succ_opt().unwrap();
        let list = notes(&h, tomorrow);
        assert_eq!(list.len(), 1);
        let n = &list[0];
        assert_eq!((n.text.as_str(), n.time.as_deref(), n.end_time.as_deref(), n.priority), ("Созвон", Some("15:00"), Some("16:00"), Some(2)));
        assert_eq!(n.tags.as_deref(), Some(&["работа".to_string()][..]));
        assert_eq!(n.repeat, Some(Repeat::Weekly));
        assert_eq!(h.state().selected, tomorrow, "показан день новой задачи");
        // поле очищено и снова в фокусе — можно вводить следующую
        assert_eq!(input(&h, QUICK).value().as_deref(), Some(""));
        assert!(input(&h, QUICK).is_focused());
        // время без конца — в подсказке одно время
        type_into(&mut h, QUICK, "10:00 Обед");
        assert!(h.query_by_label_contains("10:00").is_some());
        h.key_press(egui::Key::Enter);
        h.run();
        // фраза без названия задачу не создаёт
        type_into(&mut h, QUICK, "завтра");
        h.key_press(egui::Key::Enter);
        h.run();
        assert_eq!(notes(&h, tomorrow).len(), 2, "только «Обед» добавлен к «Созвону»");
    }

    #[test]
    fn month_arrows_today_and_day_click() {
        let (mut app, _k) = testkit::app("tasks-grid");
        let t = today();
        app.open_tasks(t);
        let mut h = harness(app);
        h.get_by_label("\u{E76C}").click();
        h.run();
        assert_eq!(h.state().month, cal::add_months(t.year(), t.month(), 1));
        h.get_by_label("\u{E76B}").click();
        h.get_by_label("\u{E76B}").click();
        h.run();
        assert_eq!(h.state().month, cal::add_months(t.year(), t.month(), -1));
        // день прошлого месяца выбирается; день из соседнего месяца в сетке переключает месяц
        let first = NaiveDate::from_ymd_opt(h.state().month.0, h.state().month.1, 1).unwrap();
        h.get_by_label(&cal::long_date(first, false)).click();
        h.run();
        assert_eq!(h.state().selected, first);
        let outside = cal::month_matrix(first.year(), first.month()).into_iter().flatten().find(|(_, inside)| !inside).unwrap().0;
        h.get_by_label(&cal::long_date(outside, false)).click();
        h.run();
        assert_eq!(h.state().selected, outside);
        assert_eq!(h.state().month, (outside.year(), outside.month()));
        h.get_by_label("Сегодня").click();
        h.run();
        assert_eq!((h.state().selected, h.state().month), (t, (t.year(), t.month())));
    }

    #[test]
    fn checklist_add_toggle_and_clean_up() {
        let (app, _k) = testkit::app("tasks-checklist");
        let mut h = harness(app);
        type_into(&mut h, "Новый пункт — Enter", "Купить хлеб");
        h.key_press(egui::Key::Enter);
        h.run();
        type_into(&mut h, "Новый пункт — Enter", "Позвонить");
        h.key_press(egui::Key::Enter);
        h.run();
        // пустой пункт не добавляется
        type_into(&mut h, "Новый пункт — Enter", "   ");
        h.key_press(egui::Key::Enter);
        h.run();
        let items: Vec<String> = h.state().cfg.checklist.items.iter().map(|x| x.text.clone()).collect();
        assert_eq!(items, ["Купить хлеб", "Позвонить"]);
        h.get(by().role(Role::CheckBox).label("Купить хлеб")).click();
        h.run();
        assert!(h.state().cfg.checklist.items[0].done);
        h.get_by_label("Удалить выполненные (1)").click();
        h.run();
        assert_eq!(h.state().cfg.checklist.items.len(), 1);
        h.get_all_by_label("Удалить").next().unwrap().click();
        h.run();
        assert!(h.state().cfg.checklist.items.is_empty());
    }

    #[test]
    fn task_row_done_edit_and_delete() {
        let t = today();
        let mut data = tasks::NotesData::default();
        let mut n = note("Отчёт");
        n.description = Some("Старое описание".into());
        tasks::add(&mut data, t + chrono::Duration::days(2), n);
        let (mut app, _k) = testkit::app_with("tasks-row", Default::default(), data);
        app.open_tasks(t + chrono::Duration::days(2));
        let day = app.selected;
        let mut h = harness(app);
        assert!(h.query_by_label("Старое описание").is_some());
        h.get(by().role(Role::CheckBox).label("Отчёт")).click();
        h.run();
        assert!(notes(&h, day)[0].done);
        // правка: открыть, поменять поля, сохранить
        h.get_by_label("Изменить").click();
        h.run();
        let name = h.get(by().role(Role::TextInput).value("Отчёт"));
        assert_eq!(name.value().as_deref(), Some("Отчёт"));
        name.focus();
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run();
        h.get(by().role(Role::TextInput).value("Отчёт")).type_text("Годовой отчёт");
        type_into(&mut h, "15:00", "9:5");
        type_into(&mut h, "16:00", "10:30");
        type_into(&mut h, "Теги через пробел", "#работа  срочно");
        h.get_by_label("!!!").click();
        h.run();
        h.get(by().role(Role::ComboBox)).click();
        h.run();
        h.get_by_label("Каждый месяц").click();
        h.run();
        h.get_by_label("Сохранить").click();
        h.run();
        let n = &notes(&h, day)[0];
        assert_eq!(n.text, "Годовой отчёт");
        assert_eq!((n.time.as_deref(), n.end_time.as_deref(), n.priority), (Some("09:05"), Some("10:30"), Some(3)));
        assert_eq!(n.tags.clone().unwrap(), ["работа", "срочно"]);
        assert_eq!(n.repeat, Some(Repeat::Monthly));
        assert_eq!(n.description.as_deref(), Some("Старое описание"));
        assert!(h.query_by_label("Сохранить").is_none(), "редактор закрыт");
        // правка без повтора сбрасывает отметки выполнения экземпляров; «Отмена» ничего не меняет
        h.get_by_label("Изменить").click();
        h.run();
        h.get(by().role(Role::ComboBox)).click();
        h.run();
        h.get_by_label("Не повторять").click();
        h.run();
        h.get(by().role(Role::TextInput).value("09:05")).focus();
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.key_press(egui::Key::Backspace);
        h.run();
        h.get_by_label("—").click();
        h.run();
        h.get_by_label("Сохранить").click();
        h.run();
        let n = &notes(&h, day)[0];
        assert_eq!((n.repeat, n.done_on.clone(), n.priority), (None, None, None));
        h.get_by_label("Изменить").click();
        h.run();
        h.get_by_label("Отмена").click();
        h.run();
        assert!(h.query_by_label("Отмена").is_none());
        // повторное «Изменить» закрывает редактор
        h.get_by_label("Изменить").click();
        h.run();
        h.get_by_label("Изменить").click();
        h.run();
        assert!(h.query_by_label("Сохранить").is_none());
        h.get_by_label("Удалить").click();
        h.run();
        assert!(notes(&h, day).is_empty());
        assert!(h.query_by_label("Заметок на этот день нет").is_some());
    }

    #[test]
    fn save_is_unavailable_without_a_name() {
        let t = today() + chrono::Duration::days(3);
        let mut data = tasks::NotesData::default();
        tasks::add(&mut data, t, note("Задача"));
        let (mut app, _k) = testkit::app_with("tasks-empty-name", Default::default(), data);
        app.open_tasks(t);
        let mut h = harness(app);
        h.get_by_label("Изменить").click();
        h.run();
        h.get(by().role(Role::TextInput).value("Задача")).focus();
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.key_press(egui::Key::Backspace);
        h.run();
        assert!(h.get_by_label("Сохранить").accesskit_node().is_disabled());
        h.get_by_label("Сохранить").click();
        h.run();
        assert_eq!(notes(&h, t)[0].text, "Задача");
        assert!(h.query_by_label("Отмена").is_some(), "редактор остался открытым");
    }

    #[test]
    fn overdue_moves_to_today_and_meeting_link_opens() {
        let t = today();
        let mut data = tasks::NotesData::default();
        let mut late = note("Просроченная");
        late.priority = Some(3);
        late.tags = Some(vec!["дом".into()]);
        late.repeat = None;
        tasks::add(&mut data, t - chrono::Duration::days(2), late);
        let mut call = note("Созвон https://zoom.us/j/42");
        call.time = Some("00:00".into());
        tasks::add(&mut data, t, call);
        let (mut app, k) = testkit::app_with("tasks-overdue", Default::default(), data);
        app.external.push(crate::agenda::ExtEvent { id: "e1".into(), source_id: "s".into(), title: "Внешнее событие".into(), start: t.and_hms_opt(23, 58, 0).unwrap(), end: t.and_hms_opt(23, 59, 0).unwrap(), all_day: false, description: String::new(), location: String::new(), url: String::new() });
        app.notes_save_failed = true;
        app.open_tasks(t);
        let mut h = harness(app);
        assert!(h.query_by_label_contains("Задачи не сохраняются").is_some());
        assert!(h.query_by_label("Внешнее событие").is_some());
        assert!(h.query_by_label_contains("просрочено").is_some());
        h.get_by_label("Подключиться · Zoom").click();
        h.run();
        assert!(k.os.called("url https://zoom.us/j/42"));
        h.get_by_label("На сегодня").click();
        h.run();
        assert_eq!(notes(&h, t).len(), 2);
    }

    #[test]
    fn closing_the_window() {
        let (app, _k) = testkit::app("tasks-close");
        let mut h = harness(app);
        h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().events.push(egui::ViewportEvent::Close);
        h.step();
        assert!(!h.state().tasks_open_for_test());
    }

    #[test]
    fn repeat_labels() {
        assert_eq!(repeat_label(Some(Repeat::Yearly)), "Каждый год");
        assert_eq!(repeat_label(None), "Не повторять");
    }

    #[test]
    fn plain_text_shows_no_recognised_hint() {
        let (mut app, _k) = testkit::app("tasks-plain");
        app.open_tasks(today());
        let mut h = harness(app);
        type_into(&mut h, QUICK, "Купить хлеб");
        assert!(h.query_by_label_contains("Распознано:").is_none(), "распознавать нечего — подсказки нет");
    }

    #[test]
    fn deleted_task_and_checklist_items_can_be_brought_back() {
        let t = today() + chrono::Duration::days(2);
        let mut data = tasks::NotesData::default();
        let mut n = note("Отчёт");
        n.repeat = Some(Repeat::Weekly);
        tasks::add(&mut data, t, n.clone());
        let mut cfg = crate::config::AppConfig::default();
        cfg.checklist.items = vec![
            crate::config::ChecklistItem { id: "a".into(), text: "Раз".into(), done: true },
            crate::config::ChecklistItem { id: "b".into(), text: "Два".into(), done: false },
            crate::config::ChecklistItem { id: "c".into(), text: "Три".into(), done: true },
        ];
        let (mut app, _k) = testkit::app_with("tasks-undo", cfg, data);
        app.open_tasks(t);
        let mut h = harness(app);
        // задача: удалить → «Задача удалена · Отменить» → вернулась та же, со всеми полями
        h.get_all_by_label("Удалить").last().unwrap().click();
        h.run();
        assert_eq!(notes(&h, t), vec![n.clone()]);
        h.get_by_label("Только в этот день").click();
        h.run();
        let snap = h.state().snapshot();
        assert!(agenda::items_for_day(&snap, true, false, t).is_empty());
        assert_eq!(agenda::items_for_day(&snap, true, false, t + chrono::Duration::days(7)).len(), 1);
        assert_eq!(tasks::from_json(&tasks::to_json(&snap.notes)), snap.notes);
        h.get_by_label("Отменить").click();
        h.run();
        assert_eq!(notes(&h, t), vec![n.clone()]);
        h.get_all_by_label("Удалить").last().unwrap().click();
        h.run();
        h.get_by_label("Удалить серию").click();
        h.run();
        assert!(notes(&h, t).is_empty());
        assert!(h.query_by_label("Задача удалена").is_some());
        h.get_by_label("Отменить").click();
        h.run();
        assert_eq!(notes(&h, t), vec![n]);
        assert!(h.query_by_label("Задача удалена").is_none());
        // «Удалить выполненные» → отменить: пункты на прежних местах
        h.get_by_label("Удалить выполненные (2)").click();
        h.run();
        assert!(h.query_by_label("Удалено пунктов: 2").is_some());
        h.get_by_label("Отменить").click();
        h.run();
        let ids: Vec<String> = h.state().cfg.checklist.items.iter().map(|x| x.id.clone()).collect();
        assert_eq!(ids, vec!["a", "b", "c"]);
        // один пункт: удалить и закрыть полосу — удаление остаётся
        h.get_all_by_label("Удалить").next().unwrap().click();
        h.run();
        assert!(h.query_by_label("Пункт удалён").is_some());
        h.get_by_label("Закрыть").click();
        h.run();
        assert_eq!(h.state().cfg.checklist.items.len(), 2);
        assert!(h.query_by_label("Пункт удалён").is_none());
    }

    #[test]
    fn add_button_shows_new_task_even_when_hidden_on_widget() {
        let (mut app, _k) = testkit::app("tasks-local-hidden");
        app.cfg.calendar.local_enabled = false;
        app.open_tasks(today());
        let mut h = harness(app);
        type_into(&mut h, QUICK, "Тестовая задача");
        h.get_by_label("Добавить задачу (Enter)").click();
        h.run();
        assert_eq!(notes(&h, today()).len(), 1);
        assert!(h.query(by().role(Role::CheckBox).label("Тестовая задача")).is_some());
        assert!(!h.state().cfg.calendar.local_enabled);
    }

    #[test]
    fn invalid_editor_time_cannot_erase_existing_time() {
        let mut data = tasks::NotesData::default();
        tasks::add(&mut data, today(), Note { time: Some("09:00".into()), ..note("Созвон") });
        let (mut app, _k) = testkit::app_with("tasks-invalid-time", Default::default(), data);
        app.open_tasks(today());
        let mut h = harness(app);
        h.get_by_label("Изменить").click();
        h.run();
        h.get(by().role(Role::TextInput).value("09:00")).focus();
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run();
        h.get(by().role(Role::TextInput).value("09:00")).type_text("25:00");
        h.run();
        assert!(h.query_by_label("Введите время от 00:00 до 23:59").is_some());
        assert!(h.get_by_label("Сохранить").accesskit_node().is_disabled());
        assert_eq!(notes(&h, today())[0].time.as_deref(), Some("09:00"));
    }

    #[test]
    fn end_time_must_be_after_start() {
        assert_eq!(end_after(Some("10:00"), Some("11:00".into())), Some("11:00".into()));
        assert_eq!(end_after(Some("10:00"), Some("09:00".into())), None);
        assert_eq!(end_after(Some("10:00"), Some("10:00".into())), None);
        assert_eq!(end_after(None, Some("11:00".into())), None);
        let t = today() + chrono::Duration::days(3);
        let mut data = tasks::NotesData::default();
        tasks::add(&mut data, t, Note { time: Some("10:00".into()), ..note("Встреча") });
        let (mut app, _k) = testkit::app_with("tasks-end-time", Default::default(), data);
        app.open_tasks(t);
        let mut h = harness(app);
        h.get_by_label("Изменить").click();
        h.run();
        input(&h, "16:00").focus();
        h.run();
        input(&h, "16:00").type_text("09:30");
        h.run();
        assert!(h.query_by_label("Окончание должно быть позже начала").is_some());
        assert!(h.get_by_label("Сохранить").accesskit_node().is_disabled());
        // стёрли начало — задача на весь день: сохранить можно, окончание не сохраняется
        h.get(by().role(Role::TextInput).value("10:00")).focus();
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.key_press(egui::Key::Backspace);
        h.run();
        assert!(h.query_by_label("Окончание должно быть позже начала").is_none());
        h.get_by_label("Сохранить").click();
        h.run();
        let n = &notes(&h, t)[0];
        assert_eq!((n.time.as_deref(), n.end_time.as_deref()), (None, None));
    }

    #[test]
    fn phrase_without_a_title_asks_for_one_and_keeps_focus() {
        let (mut app, _k) = testkit::app("tasks-no-title");
        app.open_tasks(today());
        let mut h = harness(app);
        type_into(&mut h, QUICK, "завтра 15:00");
        assert!(h.query_by_label("Допишите, что нужно сделать").is_some());
        h.key_press(egui::Key::Enter);
        h.run();
        h.run();
        // введённое не потерялось, фокус остался в поле
        assert!(h.get(by().role(Role::TextInput).value("завтра 15:00")).is_focused());
    }

    #[test]
    fn explicit_dates_use_today_and_plain_tasks_use_selection() {
        let (mut app, _k) = testkit::app("review-tomorrow");
        let tomorrow = today().succ_opt().unwrap();
        app.open_tasks(tomorrow);
        let mut h = harness(app);
        type_into(&mut h, QUICK, "tomorrow 15:00 Call");
        h.key_press(egui::Key::Enter);
        h.run();
        assert_eq!(h.state().selected, tomorrow);
        assert_eq!(notes(&h, tomorrow).len(), 1);
        type_into(&mut h, QUICK, "Без даты");
        h.key_press(egui::Key::Enter);
        h.run();
        assert_eq!(notes(&h, tomorrow).len(), 2);
        type_into(&mut h, QUICK, "сегодня Отчёт");
        h.key_press(egui::Key::Enter);
        h.run();
        assert_eq!(notes(&h, today()).len(), 1);
    }
}
