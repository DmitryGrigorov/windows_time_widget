//! Сравнение городов в один момент выбранного дня рабочего пояса.
use super::*;
use crate::{cities, config::ClockEntry, planner::hm, timecore};
use chrono::{DateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;

#[derive(Default)]
pub(super) struct State {
    compare: Option<i32>,
    // Второе вхождение повторённого часа при переводе часов назад.
    repeated_hour: Option<(NaiveDate, Tz, i32)>,
    editor: Option<Editor>,
    focus: bool,
    removed: Option<(usize, ClockEntry)>,
}

enum Editor {
    Search(String),
    Rename { zone: String, label: String },
}

fn entry(zone: &str, label: &str) -> ClockEntry {
    ClockEntry {
        id: zone.into(),
        time_zone: zone.into(),
        label: label.into(),
    }
}

fn initial(app: &App) -> Vec<ClockEntry> {
    let local = &app.cfg.local;
    let system = planner::system();
    let mut list = vec![entry(system.name(), "")];
    let mut add = |zone: &str, label: &str| {
        if let Some(item) = list.iter_mut().find(|c| c.time_zone == zone) {
            if item.label.is_empty() {
                item.label = label.into();
            }
        } else if zone.parse::<Tz>().is_ok() {
            list.push(entry(zone, label));
        }
    };
    add(
        if local.time_zone.is_empty() {
            system.name()
        } else {
            &local.time_zone
        },
        &local.label,
    );
    for c in &app.cfg.clocks {
        add(&c.time_zone, &c.label);
    }
    add(app.cfg.calendar.work.zone().name(), "");
    list
}

fn name(city: &ClockEntry, en: bool) -> String {
    cities::display_name(&city.time_zone, &city.label, en)
}

#[derive(Clone, Copy)]
struct WorkDate {
    day: NaiveDate,
    zone: Tz,
    repeated_hour: Option<i32>,
}

impl WorkDate {
    fn new(app: &App, st: &State) -> Self {
        let day = app.selected;
        let zone = app.cfg.calendar.work.zone();
        let repeated_hour = st
            .repeated_hour
            .and_then(|(d, z, h)| (d == day && z == zone).then_some(h));
        Self {
            day,
            zone,
            repeated_hour,
        }
    }

    fn instant(self, minute: i32) -> Option<DateTime<Utc>> {
        let wall = self.day.and_time(NaiveTime::MIN) + Duration::minutes(i64::from(minute));
        let local = self.zone.from_local_datetime(&wall);
        let dt = if self.repeated_hour == Some(minute / 60) {
            local.latest()
        } else {
            local.earliest()
        };
        dt.map(|dt| dt.to_utc())
    }
}

fn selected(app: &App, st: &State) -> Option<DateTime<Utc>> {
    WorkDate::new(app, st).instant(st.compare.unwrap_or(app.cfg.calendar.work.start))
}

fn set_moment(app: &mut App, st: &mut State, at: DateTime<Utc>) {
    let zone = app.cfg.calendar.work.zone();
    let dt = at.with_timezone(&zone).naive_local();
    st.repeated_hour = zone
        .from_local_datetime(&dt)
        .earliest()
        .filter(|first| first.to_utc() != at)
        .map(|_| (dt.date(), zone, planner::minute(dt) / 60));
    select_day(app, dt.date());
    st.compare = Some(planner::minute(dt));
}

fn switch(app: &mut App, st: &mut State, zone: String, comparing: bool) {
    let at = selected(app, st);
    app.cfg.calendar.work.zone = zone;
    if let Some(at) = at.filter(|_| comparing) {
        set_moment(app, st, at);
    }
}

pub(super) fn chooser(ui: &mut Ui, app: &mut App, st: &mut State, comparing: bool) -> bool {
    let en = app.cfg.language == "en";
    let zone = app.cfg.calendar.work.zone();
    let at = selected(app, st).or_else(|| WorkDate::new(app, st).instant(720));
    let mut choices = app
        .cfg
        .calendar
        .comparison_cities
        .clone()
        .unwrap_or_else(|| initial(app));
    for z in [zone, planner::system()] {
        if !choices.iter().any(|c| c.time_zone == z.name()) {
            choices.push(entry(z.name(), ""));
        }
    }
    let title = |c: &ClockEntry| {
        let n = name(c, en);
        let short = if n.chars().count() > 19 {
            format!("{}…", n.chars().take(18).collect::<String>())
        } else {
            n
        };
        match at {
            Some(dt) => format!(
                "{short}  ·  {}",
                timecore::format_utc_offset(timecore::offset_minutes(dt, &c.time_zone))
            ),
            None => short,
        }
    };
    let current = choices
        .iter()
        .find(|c| c.time_zone == zone.name())
        .expect("work zone added above");
    let button = ui.add_enabled(!app.config_blocked, Button::new(format!("{}   ▾", title(current))));
    let mut search = false;
    egui::Popup::menu(&button).show(|ui| {
        ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
            for c in choices {
                if ui
                    .selectable_label(zone.name() == c.time_zone, title(&c))
                    .on_hover_text(&c.time_zone)
                    .clicked()
                {
                    switch(app, st, c.time_zone, comparing);
                    ui.close();
                }
            }
        });
        if ui.button(t("Другой пояс…")).clicked() {
            st.editor = Some(Editor::Search(String::new()));
            st.focus = true;
            search = true;
            ui.close();
        }
    });
    search
}

fn card(m: &M3) -> Frame {
    Frame::new()
        .fill(m.surface_container)
        .corner_radius(16)
        .inner_margin(Margin::same(16))
}

fn heading(text: &str) -> RichText {
    RichText::new(t(text)).family(fonts::ui_bold()).size(18.0)
}

fn muted(text: String, m: &M3) -> RichText {
    RichText::new(text).size(13.0).color(m.on_surface_variant)
}

fn primary(ui: &mut Ui, text: String, m: &M3) -> bool {
    ui.add(
        Button::new(RichText::new(text).color(m.on_primary).family(fonts::ui_bold()))
            .fill(m.primary)
            .corner_radius(10)
            .min_size(vec2(0.0, 34.0)),
    )
    .clicked()
}

fn clock_edit(ui: &mut Ui, value: &mut i32, lo: i32, hi: i32) {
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

fn sidebar(ui: &mut Ui, app: &mut App, st: &mut State, m: &M3) {
    let en = app.cfg.language == "en";
    let base = app.cfg.calendar.work.zone();
    let city = app
        .cfg
        .calendar
        .comparison_cities
        .as_ref()
        .and_then(|v| v.iter().find(|c| c.time_zone == base.name()))
        .map_or_else(|| cities::city_name(base.name(), en), |c| name(c, en));
    card(m).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(heading("Время сравнения"));
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("‹").on_hover_text(t("Предыдущий день")).clicked() {
                select_day(app, app.selected - Duration::days(1));
            }
            ui.label(format!("{} {}", cal::short_date(app.selected, en), app.selected.year()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("›").on_hover_text(t("Следующий день")).clicked() {
                    select_day(app, app.selected + Duration::days(1));
                }
            });
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let time = st.compare.get_or_insert(app.cfg.calendar.work.start);
            ui.scope(|ui| {
                let style = ui.style().drag_value_text_style.clone();
                ui.style_mut()
                    .text_styles
                    .insert(style, FontId::new(32.0, fonts::ui_bold()));
                ui.visuals_mut().override_text_color = Some(m.primary);
                clock_edit(ui, time, 0, 1439);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(t("Сейчас")).clicked() {
                    set_moment(app, st, Utc::now());
                }
            });
        });
        ui.add_space(4.0);
        if let Some(at) = selected(app, st) {
            let offset = timecore::format_utc_offset(timecore::offset_minutes(at, base.name()));
            ui.add(egui::Label::new(muted(format!("{city}  ·  {offset}"), m)).truncate())
                .on_hover_text(base.name());
        } else {
            ui.colored_label(m.error, t("Время пропущено при переводе часов"));
        }
    });
    ui.add_space(10.0);
    card(m).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let w = &mut app.cfg.calendar.work;
        ui.label(heading("Рабочий день"));
        ui.add_space(8.0);
        ui.columns(2, |cols| {
            cols[0].label(muted(t("Начало"), m));
            clock_edit(&mut cols[0], &mut w.start, 0, w.end - 60);
            cols[1].label(muted(t("Конец"), m));
            clock_edit(&mut cols[1], &mut w.end, w.start + 60, 1440);
        });
        w.normalize();
        ui.add_space(6.0);
        ui.checkbox(&mut w.lunch, t("Обед"));
        if w.lunch {
            ui.columns(2, |cols| {
                clock_edit(&mut cols[0], &mut w.lunch_start, w.start, w.lunch_end - 15);
                clock_edit(&mut cols[1], &mut w.lunch_end, w.lunch_start + 15, w.end);
            });
        }
        let net = w.end - w.start - if w.lunch { w.lunch_end - w.lunch_start } else { 0 };
        ui.add_space(10.0);
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
        let segment = |a, b, color| {
            let x = |n| bar.left() + bar.width() * n as f32 / 1440.0;
            ui.painter().rect_filled(
                egui::Rect::from_min_max(pos2(x(a), bar.top()), pos2(x(b), bar.bottom())),
                3,
                color,
            );
        };
        segment(0, 1440, m.surface_container_highest);
        segment(w.start, w.end, m.primary);
        if w.lunch {
            segment(w.lunch_start, w.lunch_end, m.secondary_container);
        }
        ui.add_space(4.0);
        ui.label(muted(
            format!("{}  ·  {}", t("Рабочее время"), planner_ui::duration(net)),
            m,
        ));
    });
    ui.add_space(8.0);
    ui.label(muted(t("Смена рабочего пояса не переносит встречи."), m));
}

fn tone(m: &M3, day: bool) -> Color32 {
    match (m.dark, day) {
        (true, true) => Color32::from_rgb(255, 201, 125),
        (true, false) => Color32::from_rgb(159, 180, 255),
        (false, true) => Color32::from_rgb(157, 84, 8),
        (false, false) => Color32::from_rgb(52, 79, 161),
    }
}

fn daytime(min: i32) -> bool {
    (420..1140).contains(&min)
}

fn dial(ui: &mut Ui, minute: i32, m: &M3) {
    let (r, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
    let p = ui.painter();
    let c = r.center();
    let color = tone(m, daytime(minute));
    p.circle_filled(c, 21.5, alpha(color, 0.12));
    p.circle_stroke(c, 21.0, Stroke::new(1.0, alpha(color, 0.55)));
    let dir = |turns: f32| egui::Vec2::angled((turns - 0.25) * std::f32::consts::TAU);
    for hour in 0..12 {
        let v = dir(hour as f32 / 12.0);
        p.circle_filled(c + v * 17.0, if hour % 3 == 0 { 1.5 } else { 0.7 }, color);
    }
    for (period, len, width) in [(720.0, 9.0, 2.4), (60.0, 13.0, 1.6)] {
        let v = dir(minute as f32 / period);
        p.line_segment([c - v * 2.0, c + v * len], Stroke::new(width, color));
    }
    p.circle_filled(c, 2.0, color);
}

// Каждая колонка — один час рабочего пояса. Считаем смещение отдельно для каждого часа:
// при переходе на летнее время один из часов может отсутствовать.
struct Scale {
    at: Option<DateTime<Utc>>,
    hours: [Option<DateTime<Utc>>; 24],
    date: WorkDate,
    en: bool,
}

fn scale(ui: &mut Ui, axis: &Scale, zone: Tz, time: &mut i32, m: &M3) {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click_and_drag());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            true,
            format!("{} · {}", t("Шкала дня"), zone.name()),
        )
    });
    let response = response.on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    let at_x = |x: f32| (((x - r.left()) / r.width() * 96.0).round() as i32 * 15).clamp(0, 1425);
    if let Some(pos) = response
        .interact_pointer_pos()
        .filter(|_| response.clicked() || response.dragged())
    {
        let minute = at_x(pos.x);
        if *time != minute {
            *time = minute;
            ui.ctx().request_repaint();
        }
    }
    if let Some(pos) = response.hover_pos().filter(|_| !response.is_pointer_button_down_on()) {
        let minute = at_x(pos.x);
        let tip = axis.date.instant(minute).map_or_else(
            || t("Время пропущено при переводе часов"),
            |at| {
                let dt = at.with_timezone(&zone);
                format!(
                    "{}  ·  {}",
                    dt.format("%H:%M"),
                    cal::short_date(dt.date_naive(), axis.en)
                )
            },
        );
        response.on_hover_text(tip);
    }
    let p = ui.painter();
    let width = r.width() / 24.0;
    for (i, instant) in axis.hours.iter().enumerate() {
        let x = r.left() + width * i as f32;
        let local = instant.map(|dt| planner::minute(dt.with_timezone(&zone).naive_local()));
        let color = local.map_or(m.outline, |n| tone(m, daytime(n)));
        let selected = *time / 60 == i as i32;
        let cell = egui::Rect::from_min_size(pos2(x + 1.0, r.top() + 3.0), vec2(width - 2.0, 14.0));
        p.rect_filled(cell, 4, if selected { m.primary } else { alpha(color, 0.36) });
        if i % 3 == 0 {
            let label = match local {
                None => "–".into(),
                Some(n) if n % 60 == 0 => format!("{:02}", n / 60),
                Some(n) => hm(n),
            };
            p.text(
                pos2(x, r.bottom() - 9.0),
                Align2::LEFT_CENTER,
                label,
                FontId::new(12.0, egui::FontFamily::Proportional),
                m.on_surface_variant,
            );
        }
    }
    let x = r.left() + r.width() * *time as f32 / 1440.0;
    let top = pos2(x, r.top());
    p.line_segment([top, pos2(x, r.top() + 21.0)], Stroke::new(2.0, m.primary));
    p.circle_filled(top, 3.0, m.primary);
}

fn search(ui: &mut Ui, app: &mut App, st: &mut State, m: &M3) {
    let Some(Editor::Search(query)) = &mut st.editor else {
        return;
    };
    let en = app.cfg.language == "en";
    let mut close = false;
    let mut add = None;
    card(m).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let mut enter = false;
        ui.horizontal(|ui| {
            let field = ui.add(
                TextEdit::singleline(query)
                    .hint_text(t("Найти город или пояс…"))
                    .margin(vec2(10.0, 8.0))
                    .desired_width((ui.available_width() - 120.0).max(100.0)),
            );
            if std::mem::take(&mut st.focus) {
                field.request_focus();
            }
            enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            close = ui.button(t("Отмена")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
        });
        let empty = query.trim().is_empty();
        let results = if empty {
            vec!["Europe/London", "America/New_York", "Asia/Tokyo", "Asia/Dubai"]
        } else {
            crate::settings::search_zones(query, 6)
        };
        if results.is_empty() {
            ui.label(muted(
                t("Ничего не найдено. Попробуйте другое название или код пояса."),
                m,
            ));
        }
        for (i, id) in results.into_iter().enumerate() {
            let exists = app
                .cfg
                .calendar
                .comparison_cities
                .as_ref()
                .is_some_and(|v| v.iter().any(|c| c.time_zone == id));
            ui.horizontal(|ui| {
                ui.add_sized(
                    [ui.available_width() - 112.0, 31.0],
                    egui::Label::new(format!("{}   ·   {id}", cities::city_name(id, en)))
                        .halign(Align::Min)
                        .truncate(),
                );
                if exists {
                    ui.label(muted(t("В списке"), m));
                } else if ui.button(t("Добавить")).clicked() || (enter && !empty && i == 0) {
                    add = Some(id);
                }
            });
        }
    });
    if let Some(id) = add {
        if st.removed.as_ref().is_some_and(|(_, c)| c.time_zone == id) {
            st.removed = None;
        }
        app.cfg
            .calendar
            .comparison_cities
            .get_or_insert_default()
            .insert(0, entry(id, ""));
        close = true;
    }
    if close {
        st.editor = None;
    }
}

fn rename(ui: &mut Ui, city: &mut ClockEntry, st: &mut State, m: &M3) {
    let Some(Editor::Rename { zone, label }) = &mut st.editor else {
        return;
    };
    if *zone != city.time_zone {
        return;
    }
    ui.add_space(6.0);
    let mut close = false;
    ui.horizontal_wrapped(|ui| {
        let field = ui.add(
            TextEdit::singleline(label)
                .hint_text(t("Своё название"))
                .char_limit(48)
                .margin(vec2(10.0, 8.0))
                .desired_width((ui.available_width() - 220.0).clamp(128.0, 360.0)),
        );
        if std::mem::take(&mut st.focus) {
            field.request_focus();
            if let Some(mut state) = TextEdit::load_state(ui.ctx(), field.id) {
                use egui::text::{CCursor, CCursorRange};
                state.cursor.set_char_range(Some(CCursorRange::two(
                    CCursor::new(0),
                    CCursor::new(label.chars().count()),
                )));
                state.store(ui.ctx(), field.id);
            }
        }
        if primary(ui, t("Сохранить"), m) || field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
        {
            city.label = label.trim().into();
            close = true;
        }
        close |= ui.button(t("Отмена")).clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
    });
    ui.label(muted(t("Оставьте поле пустым, чтобы вернуть название города."), m));
    if close {
        st.editor = None;
    }
}

#[derive(Default)]
enum Action {
    #[default]
    None,
    Work,
    Remove,
    Pin,
}

fn action_button(ui: &mut Ui, glyph: char, tip: String) -> bool {
    let resp = ui.add(
        Button::new(RichText::new(glyph.to_string()).family(fonts::icons()).size(16.0))
            .frame(false)
            .min_size(vec2(32.0, 32.0)),
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));
    resp.on_hover_text(tip).clicked()
}

fn row(ui: &mut Ui, city: &mut ClockEntry, st: &mut State, axis: &Scale, pinned: bool, m: &M3) -> Action {
    let Ok(zone) = city.time_zone.parse::<Tz>() else {
        return Action::None;
    };
    let active = axis.date.zone == zone;
    let title = name(city, axis.en);
    let mut action = Action::None;
    let stroke = if active {
        m.primary
    } else {
        alpha(m.outline_variant, 0.65)
    };
    card(m).stroke(Stroke::new(1.0, stroke)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let wide = ui.available_width() > 595.0;
        let local = axis.at.map(|at| at.with_timezone(&zone));
        let mut actions = |ui: &mut Ui, st: &mut State| {
            ui.spacing_mut().item_spacing.x = 5.0;
            if action_button(ui, '\u{E74D}', format!("{} · {title}", t("Удалить"))) {
                action = Action::Remove;
            }
            if action_button(ui, '\u{E70F}', format!("{} · {title}", t("Переименовать"))) {
                st.editor = Some(Editor::Rename {
                    zone: city.time_zone.clone(),
                    label: title.clone(),
                });
                st.focus = true;
            }
            if !pinned && action_button(ui, '\u{E710}', format!("{} · {title}", t("Добавить на виджет")))
            {
                action = Action::Pin;
            }
            if active {
                ui.label(
                    RichText::new(t("Рабочий пояс"))
                        .color(m.primary)
                        .family(fonts::ui_bold()),
                );
            } else if ui.button(t("Сделать рабочим")).clicked() {
                action = Action::Work;
            }
        };
        ui.horizontal(|ui| {
            let width = ui.available_width();
            if let Some(dt) = local {
                dial(ui, planner::minute(dt.naive_local()), m);
            }
            let info = (width - if wide { 455.0 } else { 196.0 }).max(110.0);
            ui.allocate_ui_with_layout(vec2(info, 44.0), Layout::top_down(Align::Min), |ui| {
                ui.set_width(info);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add(egui::Label::new(RichText::new(&title).family(fonts::ui_bold()).size(19.0)).truncate())
                    .on_hover_text(&title);
                let mut detail = cities::city_name(zone.name(), axis.en);
                if let Some(at) = axis.at {
                    let off = timecore::offset_minutes(at, zone.name());
                    let diff = off - timecore::offset_minutes(at, axis.date.zone.name());
                    let utc = timecore::format_utc_offset(off);
                    detail = if detail != title {
                        format!("{detail}  ·  {utc}")
                    } else {
                        utc
                    };
                    if !active {
                        detail = format!("{}  ·  {detail}", timecore::format_diff(diff, axis.en));
                    }
                }
                ui.add(egui::Label::new(muted(detail, m)).truncate())
                    .on_hover_text(zone.name());
            });
            ui.allocate_ui_with_layout(vec2(114.0, 44.0), Layout::top_down(Align::Min), |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if let Some(dt) = local {
                    ui.label(
                        RichText::new(dt.format("%H:%M").to_string())
                            .family(fonts::ui_bold())
                            .size(24.0),
                    );
                    ui.label(muted(cal::short_date(dt.date_naive(), axis.en), m));
                } else {
                    ui.label("—");
                }
            });
            if wide {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| actions(ui, st));
            }
        });
        if !wide {
            ui.horizontal(|ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| actions(ui, st)));
        }
        rename(ui, city, st, m);
        ui.add_space(9.0);
        scale(ui, axis, zone, st.compare.get_or_insert(0), m);
    });
    action
}

fn dashboard(ui: &mut Ui, app: &mut App, st: &mut State, m: &M3) {
    let en = app.cfg.language == "en";
    let count = app.cfg.calendar.comparison_cities.as_ref().map_or(0, Vec::len);
    ui.horizontal(|ui| {
        ui.label(RichText::new(t("Мои города")).size(23.0).family(fonts::ui_bold()));
        ui.label(RichText::new(count.to_string()).size(17.0).color(m.primary));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if primary(ui, t("+ Добавить город"), m) {
                st.editor = Some(Editor::Search(String::new()));
                st.focus = true;
            }
        });
    });
    ui.add_space(5.0);
    search(ui, app, st, m);
    if let Some((index, c)) = &st.removed {
        let mut undo = false;
        let mut dismiss = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} · {}", t("Удалено"), name(c, en)));
            undo = ui.button(t("Вернуть")).clicked();
            dismiss = icon_button(ui, '\u{E711}', "Закрыть");
        });
        if undo {
            let list = app.cfg.calendar.comparison_cities.get_or_insert_default();
            list.insert((*index).min(list.len()), c.clone());
        }
        if undo || dismiss {
            st.removed = None;
        }
    }
    if app.cfg.calendar.comparison_cities.as_ref().is_none_or(|v| v.is_empty()) {
        ui.add_space(32.0);
        ui.vertical_centered(|ui| {
            ui.label(muted(t("Добавьте город, чтобы сравнить время."), m));
        });
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(muted(t("Выберите время на любой шкале"), m));
        for (day, text) in [(true, t("День")), (false, t("Ночь"))] {
            ui.label(RichText::new(format!("●  {text}")).size(13.0).color(tone(m, day)));
        }
    });
    ui.add_space(9.0);
    let date = WorkDate::new(app, st);
    let axis = Scale {
        date,
        en,
        at: selected(app, st),
        hours: std::array::from_fn(|i| date.instant(i as i32 * 60)),
    };
    let mut list = app.cfg.calendar.comparison_cities.take().unwrap_or_default();
    let mut remove = None;
    for (i, c) in list.iter_mut().enumerate() {
        let pinned = (app.cfg.local.show
            && (app.cfg.local.time_zone == c.time_zone
                || (app.cfg.local.time_zone.is_empty() && c.time_zone == planner::system().name())))
            || app.cfg.clocks.iter().any(|x| x.time_zone == c.time_zone);
        match ui
            .push_id(c.time_zone.clone(), |ui| row(ui, c, st, &axis, pinned, m))
            .inner
        {
            Action::Work => switch(app, st, c.time_zone.clone(), true),
            Action::Remove => remove = Some(i),
            Action::Pin => app.cfg.clocks.push(ClockEntry {
                id: tasks::new_id(),
                ..c.clone()
            }),
            Action::None => {}
        }
        ui.add_space(8.0);
    }
    if let Some(i) = remove {
        st.removed = Some((i, list.remove(i)));
        ui.scroll_to_rect(ui.min_rect(), Some(Align::Min));
        st.editor = None;
    }
    app.cfg.calendar.comparison_cities = Some(list);
}

pub(super) fn show(ui: &mut Ui, app: &mut App, st: &mut State, m: &M3) {
    if app.config_blocked {
        ui.colored_label(m.error, t("Настройки недоступны. Повторите загрузку в настройках."));
        return;
    }
    if app.cfg.calendar.comparison_cities.is_none() {
        app.cfg.calendar.comparison_cities = Some(initial(app));
    }
    let size = ui.available_size();
    // Встроенное окно может получить размер виджета до первого изменения размеров.
    if size.x < 690.0 {
        ScrollArea::both().id_salt("zones-stacked").show(ui, |ui| {
            ui.set_width(size.x.max(420.0));
            sidebar(ui, app, st, m);
            ui.add_space(16.0);
            dashboard(ui, app, st, m);
        });
        return;
    }
    let left = (size.x * 0.26).clamp(242.0, 320.0);
    let gap = 18.0;
    ui.spacing_mut().item_spacing.x = gap;
    ui.horizontal_top(|ui| {
        for (sidebar_visible, width) in [(true, left), (false, size.x - left - gap)] {
            ui.allocate_ui_with_layout(vec2(width, size.y), Layout::top_down(Align::Min), |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.x = 8.0;
                let mut scroll = ScrollArea::vertical()
                    .id_salt(("zones", sidebar_visible))
                    .auto_shrink([false, false]);
                if !sidebar_visible && st.focus && matches!(st.editor, Some(Editor::Search(_))) {
                    scroll = scroll.vertical_scroll_offset(0.0);
                }
                scroll.show(ui, |ui| {
                    ui.set_width(ui.available_width() - 6.0);
                    if sidebar_visible {
                        sidebar(ui, app, st, m);
                    } else {
                        dashboard(ui, app, st, m);
                    }
                });
            });
        }
    });
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn comparison_skips_spring_gap_and_preserves_second_autumn_hour_on_switch() {
        let (mut app, _kit) = crate::app::testkit::app("zone-transition");
        let mut st = State::default();
        app.cfg.calendar.work.zone = "Europe/Berlin".into();
        app.selected = NaiveDate::from_ymd_opt(2026, 3, 29).unwrap();
        st.compare = Some(150);
        assert!(selected(&app, &st).is_none());
        let at = Utc.with_ymd_and_hms(2026, 10, 25, 1, 30, 0).unwrap();
        set_moment(&mut app, &mut st, at);
        assert_eq!(st.compare, Some(150));
        assert_eq!(selected(&app, &st), Some(at));
        switch(&mut app, &mut st, "Asia/Tokyo".into(), true);
        assert_eq!(st.compare, Some(630));
        assert_eq!(selected(&app, &st), Some(at));
    }

    #[test]
    fn original_clocks_merge_by_zone_and_keep_custom_names() {
        let (mut app, _kit) = crate::app::testkit::app("zone-seed");
        app.cfg.local.time_zone = "Europe/Moscow".into();
        app.cfg.local.label = "Дом".into();
        app.cfg.clocks = vec![entry("Europe/Moscow", ""), entry("Europe/London", "Офис")];
        app.cfg.calendar.work.zone = "Europe/London".into();
        let cities = initial(&app);
        assert_eq!(cities.iter().filter(|c| c.time_zone == "Europe/Moscow").count(), 1);
        assert!(cities.contains(&entry("Europe/Moscow", "Дом")));
        assert!(cities.contains(&entry("Europe/London", "Офис")));
    }
}
