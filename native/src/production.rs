//! Производственный календарь. Какие дни нерабочие, перенесённые или сокращённые — берётся с isdayoff.ru
//! (переносы утверждаются каждый год, «вшить» их нельзя). Ответ `/api/getdata?year=YYYY&cc=ru&pre=1` — строка из
//! 365/366 цифр, по одной на день года: 0 — рабочий, 1 — нерабочий, 2 — сокращённый предпраздничный.
//! Здесь хранятся только названия государственных праздников — они закреплены законом.
use chrono::{Datelike, NaiveDate, Weekday};
use std::collections::{BTreeMap, HashMap};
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

pub type Special = BTreeMap<NaiveDate, DayInfo>;

pub const COUNTRIES: [(&str, &str); 4] = [("ru", "Россия"), ("by", "Беларусь"), ("kz", "Казахстан"), ("uz", "Узбекистан")];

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
pub fn classify_year(year: i32, country: &str, codes: Option<&str>, show_shortened: bool) -> Special {
    let names = holidays(country);
    let codes = codes.filter(|c| valid_codes(c, year)).map(str::as_bytes);
    let mut out = Special::new();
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

/// Ответы сервиса по ключу «страна-год» и время загрузки (секунды Unix).
#[derive(Default)]
pub struct Shared {
    pub codes: HashMap<String, (String, i64)>,
    pub version: u64,
    pub error: String,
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

/// Фоновый поток: загружает текущий и следующий год выбранной страны, раз в неделю обновляет.
/// В канал приходит код страны (пустая строка — календарь выключен).
pub fn spawn(ctx: egui::Context, shared: Arc<Mutex<Shared>>, country: String) -> Sender<String> {
    spawn_with(ctx, shared, country, cache_path(), Arc::new(crate::calsync::fetch), Duration::from_secs(5))
}

/// Когда спрашивать снова: после удачи — через 6 ч, после ошибки (нет сети при старте) — через 20 минут,
/// а не через 6 часов, как раньше: иначе праздники полдня не появлялись.
fn retry_after(error: &str) -> Duration {
    Duration::from_secs(if error.is_empty() { 6 * 3600 } else { 20 * 60 })
}

fn spawn_with(ctx: egui::Context, shared: Arc<Mutex<Shared>>, mut country: String, cache: std::path::PathBuf, fetch: crate::calsync::Fetch, first: Duration) -> Sender<String> {
    let (tx, rx) = channel::<String>();
    {
        let mut s = shared.lock().unwrap();
        s.codes = load_cache(&cache);
        s.version += 1;
    }
    std::thread::spawn(move || {
        let mut wait = first;
        loop {
            match rx.recv_timeout(wait) {
                Ok(c) => country = c,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            wait = Duration::from_secs(6 * 3600);
            if country.is_empty() {
                continue;
            }
            let now = chrono::Utc::now();
            let mut changed = false;
            let mut error = String::new();
            for year in [now.year(), now.year() + 1] {
                let key = format!("{country}-{year}");
                let fresh = shared.lock().unwrap().codes.get(&key).is_some_and(|(_, at)| now.timestamp() - at < WEEK);
                if fresh {
                    continue;
                }
                let answer = fetch(&format!("https://isdayoff.ru/api/getdata?year={year}&cc={country}&pre=1"));
                match take_answer(answer, year, now.year()) {
                    Ok(Some(codes)) => {
                        shared.lock().unwrap().codes.insert(key, (codes, now.timestamp()));
                        changed = true;
                    }
                    Ok(None) => {}
                    Err(e) => error = e,
                }
            }
            wait = retry_after(&error);
            let mut s = shared.lock().unwrap();
            if changed {
                save_cache(&cache, &s.codes);
            }
            if changed || s.error != error {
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
        let tx = spawn_with(egui::Context::default(), shared.clone(), "ru".into(), cache.clone(), fetch.clone(), Duration::ZERO);
        assert!(wait_for(&shared, |s| s.codes.contains_key(&format!("ru-{this}"))));
        assert!(wait_for(&shared, |_| cache.exists()), "кэш записан");
        assert!(shared.lock().unwrap().error.is_empty(), "следующий год ещё не опубликован — не ошибка");
        // свежие данные повторно не запрашиваются
        let before = calls.lock().unwrap().len();
        tx.send("ru".into()).unwrap();
        tx.send(String::new()).unwrap();
        tx.send("by".into()).unwrap();
        assert!(wait_for(&shared, |s| s.error == "HTTP 503"));
        assert_eq!(calls.lock().unwrap().iter().skip(before).filter(|u| u.contains("cc=ru") && u.contains(&format!("year={this}"))).count(), 0);
        drop(tx);
        // новый запуск берёт ответы из кэша
        let shared2 = Arc::new(Mutex::new(Shared::default()));
        drop(spawn_with(egui::Context::default(), shared2.clone(), String::new(), cache, fetch, Duration::from_secs(3600)));
        assert!(shared2.lock().unwrap().codes.contains_key(&format!("ru-{this}")));
    }

    #[test]
    fn program_loader_starts_and_stops() {
        drop(spawn(egui::Context::default(), Arc::new(Mutex::new(Shared::default())), String::new()));
    }
}
