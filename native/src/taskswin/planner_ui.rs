use super::*;
use crate::{
    cities,
    planner::{self, hm, Lane, Workday},
    tasks::Stage,
    timecore,
};
use chrono::{NaiveTime, Utc};
use chrono_tz::Tz;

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
    search: String,
    pub message: String,
    pub export: Option<std::path::PathBuf>,
    pub compact_plan: bool,
}

fn lane_name(l: Lane) -> String {
    match l {
        Lane::Backlog => t("Бэклог"),
        Lane::Scheduled => t("В календаре"),
        Lane::Active => t("В работе"),
        Lane::Done => t("Готово"),
    }
}

fn zone_label(z: Tz, en: bool) -> String {
    let name = cities::city_name(z.name(), en);
    let offset = timecore::format_utc_offset(timecore::offset_minutes(Utc::now(), z.name()));
    format!("{name}  ·  {offset}")
}

fn zones_list(app: &App) -> Vec<Tz> {
    let mut list = vec![planner::system()];
    for id in std::iter::once(&app.cfg.local.time_zone)
        .chain(app.cfg.clocks.iter().map(|c| &c.time_zone))
        .chain([&app.cfg.calendar.work.zone])
    {
        if let Ok(z) = id.parse::<Tz>() {
            if !list.contains(&z) {
                list.push(z);
            }
        }
    }
    list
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
                for (tab, name) in [
                    (Tab::Day, t("Календарь и задачи")),
                    (Tab::Board, t("Доска")),
                    (Tab::Zones, t("Часовые пояса")),
                ] {
                    let active = st.plan.tab == tab;
                    if ui
                        .add(
                            Button::new(
                                RichText::new(name)
                                    .color(if active {
                                        m.on_secondary_container
                                    } else {
                                        m.on_surface_variant
                                    })
                                    .size(14.0),
                            )
                            .fill(if active {
                                m.secondary_container
                            } else {
                                Color32::TRANSPARENT
                            })
                            .corner_radius(12),
                        )
                        .clicked()
                    {
                        st.plan.tab = tab;
                        st.deleting = None;
                        st.plan.message.clear();
                        st.plan.export = None;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let en = app.cfg.language == "en";
                    let zone = app.cfg.calendar.work.zone();
                    let button = ui.button(format!("{}   ▾", zone_label(zone, en)));
                    egui::Popup::menu(&button).show(|ui| {
                        for z in zones_list(app) {
                            if ui.selectable_label(zone == z, zone_label(z, en)).clicked() {
                                app.cfg.calendar.work.zone = z.to_string();
                            }
                        }
                        if ui.button(t("Другой пояс…")).clicked() {
                            st.plan.tab = Tab::Zones;
                        }
                    });
                    if ui.available_width() > 120.0 {
                        ui.label(RichText::new(t("Рабочий пояс")).size(12.0).color(m.on_surface_variant));
                    }
                });
            });
        });
}

fn clock_edit(ui: &mut Ui, label: String, value: &mut i32, lo: i32, hi: i32) {
    ui.label(label);
    ui.add(
        egui::DragValue::new(value)
            .speed(15.0)
            .range(lo..=hi)
            .custom_formatter(|n, _| hm(n as i32))
            .custom_parser(|s| {
                if s == "24:00" {
                    return Some(1440.0);
                }
                let t = NaiveTime::parse_from_str(s, "%H:%M").ok()?;
                Some(f64::from(
                    chrono::Timelike::hour(&t) * 60 + chrono::Timelike::minute(&t),
                ))
            }),
    );
}

pub(super) fn zones(ui: &mut Ui, app: &mut App, st: &mut TasksUi, m: &M3) {
    let en = app.cfg.language == "en";
    ScrollArea::vertical().id_salt("work-zones").show(ui, |ui| {
        let w = &mut app.cfg.calendar.work;
        ui.label(RichText::new(t("Рабочий день")).size(22.0));
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            clock_edit(ui, t("Начало"), &mut w.start, 0, w.end - 60);
            clock_edit(ui, t("Конец"), &mut w.end, w.start + 60, 1440);
            ui.add_space(16.0);
            ui.checkbox(&mut w.lunch, t("Обед"));
            if w.lunch {
                w.normalize();
                clock_edit(ui, t("с"), &mut w.lunch_start, w.start, w.lunch_end - 15);
                clock_edit(ui, t("до"), &mut w.lunch_end, w.lunch_start + 15, w.end);
            }
        });
        w.normalize();
        ui.add_space(10.0);
        ui.label(
            RichText::new(t(
                "Выберите час для сравнения на выбранную дату. Изменение пояса не переносит встречи.",
            ))
            .color(m.on_surface_variant),
        );
        let compare = st.compare.get_or_insert(w.start);
        ui.horizontal(|ui| {
            ui.label(cal::long_date(app.selected, en));
            clock_edit(ui, t("Время"), compare, 0, 1439);
            ui.label(zone_label(w.zone(), en));
        });
        let at = app.selected.and_time(NaiveTime::MIN) + Duration::minutes(i64::from(*compare));
        let base = w.zone();
        ui.add_space(14.0);
        ui.add(
            TextEdit::singleline(&mut st.plan.search)
                .hint_text(t("Найти город или пояс…"))
                .desired_width(420.0)
                .margin(vec2(12.0, 8.0)),
        );
        for id in crate::settings::search_zones(&st.plan.search, 6) {
            ui.horizontal_wrapped(|ui| {
                if ui.button(format!("{}   ·   {id}", cities::city_name(id, en))).clicked() {
                    app.cfg.calendar.work.zone = id.to_owned();
                    st.plan.search.clear();
                }
                if id != planner::system().name()
                    && !app.cfg.clocks.iter().any(|c| c.time_zone == id)
                    && ui.button(t("Добавить на виджет")).clicked()
                {
                    app.cfg.clocks.push(crate::config::ClockEntry {
                        id: tasks::new_id(),
                        time_zone: id.into(),
                        label: String::new(),
                    });
                }
            });
        }
        ui.label(
            RichText::new(t("Нажмите на город в результатах поиска, чтобы выбрать рабочий пояс."))
                .size(13.0)
                .color(m.on_surface_variant),
        );
        ui.add_space(12.0);
        for z in zones_list(app) {
            let when = planner::convert(at, base, z);
            let active = base == z;
            Frame::new()
                .fill(if active {
                    m.secondary_container
                } else {
                    m.surface_container
                })
                .corner_radius(12)
                .inner_margin(Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(cities::city_name(z.name(), en))
                                    .size(17.0)
                                    .family(fonts::ui_bold()),
                            );
                            ui.small(z.name());
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add_enabled(
                                    !active,
                                    Button::new(if active {
                                        t("Рабочий пояс")
                                    } else {
                                        t("Выбрать")
                                    }),
                                )
                                .clicked()
                            {
                                app.cfg.calendar.work.zone = z.to_string();
                            }
                            if let Some(dt) = when {
                                ui.label(RichText::new(dt.format("%H:%M").to_string()).size(23.0));
                                ui.label(cal::short_date(dt.date(), en));
                            } else {
                                ui.label(t("Время пропущено при переводе часов"));
                            }
                        });
                    });
                });
            ui.add_space(6.0);
        }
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

pub(super) fn timeline(ui: &mut Ui, app: &App, st: &mut TasksUi, m: &M3, items: &[AgendaItem]) {
    use egui::{Rect, StrokeKind};
    let w = &app.cfg.calendar.work;
    let day = app.selected;
    let mut events: Vec<_> = items
        .iter()
        .filter_map(|it| planner::interval(it, day).map(|(a, b)| (a, b, it)))
        .collect();
    events.sort_by_key(|e| e.0);
    let from = events.first().map_or(w.start, |x| w.start.min(x.0)) / 60 * 60;
    let to = (events.iter().map(|e| e.1).max().unwrap_or(w.end).max(w.end) + 59) / 60 * 60;
    let now = Utc::now().with_timezone(&w.zone()).naive_local();
    let width = ui.available_width();
    let hour = ((ui.available_height() - 32.0) * 60.0 / (to - from) as f32).clamp(46.0, 86.0);
    ScrollArea::vertical()
        .id_salt(("schedule", day))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let (area, response) = ui.allocate_exact_size(
                vec2(width - 12.0, (to - from) as f32 * hour / 60.0 + 32.0),
                Sense::click(),
            );
            let y = |v: i32| area.top() + 14.0 + (v - from) as f32 * hour / 60.0;
            let x = area.left() + 49.0;
            let r = area.right() - 3.0;
            let p = ui.painter();
            p.rect_filled(area, 12, m.surface_container_low);
            let range = |a, b| Rect::from_min_max(pos2(x, y(a)), pos2(r, y(b)));
            p.rect_filled(range(w.start, w.end), 4, alpha(m.primary, 0.045));
            for v in (from..=to).step_by(30) {
                let full = v % 60 == 0;
                p.hline(
                    x..=r,
                    y(v),
                    Stroke::new(1.0, alpha(m.outline_variant, if full { 0.65 } else { 0.23 })),
                );
                if full {
                    p.text(
                        pos2(x - 8.0, y(v)),
                        Align2::RIGHT_CENTER,
                        hm(v),
                        FontId::proportional(11.5),
                        m.on_surface_variant,
                    );
                }
            }
            if w.lunch {
                let rect = range(w.lunch_start, w.lunch_end);
                p.rect_filled(rect, 4, alpha(m.on_surface, 0.05));
                p.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    t("Обед"),
                    FontId::proportional(12.0),
                    m.on_surface_variant,
                );
            }
            // Группы пересекающихся встреч делят ширину только на время конфликта.
            let mut i = 0;
            while i < events.len() {
                let mut j = i;
                let mut end = events[i].1;
                let mut lanes = Vec::<i32>::new();
                let mut layout = Vec::new();
                while j < events.len() && events[j].0 < end {
                    let (a, b, _) = events[j];
                    let idx = lanes.iter().position(|v| *v <= a).unwrap_or(lanes.len());
                    if idx == lanes.len() {
                        lanes.push(b)
                    } else {
                        lanes[idx] = b;
                    }
                    layout.push(idx);
                    end = end.max(b);
                    j += 1;
                }
                let col = (r - x) / lanes.len() as f32;
                for (k, &idx) in layout.iter().enumerate() {
                    let (a, b, it) = events[i + k];
                    let rect = Rect::from_min_size(
                        pos2(x + idx as f32 * col, y(a) + 1.0),
                        vec2((col - 2.0).max(1.0), (y(b) - y(a) - 2.0).max(4.0)),
                    );
                    let color = if it.done {
                        m.outline
                    } else if !it.local {
                        m.tertiary
                    } else if it.priority == 3 {
                        m.error
                    } else {
                        m.primary
                    };
                    p.rect_filled(rect, 6, m.surface_container_high);
                    p.rect_filled(rect, 6, alpha(color, 0.10));
                    p.rect_stroke(rect, 6, Stroke::new(1.0, alpha(color, 0.3)), StrokeKind::Inside);
                    p.vline(rect.left() + 2.0, rect.y_range(), Stroke::new(3.0, color));
                    let times = format!("{} – {}", hm(a), hm(b));
                    let clip = p.with_clip_rect(rect.intersect(p.clip_rect()));
                    clip.text(
                        rect.left_top() + vec2(9.0, 2.0),
                        Align2::LEFT_TOP,
                        &it.title,
                        FontId::new(13.0, fonts::ui_bold()),
                        m.on_surface,
                    );
                    if rect.height() >= 34.0 {
                        clip.text(
                            rect.left_top() + vec2(9.0, 18.0),
                            Align2::LEFT_TOP,
                            &times,
                            FontId::proportional(12.0),
                            m.on_surface_variant,
                        );
                    }
                    if ui.rect_contains_pointer(rect) {
                        response.clone().on_hover_text(format!("{}  ·  {times}", it.title));
                    }
                }
                i = j;
            }
            if now.date() == day && (from..=to).contains(&planner::minute(now)) {
                let pos = y(planner::minute(now));
                p.hline(x..=r, pos, Stroke::new(1.5, m.error));
                p.circle_filled(pos2(x, pos), 3.0, m.error);
            }
            if response.clicked() {
                if let Some(point) = response.interact_pointer_pos() {
                    let v = (((point.y - y(from)) * 4.0 / hour).floor() as i32 * 15 + from).clamp(0, 1439);
                    if !events.iter().any(|e| e.0 <= v && v < e.1) {
                        let input = st.input.trim();
                        let title = input
                            .split_once(' ')
                            .filter(|(token, _)| clean_time(token).is_some())
                            .map_or(input, |(_, title)| title);
                        st.input = format!("{} {}", hm(v), if clean_time(title).is_some() { "" } else { title });
                        st.focus_input = true;
                    }
                }
            }
        });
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
            ui.label(if item.done {
                title.strikethrough().color(m.on_surface_variant)
            } else {
                title
            });
            ui.horizontal_wrapped(|ui| {
                let label = match n.priority {
                    Some(3) => t("Высокий"),
                    Some(1) => t("Низкий"),
                    _ => t("Средний"),
                };
                let meeting = planner::is_meeting(&n.text);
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
                        }
                    } else if focus_button(ui, app, m, &n.text) && n.repeat.is_none() && lane != Lane::Active {
                        move_card(app, st, base, n, day, Lane::Active);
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
