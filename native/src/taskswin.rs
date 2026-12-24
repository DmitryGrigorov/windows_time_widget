//! Окно «Календарь и задачи»: сетка месяца слева, дела выбранного дня справа, быстрый ввод фразой
//! («завтра 15:00 Созвон !! #работа»), правка, перенос и удаление задач.
use crate::agenda::{self, AgendaItem};
use crate::app::App;
use crate::calendar as cal;
use crate::fonts;
use crate::i18n::{t, tv};
use crate::platform;
mod planner_ui;
mod editor;
mod timeline;
mod zones;
use planner_ui::Span;
use crate::navigation::Page;
use crate::planner;
use crate::tasks::{self, Note, Repeat};
use crate::theme::{alpha, M3};
use crate::view::Action;
use chrono::{Datelike, Duration, NaiveDate};
use egui::{pos2, vec2, Align, Align2, Button, Color32, CornerRadius, FontId, Frame, Layout, Margin, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, ViewportBuilder, ViewportId};

#[derive(Default)]
pub struct TasksUi {
    plan: planner_ui::State,
    zones: zones::State,
    /// Строка быстрого ввода
    input: String,
    editing: Option<editor::Draft>,
    timeline: timeline::State,
    /// Связь с задачей, выбранной для фокуса в планировщике, даже у одноимённых задач.
    focus_id: Option<String>,
    focus_input: bool,
    /// Новый пункт чек-листа
    check_input: String,
    /// Последнее добавление или удаление, доступное для отмены.
    undo: Option<Undo>,
    deleting: Option<(String, NaiveDate)>,
}

/// Снимок для отмены последней операции.
#[derive(Clone, Debug, PartialEq)]
enum Undo {
    Added(NaiveDate, Note),
    Moved { old: NaiveDate, before: Box<Note>, new: NaiveDate, after: Box<Note> },
    Canceled(NaiveDate, Note),
    /// Задача и дата, под которой она хранилась
    Task(NaiveDate, crate::tasks::Note),
    Occurrence(NaiveDate, String, String),
    /// Пункты чек-листа с их местами в списке (по возрастанию)
    Checks(Vec<(usize, crate::config::ChecklistItem)>),
}

impl TasksUi {
    pub fn focus(&mut self) {
        self.plan.compact_plan = false;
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
        Undo::Moved { old, before, new, after } => {
            if let Some(n) = tasks::find_mut(&mut app.notes, new, &after.id) {
                *n = *before;
                tasks::move_to(&mut app.notes, new, &after.id, old);
                app.notes_changed();
            }
        }
        Undo::Added(base, note) => {
            tasks::remove(&mut app.notes, base, &note.id);
            app.notes_changed();
        }
        Undo::Task(base, note) | Undo::Canceled(base, note) => {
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
    let check = match &undo {
        Undo::Added(base, note) => Some((base, note)),
        Undo::Moved { new, after, .. } => Some((new, after.as_ref())),
        _ => None,
    };
    if let Some((base, note)) = check {
        if tasks::find_mut(&mut app.notes, *base, &note.id).as_deref() != Some(note) {
            st.undo = None;
            return;
        }
    }
    let text = match &undo {
        Undo::Moved { after, .. } => format!("{} · {}", t("Время изменено"), after.text),
        Undo::Added(_, note) | Undo::Canceled(_, note) => {
            let action = if matches!(undo, Undo::Added(..)) { t("Добавлено") } else { t("Отменено") };
            format!("{action}  ·  {}", note.text)
        }
        Undo::Task(..) | Undo::Occurrence(..) => t("Задача удалена"),
        Undo::Checks(list) if list.len() == 1 => t("Пункт удалён"),
        Undo::Checks(list) => tv("Удалено пунктов: {n}", &[("n", &list.len().to_string())]),
    };
    Frame::new().fill(m.inverse_surface).corner_radius(8).inner_margin(Margin::symmetric(12, 6)).show(ui, |ui| {
        ui.horizontal(|ui| {
            let label = if matches!(undo, Undo::Canceled(..)) { t("Вернуть") } else { t("Отменить") };
            ui.add_sized([(ui.available_width()-145.0).clamp(64.0,480.0),24.0], egui::Label::new(RichText::new(text).color(m.inverse_on_surface)).truncate());
            if ui.add(Button::new(RichText::new(label).color(m.inverse_on_surface).family(fonts::ui_bold())).frame(false)).clicked() {
                st.undo = match &undo {
                    Undo::Added(base, note) => Some(Undo::Canceled(*base, note.clone())),
                    _ => None,
                };
                restore(app, undo);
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
        .with_title(crate::navigation::title())
        .with_inner_size([1260.0, app.hooks.settings_height.unwrap_or(782.0)])
        .with_min_inner_size([780.0, 520.0])
        .with_icon(egui::IconData { rgba, width: w, height: h });
    let mut st = app.take_tasks_ui();
    crate::app::show_child(ctx, ViewportId::from_hash_of("workspace"), builder, |ui, _class| {
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            *open = false;
        }
        crate::navigation::focus_window(ui, &mut app.workspace.raise);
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

/// Клавиши сетки (когда не идёт ввод текста): стрелки — дни, PageUp / PageDown — месяцы, Home — сегодня.
const NAV_KEYS: [egui::Key; 7] = [egui::Key::ArrowLeft, egui::Key::ArrowRight, egui::Key::ArrowUp, egui::Key::ArrowDown, egui::Key::PageUp, egui::Key::PageDown, egui::Key::Home];

fn key_move(sel: NaiveDate, today: NaiveDate, key: egui::Key) -> Option<NaiveDate> {
    use egui::Key::*;
    match key {
        ArrowLeft => Some(sel - Duration::days(1)),
        ArrowRight => Some(sel + Duration::days(1)),
        ArrowUp => Some(sel - Duration::days(7)),
        ArrowDown => Some(sel + Duration::days(7)),
        PageUp => sel.checked_sub_months(chrono::Months::new(1)),
        PageDown => sel.checked_add_months(chrono::Months::new(1)),
        Home => Some(today),
        _ => None,
    }
}

fn select_day(app: &mut App, d: NaiveDate) {
    app.selected = d;
    app.month = (d.year(), d.month());
}

fn window(ui: &mut Ui, app: &mut App, st: &mut TasksUi) {
    let m = app.m3().clone();
    if app.workspace.page() == Page::Day && !ui.ctx().egui_wants_keyboard_input() && !ui.input(|i| i.modifiers.alt) {
        let today = chrono::Utc::now().with_timezone(&app.cfg.calendar.work.zone()).date_naive();
        let key = ui.input(|i| NAV_KEYS.into_iter().find(|k| i.key_pressed(*k)));
        if let Some(d) = key.and_then(|k| key_move(app.selected, today, k)) {
            select_day(app, d);
        }
    }
    Frame::new().fill(m.surface).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        let before = app.workspace.page();
        planner_ui::nav(ui, app, st, &m);
        if app.workspace.page() != before {
            st.deleting = None;
            ui.ctx().request_repaint();
        }
        if app.workspace.in_settings() {
            crate::settings::content(ui, app);
            return;
        }
        if app.workspace.page() == Page::Day {
            let sidebar = if ui.available_width() < 980.0 { 255.0 } else { 310.0 };
            egui::Panel::left("grid")
                .exact_size(sidebar)
                .resizable(false)
                .frame(Frame::new().fill(m.surface_container).inner_margin(Margin::same(18)))
                .show(ui, |ui| {
                    ScrollArea::vertical().id_salt("planner-sidebar").auto_shrink([false, false]).show(ui, |ui| {
                        grid(ui, app, &m, &mut st.plan.span);
                        ui.add_space(14.0);
                        if app.cfg.pomodoro.enabled {
                            pomo_mini(ui, app, st, &m);
                            ui.add_space(14.0);
                        }
                        if app.config_blocked {
                            ui.colored_label(m.error, t("Чек-лист недоступен. Повторите загрузку в настройках."));
                        } else {
                            checklist(ui, app, st, &m);
                        }
                    });
                });
        }
        egui::CentralPanel::default().frame(Frame::new().fill(m.surface).inner_margin(Margin::same(18))).show(ui, |ui| {
            if app.workspace.page() == Page::Zones {
                zones::show(ui, app, &mut st.zones, &m);
                return;
            }
            if app.notes_blocked {
                notes_warning(ui, app, &m);
                return;
            }
            if app.notes_save_failed {
                let p = app.data_dir().join("notes.json").display().to_string();
                ui.add(
                    egui::Label::new(
                        RichText::new(crate::i18n::tv("Задачи не сохраняются: нет доступа к файлу {p}", &[("p", &p)])).size(13.0).color(m.error),
                    )
                    .wrap(),
                );
                ui.add_space(8.0);
            }
            undo_bar(ui, app, st, &m);
            planner_ui::status(ui, app, st, &m);
            if app.workspace.page() == Page::Board {
                planner_ui::board(ui, app, st, &m);
            } else {
                day(ui, app, st, &m)
            }
        });
    });
}

/// Сетка месяца: клик по дню выбирает его.
fn shift_grid(app: &mut App, span: Span, delta: i32) {
    let (year, month) = app.month;
    match span {
        Span::Year => app.month = (year + delta, month),
        Span::Month => app.month = cal::add_months(year, month, delta),
        Span::Week => select_day(app, app.selected + Duration::weeks(delta.into())),
    }
}

fn grid(ui: &mut Ui, app: &mut App, m: &M3, span: &mut Span) {
    let en = app.cfg.language == "en";
    let zone = app.cfg.calendar.work.zone();
    let today = chrono::Utc::now().with_timezone(&zone).date_naive();
    let (year, month) = app.month;
    ui.horizontal(|ui| {
        let heading = if *span == Span::Year { year.to_string() } else { cal::month_title(year, month, en) };
        ui.label(RichText::new(heading).size(18.0).family(fonts::ui_bold()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let arrow = |ui: &mut Ui, g: char| ui.add(Button::new(RichText::new(g.to_string()).family(fonts::icons())).frame(false)).clicked();
            if arrow(ui, '\u{E76C}') {
                shift_grid(app, *span, 1);
            }
            if arrow(ui, '\u{E76B}') {
                shift_grid(app, *span, -1);
            }
            if ui.add(Button::new(t("Сегодня")).frame(false)).clicked() {
                app.selected = today;
                app.month = (today.year(), today.month());
            }
        });
    });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        for (mode, label) in [(Span::Year, t("Год")), (Span::Month, t("Месяц")), (Span::Week, t("Неделя"))] {
            if ui.selectable_value(span, mode, label).clicked() && mode == Span::Week {
                select_day(app, app.selected);
            }
        }
    });
    if *span == Span::Year {
        for row in 0..4 {
            ui.columns(3, |cols| {
                for (i, col) in cols.iter_mut().enumerate() {
                    let mo = row * 3 + i as u32 + 1;
                    let selected = (year, mo) == (app.selected.year(), app.selected.month());
                    if col.add_sized([col.available_width(), 36.0], Button::new(cal::month_abbr(mo, en)).selected(selected)).clicked() {
                        app.month = (year, mo);
                        *span = Span::Month;
                    }
                }
            });
        }
        return;
    }
    let cell = ((ui.available_width()) / 7.0).floor();
    let (rect, _) = ui.allocate_exact_size(vec2(cell * 7.0, 18.0), Sense::hover());
    for (i, name) in cal::weekday_names(en).iter().enumerate() {
        ui.painter().text(
            pos2(rect.left() + cell * (i as f32 + 0.5), rect.center().y),
            Align2::CENTER_CENTER,
            name,
            FontId::proportional(12.0),
            if i >= 5 { m.tertiary } else { m.on_surface_variant },
        );
    }
    let snap = app.snapshot();
    for row in cal::month_matrix(year, month) {
        if *span == Span::Week && !row.iter().any(|(d, _)| *d == app.selected) {
            continue;
        }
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
            let color = if is_today {
                m.on_primary
            } else if i >= 5 {
                m.tertiary
            } else {
                m.on_surface
            };
            ui.painter().text(
                center,
                Align2::CENTER_CENTER,
                day.day(),
                FontId::proportional(14.0),
                alpha(color, if *inside || is_today { 1.0 } else { 0.4 }),
            );
            let dots = if zone == planner::system() {
                agenda::day_dots(&snap, true, *day)
            } else {
                planner::day_items(&snap, *day, zone).iter().filter(|i| !i.done).take(3).map(|i| i.local).collect()
            };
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

/// Мини-таймер Pomodoro: кольцо со временем, фаза и задача, старт / пауза, пропустить, сброс.
fn pomo_mini(ui: &mut Ui, app: &mut App, st: &mut TasksUi, m: &M3) {
    use crate::pomodoro::{format_clock, profile, Cmd, Phase};
    let en = app.cfg.language == "en";
    let now = chrono::Utc::now().timestamp_millis();
    let s = app.pomo().clone();
    let prof = profile(&app.cfg.pomodoro.profile_id);
    let idle = s.phase == Phase::Idle;
    let linked = st.focus_id.as_ref().and_then(|id| {
        app.notes.iter().find_map(|(key,list)| {
            let note = list.iter().find(|n| &n.id == id && n.text == s.task)?;
            let base = tasks::parse_key(key)?;
            let mut item = agenda::note_item(base, note, base, false);
            planner::project(&mut item, app.cfg.calendar.work.zone());
            Some(item)
        })
    });
    let color = if s.phase.is_break() { m.tertiary } else { m.primary };
    let mut cmd = None;
    Frame::new().fill(m.surface_container_high).corner_radius(12).inner_margin(Margin::same(10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let shown = if idle { if prof.flow { 0 } else { prof.work as i64 * 60_000 } } else { s.display(now) };
            let clock = format_clock(shown);
            let (r, resp) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &clock));
            let rad = 24.0;
            ui.painter().circle_stroke(r.center(), rad, Stroke::new(4.0, alpha(color, 0.22)));
            if let Some(arc) = crate::view::progress_arc(r.center(), rad, s.progress(now), Stroke::new(4.0, color)) {
                ui.painter().add(arc);
            }
            ui.painter().text(r.center(), Align2::CENTER_CENTER, clock, FontId::proportional(13.0), m.on_surface);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(crate::i18n::translate(s.status_label(), en)).size(12.0).family(fonts::ui_bold()).color(color));
                let task = if !s.task.is_empty() { s.task.clone() } else if idle { t("Над чем работаем?") } else { t("Без задачи") };
                ui.add(egui::Label::new(RichText::new(task).size(13.0)).truncate());
                ui.horizontal(|ui| {
                    let main = if s.running { ('\u{E769}', "Пауза") } else if idle { ('\u{E768}', "Старт") } else { ('\u{E768}', "Продолжить") };
                    if icon_button(ui, main.0, main.1) {
                        cmd = Some(Cmd::Toggle);
                    }
                    ui.add_enabled_ui(!idle, |ui| {
                        if icon_button(ui, '\u{E893}', "Пропустить этап") {
                            cmd = Some(Cmd::Skip);
                        }
                        if icon_button(ui, '\u{E72C}', "Сбросить") {
                            cmd = Some(Cmd::Reset);
                        }
                    });
                    if let Some(item) = &linked {
                        if icon_button(ui, '\u{E70F}', "Изменить задачу в фокусе") {
                            if item.repeat.is_none() {
                                select_day(app, item.start.map_or(item.date, |s| s.date()));
                            }
                            editor::open(app, st, item);
                        }
                    }
                });
            });
        });
    });
    if let Some(c) = cmd {
        app.act(Action::Pomodoro(c));
    }
}

/// «Фокус» у задачи: запускает таймер на ней; если она уже в фокусе — показывает оставшееся время, клик — пауза.
pub(crate) fn focus_button(ui: &mut Ui, app: &mut App, m: &M3, title: &str) -> bool {
    let now = chrono::Utc::now().timestamp_millis();
    let active = app.pomo().is_task(title);
    let text = if active { crate::pomodoro::format_clock(app.pomo().display(now)) } else { t("Фокус") };
    let button = if active { Button::new(RichText::new(text).color(m.on_primary)).fill(m.primary) } else { Button::new(text).stroke(Stroke::new(1.0, m.outline_variant)) };
    let tip = t(if !active { "Начать фокус на задаче" } else if app.pomo().running { "Пауза" } else { "Продолжить" });
    if ui.add(button).on_hover_text(tip).clicked() {
        app.act(Action::FocusTask(title.to_string()));
        return true;
    }
    false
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
    let zone = app.cfg.calendar.work.zone();
    let now = chrono::Utc::now().with_timezone(&zone).naive_local();
    let today = now.date();
    let selected = app.selected;

    ui.label(RichText::new(cal::relative_days(selected, today, en).to_uppercase()).size(12.0).family(fonts::ui_bold()).color(m.primary));
    let snapshot = app.snapshot();
    let items = planner::day_items(&snapshot, selected, zone);
    let editing_here = st.editing.as_ref().is_some_and(|d| d.page == selected);
    if st.deleting.as_ref().is_some_and(|(id, day)| !items.iter().any(|it| it.note_id.as_ref() == Some(id) && it.date == *day)) {
        st.deleting = None;
    }
    let wide = ui.available_width() >= 780.0;
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(cal::long_date(selected, en)).size(20.0));
        if !editing_here {
            ui.label(RichText::new(planner_ui::free_text(&app.cfg.calendar.work, selected, &items)).color(m.on_surface_variant));
            if ui.button(t("Создать…")).clicked() {
                editor::begin(app, st, None);
            }
        }
        if !wide {
            if editing_here {
                if ui.button(if st.timeline.show_form { t("Расписание") } else { t("Редактор") }).clicked() {
                    st.timeline.show_form = !st.timeline.show_form;
                }
            } else {
                ui.toggle_value(&mut st.plan.compact_plan, t("Расписание"));
            }
        }
    });
    ui.add_space(8.0);
    if editing_here {
        editor::header(ui, app, st, m);
    } else {
        quick_add(ui, app, st, m);
    }
    if app.selected != selected { return; }
    let show_line = wide || if editing_here { !st.timeline.show_form } else { st.plan.compact_plan };
    if show_line {
        let draft = st.editing.as_ref().filter(|d|d.page==selected);
        let hint = match draft {
            Some(d) if d.series() => t("Время серии меняется в редакторе"),
            Some(d) if d.zone != zone => t("Пояс редактора отличается от рабочего. Измените время в форме."),
            Some(d) if d.anchor.is_some() => t("Щёлкните по времени окончания или потяните край выделения"),
            Some(d) if d.span().is_some_and(|(a,b)|items.iter().any(|it| !d.matches(it) && planner::interval(it,selected).is_some_and(|(c,e)| a<e && b>c))) =>
                t("В этом интервале уже есть другое дело"),
            Some(d) if d.span().is_some() => t("Потяните блок для переноса или его край для изменения времени"),
            _ => t("Выделите время мышью или щёлкните по началу и концу"),
        };
        ui.label(RichText::new(hint).size(12.0).color(m.on_surface_variant));
    }
    if wide {
        let width = ui.available_width();
        let height = ui.available_height();
        let left = (width * 0.52).min(width - 397.0);
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(vec2(left, height), Layout::top_down(Align::Min), |ui| {
                timeline::show(ui, app, st, m, &items);
            });
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                if let Some(d) = st.editing.as_mut().filter(|d| d.page == selected) {
                    editor::form(ui, d, m);
                } else {
                    ui.label(RichText::new(t("Дела дня")).family(fonts::ui_bold()).size(15.0));
                    day_list(ui, app, st, m, now, items);
                }
            });
        });
    } else if show_line {
        timeline::show(ui, app, st, m, &items);
    } else if let Some(d) = st.editing.as_mut().filter(|d| d.page == selected) {
        editor::form(ui, d, m);
    } else {
        day_list(ui, app, st, m, now, items);
    }
}

fn quick_add(ui: &mut Ui, app: &mut App, st: &mut TasksUi, m: &M3) {
    let en = app.cfg.language == "en";
    let selected = app.selected;
    let zone = app.cfg.calendar.work.zone();
    // быстрый ввод: дата, время, приоритет и теги распознаются прямо из фразы
    if !app.cfg.calendar.local_enabled {
        ui.label(RichText::new(t("Локальные задачи видны только здесь. Напоминания о них выключены.")).size(12.0).color(m.on_surface_variant));
    }
    let (resp, add) = ui
        .horizontal(|ui| {
            let full = ui.available_width() >= 760.0;
            let button_width = if full { 100.0 } else { 40.0 };
            let width = (ui.available_width() - button_width - 4.0 - ui.spacing().item_spacing.x).max(80.0);
            let field = ui.add_sized(
                [width, 38.0],
                TextEdit::singleline(&mut st.input).hint_text(t("Новая задача: «завтра 15:00 Созвон !! #работа»")).margin(vec2(10.0, 8.0)),
            );
            let tip = t("Добавить задачу (Enter)");
            let button = ui.add_enabled(
                !st.input.trim().is_empty(),
                Button::new(RichText::new(if full { t("Добавить") } else { "+".into() }).size(if full { 14.0 } else { 20.0 }).color(m.on_primary))
                    .min_size(vec2(button_width, 38.0))
                    .fill(m.primary),
            );
            button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));
            (field.on_hover_text(t("Созвон с @Петей завтра 15:00 45 мин по Берлину !high — повестка")), button.on_hover_text(tip).clicked())
        })
        .inner;
    if std::mem::take(&mut st.focus_input) {
        resp.request_focus();
    }
    // Явные даты («завтра», «через неделю») считаем от сегодняшнего дня.
    let parsed = (!st.input.trim().is_empty()).then(|| planner::parse(&st.input, selected, zone, chrono::Utc::now(), app.workspace.page() == Page::Board));
    if let Some(entry) = &parsed {
        let p = &entry.task;
        let mut hint = vec![];
        if entry.backlog {
            hint.push(t("Бэклог"));
        }
        if let Some(v) = entry.duration {
            hint.push(planner_ui::duration(v.into()));
        }
        if entry.zone != zone {
            hint.push(crate::cities::city_name(entry.zone.name(), en));
        }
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
        if let Some(entry) = parsed.filter(|p| !p.task.title.is_empty()) {
            st.plan.message.clear();
            st.plan.export = None;
            match planner_ui::create(app, entry) {
                Ok((base, note, display)) => {
                    if note.stage == Some(tasks::Stage::Backlog) {
                        app.workspace.visit(Page::Board);
                    }
                    st.undo = Some(Undo::Added(base, note.clone()));
                    tasks::add(&mut app.notes, base, note);
                    app.notes_changed();
                    select_day(app, display);
                    st.input.clear();
                }
                Err(e) => st.plan.message = e,
            }
        }
        // поле остаётся в фокусе: можно сразу вводить следующую задачу или дописать название
        st.focus_input = true;
    }
    ui.add_space(8.0);
}

fn day_list(ui: &mut Ui, app: &mut App, st: &mut TasksUi, m: &M3, now: chrono::NaiveDateTime, items: Vec<AgendaItem>) {
    let today = now.date();
    let selected = app.selected;
    let en = app.cfg.language == "en";
    let snap = app.snapshot();
    // Переключатель виджета не должен скрывать задачи в самом редакторе.
    let zone = app.cfg.calendar.work.zone();
    let is_today = selected == today;
    let overdue = if is_today { planner::overdue(&snap, today, zone) } else { vec![] };
    let items = if is_today { agenda::order_by_now(items, now) } else { items };
    let upcoming = planner::upcoming(&snap, today, selected, zone);
    let focus = is_today && app.cfg.pomodoro.enabled;

    ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if !overdue.is_empty() {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tv("Просрочено: {n}", &[("n", &overdue.len().to_string())])).size(13.0).family(fonts::ui_bold()).color(m.error),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(Button::new(t("Всё на сегодня")).frame(false)).clicked() {
                        for it in &overdue {
                            if !planner::reschedule(&mut app.notes, it, today, zone) {
                                st.plan.message = planner_ui::bad_time();
                            }
                        }
                        app.notes_changed();
                    }
                });
            });
            for it in &overdue {
                row(ui, app, st, m, it, false, focus, en);
            }
            if !items.is_empty() {
                ui.label(RichText::new(t("Задачи")).size(13.0).family(fonts::ui_bold()).color(m.on_surface_variant));
            }
        }
        if items.is_empty() && overdue.is_empty() {
            ui.add_space(20.0);
            ui.label(RichText::new(t("Заметок на этот день нет")).color(m.on_surface_variant));
        }
        for it in &items {
            row(ui, app, st, m, it, is_today && agenda::is_past(it, now), focus, en);
        }
        if !upcoming.is_empty() {
            ui.add_space(12.0);
            ui.label(RichText::new(t("Ближайшие")).size(13.0).family(fonts::ui_bold()).color(m.on_surface_variant));
            for (d, list) in &upcoming {
                let mut text = format!("{}   {}", cal::short_date(*d, en), list[0].title);
                if list.len() > 1 {
                    text.push_str(&tv(" · ещё {n}", &[("n", &(list.len() - 1).to_string())]));
                }
                if ui.add(Button::new(RichText::new(text).color(m.on_surface_variant)).frame(false)).clicked() {
                    select_day(app, *d);
                }
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn row(ui: &mut Ui, app: &mut App, st: &mut TasksUi, m: &M3, it: &AgendaItem, past: bool, focus: bool, en: bool) {
    let key = it.note_id.clone().zip(it.base_date);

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
                let mut actions = if it.local { 82.0 } else { 0.0 };
                if it.local && focus && !it.done { actions += 84.0; }
                if it.overdue { actions += 100.0; }
                ui.set_max_width((ui.available_width() - actions).max(85.0));
                ui.spacing_mut().item_spacing.y = 1.0;
                let mut title = RichText::new(&it.title).size(15.0).color(alpha(if it.overdue { m.error } else { m.on_surface }, dim));
                if it.done {
                    title = title.strikethrough();
                }
                if it.priority >= 3 {
                    title = title.family(fonts::ui_bold());
                }
                ui.label(title);
                let mut sub = if it.overdue { tv("просрочено · {d}", &[("d", &cal::short_date(it.start.map_or(it.date, |s| s.date()), en))]) } else { agenda::time_range(it, app.cfg.format.hour12, en) };
                for tag in &it.tags {
                    sub.push_str(&format!("  #{tag}"));
                }
                if it.repeat.is_some() {
                    sub.push_str(&format!("  ⟳ {}", repeat_label(it.repeat)));
                }
                ui.label(RichText::new(sub).size(12.0).color(alpha(m.on_surface_variant, dim)));
                if it.meeting { ui.label(RichText::new(t("Встреча")).size(12.0).color(m.primary)); }
                if !it.location.is_empty() { ui.label(RichText::new(&it.location).size(12.0)); }
                if !it.description.is_empty() {
                    ui.label(RichText::new(&it.description).size(12.0).color(alpha(m.on_surface_variant, dim)));
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let icon = icon_button;
                if let Some((id, base)) = &key {
                    let actions = t("Действия");
                    let more = ui.add(Button::new(RichText::new('\u{E712}'.to_string()).family(fonts::icons())).frame(false)).on_hover_text(&actions);
                    more.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &actions));
                    egui::Popup::menu(&more).show(|ui| {
                        let zone = app.cfg.calendar.work.zone();
                        let today = chrono::Utc::now().with_timezone(&zone).date_naive();
                        let mut moved = None;
                        if it.repeat.is_none() {
                            if ui.button(t("Перенести на завтра")).clicked() {
                                moved = Some(today + Duration::days(1));
                            }
                            if ui.button(t("Перенести на неделю вперёд")).clicked() {
                                moved = Some(it.start.map_or(it.date, |s| s.date()) + Duration::days(7));
                            }
                        }
                        if let Some(to) = moved {
                            if planner::reschedule(&mut app.notes, it, to, zone) {
                                app.notes_changed();
                            } else {
                                st.plan.message = planner_ui::bad_time();
                            }
                        }
                        if ui.button(t("Экспорт .ics")).clicked() {
                            if let Some(n)=tasks::find_mut(&mut app.notes,*base,id) {
                                let original=agenda::note_item(it.date,n,*base,false);
                                planner_ui::export(app,st,&original);
                            }
                        }
                        if ui.button(t("Дублировать")).clicked() {
                            tasks::duplicate(&mut app.notes, *base, id);
                            app.notes_changed();
                        }
                    });
                    if icon(ui, '\u{E74D}', "Удалить") {
                        if it.repeat.is_some() {
                            st.deleting = Some((id.clone(), it.date));
                        } else {
                            delete_task(app, st, *base, id);
                        }
                    }
                    if icon(ui, '\u{E70F}', "Изменить") {
                        editor::open(app, st, it);
                    }
                    if it.overdue && ui.add(Button::new(t("На сегодня"))).clicked() {
                        let zone = app.cfg.calendar.work.zone();
                        if planner::reschedule(&mut app.notes, it, chrono::Utc::now().with_timezone(&zone).date_naive(), zone) {
                            app.notes_changed();
                        } else {
                            st.plan.message = planner_ui::bad_time();
                        }
                    }
                    if focus && !it.done && focus_button(ui, app, m, &it.title) {
                        st.focus_id = Some(id.clone());
                        if it.repeat.is_none() {
                            planner::change_lane(&mut app.notes, *base, id, it.date, planner::Lane::Active);
                            app.notes_changed();
                        }
                    }
                }
            });
        });
        if let Some((url, service)) = &it.join {
            if ui.add(Button::new(RichText::new(tv("Подключиться · {s}", &[("s", service)])).color(m.on_primary_container)).fill(m.primary_container)).clicked() && agenda::is_safe_url(url) {
                app.os.open_url(url);
            }
        }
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
            }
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

    #[test]
    fn keys_move_the_selected_day() {
        let d = |y, m, dd| NaiveDate::from_ymd_opt(y, m, dd).unwrap();
        let (sel, today) = (d(2026, 1, 31), d(2026, 12, 18));
        assert_eq!(key_move(sel, today, egui::Key::ArrowLeft), Some(d(2026, 1, 30)));
        assert_eq!(key_move(sel, today, egui::Key::ArrowRight), Some(d(2026, 2, 1)));
        assert_eq!(key_move(sel, today, egui::Key::ArrowUp), Some(d(2026, 1, 24)));
        assert_eq!(key_move(sel, today, egui::Key::ArrowDown), Some(d(2026, 2, 7)));
        // в коротком месяце — его последний день
        assert_eq!(key_move(sel, today, egui::Key::PageDown), Some(d(2026, 2, 28)));
        assert_eq!(key_move(sel, today, egui::Key::PageUp), Some(d(2025, 12, 31)));
        assert_eq!(key_move(sel, today, egui::Key::Home), Some(today));
        assert_eq!(key_move(sel, today, egui::Key::A), None);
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
            app.workspace_open_flag_for_test(open);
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

    fn pomo_app(name: &str, data: tasks::NotesData) -> (App, testkit::Kit) {
        let mut c = crate::config::AppConfig::default();
        c.pomodoro.enabled = true;
        let (mut app, k) = testkit::app_with(name, c, data);
        app.open_tasks(today());
        (app, k)
    }

    fn press(h: &mut Harness<'static, App>, key: egui::Key) {
        h.key_press(key);
        h.run();
    }

    #[test]
    fn keyboard_moves_the_selection_unless_typing() {
        let (mut app, _k) = testkit::app("tasks-keys");
        let t = today();
        app.open_tasks(t);
        let mut h = harness(app);
        // окно открывается с фокусом в поле быстрого ввода — стрелки там двигают курсор, а не день
        press(&mut h, egui::Key::ArrowRight);
        assert_eq!(h.state().selected, t);
        // клик по дню в сетке убирает фокус из поля
        h.get(by().role(Role::Button).label(&cal::long_date(t, false))).click();
        h.run();
        press(&mut h, egui::Key::ArrowRight);
        assert_eq!(h.state().selected, t + Duration::days(1));
        press(&mut h, egui::Key::ArrowDown);
        assert_eq!(h.state().selected, t + Duration::days(8));
        assert_eq!(h.state().month, (h.state().selected.year(), h.state().selected.month()));
        press(&mut h, egui::Key::Home);
        assert_eq!(h.state().selected, t);
        press(&mut h, egui::Key::ArrowLeft);
        assert_eq!(h.state().selected, t - Duration::days(1));
        // в поле ввода стрелки двигают курсор, а не день
        type_into(&mut h, QUICK, "abc");
        press(&mut h, egui::Key::ArrowLeft);
        assert_eq!(h.state().selected, t - Duration::days(1));
    }

    #[test]
    fn overdue_group_moves_everything_to_today() {
        let t = today();
        let mut data = tasks::NotesData::default();
        tasks::add(&mut data, t - Duration::days(1), note("Вчерашняя"));
        tasks::add(&mut data, t - Duration::days(3), note("Старая"));
        tasks::add(&mut data, t, note("Сегодняшняя"));
        let (mut app, _k) = testkit::app_with("tasks-overdue-all", Default::default(), data);
        app.open_tasks(t);
        let mut h = harness(app);
        assert!(h.query_by_label("Просрочено: 2").is_some());
        assert!(h.query_by_label("Задачи").is_some());
        h.get_by_label("Всё на сегодня").click();
        h.run();
        assert_eq!(notes(&h, t).len(), 3);
        assert!(h.query_by_label_contains("Просрочено").is_none());
    }

    #[test]
    fn overdue_only_has_no_tasks_header() {
        let t = today();
        let mut data = tasks::NotesData::default();
        tasks::add(&mut data, t - Duration::days(1), note("Вчерашняя"));
        let (mut app, _k) = testkit::app_with("tasks-overdue-only", Default::default(), data);
        app.open_tasks(t);
        let h = harness(app);
        assert!(h.query_by_label("Просрочено: 1").is_some());
        assert!(h.query_by_label("Задачи").is_none());
        assert!(h.query_by_label("Заметок на этот день нет").is_none());
    }

    fn open_menu(h: &mut Harness<'static, App>) {
        h.get_all_by_label("Действия").next().unwrap().click();
        h.run();
    }

    #[test]
    fn task_menu_duplicates_and_postpones() {
        let t = today();
        let mut data = tasks::NotesData::default();
        tasks::add(&mut data, t, note("Отчёт"));
        let (mut app, _k) = testkit::app_with("tasks-menu", Default::default(), data);
        app.open_tasks(t);
        let mut h = harness(app);
        open_menu(&mut h);
        h.get_by_label("Дублировать").click();
        h.run();
        assert_eq!(notes(&h, t).iter().filter(|n| n.text == "Отчёт").count(), 2);
        open_menu(&mut h);
        h.get_by_label("Перенести на завтра").click();
        h.run();
        assert_eq!(notes(&h, t + Duration::days(1)).len(), 1);
        open_menu(&mut h);
        h.get_by_label("Перенести на неделю вперёд").click();
        h.run();
        assert_eq!(notes(&h, t + Duration::days(7)).len(), 1);
        assert!(notes(&h, t).is_empty());
    }

    #[test]
    fn repeating_task_menu_only_duplicates() {
        let t = today();
        let mut data = tasks::NotesData::default();
        let mut rep = note("Зарядка");
        rep.repeat = Some(Repeat::Daily);
        tasks::add(&mut data, t, rep);
        let (mut app, _k) = testkit::app_with("tasks-menu-rep", Default::default(), data);
        app.open_tasks(t);
        let mut h = harness(app);
        open_menu(&mut h);
        assert!(h.query_by_label("Перенести на завтра").is_none());
        h.get_by_label("Дублировать").click();
        h.run();
        assert_eq!(notes(&h, t).len(), 2);
    }

    #[test]
    fn upcoming_days_are_listed_and_open_on_click() {
        let t = today();
        let mut data = tasks::NotesData::default();
        tasks::add(&mut data, t + Duration::days(1), note("Первая"));
        tasks::add(&mut data, t + Duration::days(1), note("Вторая"));
        tasks::add(&mut data, t + Duration::days(3), note("Третья"));
        let (mut app, _k) = testkit::app_with("tasks-upcoming", Default::default(), data);
        app.open_tasks(t);
        let mut h = harness(app);
        assert!(h.query_by_label("Ближайшие").is_some());
        assert!(h.query_by_label_contains("Третья").is_some());
        h.get_by_label_contains("ещё 1").click();
        h.run();
        assert_eq!(h.state().selected, t + Duration::days(1));
        // выбранный день в «Ближайших» не повторяется
        assert!(h.query_by_label_contains("ещё 1").is_none());
    }

    #[test]
    fn focus_button_runs_the_timer_on_the_task() {
        let t = today();
        let mut data = tasks::NotesData::default();
        tasks::add(&mut data, t, note("Отчёт"));
        let mut done = note("Готово");
        done.done = true;
        tasks::add(&mut data, t, done);
        tasks::add(&mut data, t + Duration::days(1), note("Завтрашняя"));
        let (app, _k) = pomo_app("tasks-focus", data);
        let mut h = harness(app);
        // у выполненной задачи кнопки нет
        assert_eq!(h.get_all_by_label("Фокус").count(), 1);
        h.get_by_label("Фокус").click();
        h.run();
        assert!(h.state().pomo().is_task("Отчёт") && h.state().pomo().running);
        assert_eq!(notes(&h,t)[0].stage, Some(tasks::Stage::Active));
        // теперь на кнопке время; нажатие — пауза
        h.get(by().role(Role::Button).label("25:00")).click();
        h.run();
        assert!(!h.state().pomo().running);
        assert!(h.query_by_label("Фокус").is_none());
        // на другие дни таймер не запускается
        press(&mut h, egui::Key::ArrowRight);
        assert!(h.query_by_label("Фокус").is_none());
    }

    #[test]
    fn focus_editor_renames_only_the_selected_task_without_restarting() {
        let t = today();
        let mut data = tasks::NotesData::default();
        tasks::add(&mut data, t, note("Отчёт"));
        tasks::add(&mut data, t + Duration::days(1), note("Отчёт"));
        let (app, _k) = pomo_app("focus-editor", data);
        let mut h = harness(app);
        h.get_by_label("Фокус").click();
        h.run();
        let started = h.state().pomo().started_at;
        h.get_by_label("Изменить задачу в фокусе").click();
        h.run();
        h.get(by().role(Role::TextInput).value("Отчёт")).focus();
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run();
        h.get(by().role(Role::TextInput).value("Отчёт")).type_text("Итоги года");
        h.run();
        h.get_by_label("Сохранить").click();
        h.run();
        assert_eq!(notes(&h, t)[0].text, "Итоги года");
        assert_eq!(notes(&h, t + Duration::days(1))[0].text, "Отчёт");
        assert!(h.state().pomo().is_task("Итоги года") && h.state().pomo().running);
        assert_eq!(h.state().pomo().started_at, started);
    }

    #[test]
    fn pomodoro_mini_card_controls_the_timer() {
        let (app, _k) = pomo_app("tasks-mini", Default::default());
        let mut h = harness(app);
        assert!(h.query_by_label("Над чем работаем?").is_some());
        assert!(h.query_by_label("25:00").is_some());
        h.get_by_label("Старт").click();
        h.run();
        assert!(h.state().pomo().running);
        assert!(h.query_by_label("Без задачи").is_some());
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run();
        h.get_by_label("Пауза").click();
        h.run();
        assert!(!h.state().pomo().running);
        h.get_by_label("Продолжить").click();
        h.run();
        h.get_by_label("Пропустить этап").click();
        h.run();
        assert!(h.state().pomo().phase.is_break());
        h.get_by_label("Сбросить").click();
        h.run();
        assert_eq!(h.state().pomo().phase, crate::pomodoro::Phase::Idle);
    }

    #[test]
    fn pomodoro_mini_card_flowtime_and_task() {
        let mut c = crate::config::AppConfig::default();
        c.pomodoro.enabled = true;
        c.pomodoro.profile_id = "flowtime".into();
        let (mut app, _k) = testkit::app_with("tasks-mini-flow", c, Default::default());
        app.open_tasks(today());
        app.act(Action::FocusTask("Чтение".into()));
        app.act(Action::Pomodoro(crate::pomodoro::Cmd::Reset));
        let mut h = harness(app);
        assert!(h.query_by_label("00:00").is_some());
        // после сброса задача остаётся и показывается вместо подсказки
        assert!(h.query_by_label("Чтение").is_some());
        // таймер выключен — мини-карточки нет
        h.state_mut().cfg.pomodoro.enabled = false;
        h.run();
        assert!(h.query_by_label("Старт").is_none());
    }

    fn gesture(h: &mut Harness<'static, App>, from: egui::Pos2, to: egui::Pos2) {
        let button = |pos, pressed| egui::Event::PointerButton {
            pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default()
        };
        h.event(egui::Event::PointerMoved(from));
        h.run();
        h.event(button(from, true));
        h.run();
        if from != to {
            for step in 1..=4 {
                h.event(egui::Event::PointerMoved(from + (to - from) * (step as f32 / 4.0)));
                h.run();
            }
        }
        h.event(button(to, false));
        h.run();
        h.run();
    }

    fn line_at(h: &Harness<'static, App>, minute: i32) -> egui::Pos2 {
        let rect = h.get_by_label("Шкала дня").rect();
        pos2(rect.center().x, rect.top() + rect.height() * minute as f32 / 1440.0)
    }

    #[test]
    fn timeline_selects_0930_to_noon_by_drag_or_two_clicks() {
        for drag in [true, false] {
            let (mut app, _k) = testkit::app(if drag { "timeline-drag" } else { "timeline-click" });
            let day = today() + Duration::days(1);
            app.open_tasks(day);
            let mut h = testkit::harness(app, [1280.0, 900.0], |ui, app| show(ui.ctx(), app, &mut true));
            let start = line_at(&h, 570);
            if drag {
                let end = line_at(&h, 720);
                gesture(&mut h, start, end);
            } else {
                gesture(&mut h, start, start);
                let end = line_at(&h, 720);
                gesture(&mut h, end, end);
            }
            assert!(notes(&h, day).is_empty());
            h.get(by().role(Role::TextInput).value("09:30"));
            h.get(by().role(Role::TextInput).value("12:00"));
            type_into(&mut h, "Название", "Обзор");
            if drag {
                h.get_by_label("Встреча").click();
                h.run();
                type_into(&mut h, "Имена или адреса участников", "Мария");
                type_into(&mut h, "Место или переговорная", "Зал 2");
                type_into(&mut h, "Ссылка на встречу", "https://meet.google.com/abc-defg-hij");
            }
            h.get_by_label("Сохранить").click();
            h.run();
            let n = &notes(&h, day)[0];
            assert_eq!(n.meeting, Some(drag));
            assert_eq!(n.duration_minutes, Some(150));
            let item = agenda::note_item(day, n, day, true);
            assert_eq!(item.join.is_some(), drag);
            if drag {
                let export = planner::ical(&item, chrono::Utc::now()).unwrap();
                assert!(export.contains("LOCATION:Зал 2") && export.contains("Мария"));
            }
            let block = h.get_by_label("Обзор  09:30 – 12:00").rect();
            gesture(&mut h, block.center(), block.center() + vec2(0.0, 72.0));
            assert_eq!(notes(&h, day)[0].time.as_deref(), Some("10:30"));
            let block = h.get_by_label("Обзор  10:30 – 13:00").rect();
            let bottom = block.center_bottom() - vec2(0.0, 2.0);
            gesture(&mut h, bottom, bottom - vec2(0.0, 18.0));
            assert_eq!(notes(&h, day)[0].end_time.as_deref(), Some("12:45"));
            h.get_by_label("Отменить").click();
            h.run();
            assert_eq!(notes(&h, day)[0].end_time.as_deref(), Some("13:00"));
        }
    }

    #[test]
    fn compact_timeline_scrolls_and_selects_end_before_switching_to_form() {
        let (mut app, _k) = testkit::app("planner-compact-range");
        app.open_tasks(today());
        let mut h = testkit::harness(app, [800.0, 720.0], |ui, app| show(ui.ctx(), app, &mut true));
        h.get_by_label("Расписание").click();
        h.run();
        let initial = line_at(&h, 600);
        h.event(egui::Event::PointerMoved(initial));
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0,72.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Default::default(),
        });
        h.run();
        assert!(line_at(&h, 600).y > initial.y);
        let point = line_at(&h, 570);
        gesture(&mut h, point, point);
        let point = line_at(&h, 720);
        gesture(&mut h, point, point);
        h.get(by().role(Role::TextInput).value("09:30"));
        h.get(by().role(Role::TextInput).value("12:00"));
        h.get_by_label("Отмена").click();
        h.run();
        assert!(h.state().notes.is_empty());
    }

    #[test]
    fn timeline_changes_start_and_round_trips_the_work_zone() {
        let (mut app, _k) = testkit::app("planner-top-edge");
        let d = today() + Duration::days(1);
        app.cfg.calendar.work.zone = "Asia/Tokyo".into();
        app.open_tasks(d);
        let mut h = testkit::harness(app, [1280.0, 920.0], |ui, app| show(ui.ctx(), app, &mut true));
        let a = line_at(&h, 720);
        let b = line_at(&h, 570);
        gesture(&mut h, a, b);
        type_into(&mut h, "Название", "Отчёт");
        h.get_by_label("Сохранить").click();
        h.run();
        let block = h.get_by_label("Отчёт  09:30 – 12:00").rect();
        let top = block.center_top() + vec2(0.0,2.0);
        gesture(&mut h, top, top + vec2(0.0,18.0));
        let items = planner::day_items(&h.state().snapshot(), d, chrono_tz::Asia::Tokyo);
        assert_eq!(planner::interval(&items[0],d),Some((585,720)));
        h.get_by_label("Отчёт  09:45 – 12:00").click();
        h.run();
        h.get(by().role(Role::TextInput).value("09:45"));
        h.get_by_label("Отмена").click();
        h.run();
        h.get_by_label("Доска").click();
        h.run();
        h.get_by_label("Отчёт").click();
        h.run();
        h.get_by_label("Редактирование");
    }

    #[test]
    fn workspace_history_tracks_sections_and_settings_without_losing_the_date() {
        let (mut app, _k) = testkit::app("workspace-history");
        let day = today() + Duration::days(3);
        app.open_tasks(day);
        let mut h = harness(app);
        let click = |h: &mut Harness<'static, App>, label: &str| {
            h.get_by_label(label).click();
            h.run();
        };
        click(&mut h, "Доска");
        click(&mut h, "Настройки");
        assert!(h.query_by_label("Бэклог").is_none());
        h.get(by().role(Role::Tab).label("Часы")).click();
        h.run();
        click(&mut h, "Тема");
        assert_eq!(h.state().workspace.page(), Page::Settings(3));
        click(&mut h, "Назад");
        assert_eq!(h.state().workspace.page(), Page::Settings(2));
        click(&mut h, "Сравнить время");
        h.get_by_label("Мои города");
        assert!(h.query_by_label("Сравнить время").is_none());
        click(&mut h, "Назад");
        click(&mut h, "Вперёд");
        assert_eq!(h.state().workspace.page(), Page::Zones);
        click(&mut h, "Календарь и задачи");
        h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::ArrowLeft);
        h.run();
        assert_eq!(h.state().workspace.page(), Page::Zones);
        h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::ArrowRight);
        h.run();
        assert_eq!(h.state().workspace.page(), Page::Day);
        assert_eq!(h.state().selected, day);
        click(&mut h, "Настройки");
        assert_eq!(h.state().workspace.page(), Page::Settings(2));
    }

    #[test]
    fn planner_links_keep_the_date_and_draft_while_switching_pages() {
        use crate::navigation::Destination;
        let (mut app, _k) = testkit::app("planner-links");
        let day = today() + Duration::days(4);
        app.open_tasks(day);
        let mut st = app.take_tasks_ui();
        st.input = "Незавершённая встреча".into();
        app.put_tasks_ui(st);
        let mut h = harness(app);
        h.get_by_label("Доска").click();
        h.run();
        h.get_by_label("Настройки").click();
        h.run();
        assert!(h.state().settings_open_for_test());
        h.state_mut().navigate(Destination::Planner);
        h.run();
        let st = h.state_mut().take_tasks_ui();
        assert_eq!(h.state().workspace.page(), Page::Board);
        assert_eq!(st.input, "Незавершённая встреча");
        assert_eq!(h.state().selected, day);
        h.state_mut().put_tasks_ui(st);
        h.state_mut().act(Action::Navigate(Destination::Zones));
        h.run();
        h.get_by_label("Мои города");
        h.state_mut().act(Action::Navigate(Destination::Calendar));
        h.run();
        assert_eq!(h.state().workspace.page(), Page::Day);
    }

    #[test]
    fn zones_add_rename_delete_and_undo_preserve_widget_and_work_zone() {
        let (mut app, _k) = testkit::app("zone-list");
        app.cfg.calendar.comparison_cities = Some(Vec::new());
        app.cfg.calendar.work.zone = "Europe/Moscow".into();
        let widget = app.cfg.clocks.clone();
        let mut h = harness(app);
        h.get_by_label("Часовые пояса").click();
        h.run();
        h.get_by_label("+ Добавить город").click();
        h.run();
        type_into(&mut h, "Найти город или пояс…", "Токио");
        press(&mut h, egui::Key::Enter);
        h.get_by_label("Переименовать · Токио").click();
        h.run();
        h.get(by().role(Role::TextInput).value("Токио")).type_text("Офис");
        h.run();
        h.get_by_label("Сохранить").click();
        h.run();
        let saved = crate::config::AppConfig::from_json(&h.state().cfg.to_json()).unwrap();
        let list = saved.calendar.comparison_cities.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!((&*list[0].label, &*list[0].time_zone), ("Офис", "Asia/Tokyo"));
        h.get_by_label("Удалить · Офис").click();
        h.run();
        let saved = crate::config::AppConfig::from_json(&h.state().cfg.to_json()).unwrap();
        assert_eq!(saved.calendar.comparison_cities, Some(vec![]));
        h.get_by_label("Вернуть").click();
        h.run();
        let cfg = &h.state().cfg;
        assert_eq!(cfg.calendar.comparison_cities.as_ref(), Some(&list));
        assert_eq!(cfg.clocks, widget);
        assert_eq!(cfg.calendar.work.zone, "Europe/Moscow");
    }

    #[test]
    fn zones_select_time_at_minimum_window_size_and_switch_across_midnight() {
        let (mut app, _k) = testkit::app("zone-scale");
        app.cfg.calendar.work.zone = "Europe/Moscow".into();
        app.cfg.calendar.comparison_cities = Some(vec![crate::config::ClockEntry {
            time_zone: "Asia/Tokyo".into(), label: "Офис".into(), ..Default::default()
        }]);
        let date = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        app.open_tasks(date);
        let mut st = TasksUi::default();
        let mut h = testkit::harness(app, [780.0, 520.0], move |ui, app| window(ui, app, &mut st));
        h.get_by_label("Часовые пояса").click();
        h.run();
        let rect = h.get_by_label("Шкала дня · Asia/Tokyo").rect();
        assert!(rect.right() <= 780.0);
        let pos = pos2(rect.left() + rect.width() * 19.5 / 24.0, rect.center().y);
        assert!(rect.bottom() <= 520.0, "{rect:?}");
        gesture(&mut h, pos, pos);
        h.get_by_label("01:30");
        h.get_by_label("Сделать рабочим").click();
        h.run();
        assert_eq!(h.state().selected, date.succ_opt().unwrap());
        assert_eq!(h.state().cfg.calendar.work.zone, "Asia/Tokyo");
        h.get_by_label("Удалить · Офис").click();
        h.run();
        assert_eq!(h.state().cfg.calendar.work.zone, "Asia/Tokyo");
        assert_eq!(h.state().cfg.calendar.comparison_cities, Some(vec![]));
    }

    #[test]
    fn checklist_keeps_times_as_plain_text_without_scheduling() {
        let (app, _k) = testkit::app("checklist-independent");
        let mut h = harness(app);
        let text = "Завтра 09:30-12:00 Созвон !high";
        type_into(&mut h, "Новый пункт — Enter", text);
        press(&mut h, egui::Key::Enter);
        assert!(h.state().notes.is_empty());
        assert_eq!(h.state().cfg.checklist.items[0].text, text);
        h.get_by_label("Доска").click();
        h.run();
        assert!(h.query_by_label_contains("Созвон !high").is_none());
    }

    #[test]
    fn planner_board_schedules_completes_exports_and_restores() {
        let (mut app, _k) = testkit::app("planner-board");
        let d = today() + Duration::days(2);
        app.open_tasks(d);
        let mut h = testkit::harness(app, [1280.0, 820.0], |ui, app| {
            show(ui.ctx(), app, &mut true);
        });
        h.get_by_label("Дела дня");
        h.get_by_label("Доска").click();
        h.run();
        type_into(&mut h, QUICK, "Проект 3 ч !high");
        press(&mut h, egui::Key::Enter);
        assert_eq!(notes(&h, d)[0].stage, Some(tasks::Stage::Backlog));
        for expected in planner::Lane::ALL.into_iter().skip(1) {
            h.get_by_label("→").click();
            h.run();
            let n = &notes(&h, d)[0];
            assert_eq!(planner::Lane::of(n, d), expected);
            assert_eq!((n.time.as_deref(), n.end_time.as_deref()), (Some("10:00"), Some("13:00")));
        }
        h.get_by_label(".ics").click();
        h.run();
        let dir = h.state().data_dir().join("exports");
        let file = std::fs::read_dir(dir).unwrap().next().unwrap().unwrap().path();
        assert!(std::fs::read_to_string(file).unwrap().contains("SUMMARY:Проект"));
        h.get_by_label("Открыть папку");
        h.get_by_label("←").click();
        h.run();
        assert!(!notes(&h, d)[0].done);
        h.get_by_label("×").click();
        h.run();
        assert!(notes(&h, d).is_empty());
        h.get_by_label("Отменить").click();
        h.run();
        assert_eq!(notes(&h, d)[0].stage, Some(tasks::Stage::Active));
        h.get_by_label("Часовые пояса").click();
        h.run();
        h.get_by_label("Рабочий день");
    }

    #[test]
    fn planner_undo_and_restore_new_meeting() {
        let (mut app, _k) = testkit::app("planner-undo");
        app.open_tasks(today());
        let mut h = harness(app);
        type_into(&mut h, QUICK, "Созвон с @Петей завтра 15:00 45 мин по Берлину !high — повестка");
        press(&mut h, egui::Key::Enter);
        let original = h.state().notes.clone();
        let n = &original.values().next().unwrap()[0];
        assert_eq!(n.duration_minutes, Some(45));
        h.get_by_label("Отменить").click();
        h.run();
        assert!(h.state().notes.is_empty());
        h.get_by_label("Вернуть").click();
        h.run();
        assert_eq!(h.state().notes, original);
    }

    #[test]
    fn changing_days_while_editing_keeps_the_schedule_available() {
        let d = today();
        let mut data = tasks::NotesData::default();
        tasks::add(&mut data, d, note("Отчёт"));
        let (mut app, _k) = testkit::app_with("planner-edit-day", Default::default(), data);
        app.open_tasks(d);
        let mut h = harness(app);
        h.get_by_label("Изменить").click();
        h.run();
        h.get_by_label("Сохранить");
        h.get_by_label(&cal::long_date(d + Duration::days(1), false)).click();
        h.run();
        h.get_by_label("Расписание");
        h.get_by_label("Сегодня").click();
        h.run();
        h.get_by_label("Сохранить");
    }

    #[test]
    fn planner_compact_schedule_and_calendar_modes() {
        let (mut app, _k) = testkit::app("planner-modes");
        app.open_tasks(today());
        let mut h = harness(app);
        for mode in ["Год", "Неделя", "Месяц", "Расписание", "Расписание"] {
            h.get_by_label(mode).click();
            h.run();
        }
        h.get_by_label("Заметок на этот день нет");
    }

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
        // В отдельной форме закрытие доступно независимо от прокрутки полей.
        h.get_by_label("Изменить").click();
        h.run();
        h.get_by_label("Закрыть редактор").click();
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
