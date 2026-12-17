//! Внешние календари по секретной ссылке .ics (Google, Outlook, Яндекс, iCloud): загрузка в фоновом потоке,
//! разбор, кэш на диске (`events-cache.json`: после запуска события видны сразу, до первой синхронизации и без
//! сети). События только для чтения. CalDAV по паролю приложения в эту версию пока не перенесён.
use crate::agenda::ExtEvent;
use crate::config::CalendarSource;
use crate::ics;
use chrono::{Duration as ChronoDuration, NaiveDateTime};
use std::collections::HashMap;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Состояние источника для строки в настройках.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SourceStatus {
    pub count: usize,
    /// Время последней удачной загрузки (местное) и текст ошибки последней попытки
    pub synced: Option<NaiveDateTime>,
    pub error: String,
    pub loading: bool,
}

#[derive(Default)]
pub struct Shared {
    /// События по источникам
    pub events: HashMap<String, Vec<ExtEvent>>,
    pub status: HashMap<String, SourceStatus>,
    /// Счётчик изменений — чтобы окна знали, что список событий обновился
    pub version: u64,
}

pub enum Cmd {
    Config(Vec<CalendarSource>, u64),
    Refresh,
}

fn agent() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| {
        let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
        ureq::Agent::config_builder()
            .user_agent(concat!("WindowsTimeWidget/", env!("CARGO_PKG_VERSION")))
            .timeout_connect(Some(Duration::from_secs(8)))
            .timeout_global(Some(Duration::from_secs(25)))
            .http_status_as_error(false)
            .tls_config(tls)
            .build()
            .into()
    })
}

/// Загрузка текста календаря. Только https: ссылка секретная, по открытому каналу её не отправляем.
pub fn fetch(url: &str) -> Result<String, String> {
    let url = ics::normalize_url(url);
    if !url.starts_with("https://") {
        return Err("нужна ссылка https://".into());
    }
    read_body(agent().get(&url).call().map_err(|e| e.to_string())?)
}

/// Ответ сервера → текст: не 2xx — ошибка с кодом, тело не больше 16 МБ.
fn read_body(mut resp: ureq::http::Response<ureq::Body>) -> Result<String, String> {
    let code = resp.status().as_u16();
    if !(200..300).contains(&code) {
        return Err(format!("HTTP {code}"));
    }
    resp.body_mut().with_config().limit(16 * 1024 * 1024).read_to_string().map_err(|e| e.to_string())
}

const STAMP: &str = "%Y-%m-%dT%H:%M:%S";

/// События источников → текст кэша. Ключ — id источника; ссылка хранится, чтобы не показать события
/// прежнего календаря, если её заменили.
pub fn cache_to_json(sources: &[CalendarSource], shared: &Shared) -> String {
    let mut map = serde_json::Map::new();
    for src in sources {
        let Some(events) = shared.events.get(&src.id) else { continue };
        let list: Vec<serde_json::Value> = events
            .iter()
            .map(|e| serde_json::json!({ "id": e.id, "title": e.title, "start": e.start.format(STAMP).to_string(), "end": e.end.format(STAMP).to_string(), "allDay": e.all_day, "description": e.description, "location": e.location, "url": e.url }))
            .collect();
        let synced = shared.status.get(&src.id).and_then(|s| s.synced).map(|t| t.format(STAMP).to_string());
        map.insert(src.id.clone(), serde_json::json!({ "url": src.url, "synced": synced, "events": list }));
    }
    serde_json::Value::Object(map).to_string()
}

/// Текст кэша → события включённых источников с той же ссылкой. Испорченные записи пропускаются.
pub fn cache_from_json(text: &str, sources: &[CalendarSource]) -> Vec<(String, Option<NaiveDateTime>, Vec<ExtEvent>)> {
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str(text) else { return vec![] };
    let time = |v: &serde_json::Value| v.as_str().and_then(|s| NaiveDateTime::parse_from_str(s, STAMP).ok());
    let text_of = |v: &serde_json::Value, key: &str| v.get(key).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let mut out = vec![];
    for src in sources.iter().filter(|s| s.enabled) {
        let Some(entry) = map.get(&src.id) else { continue };
        if entry.get("url").and_then(|u| u.as_str()) != Some(src.url.as_str()) {
            continue;
        }
        let events = entry
            .get("events")
            .and_then(|e| e.as_array())
            .map(|list| {
                list.iter()
                    .filter_map(|e| {
                        Some(ExtEvent { id: text_of(e, "id"), source_id: src.id.clone(), title: text_of(e, "title"), start: time(e.get("start")?)?, end: time(e.get("end")?)?, all_day: e.get("allDay").and_then(|b| b.as_bool()).unwrap_or(false), description: text_of(e, "description"), location: text_of(e, "location"), url: text_of(e, "url") })
                    })
                    .collect()
            })
            .unwrap_or_default();
        out.push((src.id.clone(), entry.get("synced").and_then(time), events));
    }
    out
}

fn cache_path() -> std::path::PathBuf {
    crate::config::data_dir().join("events-cache.json")
}

/// Окно, в котором разворачиваются события: месяц назад и чуть больше года вперёд.
fn window(now: NaiveDateTime) -> (NaiveDateTime, NaiveDateTime) {
    (now - ChronoDuration::days(31), now + ChronoDuration::days(400))
}

fn out_zone() -> chrono_tz::Tz {
    crate::timecore::system_zone().parse().unwrap_or(chrono_tz::UTC)
}

/// Загрузчик текста по ссылке: в программе — `fetch`, в тестах — подставной.
pub type Fetch = Arc<dyn Fn(&str) -> Result<String, String> + Send + Sync>;

fn sync_one(src: &CalendarSource, shared: &Arc<Mutex<Shared>>, ctx: &egui::Context, fetch: &Fetch) {
    {
        let mut s = shared.lock().unwrap();
        s.status.entry(src.id.clone()).or_default().loading = true;
    }
    ctx.request_repaint();
    let now = chrono::Local::now().naive_local();
    let (from, to) = window(now);
    let result = fetch(&src.url).and_then(|text| {
        if !ics::valid_calendar(&text) {
            return Err("Ответ не содержит корректного календаря iCalendar".into());
        }
        Ok(ics::parse_ics(&text, &src.id, from, to, out_zone()))
    });
    apply_result(&mut shared.lock().unwrap(), &src.id, result, now);
    ctx.request_repaint();
}

/// Итог загрузки источника `id` → общее состояние.
fn apply_result(s: &mut Shared, id: &str, result: Result<Vec<ExtEvent>, String>, now: NaiveDateTime) {
    let st = s.status.entry(id.to_string()).or_default();
    st.loading = false;
    match result {
        Ok(events) => {
            st.count = events.len();
            st.synced = Some(now);
            st.error.clear();
            s.events.insert(id.to_string(), events);
        }
        // при ошибке остаются события прошлой удачной загрузки
        Err(e) => st.error = e,
    }
    s.version += 1;
}

/// Новый список источников из настроек: события удалённых, выключенных и со сменённой ссылкой убираются сразу.
/// `true` — появился включённый источник или сменилась ссылка: пора загружать.
fn apply_sources(s: &mut Shared, old: &[CalendarSource], list: &[CalendarSource]) -> bool {
    let keep: Vec<&str> = list.iter().filter(|x| x.enabled).map(|x| x.id.as_str()).collect();
    // ссылку заменили — события старой ссылки чужие, даже если новая не загрузится
    let relinked: Vec<&str> = list.iter().filter(|n| old.iter().any(|o| o.id == n.id && o.url != n.url)).map(|n| n.id.as_str()).collect();
    s.events.retain(|id, _| keep.contains(&id.as_str()) && !relinked.contains(&id.as_str()));
    s.status.retain(|id, _| list.iter().any(|x| x.id == *id));
    for id in &relinked {
        if let Some(st) = s.status.get_mut(*id) {
            *st = SourceStatus::default();
        }
    }
    s.version += 1;
    list.iter().filter(|n| n.enabled).any(|n| !old.iter().any(|o| o.id == n.id && o.url == n.url && o.enabled))
}

/// Фоновый поток: синхронизация по таймеру, при смене списка источников и по команде «сейчас».
pub fn spawn(ctx: egui::Context, shared: Arc<Mutex<Shared>>, sources: Vec<CalendarSource>, minutes: u64) -> Sender<Cmd> {
    spawn_with(ctx, shared, sources, minutes, cache_path(), Arc::new(fetch), Duration::from_secs(3))
}

fn spawn_with(ctx: egui::Context, shared: Arc<Mutex<Shared>>, mut sources: Vec<CalendarSource>, mut minutes: u64, cache: std::path::PathBuf, fetch: Fetch, first: Duration) -> Sender<Cmd> {
    let (tx, rx) = channel::<Cmd>();
    // события прошлой синхронизации — сразу, до первой загрузки
    if let Ok(text) = std::fs::read_to_string(&cache) {
        let mut s = shared.lock().unwrap();
        for (id, synced, events) in cache_from_json(&text, &sources) {
            s.status.insert(id.clone(), SourceStatus { count: events.len(), synced, ..Default::default() });
            s.events.insert(id, events);
        }
        s.version += 1;
    }
    std::thread::spawn(move || {
        let mut next = Instant::now() + first;
        loop {
            match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
                Ok(Cmd::Config(list, mins)) => {
                    let changed = apply_sources(&mut shared.lock().unwrap(), &sources, &list);
                    sources = list;
                    minutes = mins;
                    ctx.request_repaint();
                    if !changed {
                        continue;
                    }
                }
                Ok(Cmd::Refresh) => {}
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            for src in sources.iter().filter(|s| s.enabled && !s.url.trim().is_empty()) {
                sync_one(src, &shared, &ctx, &fetch);
            }
            let text = cache_to_json(&sources, &shared.lock().unwrap());
            crate::config::write_atomic(&cache, &text);
            next = Instant::now() + Duration::from_secs(minutes.clamp(5, 24 * 60) * 60);
        }
    });
    tx
}

/// Все события включённых источников одним списком.
pub fn all_events(shared: &Arc<Mutex<Shared>>) -> Vec<ExtEvent> {
    let s = shared.lock().unwrap();
    let mut out: Vec<ExtEvent> = s.events.values().flatten().cloned().collect();
    out.sort_by_key(|e| e.start);
    out
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn cache_keeps_events_between_runs() {
        let at = |h: u32| chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap().and_hms_opt(h, 30, 0).unwrap();
        let src = |id: &str, url: &str, enabled: bool| CalendarSource { id: id.into(), url: url.into(), enabled, ..Default::default() };
        let sources = vec![src("a", "https://example.com/a.ics", true), src("b", "https://example.com/b.ics", true)];
        let mut shared = Shared::default();
        let ev = ExtEvent { id: "1".into(), source_id: "a".into(), title: "Созвон «Ёлка»".into(), start: at(10), end: at(11), all_day: false, description: "строка\nвторая".into(), location: "Zoom".into(), url: "https://zoom.us/j/1".into() };
        shared.events.insert("a".into(), vec![ev.clone()]);
        shared.status.insert("a".into(), SourceStatus { count: 1, synced: Some(at(9)), ..Default::default() });
        let text = cache_to_json(&sources, &shared);
        let back = cache_from_json(&text, &sources);
        assert_eq!(back, vec![("a".to_string(), Some(at(9)), vec![ev])], "источник без событий в кэш не попадает");
        // ссылку заменили или источник выключили — старые события не показываем
        assert!(cache_from_json(&text, &[src("a", "https://example.com/other.ics", true)]).is_empty());
        assert!(cache_from_json(&text, &[src("a", "https://example.com/a.ics", false)]).is_empty());
        assert!(cache_from_json("не json", &sources).is_empty());
        // запись с испорченным временем пропускается, остальное читается
        let broken = text.replace("2026-12-01T11:30:00", "когда-нибудь");
        assert_eq!(cache_from_json(&broken, &sources)[0].2.len(), 0);
        // без начала, с испорченным началом, без конца — тоже пропускаются
        let partial = r#"{"a":{"url":"https://example.com/a.ics","events":[
            {"id":"1","end":"2026-12-01T11:30:00"},
            {"id":"2","start":"вчера","end":"2026-12-01T11:30:00"},
            {"id":"3","start":"2026-12-01T10:30:00"},
            {"id":"4","start":"2026-12-01T10:30:00","end":"2026-12-01T11:30:00"}]}}"#;
        let back = cache_from_json(partial, &sources);
        assert_eq!(back[0].2.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["4"]);
    }

    #[test]
    fn only_https_links_are_fetched() {
        assert!(fetch("http://example.com/a.ics").is_err());
        assert!(fetch("file:///c:/secret.ics").is_err());
        assert!(fetch("просто текст").is_err());
    }

    #[test]
    fn expansion_window_covers_last_month_and_next_year() {
        let now = chrono::NaiveDate::from_ymd_opt(2026, 11, 30).unwrap().and_hms_opt(12, 0, 0).unwrap();
        let (from, to) = window(now);
        assert_eq!((now - from).num_days(), 31);
        assert_eq!((to - now).num_days(), 400);
    }

    fn src(id: &str, url: &str, enabled: bool) -> CalendarSource {
        CalendarSource { id: id.into(), url: url.into(), enabled, ..Default::default() }
    }

    fn event(id: &str, source: &str) -> ExtEvent {
        let at = chrono::NaiveDate::from_ymd_opt(2026, 12, 3).unwrap().and_hms_opt(10, 0, 0).unwrap();
        ExtEvent { id: id.into(), source_id: source.into(), title: "Событие".into(), start: at, end: at, all_day: false, description: String::new(), location: String::new(), url: String::new() }
    }

    #[test]
    fn failed_download_keeps_previous_events_and_shows_the_error() {
        let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 3).unwrap().and_hms_opt(9, 0, 0).unwrap();
        let mut s = Shared::default();
        s.status.entry("a".into()).or_default().loading = true;
        apply_result(&mut s, "a", Ok(vec![event("1", "a"), event("2", "a")]), now);
        let st = &s.status["a"];
        assert_eq!((st.count, st.synced, st.loading, st.error.as_str()), (2, Some(now), false, ""));
        let v = s.version;
        apply_result(&mut s, "a", Err("HTTP 404".into()), now + ChronoDuration::hours(1));
        assert_eq!(s.events["a"].len(), 2, "события прошлой загрузки остались");
        assert_eq!((s.status["a"].error.as_str(), s.status["a"].synced), ("HTTP 404", Some(now)));
        assert!(s.version > v, "окна узнают об ошибке");
        apply_result(&mut s, "a", Ok(vec![]), now);
        assert!(s.status["a"].error.is_empty(), "удачная загрузка стирает ошибку");
    }

    #[test]
    fn new_source_list_drops_removed_and_disabled_at_once() {
        let old = vec![src("a", "https://x/a.ics", true), src("b", "https://x/b.ics", true), src("c", "https://x/c.ics", true)];
        let mut s = Shared::default();
        for id in ["a", "b", "c"] {
            s.events.insert(id.into(), vec![event("1", id)]);
            s.status.insert(id.into(), SourceStatus::default());
        }
        // b выключен, c удалён
        let list = vec![src("a", "https://x/a.ics", true), src("b", "https://x/b.ics", false)];
        assert!(!apply_sources(&mut s, &old, &list), "новых ссылок нет — загружать незачем");
        let mut ids: Vec<&String> = s.events.keys().collect();
        ids.sort();
        assert_eq!(ids, vec!["a"]);
        assert!(s.status.contains_key("b") && !s.status.contains_key("c"), "выключенный остаётся в списке состояний");
    }

    #[test]
    fn new_enabled_source_or_changed_link_starts_a_download() {
        let old = vec![src("a", "https://x/a.ics", true), src("b", "https://x/b.ics", false)];
        let mut s = Shared::default();
        assert!(apply_sources(&mut s, &old, &[src("a", "https://x/new.ics", true)]), "сменилась ссылка");
        assert!(apply_sources(&mut s, &old, &[src("a", "https://x/a.ics", true), src("b", "https://x/b.ics", true)]), "включили источник");
        assert!(apply_sources(&mut s, &old, &[src("a", "https://x/a.ics", true), src("n", "https://x/n.ics", true)]), "добавили источник");
        assert!(!apply_sources(&mut s, &old, &[src("a", "https://x/a.ics", true), src("n", "https://x/n.ics", false)]), "добавили выключенный");
    }

    #[test]
    fn changed_link_drops_old_events_even_if_the_new_one_fails() {
        let now = chrono::NaiveDate::from_ymd_opt(2026, 12, 3).unwrap().and_hms_opt(9, 0, 0).unwrap();
        let old = vec![src("a", "https://x/a.ics", true), src("b", "https://x/b.ics", true)];
        let mut s = Shared::default();
        for id in ["a", "b"] {
            apply_result(&mut s, id, Ok(vec![event("1", id)]), now);
        }
        assert!(apply_sources(&mut s, &old, &[src("a", "https://x/typo.ics", true), src("b", "https://x/b.ics", true)]));
        assert!(!s.events.contains_key("a"), "события старой ссылки не показываются под новой");
        assert_eq!((s.status["a"].count, s.status["a"].synced), (0, None));
        assert_eq!(s.events["b"].len(), 1, "остальные источники не трогаются");
        apply_result(&mut s, "a", Err("HTTP 404".into()), now);
        assert!(!s.events.contains_key("a"), "ошибка новой ссылки не возвращает старые события");
    }

    /// Дождаться условия (до 10 с).
    fn wait_for(shared: &Arc<Mutex<Shared>>, ok: impl Fn(&Shared) -> bool) -> bool {
        (0..500).any(|_| ok(&shared.lock().unwrap()) || { std::thread::sleep(Duration::from_millis(20)); false })
    }

    #[test]
    fn all_sources_in_one_list_sorted_by_start() {
        let at = |h: u32| chrono::NaiveDate::from_ymd_opt(2026, 12, 3).unwrap().and_hms_opt(h, 0, 0).unwrap();
        let mut s = Shared::default();
        s.events.insert("a".into(), vec![ExtEvent { start: at(12), ..event("1", "a") }]);
        s.events.insert("b".into(), vec![ExtEvent { start: at(9), ..event("2", "b") }]);
        let all = all_events(&Arc::new(Mutex::new(s)));
        assert_eq!(all.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["2", "1"]);
    }

    const ICS: &str = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:1\r\nDTSTART:20991201T100000Z\r\nSUMMARY:Далеко\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn background_sync_loads_saves_cache_and_follows_settings() {
        let dir = crate::config::test_dir("calsync-loop");
        let cache = dir.join("events-cache.json");
        let calls = Arc::new(Mutex::new(Vec::<String>::new()));
        let log = calls.clone();
        let fetch: Fetch = Arc::new(move |url: &str| {
            log.lock().unwrap().push(url.to_string());
            if url.contains("bad") { Err("HTTP 500".into()) } else { Ok(ICS.into()) }
        });
        let shared = Arc::new(Mutex::new(Shared::default()));
        let a = src("a", "https://x/a.ics", true);
        let tx = spawn_with(egui::Context::default(), shared.clone(), vec![a.clone()], 60, cache.clone(), fetch.clone(), Duration::ZERO);
        assert!(wait_for(&shared, |s| s.status.get("a").is_some_and(|st| st.synced.is_some())), "первая загрузка сразу");
        assert!(wait_for(&shared, |_| cache.exists()), "кэш записан");
        // список не изменился — повторной загрузки нет; «Обновить» — есть
        tx.send(Cmd::Config(vec![a.clone()], 60)).unwrap();
        tx.send(Cmd::Refresh).unwrap();
        assert!(wait_for(&shared, |_| calls.lock().unwrap().len() == 2));
        // новый источник с ошибкой — загрузка сразу, ошибка видна
        tx.send(Cmd::Config(vec![a.clone(), src("b", "https://x/bad.ics", true)], 60)).unwrap();
        assert!(wait_for(&shared, |s| s.status.get("b").is_some_and(|st| st.error == "HTTP 500")));
        drop(tx);
        // следующий запуск: события из кэша видны до первой загрузки
        let shared2 = Arc::new(Mutex::new(Shared::default()));
        let tx2 = spawn_with(egui::Context::default(), shared2.clone(), vec![a], 60, cache, fetch, Duration::from_secs(3600));
        assert_eq!(shared2.lock().unwrap().status["a"].count, 0, "событие 2099 года вне окна, но запись источника из кэша есть");
        drop(tx2);
    }

    #[test]
    fn server_answers_are_read_or_reported() {
        let resp = |code: u16, body: &str| ureq::http::Response::builder().status(code).body(ureq::Body::builder().data(body.to_string())).unwrap();
        assert_eq!(read_body(resp(200, "BEGIN:VCALENDAR")), Ok("BEGIN:VCALENDAR".into()));
        assert_eq!(read_body(resp(404, "нет")), Err("HTTP 404".into()));
        // сервер не отвечает — ошибка, а не зависание и не паника
        assert!(fetch("https://127.0.0.1:1/a.ics").is_err());
    }

    #[test]
    fn program_sync_thread_starts_and_stops() {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let tx = spawn(egui::Context::default(), shared, vec![], 60);
        drop(tx);
    }

    #[test]
    fn body_in_a_broken_encoding_is_an_error() {
        let resp = ureq::http::Response::builder().status(200).body(ureq::Body::builder().data(vec![0xFF, 0xFE, 0xFD])).unwrap();
        assert!(read_body(resp).is_err());
    }

    fn synced_counts_and_error(body: &'static str) -> (usize, usize, bool) {
        let source = src("a", "https://example.com/calendar.ics", true);
        let mut s = Shared::default();
        apply_result(
            &mut s,
            "a",
            Ok(vec![event("demo", "a")]),
            chrono::Local::now().naive_local(),
        );
        let shared = Arc::new(Mutex::new(s));
        let fetch: Fetch = Arc::new(move |_| {
            read_body(
                ureq::http::Response::builder()
                    .status(200)
                    .body(ureq::Body::builder().data(body.to_string()))
                    .unwrap(),
            )
        });
        sync_one(&source, &shared, &egui::Context::default(), &fetch);
        let s = shared.lock().unwrap();
        let sources = vec![source];
        let disk = cache_from_json(&cache_to_json(&sources, &s), &sources);
        (s.events["a"].len(), disk[0].2.len(), !s.status["a"].error.is_empty())
    }
    #[test]
    fn html_response_keeps_cache() {
        assert_eq!(
            synced_counts_and_error("<html><body>Calendar unavailable</body></html>"),
            (1, 1, true)
        );
    }
    #[test]
    fn truncated_calendar_keeps_cache() {
        assert_eq!(synced_counts_and_error("BEGIN:VCALENDAR\nBEGIN:VEVENT\nEND:VCALENDAR"), (1, 1, true));
        assert_eq!(synced_counts_and_error("BEGIN:VCALENDAR\nVERSION:2.0"), (1, 1, true));
        assert!(ics::valid_calendar("\u{feff}BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:test\r\n folded\r\nEND:VEVENT\r\nEND:VCALENDAR"));
    }

    #[test]
    fn valid_empty_calendar_clears_cache() {
        assert_eq!(
            synced_counts_and_error("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Review//EN\r\nEND:VCALENDAR\r\n"),
            (0, 0, false)
        );
    }
}
