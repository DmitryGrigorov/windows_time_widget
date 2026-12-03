//! Производственный календарь. Какие дни нерабочие, перенесённые или сокращённые — берётся с isdayoff.ru
//! (переносы утверждаются каждый год, «вшить» их нельзя). Ответ `/api/getdata?year=YYYY&cc=ru&pre=1` — строка из
//! 365/366 цифр, по одной на день года: 0 — рабочий, 1 — нерабочий, 2 — сокращённый предпраздничный.
//! Здесь хранятся только названия государственных праздников — они закреплены законом.
//! Остальные страны — только праздники, без переносов: Nager.Date, `/api/v3/PublicHolidays/YYYY/CC`.
use chrono::{Datelike, NaiveDate, Weekday};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayKind {
    Holiday,
    /// Перенесённый выходной в будний день
    DayOff,
    /// Сокращённый день или памятная дата
    Short,
    /// Рабочая суббота или воскресенье
    Workday,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayInfo {
    pub kind: DayKind,
    /// Русская строка — она же ключ перевода
    pub name: &'static str,
}

/// Особые дни одной страны с кодами isdayoff.
pub type Days = BTreeMap<NaiveDate, DayInfo>;

/// Особый день для виджета: все выбранные страны вместе, подпись уже на языке интерфейса.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayMark {
    pub kind: DayKind,
    pub label: String,
}

pub type Special = BTreeMap<NaiveDate, DayMark>;

/// Страны, для которых isdayoff.ru знает переносы и сокращённые дни; остальные — через Nager.Date.
pub const ISDAYOFF: [&str; 4] = ["ru", "by", "kz", "uz"];

pub use crate::countries_data::COUNTRIES;

/// Код страны есть в списке.
pub fn known(code: &str) -> bool {
    COUNTRIES.iter().any(|c| c.0 == code)
}

/// Название страны на языке интерфейса (незнакомый код — он сам).
pub fn country_name(code: &str, en: bool) -> &str {
    COUNTRIES.iter().find(|c| c.0 == code).map_or(code, |c| if en { c.2 } else { c.1 })
}

/// Фиксированные праздники страны: (месяц, день, название).
fn holidays(country: &str) -> &'static [(u32, u32, &'static str)] {
    match country {
        "by" => &[(1, 1, "Новый год"), (1, 2, "Новый год"), (1, 7, "Рождество Христово"), (3, 8, "Международный женский день"), (5, 1, "Праздник труда"), (5, 9, "День Победы"), (7, 3, "День Независимости"), (11, 7, "День Октябрьской революции"), (12, 25, "Рождество Христово (католическое)")],
        "kz" => &[
            (1, 1, "Новый год"),
            (1, 2, "Новый год"),
            (1, 7, "Рождество Христово"),
            (3, 8, "Международный женский день"),
            (3, 21, "Наурыз мейрамы"),
            (3, 22, "Наурыз мейрамы"),
            (3, 23, "Наурыз мейрамы"),
            (5, 1, "Праздник единства народа Казахстана"),
            (5, 7, "День защитника Отечества"),
            (5, 9, "День Победы"),
            (7, 6, "День столицы"),
            (8, 30, "День Конституции"),
            (10, 25, "День Республики"),
            (12, 16, "День Независимости"),
        ],
        "uz" => &[(1, 1, "Новый год"), (3, 8, "Международный женский день"), (3, 21, "Навруз"), (5, 9, "День памяти и почестей"), (9, 1, "День независимости"), (10, 1, "День учителей и наставников"), (12, 8, "День Конституции")],
        _ => &[
            (1, 1, "Новогодние каникулы"),
            (1, 2, "Новогодние каникулы"),
            (1, 3, "Новогодние каникулы"),
            (1, 4, "Новогодние каникулы"),
            (1, 5, "Новогодние каникулы"),
            (1, 6, "Новогодние каникулы"),
            (1, 7, "Рождество Христово"),
            (1, 8, "Новогодние каникулы"),
            (2, 23, "День защитника Отечества"),
            (3, 8, "Международный женский день"),
            (5, 1, "Праздник Весны и Труда"),
            (5, 9, "День Победы"),
            (6, 12, "День России"),
            (11, 4, "День народного единства"),
        ],
    }
}

fn days_in_year(year: i32) -> usize {
    if NaiveDate::from_ymd_opt(year, 2, 29).is_some() {
        366
    } else {
        365
    }
}

/// Ответ сервиса годится: только цифры, по одной на каждый день года.
pub fn valid_codes(body: &str, year: i32) -> bool {
    body.len() == days_in_year(year) && body.bytes().all(|b| b.is_ascii_digit())
}

/// Особые дни года. `codes` — ответ isdayoff; без него — только фиксированные праздники, без переносов.
pub fn classify_year(year: i32, country: &str, codes: Option<&str>, show_shortened: bool) -> Days {
    let names = holidays(country);
    let codes = codes.filter(|c| valid_codes(c, year)).map(str::as_bytes);
    let mut out = Days::new();
    let Some(first) = NaiveDate::from_ymd_opt(year, 1, 1) else { return out };
    for (i, d) in first.iter_days().take(days_in_year(year)).enumerate() {
        let weekend = matches!(d.weekday(), Weekday::Sat | Weekday::Sun);
        let name = names.iter().find(|(m, day, _)| *m == d.month() && *day == d.day()).map(|x| x.2);
        let code = match codes {
            Some(c) => c[i],
            None if name.is_some() || weekend => b'1',
            None => b'0',
        };
        let info = match code {
            b'1' => match name {
                Some(name) => Some(DayInfo { kind: DayKind::Holiday, name }),
                None if !weekend => Some(DayInfo { kind: DayKind::DayOff, name: "Перенесённый выходной" }),
                None => None,
            },
            b'2' => show_shortened.then_some(DayInfo { kind: DayKind::Short, name: "Сокращённый рабочий день" }),
            b'0' if weekend => Some(DayInfo { kind: DayKind::Workday, name: "Рабочий день (перенос)" }),
            // праздник, который в этой стране не выходной (памятная дата)
            _ => name.filter(|_| codes.is_some()).map(|name| DayInfo { kind: DayKind::Short, name }),
        };
        if let Some(info) = info {
            out.insert(d, info);
        }
    }
    out
}

/// Праздник из Nager.Date: дата, название (по-английски), нерабочий по всей стране.
pub type Holiday = (NaiveDate, String, bool);

/// Ответ Nager.Date → праздники. Нерабочий — общегосударственный (`global`) с типом Public или Bank;
/// региональные и памятные даты показываются как памятные. Не JSON-список — None.
pub fn parse_nager(body: &str) -> Option<Vec<Holiday>> {
    let list: Vec<serde_json::Value> = serde_json::from_str(body).ok()?;
    Some(
        list.iter()
            .filter_map(|h| {
                let date = NaiveDate::parse_from_str(h.get("date")?.as_str()?, "%Y-%m-%d").ok()?;
                let name = h.get("name").or(h.get("localName"))?.as_str()?.trim().to_string();
                let global = h.get("global").and_then(|g| g.as_bool()).unwrap_or(true);
                let public = h.get("types").and_then(|t| t.as_array()).is_none_or(|t| t.iter().any(|x| matches!(x.as_str(), Some("Public" | "Bank"))));
                (!name.is_empty()).then_some((date, name, global && public))
            })
            .collect(),
    )
}

/// Ответ Nager.Date за год.
#[derive(Debug, PartialEq)]
enum Nager {
    Holidays(Vec<Holiday>),
    /// Страны у сервиса нет (404/400 или пустой ответ) — это не ошибка, в настройках будет «нет данных»
    NoData,
    Error(String),
}

fn nager_answer(answer: Result<String, String>) -> Nager {
    match answer {
        Ok(body) if body.trim().is_empty() => Nager::NoData,
        Ok(body) => parse_nager(&body).map_or_else(|| Nager::Error("неожиданный ответ сервиса".into()), Nager::Holidays),
        Err(e) if e == "HTTP 404" || e == "HTTP 400" => Nager::NoData,
        Err(e) => Nager::Error(e),
    }
}

/// Ответы сервисов по ключу «страна-год» и время загрузки (секунды Unix).
#[derive(Default)]
pub struct Shared {
    /// isdayoff.ru: коды дней
    pub codes: HashMap<String, (String, i64)>,
    /// Nager.Date: праздники
    pub holidays: HashMap<String, (Vec<Holiday>, i64)>,
    /// Страны, которых нет у Nager.Date
    pub no_data: BTreeSet<String>,
    pub version: u64,
    pub error: String,
}

fn rank(kind: DayKind) -> u8 {
    match kind {
        DayKind::Holiday => 0,
        DayKind::DayOff => 1,
        DayKind::Short => 2,
        DayKind::Workday => 3,
    }
}

/// Особые дни выбранных стран за годы `years` — вместе: день отмечен, если он особый хоть в одной стране,
/// вид дня — самый «нерабочий» из них. При нескольких странах в подписи — код страны («RU: День России»).
pub fn merge(countries: &[String], years: std::ops::RangeInclusive<i32>, shared: &Shared, show_shortened: bool, en: bool) -> Special {
    let mut all: BTreeMap<NaiveDate, Vec<(DayKind, String, &str)>> = BTreeMap::new();
    for c in countries {
        for year in years.clone() {
            let key = format!("{c}-{year}");
            if ISDAYOFF.contains(&c.as_str()) {
                let codes = shared.codes.get(&key).map(|x| x.0.as_str());
                for (d, info) in classify_year(year, c, codes, show_shortened) {
                    all.entry(d).or_default().push((info.kind, crate::i18n::translate(info.name, en), c));
                }
            } else if let Some((list, _)) = shared.holidays.get(&key) {
                for (d, name, off) in list {
                    let kind = if *off { DayKind::Holiday } else { DayKind::Short };
                    if kind == DayKind::Short && !show_shortened {
                        continue;
                    }
                    let day = all.entry(*d).or_default();
                    // у Nager один день бывает дважды (общий и региональный праздник с тем же названием)
                    if !day.iter().any(|x| x.2 == c && x.1 == *name) {
                        day.push((kind, name.clone(), c));
                    }
                }
            }
        }
    }
    let multi = countries.len() > 1;
    all.into_iter()
        .map(|(d, mut v)| {
            v.sort_by_key(|x| rank(x.0));
            let label = if multi { v.iter().map(|(_, n, c)| format!("{}: {n}", c.to_uppercase())).collect::<Vec<_>>().join("; ") } else { v[0].1.clone() };
            (d, DayMark { kind: v[0].0, label })
        })
        .collect()
}

const WEEK: i64 = 7 * 86_400;

fn cache_path() -> std::path::PathBuf {
    crate::config::data_dir().join("production-cache.json")
}

fn load_cache(path: &std::path::Path) -> HashMap<String, (String, i64)> {
    let Ok(text) = std::fs::read_to_string(path) else { return HashMap::new() };
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str(&text) else { return HashMap::new() };
    map.into_iter()
        .filter_map(|(k, v)| {
            let codes = v.get("codes")?.as_str()?.to_string();
            // `rsplit` всегда даёт хотя бы один кусок
            let year: i32 = k.rsplit('-').next().unwrap_or_default().parse().ok()?;
            valid_codes(&codes, year).then(|| (k, (codes, v.get("fetchedAt").and_then(|t| t.as_i64()).unwrap_or(0))))
        })
        .collect()
}

fn holidays_cache_path() -> std::path::PathBuf {
    crate::config::data_dir().join("holidays-cache.json")
}

fn load_holidays(path: &std::path::Path) -> HashMap<String, (Vec<Holiday>, i64)> {
    let Ok(text) = std::fs::read_to_string(path) else { return HashMap::new() };
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str(&text) else { return HashMap::new() };
    map.into_iter()
        .filter_map(|(k, v)| {
            let list = parse_nager(&v.get("days")?.to_string())?;
            Some((k, (list, v.get("fetchedAt").and_then(|t| t.as_i64()).unwrap_or(0))))
        })
        .collect()
}

fn save_holidays(path: &std::path::Path, map: &HashMap<String, (Vec<Holiday>, i64)>) {
    let out: serde_json::Map<String, serde_json::Value> = map
        .iter()
        .map(|(k, (list, t))| {
            let days: Vec<serde_json::Value> = list.iter().map(|(d, n, off)| serde_json::json!({ "date": d.format("%Y-%m-%d").to_string(), "name": n, "global": off })).collect();
            (k.clone(), serde_json::json!({ "days": days, "fetchedAt": t }))
        })
        .collect();
    crate::config::write_atomic(path, &serde_json::Value::Object(out).to_string());
}

fn save_cache(path: &std::path::Path, codes: &HashMap<String, (String, i64)>) {
    let map: serde_json::Map<String, serde_json::Value> = codes.iter().map(|(k, (c, t))| (k.clone(), serde_json::json!({ "codes": c, "fetchedAt": t }))).collect();
    crate::config::write_atomic(path, &serde_json::Value::Object(map).to_string());
}

/// Что делать с ответом сервиса за год `year`: `Ok(Some(коды))` — сохранить, `Ok(None)` — пропустить
/// (следующий год сервис может ещё не знать — это не ошибка), `Err` — показать ошибку.
fn take_answer(answer: Result<String, String>, year: i32, this_year: i32) -> Result<Option<String>, String> {
    match answer {
        Ok(body) if valid_codes(body.trim(), year) => Ok(Some(body.trim().to_string())),
        Ok(_) if year > this_year => Ok(None),
        Ok(_) => Err("неожиданный ответ сервиса".into()),
        Err(e) => Err(e),
    }
}

/// Фоновый поток: загружает текущий и следующий год выбранных стран, раз в неделю обновляет.
/// В канал приходит список кодов стран (пустой — календарь выключен).
pub fn spawn(ctx: egui::Context, shared: Arc<Mutex<Shared>>, countries: Vec<String>) -> Sender<Vec<String>> {
    spawn_with(ctx, shared, countries, cache_path(), holidays_cache_path(), Arc::new(crate::calsync::fetch), Duration::from_secs(5))
}

/// Когда спрашивать снова: после удачи — через 6 ч, после ошибки (нет сети при старте) — через 20 минут,
/// а не через 6 часов, как раньше: иначе праздники полдня не появлялись.
fn retry_after(error: &str) -> Duration {
    Duration::from_secs(if error.is_empty() { 6 * 3600 } else { 20 * 60 })
}

/// Адрес Nager.Date для страны и года.
fn nager_url(country: &str, year: i32) -> String {
    format!("https://date.nager.at/api/v3/PublicHolidays/{year}/{}", country.to_uppercase())
}

/// Один проход загрузки: недостающее и устаревшее (старше недели).
/// Возвращает (изменились коды isdayoff, изменились праздники Nager, ошибка).
fn sync_all(countries: &[String], shared: &Mutex<Shared>, fetch: &crate::calsync::Fetch, now: chrono::DateTime<chrono::Utc>) -> (bool, bool, String) {
    let (mut codes_changed, mut holidays_changed) = (false, false);
    let mut error = String::new();
    for country in countries {
        for year in [now.year(), now.year() + 1] {
            let key = format!("{country}-{year}");
            if ISDAYOFF.contains(&country.as_str()) {
                let fresh = shared.lock().unwrap().codes.get(&key).is_some_and(|(_, at)| now.timestamp() - at < WEEK);
                if fresh {
                    continue;
                }
                let answer = fetch(&format!("https://isdayoff.ru/api/getdata?year={year}&cc={country}&pre=1"));
                match take_answer(answer, year, now.year()) {
                    Ok(Some(codes)) => {
                        shared.lock().unwrap().codes.insert(key, (codes, now.timestamp()));
                        codes_changed = true;
                    }
                    Ok(None) => {}
                    Err(e) => error = e,
                }
            } else {
                let skip = {
                    let s = shared.lock().unwrap();
                    s.no_data.contains(country) || s.holidays.get(&key).is_some_and(|(_, at)| now.timestamp() - at < WEEK)
                };
                if skip {
                    continue;
                }
                match nager_answer(fetch(&nager_url(country, year))) {
                    Nager::Holidays(list) => {
                        shared.lock().unwrap().holidays.insert(key, (list, now.timestamp()));
                        holidays_changed = true;
                    }
                    // следующего года у сервиса может ещё не быть; страны нет — так и запомнить
                    Nager::NoData if year == now.year() => {
                        shared.lock().unwrap().no_data.insert(country.clone());
                        holidays_changed = true;
                    }
                    Nager::NoData => {}
                    Nager::Error(e) => error = e,
                }
            }
        }
    }
    (codes_changed, holidays_changed, error)
}

fn spawn_with(ctx: egui::Context, shared: Arc<Mutex<Shared>>, mut countries: Vec<String>, cache: std::path::PathBuf, hcache: std::path::PathBuf, fetch: crate::calsync::Fetch, first: Duration) -> Sender<Vec<String>> {
    let (tx, rx) = channel::<Vec<String>>();
    {
        let mut s = shared.lock().unwrap();
        s.codes = load_cache(&cache);
        s.holidays = load_holidays(&hcache);
        s.version += 1;
    }
    std::thread::spawn(move || {
        let mut wait = first;
        loop {
            match rx.recv_timeout(wait) {
                Ok(c) => countries = c,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            wait = Duration::from_secs(6 * 3600);
            if countries.is_empty() {
                continue;
            }
            let (codes_changed, holidays_changed, error) = sync_all(&countries, &shared, &fetch, chrono::Utc::now());
            wait = retry_after(&error);
            let mut s = shared.lock().unwrap();
            if codes_changed {
                save_cache(&cache, &s.codes);
            }
            if holidays_changed {
                save_holidays(&hcache, &s.holidays);
            }
            if codes_changed || holidays_changed || s.error != error {
                s.error = error;
                s.version += 1;
                drop(s);
                ctx.request_repaint();
            }
        }
    });
    tx
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    /// Коды года: обычные выходные и праздники, затем правки отдельных дней.
    fn codes(year: i32, country: &str, patch: &[(u32, u32, u8)]) -> String {
        let plain = classify_year(year, country, None, true);
        let mut out: Vec<u8> = d(year, 1, 1)
            .iter_days()
            .take(days_in_year(year))
            .map(|day| if plain.get(&day).is_some_and(|i| i.kind == DayKind::Holiday) || matches!(day.weekday(), Weekday::Sat | Weekday::Sun) { b'1' } else { b'0' })
            .collect();
        for (m, day, code) in patch {
            out[d(year, *m, *day).ordinal0() as usize] = *code;
        }
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn answer_must_cover_every_day_with_digits() {
        assert!(valid_codes(&"0".repeat(365), 2026));
        assert!(!valid_codes(&"0".repeat(366), 2026));
        assert!(valid_codes(&"1".repeat(366), 2028), "високосный год");
        assert!(!valid_codes(&format!("{}x", "0".repeat(364)), 2026));
        assert!(!valid_codes("", 2026));
        assert!(!valid_codes("<html>error</html>", 2026));
    }

    #[test]
    fn without_the_service_only_fixed_holidays() {
        let y = classify_year(2026, "ru", None, true);
        assert_eq!(y.get(&d(2026, 1, 7)).map(|i| (i.kind, i.name)), Some((DayKind::Holiday, "Рождество Христово")));
        assert_eq!(y.get(&d(2026, 5, 9)).map(|i| i.kind), Some(DayKind::Holiday));
        assert_eq!(y.get(&d(2026, 11, 30)), None, "обычный понедельник");
        assert_eq!(y.get(&d(2026, 11, 28)), None, "обычная суббота особым днём не считается");
        assert_eq!(y.len(), 14);
        assert_eq!(classify_year(2026, "by", None, true).get(&d(2026, 7, 3)).map(|i| i.name), Some("День Независимости"));
    }

    #[test]
    fn transfers_short_days_and_working_weekends() {
        // 31 декабря — перенесённый выходной (четверг), 30 апреля — сокращённый, суббота 14 февраля — рабочая
        let c = codes(2026, "ru", &[(12, 31, b'1'), (4, 30, b'2'), (2, 14, b'0')]);
        let y = classify_year(2026, "ru", Some(&c), true);
        assert_eq!(y.get(&d(2026, 12, 31)).map(|i| (i.kind, i.name)), Some((DayKind::DayOff, "Перенесённый выходной")));
        assert_eq!(y.get(&d(2026, 4, 30)).map(|i| i.kind), Some(DayKind::Short));
        assert_eq!(y.get(&d(2026, 2, 14)).map(|i| (i.kind, i.name)), Some((DayKind::Workday, "Рабочий день (перенос)")));
        assert_eq!(y.get(&d(2026, 6, 12)).map(|i| i.kind), Some(DayKind::Holiday));
        // сокращённые дни можно не показывать
        assert_eq!(classify_year(2026, "ru", Some(&c), false).get(&d(2026, 4, 30)), None);
        // праздник, который по данным сервиса рабочий, — памятная дата
        let c = codes(2026, "ru", &[(11, 4, b'0')]);
        assert_eq!(classify_year(2026, "ru", Some(&c), true).get(&d(2026, 11, 4)).map(|i| (i.kind, i.name)), Some((DayKind::Short, "День народного единства")));
    }

    #[test]
    fn broken_answer_falls_back_to_fixed_holidays() {
        let y = classify_year(2026, "ru", Some("мусор"), true);
        assert_eq!(y, classify_year(2026, "ru", None, true));
        // год вне календаря chrono — пусто, без паники
        assert!(classify_year(400_000, "ru", None, true).is_empty());
    }

    #[test]
    fn other_countries_have_their_own_fixed_holidays() {
        let name = |c: &str, m, day| classify_year(2026, c, None, true).get(&d(2026, m, day)).map(|i| i.name);
        assert_eq!(name("kz", 3, 22), Some("Наурыз мейрамы"));
        assert_eq!(name("uz", 9, 1), Some("День независимости"));
        assert_eq!(name("by", 11, 7), Some("День Октябрьской революции"));
        assert_eq!(name("by", 6, 12), None, "День России — только в России");
        // неизвестная страна — российский список
        assert_eq!(classify_year(2026, "xx", None, true), classify_year(2026, "ru", None, true));
    }

    #[test]
    fn cache_keeps_only_valid_answers_between_runs() {
        let dir = crate::config::test_dir("production-cache");
        let path = dir.join("production-cache.json");
        let good = codes(2026, "ru", &[]);
        let mut map = HashMap::new();
        map.insert("ru-2026".to_string(), (good.clone(), 1_700_000_000));
        map.insert("ru-2027".to_string(), ("мусор".to_string(), 1));
        save_cache(&path, &map);
        let back = load_cache(&path);
        assert_eq!(back.len(), 1, "испорченный ответ не загружается");
        assert_eq!(back["ru-2026"], (good.clone(), 1_700_000_000));
        assert!(load_cache(&dir.join("missing.json")).is_empty());
        // записи без кодов, с кодами не строкой и с ключом без года пропускаются
        let text = format!(r#"{{"ru-2026":{{"codes":"{good}"}},"ru-2027":{{"fetchedAt":1}},"by-2026":{{"codes":5}},"ru-xx":{{"codes":"{good}"}}}}"#);
        std::fs::write(&path, text).unwrap();
        assert_eq!(load_cache(&path).into_iter().collect::<Vec<_>>(), vec![("ru-2026".to_string(), (good.clone(), 0))]);
        std::fs::write(&path, "{ not json").unwrap();
        assert!(load_cache(&path).is_empty());
    }

    #[test]
    fn service_answers_are_sorted_into_save_skip_and_error() {
        let good = "0".repeat(365);
        assert_eq!(take_answer(Ok(format!("{good}\n")), 2026, 2026), Ok(Some(good)));
        assert_eq!(take_answer(Ok("100".into()), 2027, 2026), Ok(None), "следующий год ещё не опубликован");
        assert_eq!(take_answer(Ok("100".into()), 2026, 2026), Err("неожиданный ответ сервиса".into()));
        assert_eq!(take_answer(Err("HTTP 503".into()), 2026, 2026), Err("HTTP 503".into()));
    }

    /// Дождаться условия (до 10 с).
    fn wait_for(shared: &Arc<Mutex<Shared>>, ok: impl Fn(&Shared) -> bool) -> bool {
        (0..500).any(|_| ok(&shared.lock().unwrap()) || { std::thread::sleep(Duration::from_millis(20)); false })
    }

    #[test]
    fn after_a_failure_it_retries_sooner() {
        assert_eq!(retry_after(""), Duration::from_secs(6 * 3600));
        assert!(retry_after("HTTP 503") <= Duration::from_secs(30 * 60));
    }

    #[test]
    fn background_loader_fetches_both_years_once_a_week() {
        let dir = crate::config::test_dir("production-loop");
        let cache = dir.join("production-cache.json");
        let this = chrono::Utc::now().year();
        let calls = Arc::new(Mutex::new(Vec::<String>::new()));
        let log = calls.clone();
        // сервис знает только текущий год; у Беларуси — сбой
        let fetch: crate::calsync::Fetch = Arc::new(move |url: &str| {
            log.lock().unwrap().push(url.to_string());
            if url.contains("cc=by") {
                return Err("HTTP 503".into());
            }
            Ok(if url.contains(&format!("year={this}")) { "0".repeat(days_in_year(this)) } else { "error".into() })
        });
        let shared = Arc::new(Mutex::new(Shared::default()));
        let hcache = dir.join("holidays-cache.json");
        let tx = spawn_with(egui::Context::default(), shared.clone(), vec!["ru".into()], cache.clone(), hcache.clone(), fetch.clone(), Duration::ZERO);
        assert!(wait_for(&shared, |s| s.codes.contains_key(&format!("ru-{this}"))));
        assert!(wait_for(&shared, |_| cache.exists()), "кэш записан");
        assert!(shared.lock().unwrap().error.is_empty(), "следующий год ещё не опубликован — не ошибка");
        // свежие данные повторно не запрашиваются
        let before = calls.lock().unwrap().len();
        tx.send(vec!["ru".into()]).unwrap();
        tx.send(vec![]).unwrap();
        tx.send(vec!["by".into()]).unwrap();
        assert!(wait_for(&shared, |s| s.error == "HTTP 503"));
        assert_eq!(calls.lock().unwrap().iter().skip(before).filter(|u| u.contains("cc=ru") && u.contains(&format!("year={this}"))).count(), 0);
        drop(tx);
        // новый запуск берёт ответы из кэша
        let shared2 = Arc::new(Mutex::new(Shared::default()));
        drop(spawn_with(egui::Context::default(), shared2.clone(), vec![], cache, hcache, fetch, Duration::from_secs(3600)));
        assert!(shared2.lock().unwrap().codes.contains_key(&format!("ru-{this}")));
    }

    #[test]
    fn program_loader_starts_and_stops() {
        drop(spawn(egui::Context::default(), Arc::new(Mutex::new(Shared::default())), vec![]));
    }

    const NAGER_DE: &str = r#"[
        {"date":"2026-01-01","localName":"Neujahr","name":"New Year's Day","countryCode":"DE","global":true,"types":["Public"]},
        {"date":"2026-11-01","localName":"Allerheiligen","name":"All Saints' Day","countryCode":"DE","global":false,"counties":["DE-BW"],"types":["Public"]},
        {"date":"2026-10-03","localName":"Tag der Deutschen Einheit","name":"German Unity Day","countryCode":"DE","global":true,"types":["Public"]},
        {"date":"2026-12-24","name":"Christmas Eve","global":true,"types":["Optional"]},
        {"date":"не дата","name":"x"},
        {"date":"2026-05-01","name":"  "}
    ]"#;

    #[test]
    fn nager_answer_becomes_holidays_and_regional_ones_are_only_notable() {
        let list = parse_nager(NAGER_DE).unwrap();
        assert_eq!(list.len(), 4, "запись без даты или без названия пропускается");
        assert_eq!(list[0], (d(2026, 1, 1), "New Year's Day".to_string(), true));
        assert!(!list[1].2, "региональный праздник — не выходной для всей страны");
        assert!(!list[3].2, "необязательный — не выходной");
        assert_eq!(parse_nager("{}"), None);
        assert_eq!(nager_answer(Ok(String::new())), Nager::NoData, "204 — пустой ответ");
        assert_eq!(nager_answer(Err("HTTP 404".into())), Nager::NoData);
        assert_eq!(nager_answer(Err("HTTP 400".into())), Nager::NoData);
        assert_eq!(nager_answer(Err("HTTP 503".into())), Nager::Error("HTTP 503".into()));
        assert_eq!(nager_answer(Ok("<html>".into())), Nager::Error("неожиданный ответ сервиса".into()));
        assert!(matches!(nager_answer(Ok(NAGER_DE.into())), Nager::Holidays(l) if l.len() == 4));
    }

    #[test]
    fn several_countries_are_shown_together() {
        let mut shared = Shared::default();
        shared.holidays.insert("de-2026".into(), (parse_nager(NAGER_DE).unwrap(), 0));
        let ru = classify_year(2026, "ru", None, true);
        // одна страна — подпись без кода, на языке интерфейса
        let one = merge(&["ru".into()], 2026..=2026, &shared, true, true);
        assert_eq!(one[&d(2026, 6, 12)], DayMark { kind: DayKind::Holiday, label: crate::i18n::translate("День России", true) });
        assert_eq!(one.len(), ru.len());
        // вместе: 1 января — у обеих, подписи через «;»; 3 октября — только Германия
        let both = merge(&["ru".into(), "de".into()], 2026..=2026, &shared, true, false);
        assert_eq!(both[&d(2026, 1, 1)].label, "RU: Новогодние каникулы; DE: New Year's Day");
        assert_eq!(both[&d(2026, 10, 3)], DayMark { kind: DayKind::Holiday, label: "DE: German Unity Day".into() });
        assert_eq!(both[&d(2026, 11, 1)].kind, DayKind::Short, "региональный — как памятная дата");
        // без сокращённых и памятных дней региональный праздник не показывается
        let plain = merge(&["de".into()], 2026..=2026, &shared, false, false);
        assert!(!plain.contains_key(&d(2026, 11, 1)) && plain.contains_key(&d(2026, 10, 3)));
        // страны без данных и пустой список — ничего
        assert!(merge(&["fr".into()], 2026..=2026, &shared, true, false).is_empty());
        assert!(merge(&[], 2026..=2026, &shared, true, false).is_empty());
        // самый нерабочий вид дня побеждает: рабочая суббота в России, праздник в Германии
        let mut codes_patch = codes(2026, "ru", &[(10, 3, b'0')]);
        shared.codes.insert("ru-2026".into(), (std::mem::take(&mut codes_patch), 0));
        let both = merge(&["ru".into(), "de".into()], 2026..=2026, &shared, true, false);
        assert_eq!(both[&d(2026, 10, 3)].kind, DayKind::Holiday);
    }

    #[test]
    fn nager_entries_without_a_date_or_name_are_skipped() {
        let body = r#"[{"name":"x"},{"date":5,"name":"x"},{"date":"2026-01-01"},{"date":"2026-01-01","name":5},{"date":"2026-01-02","localName":"Local"}]"#;
        assert_eq!(parse_nager(body).unwrap(), vec![(d(2026, 1, 2), "Local".to_string(), true)]);
    }

    #[test]
    fn duplicate_nager_days_are_shown_once_and_a_day_off_beats_a_short_day() {
        // перенесённый выходной в России (понедельник 2 ноября) и дважды присланный региональный праздник в Германии
        let mut shared = Shared::default();
        shared.codes.insert("ru-2026".into(), (codes(2026, "ru", &[(11, 2, b'1')]), 0));
        let regional = (d(2026, 11, 2), "All Souls' Day".to_string(), false);
        shared.holidays.insert("de-2026".into(), (vec![regional.clone(), regional], 0));
        let both = merge(&["ru".into(), "de".into()], 2026..=2026, &shared, true, false);
        assert_eq!(both[&d(2026, 11, 2)], DayMark { kind: DayKind::DayOff, label: "RU: Перенесённый выходной; DE: All Souls' Day".into() });
        let de = merge(&["de".into()], 2026..=2026, &shared, true, false);
        assert_eq!(de[&d(2026, 11, 2)].label, "All Souls' Day");
    }

    #[test]
    fn background_loader_saves_holidays_of_other_countries() {
        let dir = crate::config::test_dir("production-nager-loop");
        let this = chrono::Utc::now().year();
        let fetch: crate::calsync::Fetch = Arc::new(move |_: &str| Ok(NAGER_DE.replace("2026", &this.to_string())));
        let shared = Arc::new(Mutex::new(Shared::default()));
        let hcache = dir.join("holidays-cache.json");
        let tx = spawn_with(egui::Context::default(), shared.clone(), vec!["de".into()], dir.join("production-cache.json"), hcache.clone(), fetch, Duration::ZERO);
        assert!(wait_for(&shared, |_| hcache.exists()), "праздники записаны в кэш");
        assert!(load_holidays(&hcache).contains_key(&format!("de-{this}")));
        drop(tx);
    }

    #[test]
    fn country_names_and_codes() {
        assert_eq!(COUNTRIES.len(), 195);
        assert!(known("ru") && known("de") && !known("xx"));
        assert_eq!((country_name("de", false), country_name("de", true)), ("Германия", "Germany"));
        assert_eq!(country_name("xx", true), "xx");
        assert_eq!(nager_url("de", 2026), "https://date.nager.at/api/v3/PublicHolidays/2026/DE");
    }

    #[test]
    fn holidays_cache_survives_a_restart() {
        let dir = crate::config::test_dir("holidays-cache");
        let path = dir.join("holidays-cache.json");
        let mut map = HashMap::new();
        map.insert("de-2026".to_string(), (parse_nager(NAGER_DE).unwrap(), 1_700_000_000));
        save_holidays(&path, &map);
        assert_eq!(load_holidays(&path), map);
        assert!(load_holidays(&dir.join("missing.json")).is_empty());
        std::fs::write(&path, r#"{"de-2026":{"fetchedAt":1},"fr-2026":{"days":5}}"#).unwrap();
        assert!(load_holidays(&path).is_empty());
        std::fs::write(&path, "{ not json").unwrap();
        assert!(load_holidays(&path).is_empty());
    }

    #[test]
    fn loader_uses_nager_for_other_countries_and_remembers_missing_ones() {
        let this = chrono::Utc::now().year();
        let calls = Arc::new(Mutex::new(Vec::<String>::new()));
        let log = calls.clone();
        let fetch: crate::calsync::Fetch = Arc::new(move |url: &str| {
            log.lock().unwrap().push(url.to_string());
            if url.ends_with("/VA") {
                Err("HTTP 404".into())
            } else if url.ends_with("/FR") {
                Err("HTTP 503".into())
            } else {
                Ok(NAGER_DE.replace("2026", &this.to_string()))
            }
        });
        let shared = Mutex::new(Shared::default());
        let now = chrono::Utc::now();
        let (codes, holidays, error) = sync_all(&["de".into(), "va".into(), "fr".into()], &shared, &fetch, now);
        assert!(!codes && holidays);
        assert_eq!(error, "HTTP 503");
        let s = shared.lock().unwrap();
        assert!(s.holidays.contains_key(&format!("de-{this}")) && s.holidays.contains_key(&format!("de-{}", this + 1)));
        assert!(s.no_data.contains("va") && !s.no_data.contains("fr"));
        drop(s);
        // свежее и «нет данных» повторно не запрашиваются
        let before = calls.lock().unwrap().len();
        sync_all(&["de".into(), "va".into()], &shared, &fetch, now);
        assert_eq!(calls.lock().unwrap().len(), before);
        // следующего года у сервиса нет — страна не помечается как «нет данных»
        let shared = Mutex::new(Shared::default());
        let next_missing: crate::calsync::Fetch = Arc::new(move |url: &str| if url.contains(&(this + 1).to_string()) { Err("HTTP 404".into()) } else { Ok("[]".into()) });
        let (_, holidays, error) = sync_all(&["de".into()], &shared, &next_missing, now);
        assert!(holidays && error.is_empty());
        assert!(shared.lock().unwrap().no_data.is_empty());
    }
}
