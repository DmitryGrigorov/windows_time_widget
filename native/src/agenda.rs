//! Единая повестка: локальные задачи (notes.json) + события внешних календарей. Перенос `shared/events.ts`.
//! Время здесь — местное «настенное» (как на часах пользователя); «сейчас» передаётся параметром, чтобы всё
//! поведение проверялось тестами без настоящих часов.
use crate::i18n::{fill, translate};
use crate::tasks::{date_key, parse_key, Note, NotesData, Repeat};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};

/// Событие внешнего календаря (.ics / CalDAV) — только для чтения.
#[derive(Clone, Debug, PartialEq)]
pub struct ExtEvent {
    pub id: String,
    pub source_id: String,
    pub title: String,
    pub start: NaiveDateTime,
    pub end: NaiveDateTime,
    pub all_day: bool,
    pub description: String,
    pub location: String,
    pub url: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub notes: NotesData,
    pub external: Vec<ExtEvent>,
    /// Особые дни производственного календаря: праздники, переносы, сокращённые
    pub special: std::sync::Arc<crate::production::Special>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AgendaItem {
    pub id: String,
    pub local: bool,
    /// Дата экземпляра для doneOn и excludedDates. У серии с поясом это дата в поясе серии.
    pub date: NaiveDate,
    /// Для локальных задач: id и дата, под которой задача хранится (у повторов — начало серии)
    pub note_id: Option<String>,
    pub base_date: Option<NaiveDate>,
    pub title: String,
    pub start: Option<NaiveDateTime>,
    pub end: Option<NaiveDateTime>,
    pub all_day: bool,
    pub done: bool,
    pub description: String,
    pub location: String,
    pub meeting: bool,
    pub source_id: String,
    /// Ссылка на видеовстречу и название сервиса, если нашлись
    pub join: Option<(String, &'static str)>,
    pub priority: u8,
    pub tags: Vec<String>,
    pub repeat: Option<Repeat>,
    /// Невыполненная задача из прошлого дня
    pub overdue: bool,
}

fn time_on_day(day: NaiveDate, hm: Option<&str>) -> Option<NaiveDateTime> {
    let (h, m) = hm?.split_once(':')?;
    if h.is_empty() || h.len() > 2 || m.len() != 2 {
        return None;
    }
    Some(day.and_time(NaiveTime::from_hms_opt(h.parse().ok()?, m.parse().ok()?, 0)?))
}

/* ───────────────────────────── ссылки на видеозвонки ───────────────────────────── */

const MEETING_HOSTS: &[(&str, &str, &[&str])] = &[
    ("Zoom", "zoom.us/", &["j/", "my/", "w/", "s/"]),
    ("Google Meet", "meet.google.com/", &[""]),
    ("Microsoft Teams", "teams.microsoft.com/", &["l/meetup-join/", "meet/"]),
    ("Microsoft Teams", "teams.live.com/", &["l/meetup-join/", "meet/"]),
    ("Яндекс Телемост", "telemost.yandex.ru/", &["j/"]),
    ("Яндекс Телемост", "telemost.yandex.com/", &["j/"]),
    ("Jitsi", "meet.jit.si/", &[""]),
];

/// Первая ссылка на видеовстречу в текстах (описание, место, название).
pub fn find_meeting_link(texts: &[&str]) -> Option<(String, &'static str)> {
    for text in texts {
        for (i, _) in text.match_indices("http") {
            let rest = &text[i..];
            let url: String = rest.chars().take_while(|c| !c.is_whitespace() && !matches!(c, '<' | '>' | '"' | '\'' | ')' | ']')).collect();
            let Some(after) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) else { continue };
            for (service, host, paths) in MEETING_HOSTS {
                // хост может идти с поддоменом: us02web.zoom.us
                let Some(pos) = after.find(host) else { continue };
                if pos > 0 && !after[..pos].ends_with('.') || after[..pos].contains('/') {
                    continue;
                }
                let path = &after[pos + host.len()..];
                if paths.iter().any(|p| path.starts_with(p) && path.len() > p.len()) {
                    return Some((url.trim_end_matches(['.', ',', ';']).to_string(), service));
                }
            }
        }
    }
    None
}

/// Открывать наружу только http(s).
pub fn is_safe_url(u: &str) -> bool {
    (u.starts_with("https://") || u.starts_with("http://")) && u.len() > 8 && !u.chars().any(char::is_whitespace)
}

/* ───────────────────────────── сборка повестки ───────────────────────────── */

/// Попадает ли задача, хранящаяся под `base`, в день `day`.
pub fn occurs_on(repeat: Option<Repeat>, base: NaiveDate, day: NaiveDate) -> bool {
    let Some(r) = repeat else { return day == base };
    if day < base {
        return false;
    }
    match r {
        Repeat::Daily => true,
        Repeat::Weekdays => day.weekday().num_days_from_monday() < 5,
        Repeat::Weekly => day.weekday() == base.weekday(),
        Repeat::Monthly => day.day() == base.day(),
        Repeat::Yearly => day.day() == base.day() && day.month() == base.month(),
    }
}

/// Выполнена ли задача в конкретный день (у повторов — отдельно для каждого дня).
pub fn note_done_on(n: &Note, day: NaiveDate) -> bool {
    if n.repeat.is_some() {
        n.done_on.as_ref().is_some_and(|l| l.contains(&date_key(day)))
    } else {
        n.done
    }
}

/// В файле сохранён первый старт по часам Windows. Правило применяем к дате и времени
/// исходного города, иначе понедельник в Токио может оказаться воскресеньем в Европе.
fn series_origin(n: &Note, base: NaiveDate) -> Option<(chrono_tz::Tz, NaiveDateTime)> {
    n.repeat?;
    let zone = n.repeat_zone.as_ref()?.parse().ok()?;
    let start = time_on_day(base, n.time.as_deref())?;
    Some((zone, crate::planner::convert(start, crate::planner::system(), zone)?))
}

pub(crate) fn note_item(day: NaiveDate, n: &Note, base: NaiveDate, detect_links: bool) -> AgendaItem {
    let (start, end) = if let Some((zone, origin)) = series_origin(n, base) {
        use chrono::TimeZone;
        let instant = zone.from_local_datetime(&day.and_time(origin.time())).earliest();
        let minutes = n.duration_minutes.map(i64::from).or_else(|| {
            Some((time_on_day(base, n.end_time.as_deref())? - time_on_day(base, n.time.as_deref())?).num_minutes())
        }).unwrap_or(30);
        let local = crate::planner::system();
        (instant.map(|v| v.with_timezone(&local).naive_local()),
         instant.map(|v| (v + Duration::minutes(minutes)).with_timezone(&local).naive_local()))
    } else {
        let start = time_on_day(day, n.time.as_deref());
        let end = time_on_day(day, n.end_time.as_deref()).or_else(|| start.map(|s| s + Duration::minutes(i64::from(n.duration_minutes.unwrap_or(30)))));
        (start, end)
    };
    let meeting = n.meeting.unwrap_or_else(|| crate::planner::is_meeting(&n.text));
    let mut description = n.description.clone().unwrap_or_default();
    if meeting {
        for line in [n.participants.as_deref(), n.meeting_url.as_deref()].into_iter().flatten() {
            if !description.is_empty() { description.push('\n'); }
            description.push_str(line);
        }
    }
    AgendaItem {
        id: format!("local:{}:{}", date_key(day), n.id),
        local: true,
        date: day,
        note_id: Some(n.id.clone()),
        base_date: Some(base),
        title: n.text.clone(),
        start,
        end,
        all_day: start.is_none(),
        done: note_done_on(n, day),
        join: if detect_links { find_meeting_link(&[&description, &n.text]) } else { None },
        description,
        location: n.location.clone().filter(|_| meeting).unwrap_or_default(),
        meeting,
        source_id: String::new(),
        priority: n.priority.unwrap_or(0),
        tags: n.tags.clone().unwrap_or_default(),
        repeat: n.repeat,
        overdue: false,
    }
}

fn ext_item(e: &ExtEvent, day: NaiveDate, detect_links: bool) -> AgendaItem {
    AgendaItem {
        id: format!("{}@{}", e.id, date_key(day)),
        local: false,
        date: day,
        note_id: None,
        base_date: None,
        title: e.title.clone(),
        start: (!e.all_day).then_some(e.start),
        end: (!e.all_day).then_some(e.end),
        all_day: e.all_day,
        done: false,
        join: if detect_links { find_meeting_link(&[&e.url, &e.location, &e.description]) } else { None },
        description: e.description.clone(),
        location: e.location.clone(),
        meeting: true,
        source_id: e.source_id.clone(),
        priority: 0,
        tags: vec![],
        repeat: None,
        overdue: false,
    }
}

/// Порядок в дне: невыполненные → на весь день → по времени → по приоритету → по названию.
fn sort_items(items: &mut [AgendaItem]) {
    items.sort_by(|a, b| {
        a.done
            .cmp(&b.done)
            .then((!a.all_day).cmp(&!b.all_day))
            .then(a.start.cmp(&b.start))
            .then(b.priority.cmp(&a.priority))
            .then_with(|| a.title.cmp(&b.title))
    });
}

/// Все пункты повестки на день.
pub fn items_for_day(snap: &Snapshot, local_enabled: bool, detect_links: bool, day: NaiveDate) -> Vec<AgendaItem> {
    let mut out = vec![];
    if local_enabled {
        for (key, list) in &snap.notes {
            let Some(base) = parse_key(key) else { continue };
            if base > day {
                break; // ключи идут по возрастанию дат
            }
            for n in list {
                if n.stage == Some(crate::tasks::Stage::Backlog) {
                    continue;
                }
                let included = |first, d| occurs_on(n.repeat, first, d)
                    && (n.excluded_dates.is_empty() || !n.excluded_dates.contains(&date_key(d)));
                if let Some((zone, origin)) = series_origin(n, base) {
                    // Полдень даёт центральную дату. Проверяем соседние даты на случай перевода часов.
                    let noon = day.and_hms_opt(12, 0, 0).unwrap();
                    let center = crate::planner::convert(noon, crate::planner::system(), zone).unwrap_or(noon).date();
                    for d in [center - Duration::days(1), center, center + Duration::days(1)] {
                        if included(origin.date(), d) {
                            let item = note_item(d, n, base, detect_links);
                            if item.start.is_some_and(|s| s.date() == day) {
                                out.push(item);
                            }
                        }
                    }
                } else if included(base, day) {
                    out.push(note_item(day, n, base, detect_links));
                }
            }
        }
    }
    let from = day.and_time(NaiveTime::MIN);
    let to = from + Duration::days(1);
    for e in &snap.external {
        // событие попадает в день, если пересекается с ним (конец не включается)
        if e.start < to && (e.end > from || (e.end == e.start && e.start >= from)) {
            out.push(ext_item(e, day, detect_links));
        }
    }
    sort_items(&mut out);
    out
}

/// Событие со временем уже закончилось (задачи на весь день и выполненные «прошедшими» не бывают).
pub fn is_past(it: &AgendaItem, now: NaiveDateTime) -> bool {
    !it.done && !it.all_day && it.end.is_some_and(|e| e <= now)
}

/// Список сегодняшнего дня «по часам»: идущие и предстоящие → уже закончившиеся (рисуются приглушённо) → выполненные.
pub fn order_by_now(items: Vec<AgendaItem>, now: NaiveDateTime) -> Vec<AgendaItem> {
    let (mut live, mut past, mut done) = (vec![], vec![], vec![]);
    for it in items {
        if it.done {
            done.push(it)
        } else if is_past(&it, now) {
            past.push(it)
        } else {
            live.push(it)
        }
    }
    live.extend(past);
    live.extend(done);
    live
}

/// Сколько точек рисовать под датой (до трёх): true — локальная задача, false — внешнее событие.
pub fn day_dots(snap: &Snapshot, local_enabled: bool, day: NaiveDate) -> Vec<bool> {
    items_for_day(snap, local_enabled, false, day).iter().filter(|i| !i.done).take(3).map(|i| i.local).collect()
}

/// Повестка на несколько дней без пустых дней (кроме первого).
pub fn agenda_days(snap: &Snapshot, local_enabled: bool, detect_links: bool, from: NaiveDate, days: u32) -> Vec<(NaiveDate, Vec<AgendaItem>)> {
    let mut out = vec![];
    for i in 0..days {
        let day = from + Duration::days(i as i64);
        let items = items_for_day(snap, local_enabled, detect_links, day);
        if !items.is_empty() || i == 0 {
            out.push((day, items));
        }
    }
    out
}

/// «Ближайшие»: до `limit` дней из 30 следующих за сегодняшним (кроме выбранного), где есть открытые разовые дела.
pub fn upcoming(snap: &Snapshot, today: NaiveDate, selected: NaiveDate, limit: usize) -> Vec<(NaiveDate, Vec<AgendaItem>)> {
    (1..=30)
        .map(|i| today + Duration::days(i))
        .filter(|d| *d != selected)
        .filter_map(|d| {
            let open: Vec<AgendaItem> = items_for_day(snap, true, false, d).into_iter().filter(|i| !i.done && i.repeat.is_none()).collect();
            (!open.is_empty()).then_some((d, open))
        })
        .take(limit)
        .collect()
}

pub fn horizon_days(h: &str) -> u32 {
    match h {
        "today" => 1,
        "3days" => 3,
        _ => 7,
    }
}

/// Невыполненные разовые задачи из прошлых дней (не старше `days`) — показываются в «Сегодня» как просроченные.
pub fn overdue_items(snap: &Snapshot, local_enabled: bool, today: NaiveDate, days: i64) -> Vec<AgendaItem> {
    if !local_enabled {
        return vec![];
    }
    let from = today - Duration::days(days);
    let mut out = vec![];
    for (key, list) in &snap.notes {
        let Some(base) = parse_key(key) else { continue };
        if base >= today || base < from {
            continue;
        }
        for n in list {
            if n.stage != Some(crate::tasks::Stage::Backlog) && n.repeat.is_none() && !n.done {
                out.push(AgendaItem { overdue: true, ..note_item(base, n, base, false) });
            }
        }
    }
    out.sort_by(|a, b| a.date.cmp(&b.date).then(b.priority.cmp(&a.priority)));
    out
}

/// Ближайшее событие со временем: идёт сейчас или начнётся в ближайшие 7 дней.
pub fn next_event(snap: &Snapshot, local_enabled: bool, now: NaiveDateTime) -> Option<AgendaItem> {
    for i in 0..8 {
        let day = now.date() + Duration::days(i);
        let mut best: Option<AgendaItem> = None;
        for it in items_for_day(snap, local_enabled, true, day) {
            let Some(start) = it.start else { continue };
            if it.done || it.all_day {
                continue;
            }
            let ongoing = start <= now && it.end.unwrap_or(start) > now;
            if start < now && !ongoing {
                continue;
            }
            if best.as_ref().is_none_or(|b| Some(start) < b.start) {
                best = Some(it);
            }
        }
        if best.is_some() {
            return best;
        }
    }
    None
}

/* ───────────────────────────── подписи ───────────────────────────── */

/// «10:00» / «10:00 AM».
pub fn format_hm(t: NaiveDateTime, hour12: bool) -> String {
    if hour12 {
        let h = if t.hour().is_multiple_of(12) { 12 } else { t.hour() % 12 };
        format!("{h}:{:02} {}", t.minute(), if t.hour() < 12 { "AM" } else { "PM" })
    } else {
        format!("{:02}:{:02}", t.hour(), t.minute())
    }
}

/// «10:00–11:30» или «Весь день».
pub fn time_range(it: &AgendaItem, hour12: bool, en: bool) -> String {
    match (it.all_day, it.start, it.end) {
        (false, Some(s), Some(e)) if e > s => format!("{}–{}", format_hm(s, hour12), format_hm(e, hour12)),
        (false, Some(s), _) => format_hm(s, hour12),
        _ => translate("Весь день", en),
    }
}

/// «через 15 мин», «через 2 ч 5 мин», «идёт сейчас», «завтра в 10:00».
pub fn countdown(it: &AgendaItem, now: NaiveDateTime, hour12: bool, en: bool) -> String {
    let Some(start) = it.start else { return String::new() };
    if start <= now {
        return translate("идёт сейчас", en);
    }
    let min = ((start - now).num_seconds() as f64 / 60.0).round() as i64;
    if min < 60 {
        return fill(translate("через {n} мин", en), &[("n", &min.max(1).to_string())]);
    }
    if min < 12 * 60 {
        let (h, m) = (min / 60, min % 60);
        return if m > 0 { fill(translate("через {h} ч {m} мин", en), &[("h", &h.to_string()), ("m", &m.to_string())]) } else { fill(translate("через {h} ч", en), &[("h", &h.to_string())]) };
    }
    let t = format_hm(start, hour12);
    if start.date() == now.date() + Duration::days(1) {
        return fill(translate("завтра в {t}", en), &[("t", &t)]);
    }
    format!("{}, {t}", crate::calendar::short_date(start.date(), en))
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }
    fn at(day: NaiveDate, h: u32, m: u32) -> NaiveDateTime {
        day.and_hms_opt(h, m, 0).unwrap()
    }
    fn note(id: &str, text: &str, time: Option<&str>, end: Option<&str>) -> Note {
        Note { id: id.into(), text: text.into(), time: time.map(Into::into), end_time: end.map(Into::into), ..Default::default() }
    }
    fn snap(list: Vec<(NaiveDate, Note)>) -> Snapshot {
        let mut s = Snapshot::default();
        for (day, n) in list {
            crate::tasks::add(&mut s.notes, day, n);
        }
        s
    }
    fn titles(items: &[AgendaItem]) -> Vec<&str> {
        items.iter().map(|i| i.title.as_str()).collect()
    }

    #[test]
    fn repeats() {
        let mon = d(2026, 11, 30); // понедельник
        assert!(occurs_on(None, mon, mon));
        assert!(!occurs_on(None, mon, d(2026, 12, 1)));
        assert!(occurs_on(Some(Repeat::Daily), mon, d(2027, 3, 3)));
        assert!(!occurs_on(Some(Repeat::Daily), mon, d(2026, 11, 29)), "до начала серии повтора нет");
        assert!(occurs_on(Some(Repeat::Weekdays), mon, d(2026, 12, 4)));
        assert!(!occurs_on(Some(Repeat::Weekdays), mon, d(2026, 12, 5)), "суббота");
        assert!(occurs_on(Some(Repeat::Weekly), mon, d(2026, 12, 7)));
        assert!(!occurs_on(Some(Repeat::Weekly), mon, d(2026, 12, 8)));
        assert!(occurs_on(Some(Repeat::Monthly), mon, d(2026, 12, 30)));
        assert!(!occurs_on(Some(Repeat::Monthly), mon, d(2026, 12, 29)));
        assert!(occurs_on(Some(Repeat::Yearly), mon, d(2027, 11, 30)));
        assert!(!occurs_on(Some(Repeat::Yearly), mon, d(2027, 10, 30)));
    }

    #[test]
    fn day_items_order_and_times() {
        let day = d(2026, 11, 30);
        let mut done = note("d", "Сделано", Some("09:00"), None);
        done.done = true;
        let mut urgent = note("u", "Срочное", None, None);
        urgent.priority = Some(3);
        let s = snap(vec![(day, note("b", "Вечер", Some("19:00"), Some("20:15"))), (day, note("a", "Утро", Some("08:00"), None)), (day, note("n", "Без времени", None, None)), (day, urgent), (day, done), (d(2026, 12, 1), note("x", "Завтра", None, None))]);
        let items = items_for_day(&s, true, true, day);
        // на весь день (сначала важное) → по времени → выполненное в самом низу
        assert_eq!(titles(&items), vec!["Срочное", "Без времени", "Утро", "Вечер", "Сделано"]);
        let morning = &items[2];
        assert_eq!((morning.start, morning.end), (Some(at(day, 8, 0)), Some(at(day, 8, 30))), "без конца — 30 минут");
        assert_eq!(items[3].end, Some(at(day, 20, 15)));
        assert!(items[0].all_day && !morning.all_day);
        assert!(items_for_day(&s, false, true, day).is_empty(), "локальный планировщик выключен");
    }

    #[test]
    fn repeating_note_appears_on_later_days_with_own_done_state() {
        let base = d(2026, 11, 30);
        let mut n = note("r", "Зарядка", Some("08:00"), None);
        n.repeat = Some(Repeat::Daily);
        n.done_on = Some(vec!["2026-12-02".into()]);
        let s = snap(vec![(base, n)]);
        let items = items_for_day(&s, true, false, d(2026, 12, 2));
        assert_eq!(items.len(), 1);
        assert!(items[0].done);
        assert_eq!((items[0].base_date, items[0].date), (Some(base), d(2026, 12, 2)));
        assert!(!items_for_day(&s, true, false, d(2026, 12, 3))[0].done);
        assert!(items_for_day(&s, true, false, d(2026, 11, 29)).is_empty());
    }

    #[test]
    fn past_events_go_down_and_done_last() {
        let day = d(2026, 11, 30);
        let mut done = note("d", "Сделано", Some("00:02"), Some("00:03"));
        done.done = true;
        let s = snap(vec![(day, note("p", "Прошло утром", Some("00:01"), Some("00:03"))), (day, note("f", "Будет вечером", Some("23:56"), Some("23:58"))), (day, note("n", "Без времени", None, None)), (day, done)]);
        let now = at(day, 12, 0);
        let items = order_by_now(items_for_day(&s, true, false, day), now);
        assert_eq!(titles(&items), vec!["Без времени", "Будет вечером", "Прошло утром", "Сделано"]);
        let past: Vec<&str> = items.iter().filter(|i| is_past(i, now)).map(|i| i.title.as_str()).collect();
        assert_eq!(past, vec!["Прошло утром"], "выполненное и задачи на весь день прошедшими не считаются");
        // событие, которое ещё идёт, прошедшим не считается
        assert!(!is_past(&items[1], at(day, 23, 57)));
        assert!(is_past(&items[1], at(day, 23, 58)));
    }

    #[test]
    fn overdue_only_single_undone_within_window() {
        let today = d(2026, 11, 30);
        let mut done = note("d", "Сделано вчера", None, None);
        done.done = true;
        let mut rep = note("r", "Повтор", None, None);
        rep.repeat = Some(Repeat::Daily);
        let mut high = note("h", "Важное", None, None);
        high.priority = Some(3);
        let s = snap(vec![(d(2026, 11, 29), note("y", "Вчера", None, None)), (d(2026, 11, 29), high), (d(2026, 11, 29), done), (d(2026, 11, 28), rep), (d(2026, 10, 1), note("o", "Давно", None, None)), (today, note("t", "Сегодня", None, None))]);
        let o = overdue_items(&s, true, today, 30);
        assert_eq!(titles(&o), vec!["Важное", "Вчера"]);
        assert!(o.iter().all(|i| i.overdue));
        assert!(overdue_items(&s, false, today, 30).is_empty());
    }

    #[test]
    fn upcoming_skips_selected_done_and_repeats() {
        let today = d(2026, 12, 18);
        let mut done = note("d", "Сделано", None, None);
        done.done = true;
        let mut rep = note("r", "Повтор", None, None);
        rep.repeat = Some(Repeat::Daily);
        let s = snap(vec![
            (today, note("t", "Сегодня", None, None)),
            (d(2026, 12, 19), note("a", "Завтра", None, None)),
            (d(2026, 12, 20), done),
            (d(2026, 12, 20), rep),
            (d(2026, 12, 21), note("b", "Выбранный", None, None)),
            (d(2026, 12, 22), note("c", "Потом", None, None)),
            (d(2026, 12, 23), note("e", "Ещё", None, None)),
            (d(2027, 2, 1), note("f", "Далеко", None, None)),
        ]);
        let up = upcoming(&s, today, d(2026, 12, 21), 4);
        let days: Vec<NaiveDate> = up.iter().map(|(day, _)| *day).collect();
        assert_eq!(days, vec![d(2026, 12, 19), d(2026, 12, 22), d(2026, 12, 23)]);
        assert_eq!(titles(&up[0].1), vec!["Завтра"]);
        assert_eq!(upcoming(&s, today, today, 1).len(), 1);
    }

    #[test]
    fn notes_under_a_broken_date_key_are_ignored() {
        let today = d(2026, 11, 30);
        let mut s = snap(vec![(d(2026, 11, 29), note("y", "Вчера", None, None)), (today, note("t", "Сегодня", None, None))]);
        s.notes.insert("не-дата".into(), vec![note("x", "Мусор", None, None)]);
        assert_eq!(titles(&items_for_day(&s, true, false, today)), vec!["Сегодня"]);
        assert_eq!(titles(&overdue_items(&s, true, today, 30)), vec!["Вчера"]);
    }

    #[test]
    fn external_events_overlap_days() {
        let day = d(2026, 11, 30);
        let mut s = Snapshot::default();
        let ev = |id: &str, start: NaiveDateTime, end: NaiveDateTime, all_day: bool| ExtEvent { id: id.into(), source_id: "s".into(), title: id.into(), start, end, all_day, description: String::new(), location: String::new(), url: String::new() };
        s.external = vec![
            ev("ночной", at(d(2026, 11, 29), 23, 0), at(day, 1, 0), false),
            ev("весь день", at(day, 0, 0), at(d(2026, 12, 1), 0, 0), true),
            ev("вчера", at(d(2026, 11, 29), 10, 0), at(d(2026, 11, 29), 11, 0), false),
            ev("мгновенное", at(day, 15, 0), at(day, 15, 0), false),
        ];
        assert_eq!(titles(&items_for_day(&s, true, false, day)), vec!["весь день", "ночной", "мгновенное"]);
        // событие на весь день не «протекает» в следующий день: конец не включается
        assert!(titles(&items_for_day(&s, true, false, d(2026, 12, 1))).is_empty());
    }

    #[test]
    fn next_event_and_countdown() {
        let day = d(2026, 11, 30);
        let s = snap(vec![(day, note("a", "Идёт", Some("10:00"), Some("11:00"))), (day, note("b", "Позже", Some("15:00"), None)), (d(2026, 12, 1), note("c", "Завтра", Some("10:00"), None)), (day, note("n", "Без времени", None, None))]);
        assert_eq!(next_event(&s, true, at(day, 10, 30)).unwrap().title, "Идёт");
        assert_eq!(next_event(&s, true, at(day, 11, 0)).unwrap().title, "Позже");
        let tomorrow = next_event(&s, true, at(day, 16, 0)).unwrap();
        assert_eq!(tomorrow.title, "Завтра");
        assert!(next_event(&Snapshot::default(), true, at(day, 10, 0)).is_none());

        let later = next_event(&s, true, at(day, 11, 0)).unwrap();
        assert_eq!(countdown(&later, at(day, 14, 45), false, false), "через 15 мин");
        assert_eq!(countdown(&later, at(day, 12, 55), false, false), "через 2 ч 5 мин");
        assert_eq!(countdown(&later, at(day, 13, 0), false, false), "через 2 ч");
        assert_eq!(countdown(&later, at(day, 15, 0), false, false), "идёт сейчас");
        assert_eq!(countdown(&tomorrow, at(day, 16, 0), false, false), "завтра в 10:00");
        assert_eq!(countdown(&tomorrow, at(day, 16, 0), true, true), "tomorrow at 10:00 AM");
        assert_eq!(time_range(&later, false, false), "15:00–15:30");
        assert_eq!(time_range(&items_for_day(&s, true, false, day)[0], false, false), "Весь день");
    }

    #[test]
    fn agenda_days_skips_empty_days_except_first() {
        let day = d(2026, 11, 30);
        let s = snap(vec![(d(2026, 12, 2), note("a", "Через два дня", None, None))]);
        let days = agenda_days(&s, true, false, day, 7);
        assert_eq!(days.iter().map(|(d, i)| (*d, i.len())).collect::<Vec<_>>(), vec![(day, 0), (d(2026, 12, 2), 1)]);
        assert_eq!((horizon_days("today"), horizon_days("3days"), horizon_days("week")), (1, 3, 7));
        assert_eq!(day_dots(&s, true, d(2026, 12, 2)), vec![true]);
    }

    #[test]
    fn meeting_links() {
        assert_eq!(find_meeting_link(&["Созвон https://us02web.zoom.us/j/123456?pwd=abc."]), Some(("https://us02web.zoom.us/j/123456?pwd=abc".into(), "Zoom")));
        assert_eq!(find_meeting_link(&["", "(https://meet.google.com/abc-defg-hij)"]).unwrap().1, "Google Meet");
        assert_eq!(find_meeting_link(&["https://teams.microsoft.com/l/meetup-join/19%3ameeting"]).unwrap().1, "Microsoft Teams");
        assert_eq!(find_meeting_link(&["https://telemost.yandex.ru/j/1234567890"]).unwrap().1, "Яндекс Телемост");
        assert!(find_meeting_link(&["https://example.com/zoom.us/j/1", "просто текст", "https://zoom.us/"]).is_none());
        assert!(is_safe_url("https://example.com/a") && !is_safe_url("file:///c:/x") && !is_safe_url("javascript:alert(1)") && !is_safe_url("https://a b"));
    }

    #[test]
    fn badly_written_time_makes_an_all_day_task() {
        let day = d(2026, 12, 3);
        for bad in ["9", "9:5", "123:00", ":30", "9:300", "ab:00", "10:xx", "25:00", "10:61"] {
            let s = snap(vec![(day, note("a", "Задача", Some(bad), None))]);
            let it = &items_for_day(&s, true, false, day)[0];
            assert!(it.all_day && it.start.is_none(), "время «{bad}» не разобрано — задача на весь день");
        }
        let s = snap(vec![(day, note("a", "Задача", Some("9:05"), None))]);
        assert_eq!(items_for_day(&s, true, false, day)[0].start, Some(at(day, 9, 5)), "час одной цифрой подходит");
    }

    #[test]
    fn next_event_skips_done_and_all_day() {
        let day = d(2026, 12, 3);
        let mut done = note("a", "Сделано", Some("10:00"), None);
        done.done = true;
        let s = snap(vec![(day, done), (day, note("b", "Весь день", None, None)), (day, note("c", "Встреча", Some("11:00"), None))]);
        assert_eq!(next_event(&s, true, at(day, 9, 0)).map(|i| i.title), Some("Встреча".to_string()));
        assert!(next_event(&s, true, at(day, 12, 0)).is_none(), "прошедшее и через неделю ничего");
    }

    #[test]
    fn time_range_without_proper_end_shows_only_start() {
        let day = d(2026, 12, 3);
        let mut it = items_for_day(&snap(vec![(day, note("a", "З", Some("10:00"), Some("11:30")))]), true, false, day).remove(0);
        assert_eq!(time_range(&it, false, false), "10:00–11:30");
        assert_eq!(time_range(&it, true, true), "10:00 AM–11:30 AM");
        it.end = it.start;
        assert_eq!(time_range(&it, false, false), "10:00", "конец не позже начала — только начало");
        it.end = None;
        assert_eq!(time_range(&it, false, false), "10:00");
        it.all_day = true;
        assert_eq!(time_range(&it, false, true), "All day");
        assert_eq!(format_hm(at(day, 0, 5), true), "12:05 AM");
        assert_eq!(format_hm(at(day, 12, 0), true), "12:00 PM");
    }

    #[test]
    fn countdown_far_ahead_shows_the_date() {
        let day = d(2026, 12, 3);
        let mut it = items_for_day(&snap(vec![(day, note("a", "З", Some("10:00"), None))]), true, false, day).remove(0);
        let now = at(day - Duration::days(3), 9, 0);
        assert_eq!(countdown(&it, now, false, false), format!("{}, 10:00", crate::calendar::short_date(day, false)));
        assert_eq!(countdown(&it, at(day - Duration::days(1), 9, 0), false, true), "tomorrow at 10:00");
        it.start = None;
        assert_eq!(countdown(&it, now, false, false), "", "у задачи без времени отсчёта нет");
    }

    #[test]
    fn plain_http_meeting_links_are_found_too() {
        assert_eq!(find_meeting_link(&["Созвон http://zoom.us/j/123"]).map(|l| l.1), Some("Zoom"));
        // «http» без схемы (httpbin, слово в тексте) пропускается, ссылка дальше находится
        assert_eq!(find_meeting_link(&["см. httpbin и https://meet.jit.si/room"]).map(|l| l.1), Some("Jitsi"));
    }
}
