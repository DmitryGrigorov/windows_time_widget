//! Проверка новой версии: только уведомление, ничего не скачивается и не устанавливается. Раз в шесть часов
//! спрашивается последний выпуск на GitHub и сравнивается с версией программы. Телеметрии нет.
use std::sync::{Arc, Mutex};
use std::time::Duration;

const API: &str = "https://api.github.com/repos/DmitryGrigorov/windows_time_widget/releases/latest";
pub const RELEASES: &str = "https://github.com/DmitryGrigorov/windows_time_widget/releases";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub checking: bool,
    /// Последняя версия на GitHub ('' — ещё не проверяли)
    pub latest: String,
    pub newer: bool,
    pub url: String,
    pub error: String,
}

/// Числа версии: «v2.0.0-alpha.3» → [2, 0, 0] (метка предварительного выпуска не учитывается).
fn parse(v: &str) -> Vec<u32> {
    v.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next().unwrap_or("").split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    let (a, b) = (parse(latest), parse(current));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

/// Ответ GitHub → (версия, ссылка на страницу выпуска). Ссылка принимается только на github.com.
pub fn parse_release(json: &str) -> Result<(String, String), String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let tag = v.get("tag_name").and_then(|t| t.as_str()).filter(|t| !t.is_empty()).ok_or("в ответе нет версии")?;
    let url = v.get("html_url").and_then(|u| u.as_str()).filter(|u| u.starts_with("https://github.com/")).unwrap_or(RELEASES);
    Ok((tag.trim_start_matches(['v', 'V']).to_string(), url.to_string()))
}

/// Загрузка страницы: в программе — `calsync::fetch`, в тестах — подстановка без сети.
type Fetch = fn(&str) -> Result<String, String>;

fn check(state: &Mutex<State>, ctx: &egui::Context, fetch: Fetch, current: &str) {
    state.lock().unwrap().checking = true;
    ctx.request_repaint();
    let result = fetch(API).and_then(|text| parse_release(&text));
    let mut s = state.lock().unwrap();
    s.checking = false;
    match result {
        Ok((latest, url)) => {
            s.newer = is_newer(&latest, current);
            s.latest = latest;
            s.url = url;
            s.error.clear();
        }
        Err(e) => s.error = e,
    }
    drop(s);
    ctx.request_repaint();
}

/// Фоновая проверка: через минуту после запуска и затем раз в шесть часов.
pub fn spawn(ctx: egui::Context, state: Arc<Mutex<State>>) {
    spawn_with(ctx, state, crate::calsync::fetch, Duration::from_secs(60), Duration::from_secs(6 * 3600));
}

/// Поток держит состояние слабой ссылкой: когда программа его отпускает, проверки прекращаются.
fn spawn_with(ctx: egui::Context, state: Arc<Mutex<State>>, fetch: Fetch, first: Duration, every: Duration) -> std::thread::JoinHandle<()> {
    let state = Arc::downgrade(&state);
    std::thread::spawn(move || {
        std::thread::sleep(first);
        while let Some(s) = state.upgrade() {
            check(&s, &ctx, fetch, env!("CARGO_PKG_VERSION"));
            drop(s);
            std::thread::sleep(every);
        }
    })
}

/// Проверить сейчас (кнопка в настройках).
pub fn check_now(ctx: egui::Context, state: Arc<Mutex<State>>) {
    check_now_with(ctx, state, crate::calsync::fetch);
}

fn check_now_with(ctx: egui::Context, state: Arc<Mutex<State>>, fetch: Fetch) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        // повторное нажатие, пока идёт проверка, второй запрос не отправляет
        if !state.lock().unwrap().checking {
            check(&state, &ctx, fetch, env!("CARGO_PKG_VERSION"));
        }
    })
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn version_comparison() {
        assert!(is_newer("2.0.1", "2.0.0"));
        assert!(is_newer("v2.1", "2.0.9"));
        assert!(is_newer("10.0.0", "9.9.9"));
        assert!(!is_newer("2.0.0", "2.0.0"));
        assert!(!is_newer("1.1.4", "2.0.0-alpha.3"), "старая версия на GitHub не предлагается");
        assert!(!is_newer("2.0.0", "2.0.0-alpha.3"), "метка предварительного выпуска не учитывается");
        assert!(!is_newer("мусор", "1.0.0"));
        assert!(is_newer("2.0.0.1", "2.0.0"));
    }

    #[test]
    fn release_answer() {
        assert_eq!(parse_release(r#"{"tag_name":"v2.1.0","html_url":"https://github.com/DmitryGrigorov/windows_time_widget/releases/tag/v2.1.0"}"#).unwrap(), ("2.1.0".into(), "https://github.com/DmitryGrigorov/windows_time_widget/releases/tag/v2.1.0".into()));
        // чужая ссылка заменяется на страницу выпусков
        assert_eq!(parse_release(r#"{"tag_name":"2.1.0","html_url":"https://evil.example/x"}"#).unwrap().1, RELEASES);
        assert!(parse_release(r#"{"message":"Not Found"}"#).is_err());
        assert!(parse_release("не json").is_err());
    }

    fn release(_: &str) -> Result<String, String> {
        Ok(r#"{"tag_name":"v99.0.0","html_url":"https://github.com/DmitryGrigorov/windows_time_widget/releases/tag/v99.0.0"}"#.into())
    }

    fn offline(url: &str) -> Result<String, String> {
        assert_eq!(url, API, "спрашивается только GitHub");
        Err("нет сети".into())
    }

    #[test]
    fn check_fills_the_state() {
        let ctx = egui::Context::default();
        let state = Mutex::new(State::default());
        check(&state, &ctx, release, "0.0.7");
        let s = state.lock().unwrap().clone();
        assert!(s.newer && !s.checking && s.error.is_empty());
        assert_eq!(s.latest, "99.0.0");
        assert!(s.url.ends_with("/v99.0.0"));
        // та же версия — не новее
        check(&state, &ctx, release, "99.0.0");
        assert!(!state.lock().unwrap().newer);
        // ошибка сети: прежний результат остаётся, причина видна
        check(&state, &ctx, offline, "0.0.7");
        let s = state.lock().unwrap().clone();
        assert_eq!(s.error, "нет сети");
        assert_eq!(s.latest, "99.0.0");
        assert!(!s.checking);
        // удачная проверка стирает прошлую ошибку
        check(&state, &ctx, release, "0.0.7");
        assert!(state.lock().unwrap().error.is_empty());
    }

    #[test]
    fn check_now_runs_in_background_once() {
        let ctx = egui::Context::default();
        let state = Arc::new(Mutex::new(State::default()));
        check_now_with(ctx.clone(), state.clone(), release).join().unwrap();
        assert_eq!(state.lock().unwrap().latest, "99.0.0");
        // проверка уже идёт — повторное нажатие ничего не делает
        let busy = Arc::new(Mutex::new(State { checking: true, ..Default::default() }));
        check_now_with(ctx, busy.clone(), release).join().unwrap();
        assert_eq!(busy.lock().unwrap().latest, "");
    }

    #[test]
    fn background_checks_stop_when_the_program_lets_go() {
        let ctx = egui::Context::default();
        let state = Arc::new(Mutex::new(State::default()));
        static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        fn counted(url: &str) -> Result<String, String> {
            CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            release(url)
        }
        let handle = spawn_with(ctx, state.clone(), counted, Duration::ZERO, Duration::from_millis(20));
        let t = std::time::Instant::now();
        // проверки повторяются, пока программа держит состояние
        while CALLS.load(std::sync::atomic::Ordering::SeqCst) < 2 {
            assert!(t.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(state.lock().unwrap().latest, "99.0.0");
        drop(state);
        handle.join().unwrap();
    }

    #[test]
    fn program_checkers_never_reach_the_network_in_tests() {
        let state = Arc::new(Mutex::new(State::default()));
        // проверка уже идёт — «Проверить сейчас» второй запрос не шлёт (иначе здесь был бы настоящий GitHub)
        state.lock().unwrap().checking = true;
        check_now(egui::Context::default(), state.clone());
        // фоновая проверка ждёт минуту; программа отпускает состояние раньше — запроса не будет
        spawn(egui::Context::default(), state.clone());
        drop(state);
    }
}
