//! Блоки календаря для сцены виджета: сетка месяца, повестка на несколько дней, дела выбранного дня.
//! Каждый блок строится от (0,0) и возвращает фигуры, размер и области для кликов.
use crate::production::DayKind;
use crate::agenda::{self, AgendaItem, Snapshot};
use crate::calendar as cal;
use crate::i18n::translate;
use crate::theme::alpha;
use crate::view::{Action, Block, Ctx};
use chrono::{Datelike, NaiveDate, NaiveDateTime};
use egui::epaint::RectShape;
use egui::{pos2, vec2, Color32, Pos2, Rect, Shape, Stroke, StrokeKind};

pub struct CalInput<'a> {
    pub snap: &'a Snapshot,
    pub now: NaiveDateTime,
    pub selected: NaiveDate,
    /// Месяц, который показывает сетка
    pub month: (i32, u32),
    /// Таймер Pomodoro — для кнопки «фокус на задаче» у строк
    pub pomo: &'a crate::pomodoro::State,
}

fn fs(c: &Ctx) -> f32 {
    c.cfg.fonts.label.size.max(10.0)
}

/// Текст, обрезанный многоточием до ширины `max`.
fn fit(c: &Ctx, text: &str, size: f32, weight: u32, max: f32) -> std::sync::Arc<egui::Galley> {
    let g = c.galley(text, size, weight);
    if g.size().x <= max {
        return g;
    }
    let mut chars: Vec<char> = text.chars().collect();
    while chars.len() > 1 {
        chars.pop();
        let g = c.galley(format!("{}…", chars.iter().collect::<String>().trim_end()), size, weight);
        if g.size().x <= max {
            return g;
        }
    }
    g
}

/// Строка задачи или события. Возвращает высоту строки.
#[allow(clippy::too_many_arguments)]
fn item_row(c: &Ctx, ci: &CalInput, it: &AgendaItem, origin: Pos2, width: f32, today: bool, out: &mut Vec<Shape>, hits: &mut Vec<(Rect, Action)>) -> f32 {
    let m = c.m;
    let f = fs(c);
    let past = today && agenda::is_past(it, ci.now);
    // закончившееся событие — приглушённо; выполненное — зачёркнуто и бледнее
    let k = if it.done { 0.5 } else if past { 0.5 } else { 1.0 };
    let box_size = f + 4.0;
    let text_x = origin.x + box_size + 8.0;
    // кнопка «фокус на задаче» справа — у невыполненных, когда Pomodoro включён
    let focus_btn = (c.cfg.pomodoro.enabled && !it.done).then(|| Rect::from_min_size(pos2(origin.x + width - f * 2.2, origin.y + 1.0), vec2(f * 2.2, f + 6.0)));
    let text_w = (width - box_size - 8.0 - focus_btn.map_or(0.0, |r| r.width() + 6.0)).max(40.0);
    let title_color = alpha(if it.overdue { m.error } else { m.on_surface }, k);
    let title = fit(c, &it.title, f + 1.0, if it.priority >= 3 { 700 } else { 500 }, text_w);
    let sub = {
        let mut s = if it.overdue { cal::short_date(it.date, c.en) } else { agenda::time_range(it, c.cfg.format.hour12, c.en) };
        for t in &it.tags {
            s.push_str(&format!("  #{t}"));
        }
        if it.join.is_some() {
            s.push_str("  ⦿");
        }
        fit(c, &s, f - 1.0, 400, text_w)
    };
    let h = title.size().y + sub.size().y + 6.0;

    let mark = Rect::from_min_size(pos2(origin.x, origin.y + 3.0), vec2(box_size, box_size));
    if it.local {
        // флажок: клик отмечает задачу выполненной
        let border = if it.done { m.primary } else { alpha(m.outline, k) };
        out.push(Shape::Rect(RectShape::new(mark, 4, if it.done { m.primary } else { Color32::TRANSPARENT }, Stroke::new(1.6, border), StrokeKind::Inside)));
        if it.done {
            let g = c.icon('\u{E73E}', f, m.on_primary);
            out.push(Shape::galley_with_override_text_color(mark.center() - crate::view::ink_center(&g), g, m.on_primary));
        }
        if let (Some(id), Some(base)) = (&it.note_id, it.base_date) {
            hits.push((mark.expand(4.0), Action::ToggleDone { base, id: id.clone(), day: it.date }));
        }
    } else {
        // событие внешнего календаря — цветная полоска, отметить нельзя
        out.push(Shape::rect_filled(Rect::from_min_size(pos2(origin.x + box_size / 2.0 - 2.0, origin.y + 3.0), vec2(4.0, h - 8.0)), 2, alpha(m.tertiary, k)));
    }
    c.text(out, pos2(text_x, origin.y), &title, title_color);
    if it.done {
        let y = origin.y + title.size().y * 0.55;
        out.push(Shape::line_segment([pos2(text_x, y), pos2(text_x + title.size().x, y)], Stroke::new(1.0, c.col(title_color))));
    }
    c.text(out, pos2(text_x, origin.y + title.size().y + 1.0), &sub, alpha(m.on_surface_variant, k));
    if let Some(r) = focus_btn {
        let active = ci.pomo.is_task(&it.title);
        let (fill, fg) = if active { (m.primary, m.on_primary) } else { (Color32::TRANSPARENT, m.primary) };
        out.push(Shape::Rect(RectShape::new(r, 255, fill, Stroke::new(1.0, alpha(m.primary, 0.55)), StrokeKind::Inside)));
        let glyph = if !active { '\u{E916}' } else if ci.pomo.running { '\u{E769}' } else { '\u{E768}' };
        let g = c.icon(glyph, f - 1.0, fg);
        out.push(Shape::galley_with_override_text_color(r.center() - crate::view::ink_center(&g), g, c.col(alpha(fg, k.max(0.8)))));
        hits.push((r.expand(2.0), Action::FocusTask(it.title.clone())));
    }
    // клик по тексту открывает окно задач на этом дне
    hits.push((Rect::from_min_size(pos2(text_x, origin.y), vec2(text_w, h)), Action::OpenTasks(it.date)));
    h
}

/// Сетка месяца с точками событий; клик по дню выбирает его, стрелки листают месяцы.
pub fn month_grid(c: &Ctx, ci: &CalInput) -> Block {
    let m = c.m;
    let f = fs(c);
    let en = c.en;
    let today = ci.now.date();
    let show_weeks = c.cfg.calendar.show_week_numbers;
    let cell = (f * 2.5).round();
    let week_w = if show_weeks { (f * 1.8).round() } else { 0.0 };
    let width = week_w + cell * 7.0;
    let mut shapes = vec![];
    let mut hits = vec![];

    // шапка: «Ноябрь 2026» и стрелки
    let title = c.galley(cal::month_title(ci.month.0, ci.month.1, en), f + 2.0, 600);
    let head_h = (f * 2.0).round();
    c.text(&mut shapes, pos2(4.0, (head_h - title.size().y) / 2.0), &title, m.on_surface);
    hits.push((Rect::from_min_size(pos2(0.0, 0.0), vec2(title.size().x + 8.0, head_h)), Action::ThisMonth));
    for (i, (glyph, action)) in [('\u{E76B}', Action::PrevMonth), ('\u{E76C}', Action::NextMonth)].into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(width - head_h * (2.0 - i as f32), 0.0), vec2(head_h, head_h));
        let g = c.icon(glyph, f, m.on_surface_variant);
        shapes.push(Shape::galley_with_override_text_color(r.center() - crate::view::ink_center(&g), g, c.col(m.on_surface_variant)));
        hits.push((r, action));
    }
    let mut y = head_h + 2.0;
    for (i, name) in cal::weekday_names(en).iter().enumerate() {
        let g = c.galley(*name, f - 2.0, 600);
        let x = week_w + cell * i as f32 + (cell - g.size().x) / 2.0;
        c.text(&mut shapes, pos2(x, y), &g, if i >= 5 { m.tertiary } else { m.on_surface_variant });
    }
    y += f + 4.0;

    for row in cal::month_matrix(ci.month.0, ci.month.1) {
        if show_weeks {
            let g = c.galley(cal::iso_week(row[0].0).to_string(), f - 3.0, 400);
            c.text(&mut shapes, pos2((week_w - g.size().x) / 2.0, y + (cell - g.size().y) / 2.0 - 3.0), &g, alpha(m.on_surface_variant, 0.6));
        }
        for (i, (day, inside)) in row.iter().enumerate() {
            if !inside && !c.cfg.calendar.show_adjacent {
                continue;
            }
            let r = Rect::from_min_size(pos2(week_w + cell * i as f32, y), vec2(cell, cell));
            let center = pos2(r.center().x, r.center().y - 3.0);
            let rad = cell * 0.36;
            let is_today = *day == today;
            let is_selected = *day == ci.selected;
            if is_today {
                shapes.push(Shape::circle_filled(center, rad, m.primary));
            } else if is_selected {
                shapes.push(Shape::circle_stroke(center, rad, Stroke::new(1.5, m.primary)));
            }
            // производственный календарь: праздник и перенесённый выходной — как выходные, рабочая суббота — как будни
            let special = ci.snap.special.get(day).map(|s| s.kind);
            let weekend = match special {
                Some(DayKind::Holiday | DayKind::DayOff) => true,
                Some(DayKind::Workday) => false,
                _ => i >= 5,
            };
            let color = if is_today { m.on_primary } else if matches!(special, Some(DayKind::Holiday | DayKind::DayOff)) { m.error } else if weekend { m.tertiary } else { m.on_surface };
            if special == Some(DayKind::Short) {
                // сокращённый день — маленькая отметка в углу
                shapes.push(Shape::circle_filled(pos2(center.x + rad * 0.8, center.y - rad * 0.8), 1.8, alpha(m.error, if *inside { 0.9 } else { 0.4 })));
            }
            let g = c.galley(day.day().to_string(), f, if is_today { 700 } else { 500 });
            let col = if is_today { color } else { c.col(alpha(color, if *inside { 1.0 } else { 0.4 })) };
            shapes.push(Shape::galley_with_override_text_color(center - crate::view::ink_center(&g), g, col));
            // точки событий под числом (до трёх)
            let dots = agenda::day_dots(ci.snap, c.cfg.calendar.local_enabled, *day);
            let total = dots.len() as f32;
            for (k, local) in dots.iter().enumerate() {
                let x = center.x + (k as f32 - (total - 1.0) / 2.0) * 5.0;
                shapes.push(Shape::circle_filled(pos2(x, r.max.y - 5.0), 1.6, alpha(if *local { m.primary } else { m.tertiary }, if *inside { 1.0 } else { 0.5 })));
            }
            hits.push((r, Action::SelectDay(*day)));
        }
        y += cell;
    }
    Block { shapes, size: vec2(width, y), hits }
}

/// Короткий список дел выбранного дня под сеткой (до пяти строк).
pub fn selected_day_list(c: &Ctx, ci: &CalInput, width: f32) -> Block {
    let m = c.m;
    let f = fs(c);
    let today = ci.selected == ci.now.date();
    let mut items = agenda::items_for_day(ci.snap, c.cfg.calendar.local_enabled, true, ci.selected);
    if today {
        items = agenda::order_by_now(items, ci.now);
    }
    let mut shapes = vec![Shape::hline(0.0..=width, 0.0, Stroke::new(1.0, alpha(m.outline_variant, 0.6)))];
    let mut hits = vec![];
    let mut y = 8.0;
    let special = ci.snap.special.get(&ci.selected);
    if let Some(info) = special {
        let col = if matches!(info.kind, DayKind::Holiday | DayKind::DayOff) { m.error } else { m.tertiary };
        let g = fit(c, &translate(info.name, c.en), f - 1.0, 600, width);
        c.text(&mut shapes, pos2(0.0, y), &g, col);
        y += g.size().y + 4.0;
    }
    if items.is_empty() && special.is_none() {
        let g = c.galley(translate("Свободный день", c.en), f, 400);
        c.text(&mut shapes, pos2(0.0, y), &g, m.on_surface_variant);
        y += g.size().y;
        hits.push((Rect::from_min_size(pos2(0.0, 0.0), vec2(width, y + 6.0)), Action::OpenTasks(ci.selected)));
    }
    for it in items.iter().take(5) {
        y += item_row(c, ci, it, pos2(0.0, y), width, today, &mut shapes, &mut hits) + 2.0;
    }
    if items.len() > 5 {
        let g = c.galley(crate::i18n::fill(translate("…ещё {n}", c.en), &[("n", &(items.len() - 5).to_string())]), f, 500);
        c.text(&mut shapes, pos2(0.0, y), &g, m.primary);
        hits.push((Rect::from_min_size(pos2(0.0, y), g.size()), Action::OpenTasks(ci.selected)));
        y += g.size().y;
    }
    Block { shapes, size: vec2(width, y), hits }
}

/// Повестка на несколько дней: заголовок дня и его дела; сегодня сверху — просроченные.
pub fn agenda_list(c: &Ctx, ci: &CalInput, width: f32) -> Block {
    let m = c.m;
    let f = fs(c);
    let today = ci.now.date();
    let local = c.cfg.calendar.local_enabled;
    let days = agenda::agenda_days(ci.snap, local, true, today, agenda::horizon_days(&c.cfg.view.agenda_horizon));
    let mut shapes = vec![];
    let mut hits = vec![];
    let title = c.galley(translate("Повестка", c.en), f + 2.0, 600);
    c.text(&mut shapes, pos2(0.0, 0.0), &title, m.on_surface);
    let mut y = title.size().y + 6.0;
    for (day, items) in days {
        let is_today = day == today;
        let head = c.galley(cal::relative_days(day, today, c.en).to_uppercase(), f - 2.0, 700);
        c.text(&mut shapes, pos2(0.0, y + 1.0), &head, m.primary);
        let date = c.galley(cal::short_date(day, c.en), f - 1.0, 400);
        c.text(&mut shapes, pos2(head.size().x + 8.0, y), &date, m.on_surface_variant);
        hits.push((Rect::from_min_size(pos2(0.0, y), vec2(width, head.size().y + 4.0)), Action::OpenTasks(day)));
        y += head.size().y.max(date.size().y) + 4.0;
        let mut list = vec![];
        if is_today {
            list.extend(agenda::overdue_items(ci.snap, local, today, 30));
            list.extend(agenda::order_by_now(items, ci.now));
        } else {
            list = items;
        }
        if list.is_empty() {
            let g = c.galley(translate("Свободный день", c.en), f, 400);
            c.text(&mut shapes, pos2(0.0, y), &g, alpha(m.on_surface_variant, 0.8));
            y += g.size().y + 2.0;
        }
        for it in &list {
            y += item_row(c, ci, it, pos2(0.0, y), width, is_today, &mut shapes, &mut hits) + 2.0;
        }
        y += 6.0;
    }
    Block { shapes, size: vec2(width, (y - 6.0).max(title.size().y)), hits }
}

/// Дела выбранного дня целиком (правая колонка в раскладке Split View).
pub fn day_panel(c: &Ctx, ci: &CalInput, width: f32) -> Block {
    let m = c.m;
    let f = fs(c);
    let today_date = ci.now.date();
    let today = ci.selected == today_date;
    let local = c.cfg.calendar.local_enabled;
    let mut shapes = vec![];
    let mut hits = vec![];
    let rel = c.galley(cal::relative_days(ci.selected, today_date, c.en).to_uppercase(), f - 2.0, 700);
    c.text(&mut shapes, pos2(0.0, 0.0), &rel, m.primary);
    let date = fit(c, &cal::long_date(ci.selected, c.en), f + 1.0, 600, width - 30.0);
    c.text(&mut shapes, pos2(0.0, rel.size().y + 2.0), &date, m.on_surface);
    // «+» — открыть окно задач на этом дне
    let plus = Rect::from_min_size(pos2(width - 26.0, 0.0), vec2(26.0, 26.0));
    shapes.push(Shape::circle_filled(plus.center(), 12.0, alpha(m.primary_container, 0.9)));
    let g = c.icon('\u{E710}', f, m.on_primary_container);
    shapes.push(Shape::galley_with_override_text_color(plus.center() - crate::view::ink_center(&g), g, m.on_primary_container));
    hits.push((plus, Action::OpenTasks(ci.selected)));
    let mut y = rel.size().y + date.size().y + 4.0;
    // праздник, перенос или сокращённый день — строкой под датой
    if let Some(info) = ci.snap.special.get(&ci.selected) {
        let col = if matches!(info.kind, DayKind::Holiday | DayKind::DayOff) { m.error } else { m.tertiary };
        let g = fit(c, &translate(info.name, c.en), f - 1.0, 600, width);
        c.text(&mut shapes, pos2(0.0, y), &g, col);
        y += g.size().y + 2.0;
    }
    y += 6.0;

    let mut list = vec![];
    if today {
        list.extend(agenda::overdue_items(ci.snap, local, today_date, 30));
    }
    let items = agenda::items_for_day(ci.snap, local, true, ci.selected);
    list.extend(if today { agenda::order_by_now(items, ci.now) } else { items });
    if list.is_empty() {
        let g = c.galley(translate("Заметок на этот день нет", c.en), f, 400);
        c.text(&mut shapes, pos2(0.0, y), &g, m.on_surface_variant);
        y += g.size().y;
    }
    for it in &list {
        y += item_row(c, ci, it, pos2(0.0, y), width, today, &mut shapes, &mut hits) + 2.0;
    }
    Block { shapes, size: vec2(width, y), hits }
}
