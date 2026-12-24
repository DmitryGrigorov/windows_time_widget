use super::*;
use crate::{
    planner::{self, hm, Lane, Workday},
    tasks::Stage,
};
use chrono::{NaiveTime, Utc};

#[derive(Default, Debug, PartialEq, Eq, Clone, Copy)]
pub(super) enum Span {
    Year,
    #[default]
    Month,
    Week,
}

#[derive(Default, Debug, PartialEq, Eq, Clone, Copy)]
pub(super) enum Tab {
    #[default]
    Day,
    Board,
    Zones,
}

#[derive(Default)]
pub(super) struct State {
    pub tab: Tab,
    pub span: Span,
    pub message: String,
    pub export: Option<std::path::PathBuf>,
    pub compact_plan: bool,
}

pub(super) fn lane_name(l: Lane) -> String {
    match l {
        Lane::Backlog => t("Бэклог"),
        Lane::Scheduled => t("В календаре"),
        Lane::Active => t("В работе"),
        Lane::Done => t("Готово"),
    }
}

pub(super) fn nav(ui: &mut Ui, app: &mut App, st: &mut TasksUi, m: &M3) {
    egui::Panel::top("planner-tabs")
        .resizable(false)
        .exact_size(54.0)
        .frame(
            Frame::new()
                .fill(m.surface_container)
                .inner_margin(Margin::symmetric(16, 10)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().button_padding = vec2(13.0, 8.0);
                use crate::navigation::{button, Destination};
                let narrow = ui.available_width() < 850.0;
                let compact_settings = ui.available_width() < 1050.0;
                for (tab, dest) in [
                    (Tab::Day, Destination::Calendar),
                    (Tab::Board, Destination::Board),
                    (Tab::Zones, Destination::Zones),
                ] {
                    let active = st.plan.tab == tab;
                    if button(ui, m, dest.glyph(), dest.label(), narrow && !active, Some(active)) {
                        st.select_tab(tab);
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let settings = Destination::Settings;
                    if button(ui, m, settings.glyph(), settings.label(), compact_settings, None) {
                        app.navigate(settings);
                        ui.ctx().request_repaint_of(ViewportId::ROOT);
                    }
                    crate::navigation::theme_switch(ui, app, m);
                    if button(ui, m, '\u{E737}', t("Показать виджет"), true, None) {
                        app.reveal_widget(ui.ctx());
                    }
                    ui.separator();
                    if zones::chooser(ui, app, &mut st.zones, st.plan.tab == Tab::Zones) {
                        st.select_tab(Tab::Zones);
                    }
                    if ui.available_width() > 120.0 {
                        ui.label(RichText::new(t("Рабочий пояс")).size(12.0).color(m.on_surface_variant));
                    }
                });
            });
        });
}

pub(super) fn duration(minutes: i32) -> String {
    let h = minutes / 60;
    let min = minutes % 60;
    let mut s = String::new();
    if h > 0 {
        s = format!("{h} {}", t("ч"));
    }
    if min > 0 || h == 0 {
        s.push_str(&format!(" {min} {}", t("мин")));
    }
    s.trim().to_owned()
}

pub(super) fn free_text(w: &Workday, day: NaiveDate, items: &[AgendaItem]) -> String {
    let free = w.slots(day, items).iter().map(|(a, b)| b - a).sum();
    format!("{} {}", t("Свободно"), duration(free))
}

pub(super) fn status(ui: &mut Ui, app: &App, st: &mut TasksUi, m: &M3) {
    if st.plan.message.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(&st.plan.message).color(m.primary));
        if let Some(dir) = &st.plan.export {
            if ui.button(t("Открыть папку")).clicked() {
                app.os.open_folder(dir);
            }
        }
        if ui.small_button("✕").on_hover_text(t("Закрыть")).clicked() {
            st.plan.message.clear();
            st.plan.export = None;
        }
    });
}

pub(super) fn export(app: &App, st: &mut TasksUi, it: &AgendaItem) {
    let dir = app.data_dir().join("exports");
    let file = format!("event-{}.ics", tasks::new_id());
    st.plan.export = None;
    let Some(text) = planner::ical(it, Utc::now()) else {
        st.plan.message = t("Проверьте время встречи");
        return;
    };
    let result = std::fs::create_dir_all(&dir).and_then(|_| {
        use std::io::Write;
        std::fs::File::create_new(dir.join(&file))?.write_all(text.as_bytes())
    });
    st.plan.message = match result {
        Ok(()) => {
            st.plan.export = Some(dir);
            format!("{}  ·  {file}", t("Сохранено"))
        }
        Err(e) => format!("{}  ·  {e}", t("Ошибка экспорта")),
    };
}

fn no_slot() -> String {
    t("Нет подходящего свободного интервала. Выберите другой день или укажите время.")
}
pub(super) fn bad_time() -> String {
    t("Неоднозначное или пропущенное время при переводе часов. Укажите другое время.")
}

pub(super) fn create(app: &mut App, entry: planner::Entry) -> Result<(NaiveDate, Note, NaiveDate), String> {
    let p = entry.task;
    let w = &app.cfg.calendar.work;
    let mut n = Note {
        id: tasks::new_id(),
        text: p.title,
        created_at: Utc::now().timestamp_millis(),
        priority: p.priority,
        tags: (!p.tags.is_empty()).then_some(p.tags),
        repeat: p.repeat,
        description: entry.description,
        stage: entry.backlog.then_some(Stage::Backlog),
        duration_minutes: entry.duration,
        ..Default::default()
    };
    let mut day = p.date;
    let mut display = day;
    if let Some(start) = p.time {
        let mins = |s: &str| {
            NaiveTime::parse_from_str(s, "%H:%M")
                .ok()
                .map(|t| planner::minute(day.and_time(t)))
        };
        let explicit = p.end_time.as_ref().and_then(|e| Some(mins(e)? - mins(&start)?));
        if explicit.is_some_and(|v| v <= 0) {
            return Err(t("Окончание должно быть позже начала"));
        }
        let length = explicit.map(|v| v as u16).or(entry.duration).unwrap_or(30);
        day = planner::schedule(&mut n, day, &start, entry.zone, length).ok_or_else(bad_time)?;
        let instance = if n.repeat_zone.is_some() { p.date } else { day };
        let mut item = agenda::note_item(instance, &n, day, false);
        planner::project(&mut item, w.zone());
        display = item.start.ok_or_else(bad_time)?.date();
        if explicit.is_none() && entry.duration.is_none() {
            n.end_time = None;
            n.duration_minutes = None;
        }
    } else if let Some(length) = entry.duration.filter(|_| !entry.backlog) {
        let snapshot = app.snapshot();
        day = assign_slot(w, &snapshot, day, &mut n, length)?;
    }
    Ok((day, n, display))
}

fn assign_slot(
    w: &Workday,
    snapshot: &agenda::Snapshot,
    day: NaiveDate,
    n: &mut Note,
    length: u16,
) -> Result<NaiveDate, String> {
    let items = planner::day_items(snapshot, day, w.zone());
    let now = Utc::now().with_timezone(&w.zone()).naive_local();
    let earliest = if day == now.date() {
        (planner::minute(now) / 15 + 1) * 15
    } else {
        0
    };
    let slot = w
        .slots(day, &items)
        .into_iter()
        .map(|(a, b)| (a.max(earliest), b))
        .find(|(a, b)| b - a >= i32::from(length))
        .ok_or_else(no_slot)?;
    planner::schedule(n, day, &hm(slot.0), w.zone(), length).ok_or_else(bad_time)
}

fn task_length(n: &Note, base: NaiveDate) -> Option<u16> {
    let item = agenda::note_item(base, n, base, false);
    n.duration_minutes
        .or_else(|| (item.end? - item.start?).num_minutes().try_into().ok())
}

fn move_card(app: &mut App, st: &mut TasksUi, base: NaiveDate, n: &Note, day: NaiveDate, lane: Lane) -> bool {
    let mut target = base;
    if n.stage == Some(Stage::Backlog) && matches!(lane, Lane::Scheduled | Lane::Active) {
        let w = &app.cfg.calendar.work;
        let mut planned = n.clone();
        let length = task_length(n, base).unwrap_or(30);
        match assign_slot(w, &app.snapshot(), app.selected, &mut planned, length) {
            Ok(date) => target = date,
            Err(e) => {
                st.plan.message = e;
                st.plan.export = None;
                return false;
            }
        }
        if let Some(existing) = tasks::find_mut(&mut app.notes, base, &n.id) {
            *existing = planned;
        }
        tasks::move_to(&mut app.notes, base, &n.id, target);
    }
    planner::change_lane(&mut app.notes, target, &n.id, day, lane);
    app.notes_changed();
    st.plan.message.clear();
    true
}

struct Card {
    base: NaiveDate,
    day: NaiveDate,
    note: Note,
}

pub(super) fn board(ui: &mut Ui, app: &mut App, st: &mut TasksUi, m: &M3) {
    let en = app.cfg.language == "en";
    ui.horizontal_wrapped(|ui| {
        if ui.button("‹").clicked() {
            select_day(app, app.selected - Duration::days(1));
        }
        ui.label(
            RichText::new(cal::long_date(app.selected, en))
                .size(17.0)
                .family(fonts::ui_bold()),
        );
        if ui.button("›").clicked() {
            select_day(app, app.selected + Duration::days(1));
        }
        if ui.button(t("Сегодня")).clicked() {
            select_day(
                app,
                Utc::now().with_timezone(&app.cfg.calendar.work.zone()).date_naive(),
            );
        }
        ui.label(
            RichText::new(t(
                "Новые задачи без даты попадают в бэклог. Повторы показаны за выбранный день.",
            ))
            .size(13.0)
            .color(m.on_surface_variant),
        );
    });
    ui.add_space(6.0);
    quick_add(ui, app, st, m);
    let zone = app.cfg.calendar.work.zone();
    let mut groups: [Vec<_>; 4] = Default::default();
    let occurrences = planner::day_items(&app.snapshot(), app.selected, zone);
    for (key, list) in &app.notes {
        let Some(base) = tasks::parse_key(key) else { continue };
        for n in list {
            let mut day = base;
            if n.repeat.is_some() {
                let Some(item) = occurrences.iter().find(|it| {
                    it.base_date == Some(base)
                        && it.note_id.as_ref() == Some(&n.id)
                        && it.start.is_none_or(|s| s.date() == app.selected)
                }) else {
                    continue;
                };
                day = item.date;
            }
            groups[Lane::of(n, day) as usize].push(Card {
                base,
                note: n.clone(),
                day,
            });
        }
    }
    ScrollArea::both()
        .id_salt("kanban")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width().max(885.0));
            ui.spacing_mut().item_spacing.x = 12.0;
            ui.columns(4, |cols| {
                for (i, col) in cols.iter_mut().enumerate() {
                    let lane = Lane::ALL[i];
                    let accent = [m.on_surface_variant, m.primary, m.tertiary, m.on_secondary_container][i];
                    let width = col.available_width();
                    col.horizontal(|ui| {
                        ui.label(
                            RichText::new(lane_name(lane))
                                .size(15.0)
                                .family(fonts::ui_bold())
                                .color(accent),
                        );
                        ui.label(RichText::new(groups[i].len().to_string()).color(m.on_surface_variant));
                    });
                    col.add_space(5.0);
                    if groups[i].is_empty() {
                        Frame::new()
                            .stroke(Stroke::new(1.0, m.outline_variant))
                            .corner_radius(12)
                            .show(col, |ui| {
                                ui.set_width(width - 2.0);
                                ui.set_height(56.0);
                                ui.centered_and_justified(|ui| {
                                    ui.label(RichText::new(t("Нет задач")).color(m.on_surface_variant))
                                });
                            });
                    }
                    for card in &groups[i] {
                        col.push_id((&card.note.id, card.base), |ui| {
                            show_card(ui, app, st, m, card, accent);
                        });
                        col.add_space(5.0);
                    }
                }
            });
        });
}

fn show_card(ui: &mut Ui, app: &mut App, st: &mut TasksUi, m: &M3, card: &Card, accent: Color32) {
    let en = app.cfg.language == "en";
    let zone = app.cfg.calendar.work.zone();
    let (base, day, n) = (card.base, card.day, &card.note);
    let lane = Lane::of(n, day);
    let i = lane as usize;
    let width = ui.available_width();
    Frame::new()
        .fill(m.surface_container)
        .corner_radius(12)
        .inner_margin(Margin::same(12))
        .stroke(Stroke::new(1.0, m.outline_variant))
        .show(ui, |ui| {
            ui.set_width(width - 26.0);
            ui.spacing_mut().item_spacing = vec2(5.0, 6.0);
            let mut item = agenda::note_item(day, n, base, false);
            let original = item.clone();
            planner::project(&mut item, zone);
            let date = item.start.map_or(day, |v| v.date());
            let title = RichText::new(&n.text).size(15.0).family(fonts::ui_bold());
            let title = if item.done {
                title.strikethrough().color(m.on_surface_variant)
            } else {
                title
            };
            if ui
                .add(egui::Label::new(title).wrap().sense(Sense::click()))
                .on_hover_text(t("Изменить"))
                .clicked()
            {
                if lane != Lane::Backlog {
                    select_day(app, date);
                }
                st.plan.tab = Tab::Day;
                editor::open(app, st, &item);
            }
            ui.horizontal_wrapped(|ui| {
                let label = match n.priority {
                    Some(3) => t("Высокий"),
                    Some(1) => t("Низкий"),
                    _ => t("Средний"),
                };
                let meeting = item.meeting;
                ui.label(
                    RichText::new(if meeting {
                        t("Встреча")
                    } else {
                        t("Задача")
                    })
                    .size(13.0)
                    .color(m.on_surface_variant),
                );
                ui.label(
                    RichText::new(label)
                        .size(13.0)
                        .color(if n.priority == Some(3) { m.error } else { accent }),
                );
                if let Some(length) = task_length(n, base) {
                    ui.label(RichText::new(duration(length.into())).size(13.0));
                }
                if n.repeat.is_some() {
                    ui.small(repeat_label(n.repeat));
                }
            });
            if lane != Lane::Backlog
                && ui
                    .button(format!(
                        "{}  ·  {}",
                        cal::short_date(date, en),
                        agenda::time_range(&item, app.cfg.format.hour12, en)
                    ))
                    .clicked()
            {
                select_day(app, date);
                st.plan.tab = Tab::Day;
                st.plan.compact_plan = false;
            }
            if !item.done && app.cfg.pomodoro.enabled {
                ui.horizontal(|ui| {
                    if lane == Lane::Backlog {
                        if ui.button(t("Фокус")).clicked() && move_card(app, st, base, n, day, Lane::Active) {
                            app.act(Action::FocusTask(n.text.clone()));
                            st.focus_id = Some(n.id.clone());
                        }
                    } else if focus_button(ui, app, m, &n.text) {
                        st.focus_id = Some(n.id.clone());
                        if n.repeat.is_none() && lane != Lane::Active {
                            move_card(app, st, base, n, day, Lane::Active);
                        }
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                if n.repeat.is_some() {
                    if ui
                        .button(if item.done {
                            t("Вернуть")
                        } else {
                            lane_name(Lane::Done)
                        })
                        .clicked()
                    {
                        move_card(
                            app,
                            st,
                            base,
                            n,
                            day,
                            if item.done { Lane::Scheduled } else { Lane::Done },
                        );
                    }
                } else {
                    for (arrow, next) in [("←", i.checked_sub(1)), ("→", (i < 3).then_some(i + 1))] {
                        if let Some(next) = next {
                            let to = Lane::ALL[next];
                            if ui.button(arrow).on_hover_text(lane_name(to)).clicked() {
                                move_card(app, st, base, n, day, to);
                            }
                        }
                    }
                }
                if lane != Lane::Backlog && ui.button(".ics").clicked() {
                    export(app, st, &original);
                }
                if n.repeat.is_none() && ui.button("×").on_hover_text(t("Удалить")).clicked() {
                    delete_task(app, st, base, &n.id);
                }
            });
        });
}
