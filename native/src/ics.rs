//! Разбор iCalendar (.ics, RFC 5545) без зависимостей. Перенос `shared/ics.ts`: VEVENT, часовые пояса (IANA и
//! Windows-имена от Outlook), повторения RRULE (DAILY / WEEKLY / MONTHLY / YEARLY, INTERVAL, COUNT, UNTIL, BYDAY,
//! BYMONTHDAY, BYMONTH), EXDATE и переопределённые экземпляры (RECURRENCE-ID).
//! Результат — экземпляры событий во времени зоны `out` (в приложении — системная зона).
use crate::agenda::ExtEvent;
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone};
use chrono_tz::Tz;
use std::collections::HashMap;

/// Windows-имена часовых поясов, которые пишет Outlook / Exchange.
const WINDOWS_TZ: &[(&str, &str)] = &[
    ("Russian Standard Time", "Europe/Moscow"),
    ("Kaliningrad Standard Time", "Europe/Kaliningrad"),
    ("Russia Time Zone 3", "Europe/Samara"),
    ("Ekaterinburg Standard Time", "Asia/Yekaterinburg"),
    ("Omsk Standard Time", "Asia/Omsk"),
    ("N. Central Asia Standard Time", "Asia/Novosibirsk"),
    ("North Asia Standard Time", "Asia/Krasnoyarsk"),
    ("North Asia East Standard Time", "Asia/Irkutsk"),
    ("Yakutsk Standard Time", "Asia/Yakutsk"),
    ("Vladivostok Standard Time", "Asia/Vladivostok"),
    ("Belarus Standard Time", "Europe/Minsk"),
    ("FLE Standard Time", "Europe/Kiev"),
    ("E. Europe Standard Time", "Europe/Chisinau"),
    ("GTB Standard Time", "Europe/Bucharest"),
    ("GMT Standard Time", "Europe/London"),
    ("Greenwich Standard Time", "Atlantic/Reykjavik"),
    ("W. Europe Standard Time", "Europe/Berlin"),
    ("Central Europe Standard Time", "Europe/Budapest"),
    ("Central European Standard Time", "Europe/Warsaw"),
    ("Romance Standard Time", "Europe/Paris"),
    ("Turkey Standard Time", "Europe/Istanbul"),
    ("Israel Standard Time", "Asia/Jerusalem"),
    ("Arabian Standard Time", "Asia/Dubai"),
    ("Central Asia Standard Time", "Asia/Almaty"),
    ("West Asia Standard Time", "Asia/Tashkent"),
    ("India Standard Time", "Asia/Kolkata"),
    ("SE Asia Standard Time", "Asia/Bangkok"),
    ("China Standard Time", "Asia/Shanghai"),
    ("Singapore Standard Time", "Asia/Singapore"),
    ("Tokyo Standard Time", "Asia/Tokyo"),
    ("Korea Standard Time", "Asia/Seoul"),
    ("AUS Eastern Standard Time", "Australia/Sydney"),
    ("New Zealand Standard Time", "Pacific/Auckland"),
    ("Eastern Standard Time", "America/New_York"),
    ("Central Standard Time", "America/Chicago"),
    ("Mountain Standard Time", "America/Denver"),
    ("Pacific Standard Time", "America/Los_Angeles"),
    ("E. South America Standard Time", "America/Sao_Paulo"),
    ("UTC", "UTC"),
];

/// Зона значения даты: UTC, названная или «плавающая» (местное время того, кто смотрит).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Zone {
    Named(Tz),
    Floating,
}

#[derive(Clone, Copy, Debug)]
struct DateProp {
    wall: NaiveDateTime,
    zone: Zone,
    all_day: bool,
}

fn resolve_tz(raw: Option<&str>) -> Zone {
    let Some(raw) = raw.map(|s| s.trim().trim_matches('"')).filter(|s| !s.is_empty()) else { return Zone::Floating };
    if let Ok(tz) = raw.parse::<Tz>() {
        return Zone::Named(tz);
    }
    if let Some(tz) = WINDOWS_TZ.iter().find(|(w, _)| w.eq_ignore_ascii_case(raw)).and_then(|(_, iana)| iana.parse::<Tz>().ok()) {
        return Zone::Named(tz);
    }
    // «(UTC+03:00) Moscow» и прочие описания без имени — считаем местным временем
    Zone::Floating
}

/// Момент «настенного» времени в зоне `zone`, выраженный во времени зоны `out`.
fn to_out(wall: NaiveDateTime, zone: Zone, out: Tz) -> NaiveDateTime {
    match zone {
        Zone::Floating => wall,
        Zone::Named(tz) => match tz.from_local_datetime(&wall).earliest() {
            Some(dt) => dt.with_timezone(&out).naive_local(),
            // час, которого нет (перевод стрелок вперёд), — сдвигаем на час
            None => tz.from_local_datetime(&(wall + Duration::hours(1))).earliest().map(|d| d.with_timezone(&out).naive_local()).unwrap_or(wall),
        },
    }
}

/// «20261130T150000Z», «20261130T150000», «20261130».
fn parse_date_value(value: &str, tzid: Option<&str>, value_type: Option<&str>) -> Option<DateProp> {
    let v = value.trim();
    let digits = |s: &str| s.is_ascii() && s.len() >= 8 && s[..8].bytes().all(|b| b.is_ascii_digit());
    if !digits(v) {
        return None;
    }
    // только из цифр (проверено выше и ниже) — число без разбора строки
    let num = |s: &str| s.bytes().fold(0u32, |n, b| n * 10 + u32::from(b - b'0'));
    let date = NaiveDate::from_ymd_opt(num(&v[0..4]) as i32, num(&v[4..6]), num(&v[6..8]))?;
    if v.len() == 8 || value_type == Some("DATE") {
        return Some(DateProp { wall: date.and_time(NaiveTime::MIN), zone: Zone::Floating, all_day: true });
    }
    let t = v.get(9..15).filter(|t| t.bytes().all(|b| b.is_ascii_digit()))?;
    let time = NaiveTime::from_hms_opt(num(&t[0..2]), num(&t[2..4]), num(&t[4..6]))?;
    let zone = if v.ends_with('Z') { Zone::Named(chrono_tz::UTC) } else { resolve_tz(tzid) };
    Some(DateProp { wall: date.and_time(time), zone, all_day: false })
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some(x) => out.push(x),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// «PT1H30M», «P1D», «P1W» → длительность.
fn parse_duration(v: &str) -> Duration {
    let mut total = 0i64;
    let mut num = 0i64;
    let mut in_time = false;
    for c in v.chars() {
        match c {
            '0'..='9' => num = num * 10 + c.to_digit(10).unwrap_or(0) as i64,
            'T' => in_time = true,
            'W' => {
                total += num * 7 * 86_400;
                num = 0
            }
            'D' => {
                total += num * 86_400;
                num = 0
            }
            'H' => {
                total += num * 3600;
                num = 0
            }
            'M' if in_time => {
                total += num * 60;
                num = 0
            }
            'S' => {
                total += num;
                num = 0
            }
            _ => {}
        }
    }
    Duration::seconds(total)
}

struct Prop {
    params: HashMap<String, String>,
    value: String,
}

#[derive(Default)]
struct RawEvent {
    props: HashMap<String, Prop>,
    /// (значение, TZID, VALUE)
    exdates: Vec<(String, Option<String>, Option<String>)>,
}

/// «DTSTART;TZID=Europe/Moscow:20261130T150000» → имя, параметры, значение.
fn parse_line(line: &str) -> Option<(String, HashMap<String, String>, String)> {
    // двоеточие внутри кавычек параметра разделителем не считается
    let mut quoted = false;
    let colon = line.char_indices().find(|(_, c)| {
        if *c == '"' {
            quoted = !quoted;
        }
        *c == ':' && !quoted
    })?;
    let (head, value) = (&line[..colon.0], &line[colon.0 + 1..]);
    let mut parts = head.split(';');
    // `split` всегда даёт хотя бы один кусок
    let name = parts.next().unwrap_or_default().trim().to_uppercase();
    let params = parts.filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim().to_uppercase(), v.trim().trim_matches('"').to_string())).collect();
    Some((name, params, value.to_string()))
}

/// Проверяем структуру до применения ответа. Пустой VCALENDAR допустим,
/// HTML вместо подписки и обрыв посреди компонента не должны сбрасывать кэш.
pub fn valid_calendar(text: &str) -> bool {
    let mut stack: Vec<&str> = Vec::new();
    let mut found = false;
    for line in text.trim_start_matches('\u{feff}').trim().lines() {
        if line.trim().is_empty() || line.starts_with([' ', '\t']) && !stack.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else { return false };
        let value = value.trim();
        if key.eq_ignore_ascii_case("BEGIN") {
            if value.is_empty() || stack.is_empty() != value.eq_ignore_ascii_case("VCALENDAR") {
                return false;
            }
            stack.push(value);
            found = true;
        } else if key.eq_ignore_ascii_case("END") {
            if !stack.pop().is_some_and(|name| name.eq_ignore_ascii_case(value)) {
                return false;
            }
        } else if stack.is_empty() {
            return false;
        }
    }
    found && stack.is_empty()
}

fn read_events(text: &str) -> Vec<RawEvent> {
    // «развёртка» перенесённых строк: продолжение начинается с пробела или табуляции
    let mut lines: Vec<String> = vec![];
    for raw in text.split('\n') {
        let raw = raw.trim_end_matches('\r');
        if (raw.starts_with(' ') || raw.starts_with('\t')) && !lines.is_empty() {
            lines.last_mut().unwrap().push_str(&raw[1..]);
        } else {
            lines.push(raw.to_string());
        }
    }
    let mut out = vec![];
    let mut cur: Option<RawEvent> = None;
    let mut nested = 0;
    for line in lines {
        let Some((name, params, value)) = parse_line(&line) else { continue };
        match (name.as_str(), value.trim().to_uppercase().as_str()) {
            ("BEGIN", "VEVENT") => cur = Some(RawEvent::default()),
            ("END", "VEVENT") => {
                if let Some(ev) = cur.take() {
                    out.push(ev);
                }
                nested = 0;
            }
            // вложенные блоки (VALARM) — их свойства событию не принадлежат
            ("BEGIN", _) if cur.is_some() => nested += 1,
            ("END", _) if cur.is_some() => nested -= 1,
            _ => {
                let Some(ev) = cur.as_mut() else { continue };
                if nested > 0 {
                    continue;
                }
                if name == "EXDATE" {
                    for v in value.split(',') {
                        ev.exdates.push((v.to_string(), params.get("TZID").cloned(), params.get("VALUE").cloned()));
                    }
                } else {
                    ev.props.entry(name).or_insert(Prop { params, value });
                }
            }
        }
    }
    out
}

const DAY_CODES: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];

fn days_in_month(y: i32, m: u32) -> u32 {
    let next = if m == 12 { NaiveDate::from_ymd_opt(y + 1, 1, 1) } else { NaiveDate::from_ymd_opt(y, m + 1, 1) };
    next.and_then(|d| d.pred_opt()).map(|d| d.day()).unwrap_or(28)
}

/// n-й элемент списка (с 1; n < 0 — с конца; 0 — нет).
fn nth<T: Copy>(list: &[T], n: i32) -> Option<T> {
    let i = if n > 0 { n as usize - 1 } else { list.len().checked_sub(n.unsigned_abs() as usize)? };
    list.get(i).copied()
}

/// Дни месяца с днём недели `wd`: n-й (n < 0 — с конца) или все (n = 0).
/// «2TU» — второй вторник, «-1FR» — последняя пятница, «MO» — каждый понедельник.
fn weekdays_in_month(y: i32, m: u32, wd: u32, n: i32) -> Vec<u32> {
    let dim = days_in_month(y, m);
    let days: Vec<u32> = (1..=dim).filter(|d| NaiveDate::from_ymd_opt(y, m, *d).is_some_and(|x| x.weekday().num_days_from_monday() == wd)).collect();
    if n == 0 {
        return days;
    }
    nth(&days, n).into_iter().collect()
}

/// Экземпляры повторения: «настенные» времена в зоне события, не позже `limit` (во времени зоны `out`).
fn expand_rule(rule: &str, start: DateProp, limit: NaiveDateTime, out: Tz) -> Vec<NaiveDateTime> {
    let parts: HashMap<String, String> = rule.split(';').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.trim().to_uppercase(), v.trim().to_uppercase())).collect();
    let freq = parts.get("FREQ").map(String::as_str).unwrap_or("");
    let interval: i64 = parts.get("INTERVAL").and_then(|v| v.parse().ok()).filter(|v| *v > 0).unwrap_or(1);
    // шаг больше всего промежутка до края окна даёт тот же результат (только первый экземпляр),
    // а огромный шаг переполнял бы даты — ограничиваем; запас в 3 дня — на разницу зон (до 26 ч)
    let interval = interval.min((limit - start.wall).num_days().max(0) + 3);
    let count: usize = parts.get("COUNT").and_then(|v| v.parse().ok()).unwrap_or(usize::MAX);
    let mut limit = limit;
    if let Some(until) = parts.get("UNTIL").and_then(|v| parse_date_value(v, None, None)) {
        // UNTIL без времени — до конца этого дня
        let u = if until.all_day { until.wall + Duration::days(1) - Duration::seconds(1) } else { to_out(until.wall, if until.zone == Zone::Floating { start.zone } else { until.zone }, out) };
        limit = limit.min(u);
    }
    // BYDAY: «MO», «2TU», «-1FR» → (день недели с понедельника, номер)
    let by_day: Vec<(u32, i32)> = parts.get("BYDAY").map(|v| v.split(',').filter_map(|d| {
        let d = d.trim();
        if d.len() < 2 {
            return None;
        }
        let (n, code) = d.split_at(d.len() - 2);
        Some((DAY_CODES.iter().position(|c| *c == code)? as u32, n.parse().unwrap_or(0)))
    }).collect()).unwrap_or_default();
    let by_month_day: Vec<i32> = parts.get("BYMONTHDAY").map(|v| v.split(',').filter_map(|d| d.trim().parse().ok()).collect()).unwrap_or_default();
    let by_month: Vec<u32> = parts.get("BYMONTH").map(|v| v.split(',').filter_map(|d| d.trim().parse().ok()).collect()).unwrap_or_default();
    // BYSETPOS (Outlook: «первый понедельник» = BYDAY=MO;BYSETPOS=1) — номера среди дней периода
    let by_set_pos: Vec<i32> = parts.get("BYSETPOS").map(|v| v.split(',').filter_map(|d| d.trim().parse().ok()).collect()).unwrap_or_default();

    let s = start.wall;
    let time = s.time();
    let mut result = vec![];
    let push = |w: NaiveDateTime, result: &mut Vec<NaiveDateTime>| -> bool {
        if w < s {
            return true;
        }
        if to_out(w, start.zone, out) > limit || result.len() >= count {
            return false;
        }
        result.push(w);
        true
    };
    const MAX: i64 = 5000;
    let dow = |d: NaiveDate| d.weekday().num_days_from_monday();
    match freq {
        "DAILY" => {
            for i in 0..MAX {
                let w = s + Duration::days(i * interval);
                if !by_month.is_empty() && !by_month.contains(&w.month()) {
                    continue;
                }
                if !by_day.is_empty() && !by_day.iter().any(|(wd, _)| *wd == dow(w.date())) {
                    continue;
                }
                if !push(w, &mut result) {
                    break;
                }
            }
        }
        "WEEKLY" => {
            let mut days: Vec<u32> = if by_day.is_empty() { vec![dow(s.date())] } else { by_day.iter().map(|(wd, _)| *wd).collect() };
            days.sort_unstable();
            let week_start = s.date() - Duration::days(dow(s.date()) as i64);
            'weeks: for k in 0..MAX {
                let ws = week_start + Duration::days(k * 7 * interval);
                for wd in &days {
                    if !push((ws + Duration::days(*wd as i64)).and_time(time), &mut result) {
                        break 'weeks;
                    }
                }
            }
        }
        "MONTHLY" | "YEARLY" => {
            let yearly = freq == "YEARLY";
            'outer: for k in 0..MAX {
                let (y, months): (i32, Vec<u32>) = if yearly {
                    (s.year() + (k * interval) as i32, if by_month.is_empty() { vec![s.month()] } else { by_month.clone() })
                } else {
                    let total = s.month0() as i64 + k * interval;
                    (s.year() + (total / 12) as i32, vec![(total % 12) as u32 + 1])
                };
                for m in months {
                    let dim = days_in_month(y, m);
                    let mut days: Vec<u32> = if !by_day.is_empty() {
                        by_day.iter().flat_map(|(wd, n)| weekdays_in_month(y, m, *wd, *n)).collect()
                    } else if !by_month_day.is_empty() {
                        by_month_day.iter().map(|d| if *d < 0 { dim as i32 + d + 1 } else { *d }).filter(|d| *d >= 1 && *d <= dim as i32).map(|d| d as u32).collect()
                    } else if s.day() <= dim {
                        vec![s.day()]
                    } else {
                        vec![]
                    };
                    days.sort_unstable();
                    days.dedup();
                    if !by_set_pos.is_empty() {
                        days = by_set_pos.iter().filter_map(|p| nth(&days, *p)).collect();
                        days.sort_unstable();
                        days.dedup();
                    }
                    for d in days {
                        let Some(date) = NaiveDate::from_ymd_opt(y, m, d) else { continue };
                        if !push(date.and_time(time), &mut result) {
                            break 'outer;
                        }
                    }
                }
                // год за пределами календаря — тем более за краем окна
                let Some(first) = NaiveDate::from_ymd_opt(y, if yearly { 1 } else { ((s.month0() as i64 + k * interval) % 12) as u32 + 1 }, 1) else { break };
                if to_out(first.and_time(time), start.zone, out) > limit {
                    break;
                }
            }
        }
        _ => {
            push(s, &mut result);
        }
    }
    result
}

/// Разбирает .ics и возвращает экземпляры событий, пересекающиеся с окном [from, to] (время зоны `out`).
pub fn parse_ics(text: &str, source_id: &str, from: NaiveDateTime, to: NaiveDateTime, out: Tz) -> Vec<ExtEvent> {
    let raw = read_events(text);
    let prop = |ev: &RawEvent, name: &str| ev.props.get(name).map(|p| p.value.clone()).unwrap_or_default();
    let date = |ev: &RawEvent, name: &str| ev.props.get(name).and_then(|p| parse_date_value(&p.value, p.params.get("TZID").map(String::as_str), p.params.get("VALUE").map(String::as_str)));

    // переопределённые экземпляры: uid + исходное время начала
    let mut overrides: HashMap<(String, NaiveDateTime), usize> = HashMap::new();
    let mut masters = vec![];
    for (i, ev) in raw.iter().enumerate() {
        match (date(ev, "RECURRENCE-ID"), ev.props.get("UID")) {
            (Some(rid), Some(uid)) => {
                overrides.insert((uid.value.clone(), to_out(rid.wall, rid.zone, out)), i);
            }
            _ => masters.push(i),
        }
    }

    let mut result: Vec<ExtEvent> = vec![];
    let mut emit = |ev: &RawEvent, start: NaiveDateTime, dur: Duration, all_day: bool, key: &str| {
        if prop(ev, "STATUS").trim().eq_ignore_ascii_case("CANCELLED") {
            return;
        }
        let end = start + dur.max(Duration::zero());
        if end < from || start > to {
            return;
        }
        let title = unescape(&prop(ev, "SUMMARY")).trim().to_string();
        result.push(ExtEvent {
            id: format!("{source_id}:{key}:{}", start.and_utc().timestamp()),
            source_id: source_id.to_string(),
            title: if title.is_empty() { "—".into() } else { title },
            start,
            end,
            all_day,
            description: unescape(&prop(ev, "DESCRIPTION")),
            location: unescape(&prop(ev, "LOCATION")),
            url: prop(ev, "URL").trim().to_string(),
        });
    };

    let duration_of = |ev: &RawEvent, start: &DateProp, start_out: NaiveDateTime| -> Duration {
        let mut dur = if let Some(end) = date(ev, "DTEND") {
            to_out(end.wall, end.zone, out) - start_out
        } else if ev.props.contains_key("DURATION") {
            parse_duration(&prop(ev, "DURATION"))
        } else {
            Duration::zero()
        };
        if start.all_day && dur <= Duration::zero() {
            dur = Duration::days(1);
        }
        dur
    };

    let mut master_uids = vec![];
    for &i in &masters {
        let ev = &raw[i];
        let Some(start) = date(ev, "DTSTART") else { continue };
        let start_out = to_out(start.wall, start.zone, out);
        let dur = duration_of(ev, &start, start_out);
        let uid = ev.props.get("UID").map(|p| p.value.clone()).unwrap_or_else(|| format!("{}-{}", start_out.and_utc().timestamp(), prop(ev, "SUMMARY")));
        master_uids.push(uid.clone());
        let Some(rule) = ev.props.get("RRULE").map(|p| p.value.clone()) else {
            emit(ev, start_out, dur, start.all_day, &uid);
            continue;
        };
        let excluded: Vec<NaiveDateTime> = ev.exdates.iter().filter_map(|(v, tzid, vt)| parse_date_value(v, tzid.as_deref(), vt.as_deref())).map(|d| if start.all_day { d.wall } else { to_out(d.wall, d.zone, out) }).collect();
        for w in expand_rule(&rule, start, to, out) {
            let at = to_out(w, start.zone, out);
            if excluded.contains(&at) {
                continue;
            }
            // переопределение без начала не годится — показываем обычный экземпляр
            match overrides.get(&(uid.clone(), at)).and_then(|&oi| Some((&raw[oi], date(&raw[oi], "DTSTART")?))) {
                Some((o, os)) => {
                    let o_start = to_out(os.wall, os.zone, out);
                    let o_dur = if o.props.contains_key("DTEND") { duration_of(o, &os, o_start) } else { dur };
                    emit(o, o_start, o_dur, os.all_day, &uid);
                }
                None => emit(ev, at, dur, start.all_day, &uid),
            }
        }
    }
    // переопределения, у которых нет основного события в файле
    for ((uid, _), &oi) in &overrides {
        if master_uids.contains(uid) {
            continue;
        }
        let o = &raw[oi];
        let Some(os) = date(o, "DTSTART") else { continue };
        let o_start = to_out(os.wall, os.zone, out);
        emit(o, o_start, duration_of(o, &os, o_start), os.all_day, uid);
    }
    result.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| a.title.cmp(&b.title)));
    result
}

/// webcal:// → https://
pub fn normalize_url(url: &str) -> String {
    let u = url.trim();
    for prefix in ["webcals://", "webcal://"] {
        // get(), а не срез по индексу: в ссылке могут быть не-ASCII символы, и срез посреди символа — паника
        if u.get(..prefix.len()).is_some_and(|p| p.eq_ignore_ascii_case(prefix)) {
            return format!("https://{}", &u[prefix.len()..]);
        }
    }
    u.to_string()
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    fn dt(y: i32, m: u32, d: u32, h: u32, mi: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, m, d).unwrap().and_hms_opt(h, mi, 0).unwrap()
    }
    fn helsinki() -> Tz {
        "Europe/Helsinki".parse().unwrap()
    }
    fn parse(body: &str) -> Vec<ExtEvent> {
        let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{}\r\nEND:VCALENDAR\r\n", body.trim().replace('\n', "\r\n"));
        parse_ics(&text, "src", dt(2026, 11, 1, 0, 0), dt(2027, 1, 31, 0, 0), helsinki())
    }
    fn starts(events: &[ExtEvent]) -> Vec<NaiveDateTime> {
        events.iter().map(|e| e.start).collect()
    }

    #[test]
    fn single_events_in_utc_named_and_windows_zones() {
        let ev = parse(
            "BEGIN:VEVENT\nUID:a\nDTSTART:20261130T130000Z\nDTEND:20261130T140000Z\nSUMMARY:UTC\\, созвон\nLOCATION:Офис\\; этаж 2\nDESCRIPTION:Строка 1\\nСтрока 2\nURL:https://example.com/x\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:b\nDTSTART;TZID=Europe/Moscow:20261130T180000\nDTEND;TZID=Europe/Moscow:20261130T183000\nSUMMARY:Москва\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:c\nDTSTART;TZID=\"Tokyo Standard Time\":20261201T090000\nDURATION:PT1H30M\nSUMMARY:Токио\nEND:VEVENT",
        );
        assert_eq!(ev.len(), 3);
        // Хельсинки зимой — UTC+2: 13:00Z → 15:00; Москва 18:00 → 17:00; Токио 09:00 → 02:00
        assert_eq!(starts(&ev), vec![dt(2026, 11, 30, 15, 0), dt(2026, 11, 30, 17, 0), dt(2026, 12, 1, 2, 0)]);
        assert_eq!((ev[0].title.as_str(), ev[0].location.as_str(), ev[0].description.as_str(), ev[0].url.as_str()), ("UTC, созвон", "Офис; этаж 2", "Строка 1\nСтрока 2", "https://example.com/x"));
        assert_eq!(ev[0].end, dt(2026, 11, 30, 16, 0));
        assert_eq!(ev[1].end, dt(2026, 11, 30, 17, 30));
        assert_eq!(ev[2].end, dt(2026, 12, 1, 3, 30), "длительность из DURATION");
        assert!(ev.iter().all(|e| !e.all_day && e.source_id == "src"));
    }

    #[test]
    fn all_day_floating_folded_and_cancelled() {
        let ev = parse(
            "BEGIN:VEVENT\nUID:d\nDTSTART;VALUE=DATE:20261205\nDTEND;VALUE=DATE:20261207\nSUMMARY:Двухдневное\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:e\nDTSTART;VALUE=DATE:20261210\nSUMMARY:Без конца\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:f\nDTSTART:20261211T100000\nSUMMARY:Плавающее время\n  с переносом строки\nBEGIN:VALARM\nSUMMARY:Не название\nEND:VALARM\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:g\nDTSTART:20261212T100000Z\nSTATUS:CANCELLED\nSUMMARY:Отменено\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:h\nDTSTART:20250101T100000Z\nSUMMARY:Вне окна\nEND:VEVENT",
        );
        assert_eq!(ev.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), vec!["Двухдневное", "Без конца", "Плавающее время с переносом строки"]);
        assert!(ev[0].all_day && ev[1].all_day && !ev[2].all_day);
        assert_eq!((ev[0].start, ev[0].end), (dt(2026, 12, 5, 0, 0), dt(2026, 12, 7, 0, 0)));
        assert_eq!(ev[1].end, dt(2026, 12, 11, 0, 0), "событие на весь день без конца длится сутки");
        assert_eq!(ev[2].start, dt(2026, 12, 11, 10, 0), "время без зоны — местное");
    }

    #[test]
    fn weekly_rule_with_count_and_days() {
        let ev = parse("BEGIN:VEVENT\nUID:w\nDTSTART;TZID=Europe/Helsinki:20261130T090000\nDTEND;TZID=Europe/Helsinki:20261130T093000\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR;COUNT=5\nSUMMARY:Стендап\nEND:VEVENT");
        assert_eq!(starts(&ev), vec![dt(2026, 11, 30, 9, 0), dt(2026, 12, 2, 9, 0), dt(2026, 12, 4, 9, 0), dt(2026, 12, 7, 9, 0), dt(2026, 12, 9, 9, 0)]);
        // у каждого экземпляра свой id
        let mut ids: Vec<&str> = ev.iter().map(|e| e.id.as_str()).collect();
        ids.dedup();
        assert_eq!(ids.len(), 5);
        // каждые две недели
        let ev = parse("BEGIN:VEVENT\nUID:w2\nDTSTART:20261130T090000Z\nRRULE:FREQ=WEEKLY;INTERVAL=2;COUNT=3\nSUMMARY:Раз в две недели\nEND:VEVENT");
        assert_eq!(starts(&ev), vec![dt(2026, 11, 30, 11, 0), dt(2026, 12, 14, 11, 0), dt(2026, 12, 28, 11, 0)]);
    }

    #[test]
    fn daily_until_with_exdate_and_override() {
        let ev = parse(
            "BEGIN:VEVENT\nUID:d1\nDTSTART:20261201T080000Z\nDTEND:20261201T083000Z\nRRULE:FREQ=DAILY;UNTIL=20261205T235959Z\nEXDATE:20261203T080000Z\nSUMMARY:Зарядка\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:d1\nRECURRENCE-ID:20261204T080000Z\nDTSTART:20261204T100000Z\nDTEND:20261204T110000Z\nSUMMARY:Зарядка (перенос)\nEND:VEVENT",
        );
        assert_eq!(starts(&ev), vec![dt(2026, 12, 1, 10, 0), dt(2026, 12, 2, 10, 0), dt(2026, 12, 4, 12, 0), dt(2026, 12, 5, 10, 0)]);
        assert_eq!(ev[2].title, "Зарядка (перенос)");
        assert_eq!(ev[2].end, dt(2026, 12, 4, 13, 0));
        assert_eq!(ev[0].end, dt(2026, 12, 1, 10, 30));
    }

    #[test]
    fn monthly_and_yearly_rules() {
        // второй вторник месяца
        let ev = parse("BEGIN:VEVENT\nUID:m\nDTSTART:20261110T100000\nRRULE:FREQ=MONTHLY;BYDAY=2TU\nSUMMARY:Совет\nEND:VEVENT");
        assert_eq!(starts(&ev), vec![dt(2026, 11, 10, 10, 0), dt(2026, 12, 8, 10, 0), dt(2027, 1, 12, 10, 0)]);
        // последний день месяца
        let ev = parse("BEGIN:VEVENT\nUID:m2\nDTSTART:20261130T100000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=-1\nSUMMARY:Отчёт\nEND:VEVENT");
        assert_eq!(starts(&ev), vec![dt(2026, 11, 30, 10, 0), dt(2026, 12, 31, 10, 0)]);
        // 31-е число: в месяцах без него экземпляра нет
        let ev = parse("BEGIN:VEVENT\nUID:m3\nDTSTART:20261031T100000\nRRULE:FREQ=MONTHLY\nSUMMARY:31-е\nEND:VEVENT");
        assert_eq!(starts(&ev), vec![dt(2026, 12, 31, 10, 0)], "в окне с ноября — только декабрь");
        // день рождения раз в год
        let ev = parse("BEGIN:VEVENT\nUID:y\nDTSTART;VALUE=DATE:20200115\nRRULE:FREQ=YEARLY\nSUMMARY:День рождения\nEND:VEVENT");
        assert_eq!(starts(&ev), vec![dt(2027, 1, 15, 0, 0)]);
        assert!(ev[0].all_day);
    }

    #[test]
    fn helpers() {
        assert_eq!(normalize_url(" webcal://example.com/a.ics "), "https://example.com/a.ics");
        assert_eq!(normalize_url("WEBCALS://example.com/a.ics"), "https://example.com/a.ics");
        assert_eq!(normalize_url("https://example.com/a.ics"), "https://example.com/a.ics");
        assert_eq!(normalize_url("просто текст"), "просто текст", "не-ASCII строка не роняет программу");
        assert!(parse_date_value("двадцать шестое", None, None).is_none());
        assert_eq!(parse_duration("PT1H30M"), Duration::minutes(90));
        assert_eq!(parse_duration("P1D"), Duration::days(1));
        assert_eq!(parse_duration("P1W"), Duration::days(7));
        assert_eq!(parse_duration("P1DT2H"), Duration::hours(26));
        assert_eq!(weekdays_in_month(2026, 11, 4, -1), vec![27], "последняя пятница ноября 2026");
        assert_eq!(weekdays_in_month(2026, 11, 0, 5), vec![30]);
        assert!(weekdays_in_month(2026, 11, 1, 5).is_empty());
        assert!(weekdays_in_month(2026, 11, 4, -6).is_empty(), "шестой пятницы с конца нет");
        assert_eq!(weekdays_in_month(2026, 11, 0, 0), vec![2, 9, 16, 23, 30], "без номера — все понедельники");
        assert!(parse("мусор, а не календарь").is_empty());
    }

    #[test]
    fn windows_and_unknown_zone_names() {
        let ev = parse(
            "BEGIN:VEVENT\nUID:a\nDTSTART;TZID=Russian Standard Time:20261130T120000\nSUMMARY:Москва\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:b\nDTSTART;TZID=\"(UTC+03:00) Moscow\":20261130T120000\nSUMMARY:Описание вместо зоны\nEND:VEVENT",
        );
        assert_eq!(starts(&ev), vec![dt(2026, 11, 30, 11, 0), dt(2026, 11, 30, 12, 0)], "неизвестное описание зоны — местное время");
    }

    #[test]
    fn hour_skipped_by_dst_is_moved_forward() {
        // 29 марта 2026 в Хельсинки 03:00–04:00 не существует
        let text = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:x\r\nDTSTART;TZID=Europe/Helsinki:20260329T033000\r\nSUMMARY:Ночь\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let ev = parse_ics(text, "src", dt(2026, 3, 1, 0, 0), dt(2026, 4, 30, 0, 0), helsinki());
        assert_eq!(ev[0].start, dt(2026, 3, 29, 4, 30));
    }

    #[test]
    fn escapes_seconds_and_unknown_rules() {
        let ev = parse(
            "BEGIN:VEVENT\nUID:s\nDTSTART:20261201T100000Z\nDURATION:PT1M30S\nSUMMARY:Хвост\\\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:u\nDTSTART:20261202T100000Z\nRRULE:FREQ=HOURLY;COUNT=3\nSUMMARY:Неизвестный повтор\nEND:VEVENT",
        );
        assert_eq!(ev[0].title, "Хвост", "обратная косая черта в конце строки отбрасывается");
        assert_eq!(ev[0].end - ev[0].start, Duration::seconds(90));
        assert_eq!(ev.iter().filter(|e| e.title == "Неизвестный повтор").count(), 1, "непонятный повтор — одно событие");
    }

    #[test]
    fn daily_rule_filters_and_bad_byday() {
        // по будням декабря, «X» и «XY» в BYDAY пропускаются
        let ev = parse("BEGIN:VEVENT\nUID:d\nDTSTART:20261130T100000\nRRULE:FREQ=DAILY;BYDAY=MO,X,XY,WE;BYMONTH=12;COUNT=3\nSUMMARY:Будни\nEND:VEVENT");
        assert_eq!(starts(&ev), vec![dt(2026, 12, 2, 10, 0), dt(2026, 12, 7, 10, 0), dt(2026, 12, 9, 10, 0)]);
        // BYDAY раньше начала серии в первую неделю не попадает
        let ev = parse("BEGIN:VEVENT\nUID:w\nDTSTART:20261202T100000\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE;COUNT=2\nSUMMARY:С середины недели\nEND:VEVENT");
        assert_eq!(starts(&ev), vec![dt(2026, 12, 2, 10, 0), dt(2026, 12, 7, 10, 0)]);
    }

    #[test]
    fn orphan_override_and_monthly_past_the_window() {
        let ev = parse(
            "BEGIN:VEVENT\nUID:o\nRECURRENCE-ID:20261204T080000Z\nDTSTART:20261204T100000Z\nSUMMARY:Перенос без серии\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:o2\nRECURRENCE-ID:20261205T080000Z\nSUMMARY:Без начала\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:m\nDTSTART:20261231T100000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=31\nSUMMARY:Конец месяца\nEND:VEVENT",
        );
        assert_eq!(ev.iter().filter(|e| e.title == "Перенос без серии").count(), 1, "перенос без основной записи всё равно показан");
        assert!(!ev.iter().any(|e| e.title == "Без начала"));
        assert_eq!(starts(&ev.iter().filter(|e| e.title == "Конец месяца").cloned().collect::<Vec<_>>()), vec![dt(2026, 12, 31, 10, 0)], "дальше — за краем окна");
    }

    #[test]
    fn every_windows_zone_maps_to_a_real_iana_zone() {
        for (win, iana) in WINDOWS_TZ {
            assert!(iana.parse::<Tz>().is_ok(), "{win} → {iana}");
        }
    }

    #[test]
    fn monthly_rule_stops_at_the_window_edge_even_in_short_months() {
        // 30-е число: декабрь и январь есть, в феврале 30-го нет, март — уже за краем окна
        let ev = parse("BEGIN:VEVENT\nUID:m30\nDTSTART:20261130T100000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=30\nSUMMARY:Тридцатое\nEND:VEVENT");
        assert_eq!(starts(&ev), vec![dt(2026, 11, 30, 10, 0), dt(2026, 12, 30, 10, 0), dt(2027, 1, 30, 10, 0)]);
    }

    #[test]
    fn stray_end_without_begin_is_ignored() {
        let ev = parse("END:VEVENT\nBEGIN:VEVENT\nUID:a\nDTSTART:20261201T100000Z\nSUMMARY:Целое\nEND:VEVENT");
        assert_eq!(ev.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), vec!["Целое"]);
    }

    #[test]
    fn events_without_uid_and_with_equal_start() {
        let ev = parse(
            "BEGIN:VEVENT\nDTSTART:20261201T100000Z\nSUMMARY:Бета\nEND:VEVENT\n\
             BEGIN:VEVENT\nDTSTART:20261201T100000Z\nSUMMARY:Альфа\nEND:VEVENT",
        );
        assert_eq!(ev.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), vec!["Альфа", "Бета"], "одно время — по названию");
        assert_ne!(ev[0].id, ev[1].id, "без UID id собирается из времени и названия");
    }
    #[test]
    fn malformed_dates_skip_the_event() {
        for bad in ["20261332", "20261130T15", "20261130T1x0000", "20261130T250000"] {
            let ev = parse(&format!("BEGIN:VEVENT\nUID:a\nDTSTART:{bad}\nSUMMARY:Плохая дата\nEND:VEVENT\nBEGIN:VEVENT\nUID:b\nDTSTART:20261201T100000Z\nEND:VEVENT"));
            assert_eq!(ev.len(), 1, "«{bad}» — событие пропущено, соседнее читается");
            assert_eq!(ev[0].title, "—", "событие без названия");
        }
        // строка без имени свойства до двоеточия не мешает
        assert_eq!(parse("BEGIN:VEVENT\n:пусто\nDTSTART:20261201T100000Z\nSUMMARY:Целое\nEND:VEVENT")[0].title, "Целое");
    }

    #[test]
    fn until_as_date_or_floating_time() {
        // UNTIL датой — включая весь этот день
        let ev = parse("BEGIN:VEVENT\nUID:a\nDTSTART:20261201T100000\nRRULE:FREQ=DAILY;UNTIL=20261203\nSUMMARY:До даты\nEND:VEVENT");
        assert_eq!(starts(&ev), vec![dt(2026, 12, 1, 10, 0), dt(2026, 12, 2, 10, 0), dt(2026, 12, 3, 10, 0)]);
        // UNTIL без «Z» — в зоне начала события (Москва 10:00 = Хельсинки 09:00)
        let ev = parse("BEGIN:VEVENT\nUID:b\nDTSTART;TZID=Europe/Moscow:20261201T100000\nRRULE:FREQ=DAILY;UNTIL=20261202T100000\nSUMMARY:До времени\nEND:VEVENT");
        assert_eq!(starts(&ev), vec![dt(2026, 12, 1, 9, 0), dt(2026, 12, 2, 9, 0)]);
    }

    #[test]
    fn yearly_by_month_and_monthly_every_weekday() {
        let ev = parse("BEGIN:VEVENT\nUID:y\nDTSTART:20260110T100000\nRRULE:FREQ=YEARLY;BYMONTH=1,12\nSUMMARY:Дважды в год\nEND:VEVENT");
        assert_eq!(starts(&ev), vec![dt(2026, 12, 10, 10, 0), dt(2027, 1, 10, 10, 0)]);
        // BYDAY без номера в месячном правиле — каждый такой день (раньше не было ни одного)
        let ev = parse("BEGIN:VEVENT\nUID:m\nDTSTART:20261207T100000\nRRULE:FREQ=MONTHLY;BYDAY=MO;COUNT=4\nSUMMARY:Понедельники\nEND:VEVENT");
        assert_eq!(starts(&ev), vec![dt(2026, 12, 7, 10, 0), dt(2026, 12, 14, 10, 0), dt(2026, 12, 21, 10, 0), dt(2026, 12, 28, 10, 0)]);
        // Outlook: «последний рабочий день месяца» = BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1
        let ev = parse("BEGIN:VEVENT\nUID:o\nDTSTART:20261130T100000\nRRULE:FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1\nSUMMARY:Последний рабочий\nEND:VEVENT");
        assert_eq!(starts(&ev), vec![dt(2026, 11, 30, 10, 0), dt(2026, 12, 31, 10, 0), dt(2027, 1, 29, 10, 0)]);
        // несуществующий номер дня в месяце — экземпляров нет, без паники
        let ev = parse("BEGIN:VEVENT\nUID:n\nDTSTART:20261130T100000\nRRULE:FREQ=MONTHLY;BYDAY=-6FR\nSUMMARY:Нет такого\nEND:VEVENT");
        assert!(ev.iter().all(|e| e.title != "Нет такого"));
    }

    #[test]
    fn huge_interval_gives_only_the_first_instance() {
        // раньше огромный шаг переполнял дату — паника
        for freq in ["DAILY", "WEEKLY", "MONTHLY", "YEARLY"] {
            let ev = parse(&format!("BEGIN:VEVENT\nUID:a\nDTSTART:20261201T100000\nRRULE:FREQ={freq};INTERVAL=9223372036854775807\nSUMMARY:Раз\nEND:VEVENT"));
            assert_eq!(starts(&ev), vec![dt(2026, 12, 1, 10, 0)], "{freq}");
        }
        // начало в первом году: шаг выводит за пределы календаря
        let start = DateProp { wall: dt(1, 1, 1, 10, 0), zone: Zone::Floating, all_day: false };
        assert_eq!(expand_rule("FREQ=YEARLY;INTERVAL=999999999", start, dt(2027, 1, 31, 0, 0), helsinki()), vec![dt(1, 1, 1, 10, 0)]);
        // шаг чуть больше окна — второй экземпляр всё так же за краем, и в соседней зоне тоже
        let ev = parse("BEGIN:VEVENT\nUID:k\nDTSTART;TZID=Pacific/Kiritimati:20261130T230000\nRRULE:FREQ=DAILY;INTERVAL=62\nSUMMARY:Шаг\nEND:VEVENT");
        assert_eq!(ev.len(), 1);
    }

    #[test]
    fn all_day_exdate_and_overrides_without_start_or_end() {
        let ev = parse("BEGIN:VEVENT\nUID:a\nDTSTART;VALUE=DATE:20261201\nRRULE:FREQ=DAILY;COUNT=3\nEXDATE;VALUE=DATE:20261202\nSUMMARY:Весь день\nEND:VEVENT");
        assert_eq!(starts(&ev), vec![dt(2026, 12, 1, 0, 0), dt(2026, 12, 3, 0, 0)]);
        let ev = parse(
            "BEGIN:VEVENT\nUID:r\nDTSTART:20261201T100000Z\nDTEND:20261201T110000Z\nRRULE:FREQ=DAILY;COUNT=3\nSUMMARY:Серия\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:r\nRECURRENCE-ID:20261202T100000Z\nSUMMARY:Без начала\nEND:VEVENT\n\
             BEGIN:VEVENT\nUID:r\nRECURRENCE-ID:20261203T100000Z\nDTSTART:20261203T140000Z\nSUMMARY:Без конца\nEND:VEVENT",
        );
        assert_eq!(ev.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), vec!["Серия", "Серия", "Без конца"], "переопределение без начала не прячет экземпляр");
        assert_eq!(ev[2].end - ev[2].start, Duration::hours(1), "без конца — длительность серии");
    }
}
