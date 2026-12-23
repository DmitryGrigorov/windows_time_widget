//! Блоки календаря для сцены виджета: сетка месяца, повестка на несколько дней, дела выбранного дня.
//! Каждый блок строится от (0,0) и возвращает фигуры, размер и области для кликов.
use crate::production::DayKind;
use crate::agenda::{self, AgendaItem, Snapshot};
use crate::calendar as cal;
use crate::calnav::{self, Cmd, Mode, Picker};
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
    /// Режим календаря и открытый выбор месяца / года
    pub nav: calnav::Nav,
    /// Переход: доля пройденного (0…1) и направление (−1, 1, 0 — смена вида)
    pub anim: (f32, f32),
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
    // просроченная задача из прошлого дня «прошедшей» не считается: её выделяет красный, приглушать её нельзя
    let past = today && !it.overdue && agenda::is_past(it, ci.now);
    // закончившееся событие — приглушённо; выполненное — зачёркнуто и бледнее
    let k = if it.done || past { 0.5 } else { 1.0 };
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
    let planner_day = it.start.and_then(|start| {
        crate::planner::convert(start, crate::planner::system(), c.cfg.calendar.work.zone())
    }).map_or(it.date, |s| s.date());
    hits.push((Rect::from_min_size(pos2(text_x, origin.y), vec2(text_w, h)), Action::OpenTasks(planner_day)));
    h
}

/// Цвет числа дня: сегодня — на акценте; праздник и перенесённый выходной — красным; выходные — третичным
/// (производственный календарь: рабочая суббота — как будни).
fn day_color(c: &Ctx, ci: &CalInput, day: NaiveDate, is_today: bool) -> Color32 {
    let m = c.m;
    let special = ci.snap.special.get(&day).map(|s| s.kind);
    let weekend = match special {
        Some(DayKind::Holiday | DayKind::DayOff) => true,
        Some(DayKind::Workday) => false,
        _ => day.weekday().num_days_from_monday() >= 5,
    };
    if is_today {
        m.on_primary
    } else if matches!(special, Some(DayKind::Holiday | DayKind::DayOff)) {
        m.error
    } else if weekend {
        m.tertiary
    } else {
        m.on_surface
    }
}

/// Кружок дня: сегодня — сплошной акцентный, выбранный — тонкая обводка.
fn day_mark(c: &Ctx, ci: &CalInput, day: NaiveDate, center: Pos2, rad: f32, out: &mut Vec<Shape>) {
    if day == ci.now.date() {
        out.push(Shape::circle_filled(center, rad, c.m.primary));
    } else if day == ci.selected {
        out.push(Shape::circle_stroke(center, rad, Stroke::new(1.5, c.m.primary)));
    }
}

/// Строка сокращений дней недели над колонками шириной `cell`, начиная с `x0`.
fn weekday_row(c: &Ctx, x0: f32, cell: f32, size: f32, short: bool, out: &mut Vec<Shape>) {
    for (i, name) in cal::weekday_names(c.en).iter().enumerate() {
        let name: String = if short { name.chars().take(2).collect() } else { name.to_string() };
        let g = c.galley(name, size, 600);
        let col = if i >= 5 { c.m.tertiary } else { c.m.on_surface_variant };
        c.text(out, pos2(x0 + cell * i as f32 + (cell - g.size().x) / 2.0, 0.0), &g, col);
    }
}

/// Точки событий дня (до трёх) по центру `x` на высоте `y`.
fn day_dots(c: &Ctx, ci: &CalInput, day: NaiveDate, x: f32, y: f32, k: f32, out: &mut Vec<Shape>) {
    let dots = agenda::day_dots(ci.snap, c.cfg.calendar.local_enabled, day);
    let total = dots.len() as f32;
    for (i, local) in dots.iter().enumerate() {
        let dx = (i as f32 - (total - 1.0) / 2.0) * 5.0;
        out.push(Shape::circle_filled(pos2(x + dx, y), 1.6, alpha(if *local { c.m.primary } else { c.m.tertiary }, k)));
    }
}

/// Кнопка-«таблетка» с надписью по центру. `on` — выбрана (тональная заливка).
fn pill_button(c: &Ctx, r: Rect, g: &std::sync::Arc<egui::Galley>, on: bool, out: &mut Vec<Shape>) {
    let m = c.m;
    if on {
        out.push(Shape::Rect(RectShape::new(r, 255, alpha(m.secondary_container, 0.95), Stroke::NONE, StrokeKind::Inside)));
    }
    c.text(out, r.center() - g.size() / 2.0, g, if on { m.on_secondary_container } else { m.on_surface });
}

/// Сетка месяца: дни недели и шесть недель; хвосты соседних месяцев приглушены.
fn month_body(c: &Ctx, ci: &CalInput, week_w: f32, cell: f32) -> Block {
    let m = c.m;
    let f = fs(c);
    let show_weeks = week_w > 0.0;
    let mut shapes = vec![];
    let mut hits = vec![];
    weekday_row(c, week_w, cell, f - 2.0, false, &mut shapes);
    let mut y = f + 4.0;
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
            day_mark(c, ci, *day, center, rad, &mut shapes);
            let is_today = *day == ci.now.date();
            if ci.snap.special.get(day).map(|s| s.kind) == Some(DayKind::Short) {
                // сокращённый день — маленькая отметка в углу
                shapes.push(Shape::circle_filled(pos2(center.x + rad * 0.8, center.y - rad * 0.8), 1.8, alpha(m.error, if *inside { 0.9 } else { 0.4 })));
            }
            let g = c.galley(day.day().to_string(), f, if is_today { 700 } else { 500 });
            let color = day_color(c, ci, *day, is_today);
            let col = if is_today { color } else { c.col(alpha(color, if *inside { 1.0 } else { 0.4 })) };
            shapes.push(Shape::galley_with_override_text_color(center - crate::view::ink_center(&g), g, col));
            day_dots(c, ci, *day, center.x, r.max.y - 5.0, if *inside { 1.0 } else { 0.5 }, &mut shapes);
            hits.push((r, Action::SelectDay(*day)));
        }
        y += cell;
    }
    Block { shapes, size: vec2(week_w + cell * 7.0, y), hits }
}

/// Неделя: семь дней крупными числами; стрелки листают недели.
fn week_body(c: &Ctx, ci: &CalInput, week_w: f32, cell: f32) -> Block {
    let m = c.m;
    let f = fs(c);
    let mut shapes = vec![];
    let mut hits = vec![];
    weekday_row(c, week_w, cell, f - 2.0, false, &mut shapes);
    let top = f + 4.0;
    let big = (cell * 1.35).round();
    if week_w > 0.0 {
        let g = c.galley(cal::iso_week(ci.nav.week).to_string(), f - 3.0, 400);
        c.text(&mut shapes, pos2((week_w - g.size().x) / 2.0, top + (big - g.size().y) / 2.0), &g, alpha(m.on_surface_variant, 0.6));
    }
    for i in 0..7 {
        let day = ci.nav.week + chrono::Duration::days(i);
        let r = Rect::from_min_size(pos2(week_w + cell * i as f32, top), vec2(cell, big + 8.0));
        let center = pos2(r.center().x, top + big / 2.0);
        day_mark(c, ci, day, center, (cell * 0.46).min(big * 0.46), &mut shapes);
        let is_today = day == ci.now.date();
        let g = c.galley(day.day().to_string(), (f * 1.45).round(), if is_today { 700 } else { 600 });
        let col = day_color(c, ci, day, is_today);
        shapes.push(Shape::galley_with_override_text_color(center - crate::view::ink_center(&g), g, if is_today { col } else { c.col(col) }));
        // первое число месяца подписано месяцем: неделя на стыке месяцев читается без шапки
        if day.day() == 1 {
            let g = c.galley(cal::month_abbr(day.month(), c.en), f - 3.0, 600);
            c.text(&mut shapes, pos2(center.x - g.size().x / 2.0, top + big - 1.0), &g, m.primary);
        }
        day_dots(c, ci, day, center.x, r.max.y - 2.0, 1.0, &mut shapes);
        hits.push((r, Action::SelectDay(day)));
    }
    Block { shapes, size: vec2(week_w + cell * 7.0, top + big + 8.0), hits }
}

/// Размеры мини-календаря режима «Год»: клетка дня, шрифт чисел, промежуток между месяцами.
fn mini_metrics(f: f32) -> (f32, f32, f32) {
    ((f * 1.2).round(), (f * 0.75).round().max(8.0), f.round())
}

/// Год: двенадцать мини-календарей 3×4; клик по месяцу открывает его в режиме «Месяц».
fn year_body(c: &Ctx, ci: &CalInput) -> Block {
    let m = c.m;
    let f = fs(c);
    let (mc, mfs, gap) = mini_metrics(f);
    let year = ci.month.0;
    let today = ci.now.date();
    let mini_w = mc * 7.0;
    let title_h = f + 4.0;
    let mini_h = title_h + mfs + 4.0 + mc * 6.0;
    let mut shapes = vec![];
    let mut hits = vec![];
    for month in 1..=12u32 {
        let i = (month - 1) as f32;
        let o = vec2((i % 3.0) * (mini_w + gap), (i / 3.0).floor() * (mini_h + gap * 0.6));
        let mut part = vec![];
        let current = (today.year(), today.month()) == (year, month);
        let g = c.galley(cal::month_name(month, c.en), f - 1.0, 600);
        c.text(&mut part, pos2(2.0, 0.0), &g, if current { m.primary } else { m.on_surface });
        let mut row = vec![];
        weekday_row(c, 0.0, mc, mfs - 1.0, true, &mut row);
        for mut s in row {
            s.translate(vec2(0.0, title_h));
            part.push(s);
        }
        let mut y = title_h + mfs + 4.0;
        for week in cal::month_matrix(year, month) {
            for (d, (day, inside)) in week.iter().enumerate() {
                if !inside {
                    continue;
                }
                let center = pos2(mc * d as f32 + mc / 2.0, y + mc / 2.0);
                day_mark(c, ci, *day, center, mc * 0.46, &mut part);
                let is_today = *day == today;
                let g = c.galley(day.day().to_string(), mfs, if is_today { 700 } else { 500 });
                let col = day_color(c, ci, *day, is_today);
                part.push(Shape::galley_with_override_text_color(center - crate::view::ink_center(&g), g, if is_today { col } else { c.col(col) }));
            }
            y += mc;
        }
        for mut s in part {
            s.translate(o);
            shapes.push(s);
        }
        hits.push((Rect::from_min_size(o.to_pos2(), vec2(mini_w, mini_h)), Action::Cal(Cmd::OpenMonth(year, month))));
    }
    Block { shapes, size: vec2(mini_w * 3.0 + gap * 2.0, mini_h * 4.0 + gap * 1.8), hits }
}

/// Выбор месяца или года вместо сетки, в той же карточке: 3×4 «таблетки». Текущий месяц (год) — сплошной
/// акцентный, показанный сейчас — тонкая обводка; годы соседних десятилетий бледнее.
fn picker_body(c: &Ctx, ci: &CalInput, width: f32, height: f32) -> Block {
    let m = c.m;
    let f = fs(c);
    let today = ci.now.date();
    let items: Vec<(String, bool, bool, bool, Action)> = if ci.nav.picker == Picker::Years {
        calnav::decade_years(ci.nav.decade).into_iter().map(|(y, inside)| (y.to_string(), y == today.year(), y == ci.month.0, inside, Action::Cal(Cmd::PickYear(y)))).collect()
    } else {
        (1..=12u32).map(|mo| (cal::month_abbr(mo, c.en).to_string(), (today.year(), today.month()) == (ci.month.0, mo), mo == ci.month.1, true, Action::Cal(Cmd::PickMonth(mo)))).collect()
    };
    let (cw, ch) = (width / 3.0, height / 4.0);
    let mut shapes = vec![];
    let mut hits = vec![];
    for (i, (label, current, shown, inside, action)) in items.into_iter().enumerate() {
        let cell = Rect::from_min_size(pos2(cw * (i % 3) as f32, ch * (i / 3) as f32), vec2(cw, ch));
        let r = Rect::from_center_size(cell.center(), vec2(cw - 8.0, (ch - 6.0).min(f * 2.2)));
        let k = if inside { 1.0 } else { 0.45 };
        let color = if current {
            shapes.push(Shape::Rect(RectShape::new(r, 255, m.primary, Stroke::NONE, StrokeKind::Inside)));
            m.on_primary
        } else {
            if shown {
                shapes.push(Shape::Rect(RectShape::new(r, 255, Color32::TRANSPARENT, Stroke::new(1.5, m.primary), StrokeKind::Inside)));
            }
            c.col(alpha(if shown { m.primary } else { m.on_surface }, k))
        };
        let g = c.galley(label, f, if current || shown { 700 } else { 500 });
        shapes.push(Shape::galley_with_override_text_color(r.center() - crate::view::ink_center(&g), g, color));
        hits.push((cell, action));
    }
    Block { shapes, size: vec2(width, height), hits }
}

/// Карточка календаря: шапка (месяц и год — открывают выбор, стрелки), переключатель Год | Месяц | Неделя
/// и «Сегодня», под ними — сетка режима или выбор месяца / года. Смена вида и листание — плавные (`ci.anim`).
pub fn calendar(c: &Ctx, ci: &CalInput) -> Block {
    let m = c.m;
    let f = fs(c);
    let en = c.en;
    let nav = ci.nav;
    let cell = (f * 2.5).round();
    let week_w = if c.cfg.calendar.show_week_numbers { (f * 1.8).round() } else { 0.0 };
    let body = match nav.mode {
        Mode::Year => year_body(c, ci),
        Mode::Month => month_body(c, ci, week_w, cell),
        Mode::Week => week_body(c, ci, week_w, cell),
    };

    // шапка, строка 1: [Декабрь] [2026] … ‹ ›
    let head_h = (f * 2.0).round();
    let pad = (f * 0.5).round();
    let month_g = c.galley(cal::month_name(ci.month.1, en), f + 2.0, 600);
    let year_text = if nav.picker == Picker::Years { format!("{} – {}", nav.decade, nav.decade + 9) } else { ci.month.0.to_string() };
    let year_g = c.galley(year_text, f + 2.0, 600);
    let month_w = if nav.mode == Mode::Year { 0.0 } else { month_g.size().x + pad * 2.0 };
    let year_w = year_g.size().x + pad * 2.0;
    let row1_w = month_w + year_w + 8.0 + head_h * 2.0;
    // строка 2: [Год | Месяц | Неделя]  [Сегодня]
    let seg_h = (f * 1.9).round();
    let seg_pad = (f * 0.8).round();
    let segs: Vec<_> = [("Год", Mode::Year), ("Месяц", Mode::Month), ("Неделя", Mode::Week)].into_iter().map(|(t, mode)| (c.galley(translate(t, en), f - 1.0, if nav.mode == mode { 600 } else { 500 }), mode)).collect();
    let seg_w = segs.iter().map(|(g, _)| g.size().x).fold(0.0, f32::max) + seg_pad * 2.0;
    let today_g = c.galley(translate("Сегодня", en), f - 1.0, 600);
    let today_w = today_g.size().x + seg_pad * 2.0;
    let row2_w = seg_w * 3.0 + 8.0 + today_w;
    let width = body.size.x.max(row1_w).max(row2_w);

    let mut shapes = vec![];
    let mut hits = vec![];
    let mut x = 0.0;
    if nav.mode != Mode::Year {
        let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(month_w, head_h));
        pill_button(c, r, &month_g, nav.picker == Picker::Months, &mut shapes);
        hits.push((r, Action::Cal(Cmd::Picker(Picker::Months))));
        x = month_w;
    }
    let r = Rect::from_min_size(pos2(x, 0.0), vec2(year_w, head_h));
    pill_button(c, r, &year_g, nav.picker == Picker::Years, &mut shapes);
    hits.push((r, Action::Cal(Cmd::Picker(Picker::Years))));
    for (i, (glyph, action)) in [('\u{E76B}', Cmd::Prev), ('\u{E76C}', Cmd::Next)].into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(width - head_h * (2.0 - i as f32), 0.0), vec2(head_h, head_h));
        let g = c.icon(glyph, f, m.on_surface_variant);
        shapes.push(Shape::galley_with_override_text_color(r.center() - crate::view::ink_center(&g), g, c.col(m.on_surface_variant)));
        hits.push((r, Action::Cal(action)));
    }

    let y2 = head_h + 4.0;
    let track = Rect::from_min_size(pos2(0.0, y2), vec2(seg_w * 3.0, seg_h));
    shapes.push(Shape::Rect(RectShape::new(track, 255, Color32::TRANSPARENT, Stroke::new(1.0, alpha(m.outline_variant, 0.9)), StrokeKind::Inside)));
    for (i, (g, mode)) in segs.iter().enumerate() {
        let r = Rect::from_min_size(pos2(seg_w * i as f32, y2), vec2(seg_w, seg_h));
        let on = nav.mode == *mode;
        if on {
            shapes.push(Shape::Rect(RectShape::new(r.shrink(2.0), 255, alpha(m.secondary_container, 0.95), Stroke::NONE, StrokeKind::Inside)));
        }
        c.text(&mut shapes, r.center() - g.size() / 2.0, g, if on { m.on_secondary_container } else { m.on_surface_variant });
        hits.push((r, Action::Cal(Cmd::Mode(*mode))));
    }
    let r = Rect::from_min_size(pos2(width - today_w, y2), vec2(today_w, seg_h));
    shapes.push(Shape::Rect(RectShape::new(r, 255, Color32::TRANSPARENT, Stroke::new(1.0, alpha(m.outline, 0.7)), StrokeKind::Inside)));
    c.text(&mut shapes, r.center() - today_g.size() / 2.0, &today_g, m.primary);
    hits.push((r, Action::Cal(Cmd::Today)));

    // тело: сетка режима или выбор — той же высоты, чтобы карточка не прыгала
    let top = y2 + seg_h + 8.0;
    let mut body = if nav.picker == Picker::None { body } else { picker_body(c, ci, width, body.size.y.max(f * 2.4 * 4.0)) };
    let (t, dir) = ci.anim;
    let e = 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
    crate::view::fade(&mut body.shapes, e);
    let slide = vec2(dir * (1.0 - e) * f * 1.5, if dir == 0.0 { (1.0 - e) * 6.0 } else { 0.0 });
    for s in &mut body.shapes {
        s.translate(slide);
    }
    let (bw, bh) = (body.size.x, body.size.y);
    body.place(vec2(((width - bw) / 2.0).round(), top), &mut shapes, &mut hits);
    Block { shapes, size: vec2(width, top + bh), hits }
}

/// Единая строка для пустого дня под месяцем и в повестке.
fn empty_day(c: &Ctx, shapes: &mut Vec<Shape>, y: f32, width: f32, show_label: bool) -> f32 {
    let f = fs(c);
    let action = c.galley(translate("+ Задача", c.en), f, 600);
    let x = (width - action.size().x).max(0.0);
    if show_label {
        let label = fit(c, &translate("Свободный день", c.en), f, 400, (x - 8.0).max(0.0));
        c.text(shapes, pos2(0.0, y), &label, c.m.on_surface_variant);
    }
    c.text(shapes, pos2(x, y), &action, c.m.primary);
    action.size().y
}

/// Короткий список дел выбранного дня под сеткой (до пяти строк).
pub fn selected_day_list(c: &Ctx, ci: &CalInput, width: f32) -> Block {
    let m = c.m;
    let f = fs(c);
    let today = ci.selected == ci.now.date();
    let local = c.cfg.calendar.local_enabled;
    let mut items = agenda::items_for_day(ci.snap, local, true, ci.selected);
    if today {
        // на сегодня — и невыполненное из прошлых дней, первым, как в «Повестке» (раньше здесь его не было)
        let mut list = agenda::overdue_items(ci.snap, local, ci.selected, 30);
        list.extend(agenda::order_by_now(items, ci.now));
        items = list;
    }
    let mut shapes = vec![Shape::hline(0.0..=width, 0.0, Stroke::new(1.0, alpha(m.outline_variant, 0.6)))];
    let mut hits = vec![];
    let mut y = 8.0;
    let special = ci.snap.special.get(&ci.selected);
    if let Some(info) = special {
        let col = if matches!(info.kind, DayKind::Holiday | DayKind::DayOff) { m.error } else { m.tertiary };
        let g = fit(c, &info.label.clone(), f - 1.0, 600, width);
        c.text(&mut shapes, pos2(0.0, y), &g, col);
        y += g.size().y + 4.0;
    }
    if items.is_empty() {
        y += empty_day(c, &mut shapes, y, width, special.is_none());
        // дел нет — клик по списку открывает окно задач на этом дне (и в праздник тоже: иначе добавить дело
        // отсюда было нельзя)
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
            let h = empty_day(c, &mut shapes, y, width, true) + 2.0;
            hits.push((Rect::from_min_size(pos2(0.0, y), vec2(width, h)), Action::OpenTasks(day)));
            y += h;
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
        let g = fit(c, &info.label.clone(), f - 1.0, 600, width);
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

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;
    use crate::production::DayMark;
    use crate::tasks::{Note, Repeat};
    use crate::view::testkit::*;
    use chrono::Duration;

    fn special(fx: &mut Fx, list: &[(NaiveDate, DayKind, &'static str)]) {
        fx.snap.special = std::sync::Arc::new(list.iter().map(|(d, kind, name)| (*d, DayMark { kind: *kind, label: name.to_string() })).collect());
    }

    fn ext(title: &str, from: NaiveDateTime, to: NaiveDateTime) -> agenda::ExtEvent {
        agenda::ExtEvent { id: title.into(), source_id: "s".into(), title: title.into(), start: from, end: to, all_day: false, description: String::new(), location: String::new(), url: String::new() }
    }

    fn at(d: NaiveDate, h: u32) -> NaiveDateTime {
        d.and_hms_opt(h, 0, 0).unwrap()
    }

    /// Сегодня (12:00): прошедшее, идущее позже, на весь день, выполненное и внешнее событие.
    fn busy_today(fx: &mut Fx) {
        fx.add_note(today(), timed("m", "Утро", "09:00", "10:00"));
        fx.add_note(today(), timed("l", "Обед", "13:00", "14:00"));
        fx.add_note(today(), note("w", "Весь день"));
        fx.add_note(today(), Note { done: true, ..note("d", "Сделано") });
        fx.snap.external.push(ext("Встреча", at(today(), 15), at(today(), 16)));
    }

    /// Клик по действию календаря — как в app.rs: навигация меняет выбранный день, месяц и режим.
    fn press(fx: &mut Fx, a: Action) {
        let g = calendar(&fx.ctx(false), &fx.cal());
        assert!(can(&g.hits, &a), "нельзя нажать {a:?}");
        let cmd = match a {
            Action::Cal(cmd) => cmd,
            Action::SelectDay(d) => Cmd::Select(d),
            other => panic!("{other:?}"),
        };
        fx.nav.apply(cmd, today(), &mut fx.selected, &mut fx.month);
    }

    fn cal_hits(fx: &Fx, f: impl Fn(&Action) -> bool) -> usize {
        count(&calendar(&fx.ctx(false), &fx.cal()).hits, f)
    }

    #[test]
    fn month_grid_selects_days_and_flips_months() {
        let mut fx = Fx::new();
        fx.selected = day(12, 10);
        let g = calendar(&fx.ctx(false), &fx.cal());
        assert_eq!(count(&g.hits, |a| matches!(a, Action::SelectDay(_))), 42, "6 недель вместе с соседними месяцами");
        for a in [Action::SelectDay(day(11, 30)), Action::SelectDay(today()), Action::SelectDay(day(12, 10))] {
            assert!(can(&g.hits, &a), "{a:?}");
        }
        // шапка: месяц и год — раздельные кнопки, стрелки, «Сегодня» и переключатель режимов
        for cmd in [Cmd::Prev, Cmd::Next, Cmd::Today, Cmd::Picker(Picker::Months), Cmd::Picker(Picker::Years), Cmd::Mode(Mode::Year), Cmd::Mode(Mode::Month), Cmd::Mode(Mode::Week)] {
            assert!(can(&g.hits, &Action::Cal(cmd.clone())), "{cmd:?}");
        }
        assert!(texts(&g.shapes).contains(&"Декабрь".to_string()) && texts(&g.shapes).contains(&"2026".to_string()));
        for t in ["Год", "Месяц", "Неделя", "Сегодня", "пн"] {
            assert!(has_text(&g.shapes, t), "{t}");
        }
        // номера недель — по настройке
        assert!(texts(&g.shapes).contains(&"49".to_string()));
        fx.cfg.calendar.show_week_numbers = false;
        fx.cfg.calendar.show_adjacent = false;
        let g = calendar(&fx.ctx(false), &fx.cal());
        assert!(!texts(&g.shapes).contains(&"49".to_string()));
        // без соседних месяцев — только 31 день декабря
        assert_eq!(count(&g.hits, |a| matches!(a, Action::SelectDay(_))), 31);
        assert!(!can(&g.hits, &Action::SelectDay(day(11, 30))));
        // стрелкой — следующий месяц, по-английски
        fx.en = true;
        press(&mut fx, Action::Cal(Cmd::Next));
        let g = calendar(&fx.ctx(false), &fx.cal());
        assert!(texts(&g.shapes).contains(&"January".to_string()) && texts(&g.shapes).contains(&"2027".to_string()));
        assert!(has_text(&g.shapes, "Today") && has_text(&g.shapes, "Week"));
        assert!(can(&g.hits, &Action::SelectDay(NaiveDate::from_ymd_opt(2027, 1, 1).unwrap())));
        // «Сегодня» возвращает к сегодняшнему дню
        press(&mut fx, Action::Cal(Cmd::Today));
        assert_eq!((fx.month, fx.selected), ((2026, 12), today()));
    }

    #[test]
    fn year_mode_shows_twelve_months_and_opens_one() {
        let mut fx = Fx::new();
        press(&mut fx, Action::Cal(Cmd::Mode(Mode::Year)));
        let g = calendar(&fx.ctx(false), &fx.cal());
        assert_eq!(count(&g.hits, |a| matches!(a, Action::Cal(Cmd::OpenMonth(2026, _)))), 12);
        assert_eq!(count(&g.hits, |a| matches!(a, Action::SelectDay(_))), 0);
        for name in ["Январь", "Июнь", "Декабрь", "пн", "вс"] {
            assert!(has_text(&g.shapes, name), "{name}");
        }
        // в режиме «Год» кнопки месяца нет — только год
        assert!(!can(&g.hits, &Action::Cal(Cmd::Picker(Picker::Months))) && can(&g.hits, &Action::Cal(Cmd::Picker(Picker::Years))));
        // стрелки листают годы
        press(&mut fx, Action::Cal(Cmd::Next));
        assert_eq!(cal_hits(&fx, |a| matches!(a, Action::Cal(Cmd::OpenMonth(2027, _)))), 12);
        // клик по месяцу — он в режиме «Месяц»
        press(&mut fx, Action::Cal(Cmd::OpenMonth(2027, 3)));
        assert_eq!((fx.nav.mode, fx.month), (Mode::Month, (2027, 3)));
        assert!(texts(&calendar(&fx.ctx(false), &fx.cal()).shapes).contains(&"Март".to_string()));
        // год шире сетки месяца: карточка подстраивается
        fx.nav.mode = Mode::Year;
        let year_w = calendar(&fx.ctx(false), &fx.cal()).size.x;
        fx.nav.mode = Mode::Month;
        assert!(year_w > calendar(&fx.ctx(false), &fx.cal()).size.x);
    }

    #[test]
    fn week_mode_shows_seven_days_and_flips_weeks() {
        let mut fx = Fx::new();
        fx.add_note(day(12, 3), note("a", "Дело"));
        press(&mut fx, Action::Cal(Cmd::Mode(Mode::Week)));
        let g = calendar(&fx.ctx(false), &fx.cal());
        assert_eq!(count(&g.hits, |a| matches!(a, Action::SelectDay(_))), 7);
        for d in [day(11, 30), today(), day(12, 6)] {
            assert!(can(&g.hits, &Action::SelectDay(d)), "{d}");
        }
        // 1 декабря подписано месяцем — неделя на стыке месяцев
        assert!(texts(&g.shapes).contains(&"Дек".to_string()));
        assert!(texts(&g.shapes).contains(&"49".to_string()), "номер недели");
        press(&mut fx, Action::Cal(Cmd::Next));
        let g = calendar(&fx.ctx(false), &fx.cal());
        assert!(can(&g.hits, &Action::SelectDay(day(12, 7))) && !can(&g.hits, &Action::SelectDay(today())));
        press(&mut fx, Action::SelectDay(day(12, 9)));
        assert_eq!((fx.selected, fx.nav.mode), (day(12, 9), Mode::Week));
        // неделя ниже месяца
        fx.cfg.calendar.show_week_numbers = false;
        let week_h = calendar(&fx.ctx(false), &fx.cal()).size.y;
        fx.nav.mode = Mode::Month;
        assert!(week_h < calendar(&fx.ctx(false), &fx.cal()).size.y);
    }

    #[test]
    fn month_and_year_pickers_open_inside_the_card() {
        let mut fx = Fx::new();
        let month_size = calendar(&fx.ctx(false), &fx.cal()).size;
        press(&mut fx, Action::Cal(Cmd::Picker(Picker::Months)));
        let g = calendar(&fx.ctx(false), &fx.cal());
        assert_eq!(g.size, month_size, "выбор месяца на месте сетки — карточка не прыгает");
        assert_eq!(count(&g.hits, |a| matches!(a, Action::Cal(Cmd::PickMonth(_)))), 12);
        assert_eq!(count(&g.hits, |a| matches!(a, Action::SelectDay(_))), 0);
        assert!(has_text(&g.shapes, "Янв") && has_text(&g.shapes, "Дек"));
        // стрелки при выборе месяца листают год
        press(&mut fx, Action::Cal(Cmd::Next));
        press(&mut fx, Action::Cal(Cmd::PickMonth(5)));
        assert_eq!((fx.month, fx.nav.picker), ((2027, 5), Picker::None));
        // выбор года: десятилетие с соседними годами по краям
        press(&mut fx, Action::Cal(Cmd::Picker(Picker::Years)));
        let g = calendar(&fx.ctx(false), &fx.cal());
        assert!(has_text(&g.shapes, "2020 – 2029"));
        assert_eq!(count(&g.hits, |a| matches!(a, Action::Cal(Cmd::PickYear(_)))), 12);
        assert!(can(&g.hits, &Action::Cal(Cmd::PickYear(2019))) && can(&g.hits, &Action::Cal(Cmd::PickYear(2030))));
        // год соседнего десятилетия бледнее своего
        assert!(text_color(&g.shapes, "2019").a() < text_color(&g.shapes, "2024").a());
        press(&mut fx, Action::Cal(Cmd::Next));
        assert!(has_text(&calendar(&fx.ctx(false), &fx.cal()).shapes, "2030 – 2039"));
        press(&mut fx, Action::Cal(Cmd::PickYear(2033)));
        assert_eq!((fx.month, fx.nav.picker), ((2033, 5), Picker::None));
        // в режиме «Неделя» выбор тоже на месте недели, а не ниже
        press(&mut fx, Action::Cal(Cmd::Mode(Mode::Week)));
        press(&mut fx, Action::Cal(Cmd::Picker(Picker::Months)));
        assert_eq!(cal_hits(&fx, |a| matches!(a, Action::Cal(Cmd::PickMonth(_)))), 12);
        assert_eq!(cal_hits(&fx, |a| matches!(a, Action::SelectDay(_))), 0);
    }

    #[test]
    fn transition_fades_the_body_not_the_header() {
        let fx = Fx::new();
        let opacity = |g: &Block, needle: &str| {
            g.shapes.iter().find_map(|s| match s {
                Shape::Text(t) if t.galley.text() == needle => Some(t.opacity_factor),
                _ => None,
            })
        };
        let mut ci = fx.cal();
        ci.anim = (0.0, 1.0);
        let g = calendar(&fx.ctx(false), &ci);
        assert_eq!(opacity(&g, "15"), Some(0.0), "сетка в начале перехода не видна");
        assert_eq!(opacity(&g, "Сегодня"), Some(1.0), "шапка видна всегда");
        // на середине — частично, к концу — полностью; клики работают всё время
        ci.anim = (0.5, 0.0);
        let g = calendar(&fx.ctx(false), &ci);
        let k = opacity(&g, "15").unwrap();
        assert!(k > 0.0 && k < 1.0);
        assert!(can(&g.hits, &Action::SelectDay(day(12, 15))));
        ci.anim = (1.0, -1.0);
        assert_eq!(opacity(&calendar(&fx.ctx(false), &ci), "15"), Some(1.0));
    }

    #[test]
    fn month_grid_marks_special_days_and_busy_days() {
        let mut fx = Fx::new();
        special(&mut fx, &[(day(12, 7), DayKind::Holiday, "Праздник"), (day(12, 8), DayKind::DayOff, "Выходной"), (day(12, 9), DayKind::Short, "Сокращённый день"), (day(12, 12), DayKind::Workday, "Рабочая суббота"), (day(11, 30), DayKind::Short, "Сокращённый день")]);
        busy_today(&mut fx);
        fx.add_note(day(11, 30), note("n", "В соседнем месяце"));
        fx.snap.external.push(ext("Событие", at(day(11, 30), 10), at(day(11, 30), 11)));
        let g = calendar(&fx.ctx(false), &fx.cal());
        // особые и занятые дни выбираются так же, как обычные
        for d in [day(12, 7), day(12, 8), day(12, 9), day(12, 12), day(11, 30), today()] {
            assert!(can(&g.hits, &Action::SelectDay(d)), "{d}");
        }
    }

    #[test]
    fn todays_list_live_first_then_past_then_done() {
        let mut fx = Fx::new();
        busy_today(&mut fx);
        let l = selected_day_list(&fx.ctx(false), &fx.cal(), 300.0);
        // идущие и предстоящие → закончившиеся → выполненные
        assert!(pos_of(&l.shapes, "Весь день") < pos_of(&l.shapes, "Обед"));
        assert!(pos_of(&l.shapes, "Встреча") < pos_of(&l.shapes, "Утро"));
        assert!(pos_of(&l.shapes, "Утро") < pos_of(&l.shapes, "Сделано"));
        // закончившееся — приглушённо
        assert!(text_color(&l.shapes, "Утро").a() < text_color(&l.shapes, "Обед").a());
        // флажки — только у своих задач, у события календаря его нет
        assert_eq!(count(&l.hits, |a| matches!(a, Action::ToggleDone { .. })), 4);
        assert!(can(&l.hits, &Action::ToggleDone { base: today(), id: "l".into(), day: today() }));
        assert!(can(&l.hits, &Action::OpenTasks(today())));
        assert!(!has_text(&l.shapes, "ещё"));
        // больше пяти — «…ещё N», клик открывает задачи
        fx.add_note(today(), note("x", "Ещё одна"));
        fx.add_note(today(), note("y", "И ещё"));
        let l = selected_day_list(&fx.ctx(false), &fx.cal(), 300.0);
        assert!(has_text(&l.shapes, "…ещё 2"));
        let more = l.hits.last().unwrap();
        assert_eq!(more.1, Action::OpenTasks(today()));
        // другой день: порядок обычный, ничего не приглушено
        fx.selected = today() + Duration::days(1);
        fx.local_now = at(today() - Duration::days(1), 12);
        let l = selected_day_list(&fx.ctx(false), &fx.cal(), 300.0);
        assert!(has_text(&l.shapes, "Свободный день"));
    }

    #[test]
    fn repeating_task_is_ticked_for_this_day() {
        let mut fx = Fx::new();
        fx.add_note(day(11, 1), Note { repeat: Some(Repeat::Daily), ..note("r", "Зарядка") });
        let l = selected_day_list(&fx.ctx(false), &fx.cal(), 300.0);
        assert!(can(&l.hits, &Action::ToggleDone { base: day(11, 1), id: "r".into(), day: today() }));
    }

    #[test]
    fn holiday_without_tasks_still_opens_tasks() {
        // раньше в праздник без дел клик по списку под сеткой ничего не делал — добавить дело отсюда было нельзя
        let mut fx = Fx::new();
        special(&mut fx, &[(today(), DayKind::Holiday, "День Конституции")]);
        let l = selected_day_list(&fx.ctx(false), &fx.cal(), 300.0);
        assert!(has_text(&l.shapes, "День Конституции") && !has_text(&l.shapes, "Свободный день"));
        assert!(can(&l.hits, &Action::OpenTasks(today())));
        // рабочий выходной с делом — название дня и дело
        special(&mut fx, &[(today(), DayKind::Workday, "Рабочая суббота")]);
        fx.add_note(today(), note("a", "Дело"));
        let l = selected_day_list(&fx.ctx(false), &fx.cal(), 300.0);
        assert!(has_text(&l.shapes, "Рабочая суббота") && has_text(&l.shapes, "Дело"));
    }

    #[test]
    fn agenda_shows_overdue_first_and_not_dimmed() {
        let mut fx = Fx::new();
        fx.add_note(day(12, 1), timed("o", "Просрочено", "09:00", "10:00"));
        busy_today(&mut fx);
        fx.add_note(day(12, 3), note("t", "Завтрашнее"));
        let a = agenda_list(&fx.ctx(false), &fx.cal(), 300.0);
        assert!(has_text(&a.shapes, "Повестка") && has_text(&a.shapes, "СЕГОДНЯ") && has_text(&a.shapes, "ЗАВТРА"));
        // просроченное — первым, с датой своего дня
        assert!(pos_of(&a.shapes, "Просрочено") < pos_of(&a.shapes, "Весь день"));
        assert!(has_text(&a.shapes, &cal::short_date(day(12, 1), false)));
        assert!(can(&a.hits, &Action::ToggleDone { base: day(12, 1), id: "o".into(), day: day(12, 1) }));
        // просроченное выделено, а не приглушено как закончившееся сегодня
        assert!(text_color(&a.shapes, "Просрочено").a() > text_color(&a.shapes, "Утро").a());
        // заголовок дня открывает задачи на нём; дни по порядку
        assert!(can(&a.hits, &Action::OpenTasks(day(12, 3))));
        assert!(pos_of(&a.shapes, "Сделано") < pos_of(&a.shapes, "Завтрашнее"));
        // горизонт «сегодня»
        fx.cfg.view.agenda_horizon = "today".into();
        let a = agenda_list(&fx.ctx(false), &fx.cal(), 300.0);
        assert!(!has_text(&a.shapes, "Завтрашнее"));
        // пустой сегодняшний день
        fx.snap = Default::default();
        let a = agenda_list(&fx.ctx(false), &fx.cal(), 300.0);
        assert!(has_text(&a.shapes, "Свободный день") && has_text(&a.shapes, "+ Задача"));
        assert_eq!(a.hits.iter().filter(|(_, a)| *a == Action::OpenTasks(today())).count(), 2);
    }

    #[test]
    fn day_panel_lists_the_selected_day() {
        let mut fx = Fx::new();
        fx.add_note(day(12, 1), note("o", "Просрочено"));
        fx.add_note(today(), note("a", "Сегодняшнее"));
        let p = day_panel(&fx.ctx(false), &fx.cal(), 300.0);
        assert!(has_text(&p.shapes, "СЕГОДНЯ") && has_text(&p.shapes, &cal::long_date(today(), false)));
        assert!(pos_of(&p.shapes, "Просрочено") < pos_of(&p.shapes, "Сегодняшнее"));
        assert!(can(&p.hits, &Action::OpenTasks(today())));
        // другой день: просроченных нет, пустой день, «+» на нём, праздник строкой
        fx.selected = day(12, 12);
        special(&mut fx, &[(day(12, 12), DayKind::DayOff, "Перенос"), (day(12, 13), DayKind::Short, "Короткий")]);
        let p = day_panel(&fx.ctx(false), &fx.cal(), 300.0);
        assert!(!has_text(&p.shapes, "Просрочено") && has_text(&p.shapes, "Заметок на этот день нет") && has_text(&p.shapes, "Перенос"));
        assert!(can(&p.hits, &Action::OpenTasks(day(12, 12))));
        fx.selected = day(12, 13);
        assert!(has_text(&day_panel(&fx.ctx(false), &fx.cal(), 300.0).shapes, "Короткий"));
        // очень узкая колонка — дата обрезается, но панель строится
        let p = day_panel(&fx.ctx(false), &fx.cal(), 20.0);
        assert!(can(&p.hits, &Action::OpenTasks(day(12, 13))));
    }

    #[test]
    fn rows_show_tags_meeting_links_and_focus_button() {
        let mut fx = Fx::new();
        fx.cfg.pomodoro.enabled = true;
        fx.add_note(today(), Note { priority: Some(3), tags: Some(vec!["work".into()]), description: Some("https://meet.google.com/abc-defg-hij".into()), ..timed("a", "Планёрка", "15:00", "16:00") });
        fx.add_note(today(), Note { done: true, ..note("d", "Сделано") });
        let l = selected_day_list(&fx.ctx(false), &fx.cal(), 300.0);
        assert!(has_text(&l.shapes, "#work") && has_text(&l.shapes, "⦿"));
        // «фокус на задаче» — у невыполненной, не у выполненной
        assert!(can(&l.hits, &Action::FocusTask("Планёрка".into())));
        assert!(!can(&l.hits, &Action::FocusTask("Сделано".into())));
        assert!(has_text(&l.shapes, "\u{E916}"));
        // эта задача в фокусе: идёт — пауза, на паузе — продолжить
        fx.pomo = crate::pomodoro::State { phase: crate::pomodoro::Phase::Work, running: true, task: "Планёрка".into(), duration: 1, ..Default::default() };
        assert!(has_text(&selected_day_list(&fx.ctx(false), &fx.cal(), 300.0).shapes, "\u{E769}"));
        fx.pomo.running = false;
        assert!(has_text(&selected_day_list(&fx.ctx(false), &fx.cal(), 300.0).shapes, "\u{E768}"));
        // Pomodoro выключен — кнопки нет
        fx.cfg.pomodoro.enabled = false;
        assert!(!can(&selected_day_list(&fx.ctx(false), &fx.cal(), 300.0).hits, &Action::FocusTask("Планёрка".into())));
    }

    #[test]
    fn long_titles_are_cut_with_ellipsis() {
        let mut fx = Fx::new();
        let long = "Очень длинное название задачи, которое никак не помещается в узкую колонку";
        fx.add_note(today(), note("a", long));
        let l = selected_day_list(&fx.ctx(false), &fx.cal(), 160.0);
        assert!(!has_text(&l.shapes, long) && has_text(&l.shapes, "…"));
        assert!(has_text(&l.shapes, "Очень"));
    }

    #[test]
    fn local_row_without_task_ids_is_drawn_but_not_clickable() {
        let fx = Fx::new();
        let mut it = agenda::items_for_day(&{ let mut s = fx.snap.clone(); crate::tasks::add(&mut s.notes, today(), note("a", "Задача")); s }, true, false, today()).remove(0);
        it.note_id = None;
        let (mut out, mut hits) = (vec![], vec![]);
        item_row(&fx.ctx(false), &fx.cal(), &it, pos2(0.0, 0.0), 300.0, true, &mut out, &mut hits);
        assert!(!out.is_empty());
        assert!(!hits.iter().any(|(_, a)| matches!(a, Action::ToggleDone { .. })));
    }

    #[test]
    fn todays_list_under_the_grid_shows_overdue_first() {
        let mut fx = Fx::new();
        fx.add_note(day(12, 1), timed("o", "Просрочено", "09:00", "10:00"));
        busy_today(&mut fx);
        let l = selected_day_list(&fx.ctx(false), &fx.cal(), 300.0);
        assert!(pos_of(&l.shapes, "Просрочено") < pos_of(&l.shapes, "Весь день"));
        assert!(can(&l.hits, &Action::ToggleDone { base: day(12, 1), id: "o".into(), day: day(12, 1) }));
        // другой день — без просроченного
        fx.selected = day(12, 3);
        assert!(!has_text(&selected_day_list(&fx.ctx(false), &fx.cal(), 300.0).shapes, "Просрочено"));
    }
}