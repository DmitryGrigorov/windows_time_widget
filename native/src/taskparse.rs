//! Быстрый ввод задач на естественном языке (RU/EN). Перенос `shared/taskParse.ts`:
//!   «Созвон 20:30», «завтра в 15:00 отчёт», «пт 10:00-11:00 планёрка», «28.11 подать документы»,
//!   «каждый понедельник 9:00 стендап», «купить молоко !!! #дом», «call at 3pm tomorrow #work».
//! Распознанные части вырезаются из названия; что осталось — заголовок задачи.
//! Разбор идёт по словам, без регулярных выражений (в Rust-библиотеке их нет, а тянуть её ради этого незачем).
use crate::tasks::Repeat;
use chrono::{Datelike, Duration, NaiveDate};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParsedTask {
    pub title: String,
    pub date: NaiveDate,
    pub time: Option<String>,
    pub end_time: Option<String>,
    pub priority: Option<u8>,
    pub tags: Vec<String>,
    pub repeat: Option<Repeat>,
    /// Что именно распознано — для подсказки под полем ввода
    pub found_date: bool,
    pub found_time: bool,
}

fn lower(s: &str) -> String {
    s.to_lowercase()
}

/// День недели: 0 — воскресенье … 6 — суббота (как в JS).
fn weekday_of(word: &str) -> Option<u32> {
    let w = lower(word);
    let is = |list: &[&str]| list.contains(&w.as_str());
    let starts = |p: &str| w.starts_with(p);
    if is(&["пн", "пон", "mon", "monday"]) || starts("понедельник") {
        Some(1)
    } else if is(&["вт", "вто", "tue", "tues", "tuesday"]) || starts("вторник") {
        Some(2)
    } else if is(&["ср", "сре", "среда", "среду", "среде", "среды", "wed", "wednesday"]) {
        Some(3)
    } else if is(&["чт", "чет", "thu", "thur", "thurs", "thursday"]) || starts("четверг") {
        Some(4)
    } else if is(&["пт", "пят", "пятница", "пятницу", "пятнице", "пятницы", "fri", "friday"]) {
        Some(5)
    } else if is(&["сб", "суб", "суббота", "субботу", "субботе", "субботы", "sat", "saturday"]) {
        Some(6)
    } else if is(&["вс", "вос", "воскресенье", "воскресенья", "sun", "sunday"]) {
        Some(0)
    } else {
        None
    }
}

fn month_of(word: &str) -> Option<u32> {
    let w = lower(word);
    let table: [&[&str]; 12] = [
        &["янв", "январь", "января", "jan", "january"],
        &["фев", "февраль", "февраля", "feb", "february"],
        &["мар", "март", "марта", "mar", "march"],
        &["апр", "апрель", "апреля", "apr", "april"],
        &["май", "мая", "may"],
        &["июн", "июнь", "июня", "jun", "june"],
        &["июл", "июль", "июля", "jul", "july"],
        &["авг", "август", "августа", "aug", "august"],
        &["сен", "сент", "сентябрь", "сентября", "sep", "sept", "september"],
        &["окт", "октябрь", "октября", "oct", "october"],
        &["ноя", "нояб", "ноябрь", "ноября", "nov", "november"],
        &["дек", "декабрь", "декабря", "dec", "december"],
    ];
    table.iter().position(|names| names.contains(&w.as_str())).map(|i| i as u32 + 1)
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

/// Число из одной-двух цифр.
fn small_num(s: &str) -> Option<u32> {
    (digits(s) && s.len() <= 2).then(|| s.bytes().fold(0, |n, b| n * 10 + u32::from(b - b'0')))
}

/// «15:30», «15.30», «3pm», «3:15pm», «15ч» → «ЧЧ:ММ».
fn parse_time(s: &str) -> Option<String> {
    let w = lower(s);
    for (suffix, pm) in [("am", false), ("pm", true)] {
        if let Some(body) = w.strip_suffix(suffix) {
            let (h, m) = body.split_once([':', '.']).unwrap_or((body, "00"));
            let h = small_num(h).filter(|_| m.len() == 2 && digits(m))?;
            return Some(format!("{:02}:{m}", h % 12 + if pm { 12 } else { 0 }));
        }
    }
    if let Some((h, m)) = w.split_once([':', '.']) {
        let h = small_num(h).filter(|&h| h < 24 && m.len() == 2 && small_num(m).is_some_and(|m| m < 60))?;
        return Some(format!("{h:02}:{m}"));
    }
    let h = small_num(w.strip_suffix('ч')?).filter(|&h| h < 24)?;
    Some(format!("{h:02}:00"))
}

/// Часы без минут («10») — допустимы только рядом с предлогом.
fn bare_hour(s: &str) -> Option<String> {
    small_num(s).filter(|h| *h < 24).map(|h| format!("{h:02}:00"))
}

/// Выглядит ли слово как время (форма, а не значение): «12.11», «3pm», «15ч».
fn time_shaped(s: &str) -> bool {
    let w = lower(s);
    let body = w.strip_suffix("am").or_else(|| w.strip_suffix("pm"));
    if let Some(b) = body {
        return match b.split_once([':', '.']) {
            Some((h, m)) => digits(h) && h.len() <= 2 && digits(m) && m.len() == 2,
            None => digits(b) && b.len() <= 2,
        };
    }
    if let Some((h, m)) = w.split_once([':', '.']) {
        return digits(h) && h.len() <= 2 && digits(m) && m.len() == 2;
    }
    w.strip_suffix('ч').is_some_and(|h| digits(h) && h.len() <= 2)
}

const DASHES: [char; 3] = ['-', '–', '—'];

struct Words {
    list: Vec<String>,
}

impl Words {
    fn lc(&self, i: usize) -> String {
        self.list.get(i).map(|s| lower(s)).unwrap_or_default()
    }
    fn remove(&mut self, range: std::ops::Range<usize>) {
        self.list.drain(range);
    }
    /// Время в позиции `i`, возможно с отдельным словом am/pm: (значение, сколько слов занято).
    fn time_at(&self, i: usize, allow_bare: bool) -> Option<(String, usize)> {
        let w = self.list.get(i)?;
        let next = self.lc(i + 1);
        if next == "am" || next == "pm" {
            if let Some(t) = parse_time(&format!("{w}{next}")) {
                return Some((t, 2));
            }
        }
        if let Some(t) = parse_time(w) {
            return Some((t, 1));
        }
        if allow_bare {
            return bare_hour(w).map(|t| (t, 1));
        }
        None
    }
}

/// Последовательность слов `pattern` начиная с позиции `i`?
fn matches_at(words: &Words, i: usize, pattern: &[&str]) -> bool {
    pattern.iter().enumerate().all(|(k, p)| words.lc(i + k) == *p)
}

fn find_phrase(words: &Words, phrases: &[&[&str]]) -> Option<(usize, usize)> {
    for i in 0..words.list.len() {
        for p in phrases {
            if matches_at(words, i, p) {
                return Some((i, p.len()));
            }
        }
    }
    None
}

pub fn parse_task(raw: &str, today: NaiveDate) -> ParsedTask {
    // Скобки и запятые отделяем пробелами, чтобы «(Созвон 20:30)» и «20:30,» тоже распознавались
    let mut spaced = String::with_capacity(raw.len() + 8);
    for c in raw.trim().chars() {
        if matches!(c, '(' | ')' | '[' | ']' | ',' | ';') {
            spaced.push(' ');
            spaced.push(c);
            spaced.push(' ');
        } else {
            spaced.push(c);
        }
    }
    let mut words = Words { list: spaced.split_whitespace().map(str::to_string).collect() };
    let mut out = ParsedTask { date: today, ..Default::default() };
    let mut date: Option<NaiveDate> = None;

    // #теги и приоритет «!», «!!», «!!!»
    words.list.retain(|w| {
        if let Some(tag) = w.strip_prefix('#') {
            if !tag.is_empty() && tag.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-') {
                out.tags.push(tag.to_string());
                return false;
            }
        }
        if (1..=3).contains(&w.len()) && w.chars().all(|c| c == '!') {
            out.priority = Some(w.len() as u8);
            return false;
        }
        true
    });

    // Повтор: «каждый день», «ежедневно», «по будням», «каждую неделю», «every day», «weekly»…
    let repeats: [(&[&[&str]], Repeat); 5] = [
        (&[&["каждый", "день"], &["ежедневно"], &["every", "day"], &["everyday"], &["daily"]], Repeat::Daily),
        (&[&["по", "будням"], &["в", "будни"], &["weekdays"], &["every", "weekday"]], Repeat::Weekdays),
        (&[&["каждую", "неделю"], &["еженедельно"], &["every", "week"], &["weekly"]], Repeat::Weekly),
        (&[&["каждый", "месяц"], &["ежемесячно"], &["every", "month"], &["monthly"]], Repeat::Monthly),
        (&[&["каждый", "год"], &["ежегодно"], &["every", "year"], &["yearly"], &["annually"]], Repeat::Yearly),
    ];
    for (phrases, r) in repeats {
        if let Some((i, n)) = find_phrase(&words, phrases) {
            out.repeat = Some(r);
            words.remove(i..i + n);
            break;
        }
    }
    // «каждый понедельник» / «every monday» — еженедельно с ближайшего такого дня (сегодня тоже подходит)
    for i in 0..words.list.len().saturating_sub(1) {
        if matches!(words.lc(i).as_str(), "каждый" | "каждую" | "каждое" | "every") {
            if let Some(wd) = weekday_of(&words.list[i + 1]) {
                out.repeat = Some(Repeat::Weekly);
                let diff = (wd + 7 - today.weekday().num_days_from_sunday()) % 7;
                date = Some(today + Duration::days(diff as i64));
                words.remove(i..i + 2);
                break;
            }
        }
    }

    // Время: диапазон «10:00-11:30», «с 10 до 11», затем «в 15:30», «at 3pm», затем просто «15:30»
    'range: for i in 0..words.list.len() {
        let prefix = matches!(words.lc(i).as_str(), "с" | "from");
        let start = if prefix { i + 1 } else { i };
        // «10:00-11:30» одним словом
        if let Some(w) = words.list.get(start).cloned() {
            if let Some(pos) = w.char_indices().skip(1).find(|(_, c)| DASHES.contains(c)).map(|(p, _)| p) {
                let (a, b) = (&w[..pos], &w[pos + w[pos..].chars().next().map_or(1, char::len_utf8)..]);
                let ta = parse_time(a).or_else(|| if prefix { bare_hour(a) } else { None });
                if let Some(ta) = ta {
                    if let Some(tb) = parse_time(b).or_else(|| bare_hour(b)) {
                        out.time = Some(ta);
                        out.end_time = Some(tb);
                        words.remove(i..start + 1);
                        break 'range;
                    }
                }
            }
        }
        let Some((ta, na)) = words.time_at(start, prefix) else { continue };
        let sep = start + na;
        if !matches!(words.lc(sep).as_str(), "-" | "–" | "—" | "до" | "to") {
            continue;
        }
        if let Some((tb, nb)) = words.time_at(sep + 1, true) {
            out.time = Some(ta);
            out.end_time = Some(tb);
            words.remove(i..sep + 1 + nb);
            break;
        }
    }
    if out.time.is_none() {
        let mut found = false;
        for i in 0..words.list.len() {
            if matches!(words.lc(i).as_str(), "в" | "во" | "at" | "@") {
                if let Some((t, n)) = words.time_at(i + 1, true) {
                    out.time = Some(t);
                    words.remove(i..i + 1 + n);
                    found = true;
                }
                // как и в прежней версии: проверяется только первое «в <слово>»
                if found || words.list.get(i + 1).is_some_and(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit())) {
                    break;
                }
            }
        }
        if !found {
            // первое слово, похожее на время; если оно не время («28.11») — дальше не ищем, это дата
            if let Some(i) = (0..words.list.len()).find(|&i| time_shaped(&words.list[i]) || (digits(&words.list[i]) && matches!(words.lc(i + 1).as_str(), "am" | "pm"))) {
                if let Some((t, n)) = words.time_at(i, false) {
                    out.time = Some(t);
                    words.remove(i..i + n);
                }
            }
        }
    }

    // Дата: послезавтра / завтра / сегодня
    if date.is_none() {
        let named: [(&[&[&str]], i64); 3] = [(&[&["послезавтра"], &["day", "after", "tomorrow"]], 2), (&[&["завтра"], &["tomorrow"], &["tmrw"]], 1), (&[&["сегодня"], &["today"]], 0)];
        for (phrases, add) in named {
            if let Some((i, n)) = find_phrase(&words, phrases) {
                date = Some(today + Duration::days(add));
                words.remove(i..i + n);
                break;
            }
        }
    }
    // «через 3 дня», «in 2 weeks»
    if date.is_none() {
        for i in 0..words.list.len().saturating_sub(2) {
            if matches!(words.lc(i).as_str(), "через" | "in") && digits(&words.list[i + 1]) && words.list[i + 1].len() <= 3 {
                let unit = words.lc(i + 2);
                let week = unit.starts_with("недел") || unit.starts_with("week") || unit == "w";
                let day = matches!(unit.as_str(), "день" | "дня" | "дней" | "дни" | "day" | "days" | "d");
                if week || day {
                    let n: i64 = words.list[i + 1].parse().unwrap_or(0);
                    date = Some(today + Duration::days(n * if week { 7 } else { 1 }));
                    words.remove(i..i + 3);
                    break;
                }
            }
        }
    }
    // «28.11», «28/11/2026», «28.11.26»
    if date.is_none() {
        for i in 0..words.list.len() {
            let parts: Vec<&str> = words.list[i].split(['.', '/']).collect();
            if !(2..=3).contains(&parts.len()) || !parts.iter().all(|p| digits(p)) || parts[0].len() > 2 || parts[1].len() > 2 {
                continue;
            }
            let (d, m): (u32, u32) = (parts[0].parse().unwrap_or(0), parts[1].parse().unwrap_or(0));
            if !(1..=31).contains(&d) || !(1..=12).contains(&m) {
                continue;
            }
            let year = match parts.get(2) {
                Some(y) if matches!(y.len(), 2 | 4) => {
                    let y: i32 = y.parse().unwrap_or(0);
                    Some(if y < 100 { 2000 + y } else { y })
                }
                Some(_) => continue,
                None => None,
            };
            let Some(mut dt) = NaiveDate::from_ymd_opt(year.unwrap_or(today.year()), m, d) else { continue };
            // дата без года, которая уже прошла, — в следующем году
            if year.is_none() && dt < today {
                dt = NaiveDate::from_ymd_opt(today.year() + 1, m, d).unwrap_or(dt);
            }
            date = Some(dt);
            words.remove(i..i + 1);
            break;
        }
    }
    // «5 декабря» или «dec 5»
    if date.is_none() {
        for i in 0..words.list.len().saturating_sub(1) {
            let (a, b) = (&words.list[i], &words.list[i + 1]);
            let pair = if digits(a) && a.len() <= 2 { month_of(b).map(|m| (a, m)) } else if digits(b) && b.len() <= 2 { month_of(a).map(|m| (b, m)) } else { None };
            let Some((day, month)) = pair else { continue };
            let day: u32 = day.parse().unwrap_or(0);
            let Some(mut dt) = NaiveDate::from_ymd_opt(today.year(), month, day) else { continue };
            if dt < today {
                dt = NaiveDate::from_ymd_opt(today.year() + 1, month, day).unwrap_or(dt);
            }
            date = Some(dt);
            words.remove(i..i + 2);
            break;
        }
    }
    // день недели: ближайший такой день, но не сегодня («пт» в пятницу — следующая пятница)
    if date.is_none() {
        if let Some((i, wd)) = (0..words.list.len()).find_map(|i| weekday_of(&words.list[i]).map(|w| (i, w))) {
            let diff = (wd + 7 - today.weekday().num_days_from_sunday()) % 7;
            date = Some(today + Duration::days(if diff == 0 { 7 } else { diff as i64 }));
            let from = if i > 0 && matches!(words.lc(i - 1).as_str(), "в" | "во" | "on" | "next") { i - 1 } else { i };
            words.remove(from..i + 1);
        }
    }

    // Заголовок: оставшиеся слова; пустые скобки убираем, знаки прижимаем к словам
    let mut title = String::new();
    let list = &words.list;
    let mut skip = false;
    for (i, w) in list.iter().enumerate() {
        if skip {
            skip = false;
            continue;
        }
        let next = list.get(i + 1).map(String::as_str);
        if (w == "(" && next == Some(")")) || (w == "[" && next == Some("]")) {
            skip = true;
            continue;
        }
        let closing = matches!(w.as_str(), ")" | "]" | "," | ";");
        let after_open = title.ends_with('(') || title.ends_with('[');
        if !title.is_empty() && !closing && !after_open {
            title.push(' ');
        }
        title.push_str(w);
    }
    out.title = title.trim().to_string();
    out.found_date = date.is_some();
    out.found_time = out.time.is_some();
    out.date = date.unwrap_or(today);
    out
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }
    /// Понедельник, 30 ноября 2026
    fn today() -> NaiveDate {
        d(2026, 11, 30)
    }
    fn p(s: &str) -> ParsedTask {
        parse_task(s, today())
    }

    #[test]
    fn plain_title_goes_to_today() {
        let t = p("Купить молоко");
        assert_eq!((t.title.as_str(), t.date, t.time, t.found_date, t.found_time), ("Купить молоко", today(), None, false, false));
    }

    #[test]
    fn time_forms() {
        assert_eq!(p("Созвон 20:30").time.as_deref(), Some("20:30"));
        assert_eq!(p("Созвон 20:30").title, "Созвон");
        assert_eq!(p("Созвон 9.05").time.as_deref(), Some("09:05"));
        assert_eq!(p("отчёт в 15").time.as_deref(), Some("15:00"));
        assert_eq!(p("отчёт в 15").title, "отчёт");
        assert_eq!(p("встреча 15ч").time.as_deref(), Some("15:00"));
        assert_eq!(p("call at 3pm").time.as_deref(), Some("15:00"));
        assert_eq!(p("call at 3 pm").title, "call");
        assert_eq!(p("call 12am").time.as_deref(), Some("00:00"));
        assert_eq!(p("call 12:15pm").time.as_deref(), Some("12:15"));
        assert_eq!(p("lunch @ 13:00").time.as_deref(), Some("13:00"));
        // число без предлога временем не считается
        assert_eq!(p("купить 5 яблок").time, None);
        assert_eq!(p("купить 5 яблок").title, "купить 5 яблок");
        assert_eq!(p("Созвон 25:99").time, None);
        assert_eq!(p("Созвон 23:60").time, None);
        assert_eq!(p("Созвон 9:5").time, None);
        assert_eq!(p("call at 123pm").time, None);
        assert_eq!(p("call at 3:5pm").time, None);
        assert_eq!(p("call at xpm").time, None);
        assert_eq!(p("встреча в 24ч").time, None);
        assert_eq!(p("встреча в 123ч").time, None);
    }

    #[test]
    fn time_ranges() {
        let t = p("пт 10:00-11:00 планёрка");
        assert_eq!((t.time.as_deref(), t.end_time.as_deref(), t.title.as_str()), (Some("10:00"), Some("11:00"), "планёрка"));
        let t = p("планёрка с 10 до 11");
        assert_eq!((t.time.as_deref(), t.end_time.as_deref(), t.title.as_str()), (Some("10:00"), Some("11:00"), "планёрка"));
        let t = p("meeting from 9:30 to 10:15");
        assert_eq!((t.time.as_deref(), t.end_time.as_deref(), t.title.as_str()), (Some("09:30"), Some("10:15"), "meeting"));
        // «с 10-12» одним словом: голые часы после предлога
        let t = p("приём с 10-12");
        assert_eq!((t.time.as_deref(), t.end_time.as_deref(), t.title.as_str()), (Some("10:00"), Some("12:00"), "приём"));
        let t = p("обед 13:00 – 14:00");
        assert_eq!((t.time.as_deref(), t.end_time.as_deref(), t.title.as_str()), (Some("13:00"), Some("14:00"), "обед"));
        // «3-4» без предлога — не время, а часть названия
        let t = p("позвать 3-4 человек");
        assert_eq!((t.time, t.title.as_str()), (None, "позвать 3-4 человек"));
    }

    #[test]
    fn relative_dates() {
        assert_eq!(p("завтра в 15:00 отчёт").date, d(2026, 12, 1));
        assert_eq!(p("завтра в 15:00 отчёт").title, "отчёт");
        assert_eq!(p("отчёт послезавтра").date, d(2026, 12, 2));
        assert_eq!(p("сегодня отчёт").date, today());
        assert!(p("сегодня отчёт").found_date);
        assert_eq!(p("report tomorrow").date, d(2026, 12, 1));
        assert_eq!(p("через 3 дня отчёт").date, d(2026, 12, 3));
        assert_eq!(p("отчёт через 2 недели").date, d(2026, 12, 14));
        assert_eq!(p("report in 10 days").date, d(2026, 12, 10));
        assert_eq!(p("report in 10 days").title, "report");
    }

    #[test]
    fn calendar_dates() {
        let t = p("28.11 подать документы");
        assert_eq!((t.date, t.title.as_str(), t.time), (d(2027, 11, 28), "подать документы", None), "прошедшая дата без года — в следующем году");
        assert_eq!(p("15/12 подать документы").date, d(2026, 12, 15));
        // Особенность, унаследованная от прежней версии: «5.12» через точку читается как время 05:12, а не как дата
        let quirk = p("5.12 подать документы");
        assert_eq!((quirk.time.as_deref(), quirk.date), (Some("05:12"), today()));
        assert_eq!(p("подать документы 05/12/2027").date, d(2027, 12, 5));
        assert_eq!(p("подать документы 5.12.27").date, d(2027, 12, 5));
        assert_eq!(p("5 декабря ёлка").date, d(2026, 12, 5));
        assert_eq!(p("5 декабря ёлка").title, "ёлка");
        assert_eq!(p("party dec 31").date, d(2026, 12, 31));
        assert_eq!(p("party 3 jan").date, d(2027, 1, 3));
        assert_eq!(p("32.13 мусор").date, today());
    }

    #[test]
    fn weekdays() {
        assert_eq!(p("пт планёрка").date, d(2026, 12, 4));
        assert_eq!(p("пт планёрка").title, "планёрка");
        assert_eq!(p("планёрка в пятницу").date, d(2026, 12, 4));
        assert_eq!(p("планёрка в пятницу").title, "планёрка");
        assert_eq!(p("пн отчёт").date, d(2026, 12, 7), "«пн» в понедельник — следующий понедельник");
        assert_eq!(p("report on sunday").date, d(2026, 12, 6));
        assert_eq!(p("report next wed").title, "report");
    }

    #[test]
    fn repeats() {
        let t = p("каждый понедельник 9:00 стендап");
        assert_eq!((t.repeat, t.date, t.time.as_deref(), t.title.as_str()), (Some(Repeat::Weekly), today(), Some("09:00"), "стендап"), "сегодня понедельник — серия начинается сегодня");
        assert_eq!(p("every friday standup").date, d(2026, 12, 4));
        assert_eq!(p("зарядка каждый день 8:00").repeat, Some(Repeat::Daily));
        assert_eq!(p("зарядка каждый день 8:00").title, "зарядка");
        assert_eq!(p("ежедневно зарядка").repeat, Some(Repeat::Daily));
        assert_eq!(p("отчёт по будням").repeat, Some(Repeat::Weekdays));
        assert_eq!(p("отчёт каждую неделю").repeat, Some(Repeat::Weekly));
        assert_eq!(p("оплата каждый месяц").repeat, Some(Repeat::Monthly));
        assert_eq!(p("день рождения ежегодно").repeat, Some(Repeat::Yearly));
        assert_eq!(p("standup daily").repeat, Some(Repeat::Daily));
        assert_eq!(p("review every week").title, "review");
    }

    #[test]
    fn priority_tags_and_brackets() {
        let t = p("купить молоко !!! #дом");
        assert_eq!((t.title.as_str(), t.priority, t.tags), ("купить молоко", Some(3), vec!["дом".to_string()]));
        let t = p("call at 3pm tomorrow #work !");
        assert_eq!((t.title.as_str(), t.time.as_deref(), t.date, t.priority, t.tags.len()), ("call", Some("15:00"), d(2026, 12, 1), Some(1), 1));
        assert_eq!(p("Ура!!! победа").priority, None, "восклицательные знаки внутри слова — не приоритет");
        assert_eq!(p("(Созвон 20:30)").title, "(Созвон)");
        assert_eq!(p("(Созвон 20:30)").time.as_deref(), Some("20:30"));
        assert_eq!(p("Созвон (20:30)").title, "Созвон");
        assert_eq!(p("Созвон [20:30]").title, "Созвон");
        assert_eq!(p("отчёт, завтра").title, "отчёт,");
        assert_eq!(p("#работа #срочно-важно отчёт").tags, vec!["работа".to_string(), "срочно-важно".to_string()]);
    }

    #[test]
    fn everything_at_once() {
        let t = p("завтра 15:00 Созвон !! #работа");
        assert_eq!(t, ParsedTask { title: "Созвон".into(), date: d(2026, 12, 1), time: Some("15:00".into()), end_time: None, priority: Some(2), tags: vec!["работа".into()], repeat: None, found_date: true, found_time: true });
    }

    /// Любой набор слов разбирается без падения: в сборке выпуска паника закрывает всю программу.
    #[test]
    fn parser_never_panics() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 30).unwrap();
        let tokens = ["8", "1", "20:41", "5.12", "30.11", "31.12", "32.13", "29.02", "завтра", "послезавтра", "сегодня", "через", "in", "в", "at", "на", "каждый", "каждую", "every", "пн", "пятницу", "monday", "!", "!!", "!!!", "#", "#работа", "ноября", "февраля", "30", "ч", "мин", "дня", "дней", "недель", "1:", ":5", "::", ":", "-", "—", "20:41-21:00", "20:41–", "–21:00", "ё", "до", "2026", "0", "99:99", "24:00", "7pm", "am", "12am", "", " ", "	"];
        for a in tokens {
            parse_task(a, today);
            for b in tokens {
                parse_task(&format!("{a} {b}"), today);
                parse_task(&format!("{a}{b}"), today);
                for c in tokens {
                    parse_task(&format!("{a} {b} {c}"), today);
                }
            }
        }
        for d in [NaiveDate::from_ymd_opt(2026, 12, 31).unwrap(), NaiveDate::from_ymd_opt(2028, 2, 29).unwrap()] {
            for a in tokens {
                for b in tokens {
                    parse_task(&format!("{a} {b}"), d);
                }
            }
        }
    }

    #[test]
    fn every_weekday_name_is_understood() {
        // сегодня понедельник 30 ноября: ближайший такой день впереди
        for (words, day) in [("вт", 1), ("вторник", 1), ("среду", 2), ("thu", 3), ("четверг", 3), ("пятницу", 4), ("fri", 4), ("субботу", 5), ("sat", 5), ("воскресенье", 6), ("sunday", 6)] {
            let t = p(&format!("Отчёт {words}"));
            assert_eq!(t.date, d(2026, 12, day), "«{words}»");
            assert_eq!(t.title, "Отчёт");
        }
    }

    #[test]
    fn odd_dates_and_times_stay_in_the_title() {
        let t = p("Код 28.11.202 готов");
        assert!(!t.found_date, "год из трёх цифр — не дата");
        assert_eq!(t.title, "Код 28.11.202 готов");
        assert_eq!(p("Встреча с").title, "Встреча с", "«с» в конце — не начало времени");
        let t = p("с утра пораньше");
        assert!(!t.found_time);
        assert_eq!(t.title, "с утра пораньше");
    }
}
