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

fn main() {
    // Повторный запуск показывает уже работающий виджет.
    if !platform::claim_single_instance() {
        return;
    }
    // Причина аварийного завершения — в crash.log рядом с настройками (в сборке выпуска паника закрывает программу)
    std::panic::set_hook(Box::new(|info| {
        let line = format!("{} v{} {info}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), env!("CARGO_PKG_VERSION"));
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(config::data_dir().join("crash.log")) {
            let _ = f.write_all(line.as_bytes());
        }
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
    std::process::exit(if result.is_ok() { 3 } else { 4 })
}
