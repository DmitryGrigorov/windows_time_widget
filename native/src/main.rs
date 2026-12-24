//! Windows Time Widget — нативный виджет мирового времени для Windows на Rust + egui (без Electron и WebView).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Покрытие тестами (`cargo +nightly llvm-cov`): `coverage(off)` — только у тестовых модулей. Живой слой (трей, меню,
// звук, реестр, запуск программ, точка входа) покрывает живой прогон настоящей программы: scripts/coverage.ps1.
#![cfg_attr(all(coverage_nightly, test), feature(coverage_attribute))]

// Часть функций повестки понадобится следующим шагам (мини-бейдж, напоминания)
#[allow(dead_code)]
mod agenda;
mod app;
#[allow(dead_code)]
mod calendar;
mod calnav;
mod calsync;
mod card_menu;
mod cities;
mod cities_data;
mod config;
mod contexts;
mod countries_data;
// Часть функций этих модулей пригодится следующим шагам переноса (настройки, выбор шрифта и пояса)
#[allow(dead_code)]
mod fonts;
mod hotkeys;
mod menu;
mod navigation;
#[allow(dead_code)]
mod i18n;
mod i18n_en;
mod ics;
mod notifywin;
mod platform;
mod planner;
#[allow(dead_code)]
mod pomodoro;
mod presets;
mod production;
mod reminders;
mod settings;
mod sound;
mod taskparse;
#[allow(dead_code)]
mod tasks;
mod tray_draw;
mod taskswin;
#[allow(dead_code)]
mod theme;
#[allow(dead_code)]
mod timecore;
mod update;
mod view;
mod view_cal;
mod view_cards;

/// crash.log больше 64 КБ начинается заново: файл не растёт без конца.
const LOG_LIMIT: u64 = 64 * 1024;

/// Строка в crash.log рядом с настройками (у exe нет консоли — иначе причину закрытия не узнать).
/// В тестах папка данных — временная (`config::appdata`), настоящий crash.log не трогается.
pub fn crash_log(line: &str) {
    append_log(&config::data_dir().join("crash.log"), line);
}

fn append_log(path: &std::path::Path, line: &str) {
    use std::io::Write;
    if std::fs::metadata(path).is_ok_and(|m| m.len() > LOG_LIMIT) {
        let _ = std::fs::remove_file(path);
    }
    let text = format!("{} v{} {line}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), env!("CARGO_PKG_VERSION"));
    // файл бывает ненадолго занят (антивирус проверяет только что созданный) — несколько попыток
    for _ in 0..5 {
        if std::fs::OpenOptions::new().create(true).append(true).open(path).and_then(|mut f| f.write_all(text.as_bytes())).is_ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Как `crash_log`, но одна и та же строка — не чаще раза в минуту (ошибки, которые повторяются каждый кадр).
static SEEN: std::sync::Mutex<Vec<(String, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());

pub fn crash_log_limited(line: &str) {
    let first = first_in_a_minute(&mut SEEN.lock().unwrap_or_else(|e| e.into_inner()), line, std::time::Instant::now());
    if first {
        crash_log(line);
    }
}

/// Записать ли строку: за последнюю минуту такой не было. Запоминает её.
fn first_in_a_minute(seen: &mut Vec<(String, std::time::Instant)>, line: &str, now: std::time::Instant) -> bool {
    seen.retain(|(_, at)| now.saturating_duration_since(*at).as_secs() < 60);
    if seen.iter().any(|(l, _)| l == line) {
        return false;
    }
    seen.push((line.to_string(), now));
    true
}

/// Ошибки eframe / egui / winit (например, «не удалось создать окно») — в crash.log; без логгера они пропадают молча.
struct AppLog;

impl log::Log for AppLog {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Error
    }
    fn log(&self, r: &log::Record) {
        if self.enabled(r.metadata()) {
            crash_log_limited(&format!("error {}: {}", r.target(), r.args()));
        }
    }
    fn flush(&self) {}
}


/// Перезапускаться ли после неожиданной остановки: Ok(номер перезапуска) или причина отказа.
/// Не при выходе из Windows и не по кругу: после 5 перезапусков подряд (каждый прожил меньше 10 минут) — стоп.
fn restart_plan(lived: std::time::Duration, restarts: u32, session_ending: bool) -> Result<u32, &'static str> {
    let restarts = if lived > std::time::Duration::from_secs(600) { 0 } else { restarts };
    if session_ending {
        Err("not restarting: Windows is shutting down")
    } else if restarts >= 5 {
        Err("not restarting: 5 restarts in a row")
    } else {
        Ok(restarts + 1)
    }
}

/// Аргументы новой копии: окна настроек (`--settings [вкладка]`) и задач (`--tasks`) заново не открываются.
fn restart_args(args: &[String]) -> Vec<String> {
    let mut out = vec![];
    let mut it = args.iter().cloned().peekable();
    while let Some(a) = it.next() {
        if a == "--settings" {
            if it.peek().is_some_and(|v| !v.starts_with("--")) {
                it.next();
            }
            continue;
        }
        if a != "--tasks" {
            out.push(a);
        }
    }
    out
}

/// Новая копия ждёт завершения этой (`WCW_WAIT_PID`) и знает номер перезапуска (`WCW_RESTARTS`).
fn restart_command(exe: &std::path::Path, args: Vec<String>, n: u32, pid: u32) -> std::process::Command {
    let mut c = std::process::Command::new(exe);
    c.args(args).env("WCW_RESTARTS", n.to_string()).env("WCW_WAIT_PID", pid.to_string());
    c
}

/// Запустить программу заново после неожиданной остановки (паника или цикл окон закончился сам).
/// `started` и `restarts` — когда запущена эта копия и какой это по счёту перезапуск подряд.
fn restart_self(started: std::time::Instant, restarts: u32) {
    match restart_plan(started.elapsed(), restarts, platform::session_ending()) {
        Err(why) => crash_log(why),
        Ok(n) => crash_log(&format!("restart #{n}: {}", spawn_restart(std::env::current_exe(), n))),
    }
}

/// Запустить новую копию программы `exe`: «started» или «failed» (файла нет, запуск не удался).
fn spawn_restart(exe: std::io::Result<std::path::PathBuf>, n: u32) -> &'static str {
    let spawned = exe.and_then(|exe| restart_command(&exe, restart_args(&std::env::args().skip(1).collect::<Vec<_>>()), n, std::process::id()).spawn());
    // без ветвления: ошибка запуска — «failed»
    ["failed", "started"][spawned.is_ok() as usize]
}

/// Строка о панике для crash.log. None — пропущенный кадр дочернего окна: его ловит `app::show_child`.
fn panic_line(thread: Option<&str>, at: Option<(&str, u32)>, msg: &str) -> Option<String> {
    if msg.contains(app::SKIPPED_VIEWPORT) {
        return None;
    }
    let at = at.map(|(f, l)| format!("{f}:{l}")).unwrap_or_default();
    Some(format!("PANIC in thread '{}' at {at}: {msg}", thread.unwrap_or("?")))
}

/// Ключи запуска: `--hidden` — без виджета на экране, `--settings [вкладка]` — сразу открыть настройки.
/// `--autostart` (запуск вместе с Windows) виджет не прячет: он и есть главное окно.
fn start_args(args: &[String]) -> (bool, Option<usize>) {
    let hidden = args.iter().any(|a| a == "--hidden");
    let tab = args.iter().position(|a| a == "--settings").map(|i| args.get(i + 1).and_then(|n| n.parse().ok()).unwrap_or(0));
    (hidden, tab)
}

/// Главное окно: прозрачное, без рамки и кнопки на панели задач; уровень и место — из настроек.
fn main_viewport(cfg: &config::AppConfig) -> egui::ViewportBuilder {
    let (rgba, width, height) = platform::icon_rgba(include_bytes!("../assets/icon.png"));
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Windows Time Widget")
        .with_app_id("WorldClockWidgetNative")
        .with_transparent(true)
        .with_decorations(false)
        .with_taskbar(false)
        .with_resizable(false)
        .with_inner_size([320.0, 200.0])
        .with_icon(egui::IconData { rgba, width, height });
    // Видимость по умолчанию не трогаем: eframe сам показывает окно после первого кадра. Если задать
    // `with_visible(true)` явно, окно показывается раньше и картинка на экран не выводится вовсе (окно пустое).
    // Скрытым окно не делаем никогда (см. `App::sync_root_visibility`): «скрытый» виджет — окно в одну точку.
    viewport = match cfg.window.level.as_str() {
        "desktop" => viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom),
        "normal" => viewport,
        _ => viewport.with_always_on_top(),
    };
    if let (Some(x), Some(y)) = (cfg.window.x, cfg.window.y) {
        viewport = viewport.with_position([x, y]);
    }
    viewport
}

/// «Выход» из трея завершает программу сам, с кодом 0. Сюда доходим, только если цикл окон закончился по
/// другой причине (закрылось главное окно) — код 3, при ошибке окна — 4: так внешний сторож завершений
/// (exits.log) различает, кто закрыл программу.
fn exit_report(error: Option<String>) -> (i32, String) {
    match error {
        None => (3, "exit: the window loop ended by itself (code 3)".into()),
        Some(e) => (4, format!("exit: window error (code 4): {e}")),
    }
}

/// Сборка со счётчиками покрытия (`cargo llvm-cov`) записывает их при выходе из `main`; `abort` и
/// `process::exit` (на Windows — `ExitProcess`) этот шаг пропускают — перед ними записываем сами.
/// В обычной сборке функция пустая.
pub fn flush_coverage() {
    #[cfg(coverage)]
    {
        extern "C" {
            fn __llvm_profile_write_file() -> i32;
        }
        unsafe { __llvm_profile_write_file() };
    }
}

fn env_num(name: &str) -> Option<u32> {
    std::env::var(name).ok().and_then(|v| v.trim().parse().ok())
}

fn main() {
    // Перезапуск после сбоя: подождать, пока старый процесс завершится (иначе он ещё держит «единственный экземпляр»)
    if let Some(pid) = env_num("WCW_WAIT_PID") {
        platform::wait_process(pid, 10_000);
    }
    // Повторный запуск показывает уже работающий виджет.
    if !platform::claim_single_instance() {
        return;
    }
    let restarts = env_num("WCW_RESTARTS").unwrap_or(0);
    let started = std::time::Instant::now();
    if restarts > 0 {
        crash_log(&format!("started again after a failure (#{restarts})"));
    }
    let _ = log::set_logger(&AppLog);
    log::set_max_level(log::LevelFilter::Error);
    // Паника: причина — в crash.log, программа запускается заново, процесс завершается (как раньше с
    // panic = "abort": не живём дальше с упавшим потоком).
    std::panic::set_hook(Box::new(move |info| {
        let msg = app::panic_message(info.payload());
        if let Some(line) = panic_line(std::thread::current().name(), info.location().map(|l| (l.file(), l.line())), &msg) {
            crash_log(&line);
            restart_self(started, restarts);
            flush_coverage();
            std::process::abort();
        }
    }));
    let args: Vec<String> = std::env::args().collect();
    let (start_hidden, settings_tab) = start_args(&args);
    // настройки читаются один раз: для окна и для приложения
    let (cfg, config_blocked) = config::load();
    let options = eframe::NativeOptions { viewport: main_viewport(&cfg), renderer: eframe::Renderer::Glow, ..Default::default() };
    let result = eframe::run_native("Windows Time Widget", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, cfg, config_blocked, start_hidden, settings_tab)))));
    let (code, line) = exit_report(result.as_ref().err().map(ToString::to_string));
    crash_log(&line);
    // Например, видеодрайвер сбросил OpenGL во время полноэкранной игры — запускаемся заново
    restart_self(started, restarts);
    std::process::exit(code)
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn log_text() -> String {
        std::fs::read_to_string(config::data_dir().join("crash.log")).unwrap_or_default()
    }

    #[test]
    fn crash_log_goes_to_the_test_folder_and_does_not_grow_forever() {
        assert!(config::data_dir().starts_with(std::env::temp_dir()), "тесты не пишут в настоящий %APPDATA%");
        let tag = format!("main-test-{}", std::process::id());
        crash_log(&tag);
        let text = log_text();
        assert!(text.contains(&format!("v{} {tag}", env!("CARGO_PKG_VERSION"))), "{:?}: {text}", config::data_dir());
        // слишком большой файл начинается заново
        let path = config::test_dir("crash-log").join("crash.log");
        std::fs::write(&path, vec![b'x'; LOG_LIMIT as usize + 1]).unwrap();
        append_log(&path, "после очистки");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.starts_with('x') && text.ends_with("после очистки\n"));
        append_log(&path.join("нет-такой-папки").join("crash.log"), "пропадает без паники");
    }

    #[test]
    fn repeated_lines_are_logged_once_a_minute() {
        let t0 = Instant::now();
        let mut seen = vec![];
        assert!(first_in_a_minute(&mut seen, "a", t0));
        assert!(!first_in_a_minute(&mut seen, "a", t0 + Duration::from_secs(30)));
        assert!(first_in_a_minute(&mut seen, "b", t0 + Duration::from_secs(30)));
        assert!(first_in_a_minute(&mut seen, "a", t0 + Duration::from_secs(61)), "через минуту — снова");
        assert_eq!(seen.len(), 2, "старые строки забываются");
        let tag = format!("limited-{}-{:?}", std::process::id(), t0);
        crash_log_limited(&tag);
        crash_log_limited(&tag);
        assert_eq!(log_text().matches(&tag).count(), 1);
    }

    #[test]
    fn eframe_errors_reach_the_log() {
        use log::Log;
        let tag = format!("winit-{}", std::process::id());
        let meta = |level| log::Metadata::builder().level(level).target("winit").build();
        assert!(AppLog.enabled(&meta(log::Level::Error)));
        assert!(!AppLog.enabled(&meta(log::Level::Warn)));
        AppLog.log(&log::Record::builder().level(log::Level::Warn).target("winit").args(format_args!("{tag} warn")).build());
        AppLog.log(&log::Record::builder().level(log::Level::Error).target("winit").args(format_args!("{tag} error")).build());
        AppLog.flush();
        let text = log_text();
        assert!(text.contains(&format!("error winit: {tag} error")));
        assert!(!text.contains(&format!("{tag} warn")), "предупреждения не пишутся");
    }

    #[test]
    fn restart_policy() {
        let short = Duration::from_secs(30);
        assert_eq!(restart_plan(short, 0, false), Ok(1));
        assert_eq!(restart_plan(short, 4, false), Ok(5));
        assert!(restart_plan(short, 5, false).unwrap_err().contains("5 restarts"), "не по кругу");
        assert_eq!(restart_plan(Duration::from_secs(601), 5, false), Ok(1), "прожила больше 10 минут — счёт заново");
        assert!(restart_plan(short, 0, true).unwrap_err().contains("shutting down"), "Windows выключается");
        let args = |v: &[&str]| restart_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(args(&["--settings", "3", "--hidden"]), ["--hidden"]);
        assert_eq!(args(&["--settings", "--hidden"]), ["--hidden"]);
        assert_eq!(args(&["--tasks", "--settings"]), Vec::<String>::new());
        assert_eq!(args(&["--autostart"]), ["--autostart"]);
        let c = restart_command(std::path::Path::new(r"C:\w.exe"), vec!["--hidden".into()], 2, 77);
        assert_eq!(c.get_program(), r"C:\w.exe");
        assert_eq!(c.get_args().collect::<Vec<_>>(), ["--hidden"]);
        let envs: Vec<_> = c.get_envs().map(|(k, v)| (k.to_owned(), v.map(|v| v.to_owned()))).collect();
        assert!(envs.contains(&("WCW_RESTARTS".into(), Some("2".into()))));
        assert!(envs.contains(&("WCW_WAIT_PID".into(), Some("77".into()))));
        // пять перезапусков подряд: новая копия не запускается, причина — в crash.log
        restart_self(Instant::now(), 5);
        assert!(log_text().contains("not restarting: 5 restarts in a row"));
        // новая копия не запустилась (нет файла программы) — так и пишем
        assert_eq!(spawn_restart(Err(std::io::Error::other("нет файла")), 1), "failed");
        assert_eq!(spawn_restart(Ok(std::path::PathBuf::from(r"C:\нет такой папки\w.exe")), 1), "failed");
    }

    #[test]
    fn panic_lines() {
        assert_eq!(panic_line(Some("main"), Some(("src/app.rs", 10)), "boom").unwrap(), "PANIC in thread 'main' at src/app.rs:10: boom");
        assert_eq!(panic_line(None, None, "boom").unwrap(), "PANIC in thread '?' at : boom");
        assert_eq!(panic_line(None, None, &format!("x {} y", app::SKIPPED_VIEWPORT)), None, "пропущенный кадр окна — не сбой");
    }

    #[test]
    fn start_arguments() {
        let a = |v: &[&str]| start_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(a(&["w.exe"]), (false, None));
        assert_eq!(a(&["w.exe", "--hidden"]), (true, None));
        assert_eq!(a(&["w.exe", "--autostart"]), (false, None), "автозапуск виджет не прячет");
        assert_eq!(a(&["w.exe", "--settings", "4"]), (false, Some(4)));
        assert_eq!(a(&["w.exe", "--settings"]), (false, Some(0)));
        assert_eq!(a(&["w.exe", "--settings", "--hidden"]), (true, Some(0)));
        assert_eq!(env_num("WCW_TEST_SURELY_UNSET_VARIABLE"), None);
        // число из окружения читается (переменная есть в любой Windows)
        assert!(env_num("NUMBER_OF_PROCESSORS").is_some_and(|n| n >= 1));
    }

    #[test]
    fn main_window_follows_settings() {
        let mut cfg = config::AppConfig::default();
        cfg.window.level = "desktop".into();
        cfg.window.x = Some(10.0);
        cfg.window.y = Some(20.0);
        let v = main_viewport(&cfg);
        assert_eq!(v.window_level, Some(egui::WindowLevel::AlwaysOnBottom));
        assert_eq!(v.position, Some(egui::pos2(10.0, 20.0)));
        assert_eq!(v.transparent, Some(true));
        assert_eq!(v.decorations, Some(false));
        assert_eq!(v.taskbar, Some(false));
        assert_eq!(v.visible, None, "видимость не задаётся явно (иначе окно пустое)");
        assert!(v.icon.is_some());
        cfg.window.level = "normal".into();
        cfg.window.y = None;
        let v = main_viewport(&cfg);
        assert_eq!(v.window_level, None);
        assert_eq!(v.position, None, "без обеих координат место выбирает Windows");
        cfg.window.level = "top".into();
        assert_eq!(main_viewport(&cfg).window_level, Some(egui::WindowLevel::AlwaysOnTop));
    }

    #[test]
    fn exit_codes() {
        assert_eq!(exit_report(None).0, 3);
        let (code, line) = exit_report(Some("no GL".to_string()));
        assert_eq!(code, 4);
        assert!(line.ends_with("(code 4): no GL"));
    }

    #[test]
    fn limited_log_survives_a_panic_in_another_thread() {
        // поток упал, держа список: журнал не должен падать следом
        let _ = std::thread::spawn(|| {
            let _g = SEEN.lock().unwrap();
            panic!("падение потока в тесте");
        })
        .join();
        crash_log_limited("строка после падения потока");
        assert!(SEEN.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|(l, _)| l == "строка после падения потока"));
    }
}
