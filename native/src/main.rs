//! World Clock Widget — нативный виджет мирового времени для Windows на Rust + egui (без Electron и WebView).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Часть функций повестки понадобится следующим шагам (мини-бейдж, напоминания)
#[allow(dead_code)]
mod agenda;
mod app;
#[allow(dead_code)]
mod calendar;
mod calsync;
mod card_menu;
mod cities;
mod cities_data;
mod config;
mod contexts;
// Часть функций этих модулей пригодится следующим шагам переноса (настройки, выбор шрифта и пояса)
#[allow(dead_code)]
mod fonts;
mod hotkeys;
mod menu;
#[allow(dead_code)]
mod i18n;
mod i18n_en;
mod ics;
mod notifywin;
mod platform;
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

/// Строка в crash.log рядом с настройками (у exe нет консоли — иначе причину закрытия не узнать).
pub fn crash_log(line: &str) {
    use std::io::Write;
    let path = config::data_dir().join("crash.log");
    // файл не растёт без конца: больше 64 КБ — начинаем заново
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 64 * 1024) {
        let _ = std::fs::remove_file(&path);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{} v{} {line}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), env!("CARGO_PKG_VERSION"));
    }
}

/// Как `crash_log`, но одна и та же строка — не чаще раза в минуту (ошибки, которые повторяются каждый кадр).
pub fn crash_log_limited(line: &str) {
    static SEEN: std::sync::Mutex<Vec<(String, std::time::Instant)>> = std::sync::Mutex::new(Vec::new());
    let Ok(mut seen) = SEEN.lock() else { return };
    seen.retain(|(_, at)| at.elapsed().as_secs() < 60);
    if seen.iter().any(|(l, _)| l == line) {
        return;
    }
    seen.push((line.to_string(), std::time::Instant::now()));
    drop(seen);
    crash_log(line);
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

static STARTED: std::sync::OnceLock<(std::time::Instant, u32)> = std::sync::OnceLock::new();

/// Запустить программу заново после неожиданной остановки (паника или цикл окон закончился сам).
/// Не при выходе из Windows и не по кругу: после 5 перезапусков подряд (каждый прожил меньше 10 минут) — стоп.
/// Окно настроек, открытое аргументом `--settings`, заново не открывается.
fn restart_self() {
    let Some(&(started, restarts)) = STARTED.get() else { return };
    let restarts = if started.elapsed() > std::time::Duration::from_secs(600) { 0 } else { restarts };
    if platform::session_ending() {
        crash_log("not restarting: Windows is shutting down");
    } else if restarts >= 5 {
        crash_log("not restarting: 5 restarts in a row");
    } else if let Ok(exe) = std::env::current_exe() {
        let mut args = vec![];
        let mut it = std::env::args().skip(1).peekable();
        while let Some(a) = it.next() {
            if a == "--settings" {
                if it.peek().is_some_and(|v| !v.starts_with("--")) {
                    it.next();
                }
                continue;
            }
            if a == "--tasks" {
                continue;
            }
            args.push(a);
        }
        let r = std::process::Command::new(exe).args(args).env("WCW_RESTARTS", (restarts + 1).to_string()).env("WCW_WAIT_PID", std::process::id().to_string()).spawn();
        crash_log(&format!("restart #{}: {}", restarts + 1, if r.is_ok() { "started" } else { "failed" }));
    }
}

fn main() {
    // Перезапуск после сбоя: подождать, пока старый процесс завершится (иначе он ещё держит «единственный экземпляр»)
    if let Some(pid) = std::env::var("WCW_WAIT_PID").ok().and_then(|p| p.parse::<u32>().ok()) {
        platform::wait_process(pid, 10_000);
    }
    // Повторный запуск показывает уже работающий виджет.
    if !platform::claim_single_instance() {
        return;
    }
    let restarts = std::env::var("WCW_RESTARTS").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    let _ = STARTED.set((std::time::Instant::now(), restarts));
    if restarts > 0 {
        crash_log(&format!("started again after a failure (#{restarts})"));
    }
    let _ = log::set_logger(&AppLog);
    log::set_max_level(log::LevelFilter::Error);
    // Паника: причина — в crash.log, программа запускается заново, процесс завершается (как раньше с
    // panic = "abort": не живём дальше с упавшим потоком). Исключение — пропущенный кадр дочернего окна:
    // его ловит `app::show_child`.
    std::panic::set_hook(Box::new(|info| {
        let msg = app::panic_message(info.payload());
        if msg.contains(app::SKIPPED_VIEWPORT) {
            return;
        }
        let thread = std::thread::current().name().unwrap_or("?").to_string();
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        crash_log(&format!("PANIC in thread '{thread}' at {at}: {msg}"));
        restart_self();
        std::process::abort();
    }));
    let cfg = config::load();
    // --autostart: тихий старт вместе с Windows — сразу в трей не прячемся, виджет и есть главное окно
    let start_hidden = std::env::args().any(|a| a == "--hidden");
    // --settings [вкладка] — сразу открыть окно настроек
    let args: Vec<String> = std::env::args().collect();
    let settings_tab = args.iter().position(|a| a == "--settings").map(|i| args.get(i + 1).and_then(|n| n.parse().ok()).unwrap_or(0));
    let (rgba, width, height) = platform::icon_rgba(include_bytes!("../assets/icon.png"));
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("World Clock Widget")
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
    let options = eframe::NativeOptions { viewport, renderer: eframe::Renderer::Glow, ..Default::default() };
    let result = eframe::run_native("World Clock Widget", options, Box::new(move |cc| Ok(Box::new(app::App::new(cc, start_hidden, settings_tab)))));
    // «Выход» из трея завершает программу сам, с кодом 0. Сюда доходим, только если цикл окон закончился по
    // другой причине (закрылось главное окно) — код 3, при ошибке окна — 4: так внешний сторож завершений
    // (exits.log) различает, кто закрыл программу.
    match &result {
        Ok(()) => crash_log("exit: the window loop ended by itself (code 3)"),
        Err(e) => crash_log(&format!("exit: window error (code 4): {e}")),
    }
    // Например, видеодрайвер сбросил OpenGL во время полноэкранной игры — запускаемся заново
    restart_self();
    std::process::exit(if result.is_ok() { 3 } else { 4 })
}
