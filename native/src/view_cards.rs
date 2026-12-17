//! Компактные виды блоков: бейджи (самый маленький вид каждой карточки, горизонтальный или вертикальный),
//! часы списком и чек-лист. Клик по бейджу раскрывает карточку на месте, кружок в её углу сворачивает обратно.
use crate::agenda;
use crate::calendar as cal;
use crate::i18n::{fill, translate};
use crate::pomodoro::{format_clock, profile, Phase};
use crate::theme::alpha;
use crate::timecore as tc;
use crate::view::{clock_models, main_zone, panel, Action, Block, Ctx, Input};
use egui::epaint::RectShape;
use egui::{pos2, vec2, Color32, Galley, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use std::sync::Arc;

/// Карточка виджета — блок, у которого есть вид «Бейдж».
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Card {
    Clocks,
    Calendar,
    Pomodoro,
    Checklist,
}

impl Card {
    /// Ключ карточки в настройках (`cardWindows`) — как в версии на Electron.
    pub fn key(self) -> &'static str {
        match self {
            Card::Clocks => "clocks",
            Card::Calendar => "calendar",
            Card::Pomodoro => "pomodoro",
            Card::Checklist => "checklist",
        }
    }
}

/// Включён ли у карточки вид «Бейдж» и вертикальный ли он.
pub fn badge_state(cfg: &crate::config::AppConfig, kind: Card) -> (bool, bool) {
    let b = &cfg.badges;
    match kind {
        Card::Clocks => (b.clocks.on, b.clocks.vertical),
        Card::Calendar => (b.calendar.on, b.calendar.vertical),
        Card::Pomodoro => (b.pomodoro.on, b.pomodoro.vertical),
        Card::Checklist => (b.checklist.on, b.checklist.vertical),
    }
}

/// Часть бейджа.
enum Part {
    Text(Arc<Galley>, Color32),
    /// Кольцо прогресса: диаметр, доля 0..1, цвет
    Ring(f32, f32, Color32),
    Dot(Color32),
    /// Тонкая черта-разделитель: в вертикальном бейдже — горизонтальная, в горизонтальном — вертикальная
    Rule(bool, Color32),
    /// Текст в тонкой рамке — дата: так одинокое число не путается со временем
    Boxed(Arc<Galley>, Color32),
}

impl Part {
    fn size(&self) -> egui::Vec2 {
        match self {
            Part::Text(g, _) => g.size(),
            Part::Ring(d, _, _) => vec2(*d, *d),
            Part::Dot(_) => vec2(6.0, 6.0),
            Part::Rule(vertical, _) => if *vertical { vec2(18.0, 5.0) } else { vec2(5.0, 16.0) },
            Part::Boxed(g, _) => g.size() + vec2(10.0, 4.0),
        }
    }
}

/// Оболочка бейджа: подкрашенное стекло со светлой кромкой; части — в строку или столбиком.
/// Сколько места бейдж в окне отдельной карточки отводит под значок «клики сквозь»: (справа у строки, снизу у столбика).
pub const BADGE_TOGGLE_ROOM: Vec2 = vec2(10.0, 12.0);

/// Центр значка «клики сквозь» на свёрнутом бейдже в окне отдельной карточки: в отведённом месте —
/// у столбика внизу по центру, у строки справа по центру высоты.
pub fn badge_toggle_at(size: Vec2, vertical: bool) -> Pos2 {
    if vertical {
        pos2(size.x / 2.0, size.y - 10.0)
    } else {
        pos2(size.x - 12.0, size.y / 2.0)
    }
}

fn shell(c: &Ctx, parts: Vec<Part>, vertical: bool, kind: Card) -> Block {
    let pad_k = c.cfg.layout.padding;
    let pad = if vertical { vec2((pad_k * 0.7).round(), (pad_k * 0.6).round()) } else { vec2((pad_k * 0.9).round(), (pad_k * 0.4).round()) };
    let gap = if vertical { 2.0 } else { 7.0 };
    let (mut w, mut h) = (0.0f32, 0.0f32);
    for p in &parts {
        let s = p.size();
        if vertical {
            w = w.max(s.x);
            h += s.y + gap;
        } else {
            w += s.x + gap;
            h = h.max(s.y);
        }
    }
    if vertical {
        h -= gap;
        w = w.max(c.cfg.fonts.label.size * 2.6);
    } else {
        w -= gap;
    }
    let mut size = vec2(w, h) + pad * 2.0;
    // в окне отдельной карточки сверху бейджа — место под ручку для перетаскивания
    let top = if c.card_window && c.cfg.window.drag_handle && !c.cfg.window.locked { 8.0 } else { 0.0 };
    size.y += top;
    let pad = pad + vec2(0.0, top);
    // в окне отдельной карточки — место под значок «клики сквозь» (как в Material HUD): у столбика снизу,
    // у строки справа. Фон бейджа его закрывает, пустой полосы нет; сам значок ставит app.rs (`badge_toggle_at`)
    if c.card_window {
        if vertical {
            size.y += BADGE_TOGGLE_ROOM.y;
        } else {
            size.x += BADGE_TOGGLE_ROOM.x;
        }
    }
    let radius = c.corner(if vertical { c.cfg.layout.radius.min(18.0) } else { 255.0 });
    let bg = c.cfg.theme.bg_opacity / 100.0;
    let mut shapes = vec![Shape::Rect(RectShape::new(Rect::from_min_size(Pos2::ZERO, size), radius, alpha(c.m.surface_container, bg), Stroke::new(1.0, alpha(Color32::WHITE, if c.m.dark { 0.24 } else { 0.6 })), StrokeKind::Inside))];
    let mut at = pad;
    for p in parts {
        let s = p.size();
        // по поперечной оси — по центру
        let pos = if vertical { pos2(pad.x + (w - s.x) / 2.0, at.y) } else { pos2(at.x, pad.y + (h - s.y) / 2.0) };
        match p {
            Part::Text(g, col) => c.text(&mut shapes, pos, &g, col),
            Part::Ring(d, progress, col) => {
                let center = pos + vec2(d / 2.0, d / 2.0);
                let rad = d / 2.0 - 2.5;
                shapes.push(Shape::circle_stroke(center, rad, Stroke::new(3.5, alpha(col, 0.25))));
                if progress > 0.0 {
                    let steps = (progress * 48.0).ceil().max(2.0) as usize;
                    let pts: Vec<Pos2> = (0..=steps).map(|i| {
                        let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * progress * i as f32 / steps as f32;
                        pos2(center.x + rad * a.cos(), center.y + rad * a.sin())
                    }).collect();
                    shapes.push(Shape::line(pts, Stroke::new(3.5, col)));
                }
            }
            Part::Dot(col) => shapes.push(Shape::circle_filled(pos + vec2(3.0, 3.0), 3.0, col)),
            Part::Boxed(g, col) => {
                shapes.push(Shape::Rect(RectShape::new(Rect::from_min_size(pos, s), 5, Color32::TRANSPARENT, Stroke::new(1.0, alpha(col, 0.7)), StrokeKind::Inside)));
                c.text(&mut shapes, pos + vec2(5.0, 2.0), &g, col);
            }
            Part::Rule(v, col) => {
                let r = Rect::from_min_size(pos, s);
                let pts = if v { [pos2(r.left(), r.center().y), pos2(r.right(), r.center().y)] } else { [pos2(r.center().x, r.top()), pos2(r.center().x, r.bottom())] };
                shapes.push(Shape::line_segment(pts, Stroke::new(1.0, col)));
            }
        }
        if vertical {
            at.y += s.y + gap;
        } else {
            at.x += s.x + gap;
        }
    }
    Block { shapes, size, hits: vec![(Rect::from_min_size(Pos2::ZERO, size), Action::ExpandBadge(kind))] }
}

/// Размеры текста бейджа: мелкий — как подписи виджета, крупный — как дополнительные часы.
fn sizes(c: &Ctx) -> (f32, f32) {
    let f = c.cfg.fonts.label.size.max(10.0);
    (f, (f * 1.7).max(c.cfg.fonts.secondary.size * 0.9).round())
}

/// Тексты бейджа времени: часы, минуты, секунды (если включены), город (если включён).
pub fn clock_badge_text(cfg: &crate::config::AppConfig, now: chrono::DateTime<chrono::Utc>, en: bool) -> (String, String, Option<String>, Option<&'static str>, Option<String>) {
    let b = &cfg.badges.clocks;
    let model = clock_models(cfg, en).into_iter().next();
    let tz = model.as_ref().map(|m| m.time_zone.clone()).unwrap_or_else(|| main_zone(cfg));
    let t = tc::format_time(now, &tz, cfg.format.hour12, b.seconds);
    let (h, m) = t.hm.split_once(':').map(|(h, m)| (h.to_string(), m.to_string())).unwrap_or((t.hm.clone(), String::new()));
    (h, m, t.seconds, t.period, if b.city { model.map(|m| m.name) } else { None })
}

/// Дата в бейдже часов (в поясе этих часов): день недели, число, месяц — что включено.
pub fn clock_badge_date(cfg: &crate::config::AppConfig, now: chrono::DateTime<chrono::Utc>, en: bool) -> Vec<String> {
    let b = &cfg.badges.clocks;
    let tz = clock_models(cfg, en).into_iter().next().map(|m| m.time_zone).unwrap_or_else(|| main_zone(cfg));
    let p = tc::zone_parts(now, &tz);
    // части даты — из настоящего момента в поясе, поэтому дата всегда существует
    let day = chrono::NaiveDate::from_ymd_opt(p.year, p.month, p.day).unwrap_or(now.date_naive());
    let mut out = vec![];
    if b.weekday {
        out.push(cal::weekday_short(day, en).to_string());
    }
    if b.date {
        out.push(p.day.to_string());
    }
    if b.month {
        out.push(cal::month_short(day, en).trim_end_matches('.').to_string());
    }
    out
}

/// Тексты бейджа даты: день недели, число, месяц, год — что включено.
pub fn calendar_badge_text(cfg: &crate::config::AppConfig, today: chrono::NaiveDate, en: bool) -> Vec<String> {
    use chrono::Datelike;
    let b = &cfg.badges.calendar;
    let mut out = vec![];
    if b.weekday {
        out.push(cal::weekday_short(today, en).to_uppercase());
    }
    out.push(today.day().to_string());
    if b.month {
        out.push(cal::month_short(today, en).trim_end_matches('.').to_string());
    }
    if b.year {
        out.push(today.year().to_string());
    }
    out
}

/// Бейдж карточки `kind`.
pub fn badge(c: &Ctx, inp: &Input, kind: Card) -> Block {
    let m = c.m;
    let (f, big) = sizes(c);
    let (_, vertical) = badge_state(c.cfg, kind);
    let muted = m.on_surface_variant;
    let small = |text: String, col: Color32| Part::Text(c.galley(text, f, 500), col);
    let mut parts = vec![];
    match kind {
        Card::Clocks => {
            let weight = c.cfg.fonts.secondary.weight;
            let (h, min, sec, period, city) = clock_badge_text(c.cfg, inp.now, c.en);
            if vertical {
                // столбиком, как на фитнес-браслете: часы над минутами
                parts.push(Part::Text(c.galley(h, (big * 1.15).round(), weight), m.on_surface));
                parts.push(Part::Text(c.galley(min, (big * 1.15).round(), weight), m.primary));
                // секунды — мелко под минутами, без двоеточия (просьба пользователя); дату от них отделяет черта
                if let Some(s) = sec {
                    parts.push(small(s, muted));
                }
            } else {
                let mut text = format!("{h}:{min}");
                if let Some(s) = sec {
                    text.push_str(&format!(":{s}"));
                }
                parts.push(Part::Text(c.galley(text, big, weight), m.on_surface));
            }
            if let Some(p) = period {
                parts.push(small(p.to_string(), muted));
            }
            // Дата — отдельно от времени: за чертой, другим цветом, число вместе с месяцем («1 дек»), день недели
            // заглавными. Иначе одинокое «1» под «09 / 17» читалось как часть времени.
            let date = clock_badge_date(c.cfg, inp.now, c.en);
            if !date.is_empty() {
                let b = &c.cfg.badges.clocks;
                parts.push(Part::Rule(vertical, alpha(m.outline, 0.6)));
                let wd = b.weekday.then(|| date[0].to_uppercase());
                let rest = date[usize::from(b.weekday)..].join(" ");
                if vertical {
                    if let Some(w) = wd {
                        parts.push(Part::Text(c.galley(w, f, 700), m.tertiary));
                    }
                    if !rest.is_empty() {
                        parts.push(Part::Boxed(c.galley(rest, f, 600), m.tertiary));
                    }
                } else {
                    let line = wd.into_iter().chain((!rest.is_empty()).then_some(rest)).collect::<Vec<_>>().join(" ");
                    parts.push(Part::Boxed(c.galley(line, f, 600), m.tertiary));
                }
            }
            if let Some(name) = city {
                parts.push(small(name, muted));
            }
        }
        Card::Calendar => {
            let today = inp.local_now.date();
            let texts = calendar_badge_text(c.cfg, today, c.en);
            let b = &c.cfg.badges.calendar;
            for (i, t) in texts.into_iter().enumerate() {
                let is_weekday = b.weekday && i == 0;
                let is_day = i == usize::from(b.weekday);
                if is_weekday {
                    parts.push(Part::Text(c.galley(t, f, 700), m.primary));
                } else if is_day {
                    parts.push(Part::Text(c.galley(t, if vertical { (big * 1.25).round() } else { big }, 600), m.on_surface));
                } else {
                    parts.push(small(t, muted));
                }
            }
            if b.dot && agenda::items_for_day(inp.snap, c.cfg.calendar.local_enabled, false, today).iter().any(|i| !i.done) {
                parts.push(Part::Dot(m.primary));
            }
        }
        Card::Pomodoro => {
            let s = inp.pomo;
            let color = if s.phase.is_break() { m.tertiary } else { m.primary };
            let prof = profile(&c.cfg.pomodoro.profile_id);
            let shown = if s.phase == Phase::Idle { if prof.flow { 0 } else { prof.work as i64 * 60_000 } } else { s.display(inp.now_ms) };
            if s.paused() {
                parts.push(small(translate("Пауза", c.en), color));
            }
            parts.push(Part::Ring(if vertical { (big * 1.5).round() } else { (big * 0.95).round() }, s.progress(inp.now_ms), color));
            parts.push(Part::Text(c.galley(format_clock(shown), if vertical { f + 3.0 } else { (big * 0.8).round() }, 600), m.on_surface));
        }
        Card::Checklist => {
            let total = c.cfg.checklist.items.len();
            let done = c.cfg.checklist.items.iter().filter(|x| x.done).count();
            let check = c.icon('\u{E73E}', if vertical { f + 4.0 } else { (big * 0.7).round() }, m.primary);
            parts.push(Part::Text(check, m.primary));
            if vertical {
                parts.push(Part::Text(c.galley(done.to_string(), (big * 1.15).round(), 600), m.on_surface));
                parts.push(small(fill(translate("из {n}", c.en), &[("n", &total.to_string())]), muted));
            } else {
                parts.push(Part::Text(c.galley(format!("{done} / {total}"), (big * 0.8).round(), 600), m.on_surface));
            }
        }
    }
    shell(c, parts, vertical, kind)
}

/// Раскрытая карточка с кружком «свернуть в бейдж» в правом верхнем углу.
pub fn with_collapse(c: &Ctx, mut block: Block, kind: Card) -> Block {
    // Маленький кружок в правом верхнем углу, в поле карточки: «свернуть» всегда в углу (решение пользователя).
    // «+1 ч» у часов и стрелки у календаря начинаются ниже, в пределах поля — кружок их не задевает
    // (слева вверху он закрывал значок дня/ночи часов).
    let d = 14.0;
    let r = Rect::from_min_size(pos2(block.size.x - d - 4.0, 4.0), vec2(d, d));
    block.shapes.push(Shape::circle_filled(r.center(), r.width() / 2.0, c.m.secondary_container));
    block.shapes.push(Shape::circle_stroke(r.center(), r.width() / 2.0, Stroke::new(1.0, alpha(c.m.outline, 0.5))));
    let g = c.icon('\u{E73F}', 8.0, c.m.on_secondary_container);
    block.shapes.push(Shape::galley_with_override_text_color(r.center() - crate::view::ink_center(&g), g, c.m.on_secondary_container));
    // кнопка сворачивания — раньше остальных областей, чтобы клик не уходил в карточку
    block.hits.insert(0, (r.expand(3.0), Action::CollapseBadge(kind)));
    block
}

/// Часы списком (ряд карточек): город и смещение слева, время справа.
pub fn clocks_list_block(c: &Ctx, inp: &Input, min_w: f32) -> Block {
    let m = c.m;
    let f = c.cfg.fonts.label.size.max(10.0);
    let models = clock_models(c.cfg, c.en);
    let base = main_zone(c.cfg);
    let big = (f + 6.0).max((c.cfg.fonts.secondary.size * 0.8).round());
    let mut rows = vec![];
    for model in &models {
        let t = tc::format_time(inp.now, &model.time_zone, c.cfg.format.hour12, false);
        let mut sub = tc::format_utc_offset(tc::offset_minutes(inp.now, &model.time_zone));
        let rel = tc::day_relation(inp.now, &model.time_zone, &base);
        if rel != 0 {
            sub.push_str(&format!(" · {}", tc::day_relation_label(rel, c.en)));
        }
        let time = match t.period {
            Some(p) => format!("{} {p}", t.hm),
            None => t.hm,
        };
        rows.push((c.galley(model.name.clone(), f + 1.0, 500), c.galley(sub, f - 1.0, 400), c.galley(time, big, 600)));
    }
    let inner_min = (min_w - c.cfg.layout.padding * 2.0).max(f * 15.0);
    let width = rows.iter().map(|(n, s, t)| n.size().x.max(s.size().x) + 18.0 + t.size().x).fold(inner_min, f32::max);
    let mut shapes = vec![];
    let title = c.galley(translate("Часы", c.en), f, 600);
    c.text(&mut shapes, pos2(0.0, 0.0), &title, m.on_surface_variant);
    let mut y = title.size().y + 8.0;
    if rows.is_empty() {
        let g = c.galley(translate("Нет часов — добавьте города в настройках", c.en), f, 400);
        c.text(&mut shapes, pos2(0.0, y), &g, m.on_surface_variant);
        y += g.size().y;
    }
    for (i, (name, sub, time)) in rows.iter().enumerate() {
        if i > 0 {
            shapes.push(Shape::hline(0.0..=width, y, Stroke::new(1.0, alpha(m.outline_variant, 0.6))));
        }
        let h = name.size().y + sub.size().y + 14.0;
        c.text(&mut shapes, pos2(0.0, y + 7.0), name, m.on_surface);
        c.text(&mut shapes, pos2(0.0, y + 7.0 + name.size().y), sub, m.on_surface_variant);
        c.text(&mut shapes, pos2(width - time.size().x, y + (h - time.size().y) / 2.0), time, m.on_surface);
        y += h;
    }
    panel(c, Block { shapes, size: vec2(width, y), hits: vec![] }, min_w)
}

/// Чек-лист: флажки отмечаются кликом; пункты добавляются и удаляются в окне «Календарь и задачи»
/// (`today` — день, на котором оно откроется: «сегодня» сцены, а не системные часы).
pub fn checklist_block(c: &Ctx, today: chrono::NaiveDate, min_w: f32) -> Block {
    let m = c.m;
    let f = c.cfg.fonts.label.size.max(10.0);
    let list = &c.cfg.checklist;
    let width = (min_w - c.cfg.layout.padding * 2.0).max(f * 15.0);
    let mut shapes = vec![];
    let mut hits = vec![];
    let title = c.galley(translate("Чек-лист", c.en), f, 600);
    c.text(&mut shapes, pos2(0.0, 0.0), &title, m.on_surface_variant);
    // «+» — открыть окно задач, там список правится
    let plus = Rect::from_min_size(pos2(width - 22.0, -2.0), vec2(22.0, 22.0));
    let g = c.icon('\u{E710}', f, m.primary);
    shapes.push(Shape::galley_with_override_text_color(plus.center() - crate::view::ink_center(&g), g, c.col(m.primary)));
    hits.push((plus, Action::OpenTasks(today)));
    let mut y = title.size().y + 8.0;
    let shown: Vec<_> = list.items.iter().filter(|x| !(list.hide_done && x.done)).collect();
    if shown.is_empty() {
        // все пункты выполнены и скрыты — это не пустой список
        let text = if list.items.is_empty() { "Список пуст" } else { "Всё сделано" };
        let g = c.galley(translate(text, c.en), f, 400);
        c.text(&mut shapes, pos2(0.0, y), &g, alpha(m.on_surface_variant, 0.8));
        y += g.size().y;
    }
    let box_size = f + 4.0;
    for it in shown.iter().take(12) {
        let mark = Rect::from_min_size(pos2(0.0, y + 2.0), vec2(box_size, box_size));
        shapes.push(Shape::Rect(RectShape::new(mark, 4, if it.done { m.primary } else { Color32::TRANSPARENT }, Stroke::new(1.6, if it.done { m.primary } else { m.outline }), StrokeKind::Inside)));
        if it.done {
            let g = c.icon('\u{E73E}', f, m.on_primary);
            shapes.push(Shape::galley_with_override_text_color(mark.center() - crate::view::ink_center(&g), g, m.on_primary));
        }
        // слишком длинный пункт обрезается многоточием
        let mut text: String = it.text.clone();
        let mut g = c.galley(text.clone(), f + 1.0, 500);
        while g.size().x > width - box_size - 8.0 && text.chars().count() > 2 {
            text.pop();
            g = c.galley(format!("{}…", text.trim_end()), f + 1.0, 500);
        }
        c.text(&mut shapes, pos2(box_size + 8.0, y + 1.0), &g, alpha(m.on_surface, if it.done { 0.55 } else { 1.0 }));
        if it.done {
            let ly = y + 1.0 + g.size().y * 0.55;
            shapes.push(Shape::line_segment([pos2(box_size + 8.0, ly), pos2(box_size + 8.0 + g.size().x, ly)], Stroke::new(1.0, c.col(alpha(m.on_surface, 0.55)))));
        }
        let h = g.size().y.max(box_size) + 8.0;
        hits.push((Rect::from_min_size(pos2(0.0, y), vec2(width, h)), Action::ToggleCheck(it.id.clone())));
        y += h;
    }
    if shown.len() > 12 {
        let g = c.galley(fill(translate("…ещё {n}", c.en), &[("n", &(shown.len() - 12).to_string())]), f, 500);
        c.text(&mut shapes, pos2(0.0, y), &g, m.primary);
        // как «…ещё» под сеткой: остальные пункты — в окне задач
        hits.push((Rect::from_min_size(pos2(0.0, y), vec2(width, g.size().y)), Action::OpenTasks(today)));
        y += g.size().y;
    }
    panel(c, Block { shapes, size: vec2(width, y), hits }, min_w)
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use chrono::TimeZone;

    #[test]
    fn clock_badge_shows_only_what_is_enabled() {
        let mut cfg = AppConfig::default();
        cfg.local.show = true;
        cfg.local.time_zone = "Europe/Helsinki".into();
        let now = chrono::Utc.with_ymd_and_hms(2026, 11, 30, 11, 3, 7).unwrap();
        assert_eq!(clock_badge_text(&cfg, now, false), ("13".into(), "03".into(), None, None, None));
        cfg.badges.clocks.seconds = true;
        cfg.badges.clocks.city = true;
        assert_eq!(clock_badge_text(&cfg, now, false), ("13".into(), "03".into(), Some("07".into()), None, Some("Хельсинки".into())));
        cfg.format.hour12 = true;
        let t = clock_badge_text(&cfg, now, true);
        assert_eq!((t.0.as_str(), t.3, t.4.as_deref()), ("1", Some("PM"), Some("Helsinki")));
        // основные часы скрыты — бейдж показывает первый город из списка
        cfg.local.show = false;
        cfg.format.hour12 = false;
        assert_eq!(clock_badge_text(&cfg, now, false).4.as_deref(), Some("Москва"));
        // городов нет вовсе — время основного пояса, без подписи
        cfg.clocks.clear();
        assert_eq!(clock_badge_text(&cfg, now, false), ("13".into(), "03".into(), Some("07".into()), None, None));
    }

    #[test]
    fn calendar_badge_parts() {
        let mut cfg = AppConfig::default();
        let day = chrono::NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        // по умолчанию — день недели и число
        assert_eq!(calendar_badge_text(&cfg, day, false), vec!["ПН", "30"]);
        cfg.badges.calendar.month = true;
        cfg.badges.calendar.year = true;
        assert_eq!(calendar_badge_text(&cfg, day, false), vec!["ПН", "30", "нояб", "2026"]);
        assert_eq!(calendar_badge_text(&cfg, day, true), vec!["MON", "30", "Nov", "2026"]);
        cfg.badges.calendar.weekday = false;
        cfg.badges.calendar.year = false;
        assert_eq!(calendar_badge_text(&cfg, day, false), vec!["30", "нояб"]);
    }

    #[test]
    fn badge_state_per_card() {
        let mut cfg = AppConfig::default();
        assert!([Card::Clocks, Card::Calendar, Card::Pomodoro, Card::Checklist].iter().all(|k| badge_state(&cfg, *k) == (false, false)));
        cfg.badges.pomodoro.on = true;
        cfg.badges.checklist.vertical = true;
        assert_eq!(badge_state(&cfg, Card::Pomodoro), (true, false));
        assert_eq!(badge_state(&cfg, Card::Checklist), (false, true));
    }

    #[test]
    fn clock_badge_date_in_the_clock_zone() {
        let mut cfg = AppConfig::default();
        cfg.local.show = false;
        cfg.clocks = vec![crate::config::ClockEntry { id: "t".into(), time_zone: "Asia/Tokyo".into(), label: String::new() }];
        // 30 ноября 20:00 UTC — в Токио уже вторник, 1 декабря
        let now = chrono::Utc.with_ymd_and_hms(2026, 11, 30, 20, 0, 0).unwrap();
        assert!(clock_badge_date(&cfg, now, false).is_empty(), "по умолчанию даты нет");
        cfg.badges.clocks.date = true;
        assert_eq!(clock_badge_date(&cfg, now, false), vec!["1"]);
        cfg.badges.clocks.weekday = true;
        cfg.badges.clocks.month = true;
        assert_eq!(clock_badge_date(&cfg, now, true), vec!["Tue", "1", "Dec"]);
        cfg.badges.clocks.date = false;
        assert_eq!(clock_badge_date(&cfg, now, true), vec!["Tue", "Dec"]);
    }

    use crate::config::ChecklistItem;
    use crate::view::testkit::*;

    fn badge_of(fx: &Fx, kind: Card, card_window: bool) -> Block {
        badge(&fx.ctx(card_window), &fx.input(), kind)
    }

    fn items(n: usize, done: usize) -> Vec<ChecklistItem> {
        (0..n).map(|i| ChecklistItem { id: i.to_string(), text: format!("Пункт {i}"), done: i < done }).collect()
    }

    /// Свёрнутый бейдж кликается целиком — раскрывается
    fn expands_whole(b: &Block, kind: Card) {
        assert_eq!(b.hits.len(), 1);
        assert_eq!(b.hits[0], (Rect::from_min_size(Pos2::ZERO, b.size), Action::ExpandBadge(kind)));
    }

    #[test]
    fn clock_badge_shows_time_date_and_city() {
        let mut fx = Fx::new();
        let b = &mut fx.cfg.badges.clocks;
        (b.on, b.seconds, b.city, b.date, b.weekday, b.month) = (true, true, true, true, true, true);
        let h = badge_of(&fx, Card::Clocks, false);
        assert!(has_text(&h.shapes, "12:00:00") && has_text(&h.shapes, "СР 2 дек") && has_text(&h.shapes, "Москва"));
        expands_whole(&h, Card::Clocks);
        // столбиком: часы над минутами, секунды без двоеточия, день недели отдельно от числа с месяцем
        fx.cfg.badges.clocks.vertical = true;
        let v = badge_of(&fx, Card::Clocks, true);
        let t = texts(&v.shapes);
        assert_eq!(t, vec!["12", "00", "00", "СР", "2 дек", "Москва"]);
        expands_whole(&v, Card::Clocks);
        // только день недели / только число; 12-часовой формат
        fx.cfg.badges.clocks.date = false;
        fx.cfg.badges.clocks.month = false;
        fx.cfg.format.hour12 = true;
        let t = texts(&badge_of(&fx, Card::Clocks, true).shapes);
        assert!(t.contains(&"СР".to_string()) && t.contains(&"PM".to_string()));
        fx.cfg.badges.clocks.weekday = false;
        fx.cfg.badges.clocks.date = true;
        assert!(texts(&badge_of(&fx, Card::Clocks, true).shapes).contains(&"2".to_string()));
        fx.cfg.badges.clocks.seconds = false;
        fx.m3 = crate::theme::M3::build("#3F51B5", true);
        assert!(texts(&badge_of(&fx, Card::Clocks, true).shapes).contains(&"00".to_string()));
        fx.cfg.badges.clocks.vertical = false;
        assert!(texts(&badge_of(&fx, Card::Clocks, false).shapes).contains(&"12:00".to_string()));
        // городов нет — время и дата основного пояса
        fx.cfg.local.show = false;
        fx.cfg.clocks.clear();
        assert!(texts(&badge_of(&fx, Card::Clocks, false).shapes).contains(&"2".to_string()));
    }

    #[test]
    fn calendar_badge_dot_means_open_tasks_today() {
        let mut fx = Fx::new();
        fx.cfg.badges.calendar.on = true;
        let empty = badge_of(&fx, Card::Calendar, false);
        assert_eq!(texts(&empty.shapes), vec!["СР", "2"]);
        expands_whole(&empty, Card::Calendar);
        fx.add_note(today(), note("a", "Дело"));
        let busy = badge_of(&fx, Card::Calendar, false);
        assert_eq!(busy.shapes.len(), empty.shapes.len() + 1, "точка «есть дела»");
        // выполненное дело — точки нет; точку можно выключить
        fx.snap.notes.clear();
        fx.add_note(today(), crate::tasks::Note { done: true, ..note("a", "Дело") });
        assert_eq!(badge_of(&fx, Card::Calendar, false).shapes.len(), empty.shapes.len());
        fx.add_note(today(), note("b", "Ещё"));
        fx.cfg.badges.calendar.dot = false;
        fx.cfg.badges.calendar.vertical = true;
        fx.cfg.badges.calendar.month = true;
        assert_eq!(texts(&badge_of(&fx, Card::Calendar, true).shapes), vec!["СР", "2", "дек"]);
    }

    #[test]
    fn pomodoro_and_checklist_badges() {
        let mut fx = Fx::new();
        assert!(has_text(&badge_of(&fx, Card::Pomodoro, false).shapes, "25:00"));
        fx.cfg.pomodoro.profile_id = "flowtime".into();
        assert!(has_text(&badge_of(&fx, Card::Pomodoro, false).shapes, "00:00"));
        fx.pomo = crate::pomodoro::State { phase: Phase::Short, running: true, started_at: fx.now_ms - 60_000, duration: 5 * 60_000, ..Default::default() };
        fx.cfg.badges.pomodoro.vertical = true;
        let p = badge_of(&fx, Card::Pomodoro, true);
        assert!(has_text(&p.shapes, "04:00"));
        expands_whole(&p, Card::Pomodoro);

        fx.cfg.checklist.items = items(3, 1);
        assert!(has_text(&badge_of(&fx, Card::Checklist, false).shapes, "1 / 3"));
        fx.cfg.badges.checklist.vertical = true;
        let c = badge_of(&fx, Card::Checklist, true);
        assert!(texts(&c.shapes).contains(&"1".to_string()) && has_text(&c.shapes, "из 3"));
    }

    #[test]
    fn clicks_toggle_place_is_inside_the_card_badge() {
        let mut fx = Fx::new();
        for vertical in [false, true] {
            for locked in [false, true] {
                fx.cfg.badges.checklist.vertical = vertical;
                fx.cfg.window.locked = locked;
                let b = badge_of(&fx, Card::Checklist, true);
                let p = badge_toggle_at(b.size, vertical);
                // значок на фоне бейджа: клик мимо значка по бейджу его раскрывает
                assert_eq!(view_click(&b, p), Some(Action::ExpandBadge(Card::Checklist)));
            }
        }
    }

    fn view_click(b: &Block, p: Pos2) -> Option<Action> {
        click(&b.hits, p)
    }

    #[test]
    fn collapse_button_is_first_and_in_the_top_right_corner() {
        let fx = Fx::new();
        let inner = Block { shapes: vec![], size: vec2(200.0, 100.0), hits: vec![(Rect::from_min_size(Pos2::ZERO, vec2(200.0, 100.0)), Action::Cal(crate::calnav::Cmd::Today))] };
        let b = with_collapse(&fx.ctx(false), inner, Card::Calendar);
        let (r, a) = &b.hits[0];
        assert_eq!(*a, Action::CollapseBadge(Card::Calendar));
        assert!(r.center().x > 150.0 && r.center().y < 30.0);
        assert_eq!(click(&b.hits, r.center()), Some(Action::CollapseBadge(Card::Calendar)));
        assert_eq!(click(&b.hits, pos2(100.0, 60.0)), Some(Action::Cal(crate::calnav::Cmd::Today)), "остальная карточка кликается как раньше");
    }

    #[test]
    fn clocks_list_rows() {
        let mut fx = Fx::new();
        let l = clocks_list_block(&fx.ctx(false), &fx.input(), 0.0);
        for t in ["Часы", "Москва", "UTC+03:00", "12:00", "Токио", "UTC+09:00", "18:00"] {
            assert!(has_text(&l.shapes, t), "{t}");
        }
        assert!(l.hits.is_empty());
        fx.now = chrono::TimeZone::with_ymd_and_hms(&chrono::Utc, 2026, 12, 2, 20, 0, 0).unwrap();
        fx.cfg.format.hour12 = true;
        let l = clocks_list_block(&fx.ctx(false), &fx.input(), 400.0);
        assert!(has_text(&l.shapes, "Завтра") && has_text(&l.shapes, "11:00 PM"));
        fx.cfg.local.show = false;
        fx.cfg.clocks.clear();
        assert!(has_text(&clocks_list_block(&fx.ctx(false), &fx.input(), 0.0).shapes, "Нет часов"));
    }

    fn checklist_scene(fx: &Fx) -> Block {
        checklist_block(&fx.ctx(false), fx.local_now.date(), 0.0)
    }

    #[test]
    fn checklist_ticks_items_and_hides_done() {
        let mut fx = Fx::new();
        assert!(has_text(&checklist_scene(&fx).shapes, "Список пуст"));
        fx.cfg.checklist.items = items(3, 1);
        fx.cfg.checklist.items[2].text = "Очень длинный пункт чек-листа, который не помещается в карточку целиком".into();
        let c = checklist_scene(&fx);
        for i in 0..3 {
            assert!(can(&c.hits, &Action::ToggleCheck(i.to_string())));
        }
        assert!(has_text(&c.shapes, "Пункт 0") && has_text(&c.shapes, "…"));
        fx.cfg.checklist.hide_done = true;
        let c = checklist_scene(&fx);
        assert!(!has_text(&c.shapes, "Пункт 0") && !can(&c.hits, &Action::ToggleCheck("0".into())));
        assert!(!has_text(&c.shapes, "Всё сделано"));
        // всё выполнено и скрыто — «Всё сделано», а не «Список пуст»
        fx.cfg.checklist.items = items(2, 2);
        let c = checklist_scene(&fx);
        assert!(has_text(&c.shapes, "Всё сделано") && !has_text(&c.shapes, "Список пуст"));
    }

    #[test]
    fn checklist_plus_and_more_open_tasks_on_the_scene_day() {
        // «+» и «…ещё N» открывают окно задач на «сегодня» сцены (раньше «+» брал системные часы, а «…ещё» не кликался)
        let mut fx = Fx::new();
        fx.cfg.checklist.items = items(15, 0);
        let c = checklist_scene(&fx);
        assert_eq!(count(&c.hits, |a| matches!(a, Action::ToggleCheck(_))), 12);
        assert!(has_text(&c.shapes, "…ещё 3"));
        assert_eq!(count(&c.hits, |a| *a == Action::OpenTasks(today())), 2);
        let more = c.hits.last().unwrap();
        assert_eq!(more.1, Action::OpenTasks(today()));
        assert_eq!(click(&c.hits, more.0.center()), Some(Action::OpenTasks(today())));
        let plus = &c.hits[0];
        assert_eq!((click(&c.hits, plus.0.center()), &plus.1), (Some(Action::OpenTasks(today())), &Action::OpenTasks(today())));
    }
}