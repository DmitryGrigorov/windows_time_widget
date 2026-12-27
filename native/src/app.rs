//! Приложение: окно виджета (корневое окно eframe) и трей.
use crate::config::{self, AppConfig};
use crate::fonts;
use crate::i18n;
use crate::platform::{self, MenuEntry, Tray, TrayAction};
use crate::agenda::Snapshot;
use crate::settings::SettingsUi;
use crate::tasks::{self, NotesData};
use crate::taskswin::TasksUi;
use crate::view::Action;
use chrono::{Datelike, NaiveDate};
use crate::theme::M3;
use crate::view::{self, Input};
use egui::{pos2, vec2, ViewportCommand, WindowLevel};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq)]
enum CardMove {
    /// Окно ещё едет туда, куда его поставила программа
    Wait,
    /// Окно на месте
    Settled,
    /// Окно стоит не там, где его поставила программа, — его перетащил пользователь
    Dragged,
}

/// Окно карточки стоит в `at`, а по настройкам должно быть в `want`: перетащил пользователь или окно ещё не
/// доехало после перестановки программой? Без этой разницы старое место после «Собрать в ряд» тут же
/// сохранялось обратно, и окна бесконечно прыгали между двумя положениями.
fn card_moved(want: egui::Pos2, at: egui::Pos2, pointer_down: bool, settling: Option<Duration>) -> CardMove {
    let there = (at - want).length() <= 1.0;
    match settling {
        Some(_) if there => CardMove::Settled,
        // система не дала поставить окно точно туда (край экрана) — через секунду принимаем как есть
        Some(t) if t < Duration::from_secs(1) => CardMove::Wait,
        Some(_) => CardMove::Settled,
        None if there || pointer_down => CardMove::Wait,
        None => CardMove::Dragged,
    }
}

/// Что уже применено к окну — чтобы не слать команды каждый кадр (любая команда будит следующий кадр).
#[derive(Default, PartialEq, Clone)]
struct Applied {
    passthrough: Option<bool>,
    click_through: Option<bool>,
    level: String,
    glass: Option<(bool, String)>,
    /// Показано ли корневое окно (в режиме «Отдельные карточки» оно скрыто — работают окна карточек)
    root_visible: Option<bool>,
    lang: String,
    locked: Option<bool>,
}

/// Команда значку в трее.
#[derive(Debug, Clone, PartialEq)]
pub enum TrayCmd {
    Locked(bool),
    ClickThrough(bool),
    Autostart(bool),
    Lang(bool),
    CalendarIcon(u32, bool),
}

/// Всё, что приложение делает с системой: курсор и окна Windows, трей, звук, горячие клавиши, автозапуск,
/// язык, выход. В программе — `RealOs`, в тестах — запись вызовов вместо настоящих действий.
pub trait Os {
    fn cursor_in(&self, hwnd: isize) -> Option<(f32, f32)>;
    fn cursor_over(&self, hwnd: isize) -> bool;
    /// Клавиша `key` (из `config::REVEAL_KEYS`) зажата прямо сейчас.
    fn reveal_down(&self, key: &str) -> bool;
    fn left_button_down(&self) -> bool;
    fn foreground(&self) -> (String, bool);
    fn work_area(&self, hwnd: isize) -> Option<[f32; 4]>;
    fn find_window(&self, title: &str) -> isize;
    fn set_glass(&self, hwnd: isize, on: bool, corners: &str);
    fn show_context_menu(&self, hwnd: isize, entries: &[MenuEntry]);
    fn confirm(&self, hwnd: isize, title: &str, text: &str) -> bool;
    fn open_url(&self, url: &str);
    fn open_folder(&self, path: &std::path::Path);
    fn beep(&self);
    fn light_taskbar(&self) -> bool;
    fn autostart_enabled(&self) -> bool;
    fn set_autostart(&self, on: bool) -> Result<(), String>;
    fn play_chime(&self, kind: &str, volume: f32);
    fn set_ambient(&self, kind: &str, volume: f32);
    fn check_update(&self, ctx: &egui::Context, state: Arc<std::sync::Mutex<crate::update::State>>);
    /// Фоновая проверка новой версии; поток держит `state` слабой ссылкой и останавливается, когда его отпускают.
    fn spawn_update_checker(&self, ctx: &egui::Context, state: Arc<std::sync::Mutex<crate::update::State>>);
    fn set_lang(&self, lang: &str);
    fn tray_actions(&self) -> Vec<TrayAction>;
    fn tray(&self, cmd: TrayCmd);
    fn hotkeys_update(&self, keys: Vec<String>);
    fn hotkeys_pressed(&self) -> Vec<usize>;
    fn hotkeys_ok(&self) -> Vec<bool>;
    fn exit(&self);
}

/// Настоящая система: WinAPI, трей, звук, горячие клавиши.
struct RealOs {
    tray: std::cell::RefCell<Option<Tray>>,
    hotkeys: Option<crate::hotkeys::Hotkeys>,
}

impl Os for RealOs {
    fn cursor_in(&self, hwnd: isize) -> Option<(f32, f32)> {
        platform::cursor_in(hwnd)
    }
    fn cursor_over(&self, hwnd: isize) -> bool {
        platform::cursor_over(hwnd)
    }
    fn reveal_down(&self, key: &str) -> bool {
        platform::reveal_down(key)
    }
    fn left_button_down(&self) -> bool {
        platform::left_button_down()
    }
    fn foreground(&self) -> (String, bool) {
        platform::foreground()
    }
    fn work_area(&self, hwnd: isize) -> Option<[f32; 4]> {
        platform::work_area(hwnd)
    }
    fn find_window(&self, title: &str) -> isize {
        platform::find_window(title)
    }
    fn set_glass(&self, hwnd: isize, on: bool, corners: &str) {
        platform::set_glass(hwnd, on, corners)
    }
    fn show_context_menu(&self, hwnd: isize, entries: &[MenuEntry]) {
        platform::show_context_menu(hwnd, entries)
    }
    fn confirm(&self, hwnd: isize, title: &str, text: &str) -> bool {
        platform::confirm(hwnd, title, text)
    }
    fn open_url(&self, url: &str) {
        platform::open_url(url)
    }
    fn open_folder(&self, path: &std::path::Path) {
        platform::open_folder(path)
    }
    fn beep(&self) {
        platform::beep()
    }
    fn light_taskbar(&self) -> bool {
        platform::light_taskbar()
    }
    fn autostart_enabled(&self) -> bool {
        platform::autostart_enabled()
    }
    fn set_autostart(&self, on: bool) -> Result<(), String> {
        platform::set_autostart(on)
    }
    fn play_chime(&self, kind: &str, volume: f32) {
        crate::sound::play_chime(kind, volume)
    }
    fn set_ambient(&self, kind: &str, volume: f32) {
        crate::sound::set_ambient(kind, volume)
    }
    fn check_update(&self, ctx: &egui::Context, state: Arc<std::sync::Mutex<crate::update::State>>) {
        crate::update::check_now(ctx.clone(), state)
    }
    fn spawn_update_checker(&self, ctx: &egui::Context, state: Arc<std::sync::Mutex<crate::update::State>>) {
        crate::update::spawn(ctx.clone(), state)
    }
    fn set_lang(&self, lang: &str) {
        i18n::set_lang(lang)
    }
    fn tray_actions(&self) -> Vec<TrayAction> {
        self.tray.borrow().as_ref().map(|t| t.rx.try_iter().collect()).unwrap_or_default()
    }
    fn tray(&self, cmd: TrayCmd) {
        // значка может не быть (Проводник не запущен) — тогда команде некуда идти
        self.tray.borrow_mut().iter_mut().for_each(|tr| match cmd {
            TrayCmd::Locked(v) => tr.set_locked(v),
            TrayCmd::ClickThrough(v) => tr.set_click_through(v),
            TrayCmd::Autostart(v) => tr.set_autostart(v),
            TrayCmd::Lang(en) => tr.set_lang(en),
            TrayCmd::CalendarIcon(day, light) => tr.set_calendar_icon(day, light),
        });
    }
    fn hotkeys_update(&self, keys: Vec<String>) {
        self.hotkeys.iter().for_each(|h| h.update(keys.clone()));
    }
    fn hotkeys_pressed(&self) -> Vec<usize> {
        self.hotkeys.as_ref().map(|h| h.rx.try_iter().collect()).unwrap_or_default()
    }
    fn hotkeys_ok(&self) -> Vec<bool> {
        self.hotkeys.as_ref().map(|h| h.ok.lock().unwrap().clone()).unwrap_or_default()
    }
    fn exit(&self) {
        crate::flush_coverage();
        std::process::exit(0)
    }
}

/// Переменные окружения для проверок без мыши и снимков (читаются один раз при запуске).
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Hooks {
    /// WCW_TEST_STATE=<файл> — живой тест: состояние виджета и его кнопки в экранных пикселях
    pub state_file: Option<String>,
    /// WCW_TEST_ARRANGE=<сек> — «Собрать в ряд» через столько секунд после запуска
    pub arrange_after: Option<f32>,
    /// WCW_TEST_MENU_AFTER=<сек> — открыть меню правой кнопки
    pub menu_after: Option<f32>,
    /// WCW_TEST_PANIC_AFTER=<сек> — паника в главном потоке (только debug)
    pub panic_after: Option<f32>,
    /// WCW_DEBUG_REPAINT — печатать, что будит перерисовку
    pub debug_repaint: bool,
    /// WCW_TRAY_DAY — число на значке трея вместо сегодняшнего
    pub tray_day: Option<u32>,
    /// WCW_TEST_EXPAND=clocks,calendar — раскрыть бейджи при старте
    pub expand: Option<String>,
    /// WCW_SETTINGS_HEIGHT — высота окна настроек; WCW_SETTINGS_SCROLL — прокрутка вкладки (снимки для README)
    pub settings_height: Option<f32>,
    pub settings_scroll: Option<f32>,
    /// WCW_TEST_STEPS=«сек:команда;…» — живой прогон: действия трея, меню, звуки, вопрос, выход (`App::test_step`)
    pub steps: Vec<(f32, String)>,
    /// WCW_TEST_QUIT=<файл> — файл появился: выйти как из трея (живой тест завершает программу штатно, и её
    /// счётчики покрытия записываются)
    pub quit_file: Option<String>,
}

/// «1.5:tray:Lock;3:beep» → [(1.5, "tray:Lock"), (3.0, "beep")]; записи без числа пропускаются.
fn parse_steps(v: &str) -> Vec<(f32, String)> {
    v.split(';').filter_map(|s| s.split_once(':')).filter_map(|(t, c)| Some((t.trim().parse().ok()?, c.trim().to_string()))).collect()
}

impl Hooks {
    pub fn from_env() -> Self {
        Self::from_vars(&|k| std::env::var(k).ok())
    }

    fn from_vars(var: &dyn Fn(&str) -> Option<String>) -> Self {
        let num = |k: &str| var(k).and_then(|v| v.parse::<f32>().ok());
        Self {
            state_file: var("WCW_TEST_STATE"),
            arrange_after: num("WCW_TEST_ARRANGE"),
            menu_after: num("WCW_TEST_MENU_AFTER"),
            panic_after: num("WCW_TEST_PANIC_AFTER"),
            debug_repaint: var("WCW_DEBUG_REPAINT").is_some(),
            tray_day: var("WCW_TRAY_DAY").and_then(|d| d.parse().ok()),
            expand: var("WCW_TEST_EXPAND"),
            settings_height: num("WCW_SETTINGS_HEIGHT"),
            settings_scroll: num("WCW_SETTINGS_SCROLL"),
            steps: parse_steps(&var("WCW_TEST_STEPS").unwrap_or_default()),
            quit_file: var("WCW_TEST_QUIT"),
        }
    }
}

/// Действие трея по имени (шаги живого прогона): «Lock», «Toggle», «Quit»…
fn tray_action_named(name: &str) -> Option<TrayAction> {
    Some(match name {
        "Show" => TrayAction::Show,
        "Settings" => TrayAction::Settings,
        "Calendar" => TrayAction::Calendar,
        "Toggle" => TrayAction::Toggle,
        "Lock" => TrayAction::Lock,
        "ClickThrough" => TrayAction::ClickThrough,
        "Rescue" => TrayAction::Rescue,
        "Autostart" => TrayAction::Autostart,
        "Quit" => TrayAction::Quit,
        _ => return None,
    })
}

/// Из чего собирается приложение: в программе — настоящие файлы, потоки и система, в тестах — свои.
pub(crate) struct Parts {
    pub cfg: AppConfig,
    pub notes: NotesData,
    pub pomo: (crate::pomodoro::State, Vec<crate::pomodoro::Session>),
    /// Папка данных (config.json, notes.json, pomodoro.json)
    pub data: std::path::PathBuf,
    pub os: Box<dyn Os>,
    pub hooks: Hooks,
    pub hwnd: isize,
    pub show_signal: Arc<AtomicBool>,
    pub cal: Arc<std::sync::Mutex<crate::calsync::Shared>>,
    pub cal_tx: Option<std::sync::mpsc::Sender<crate::calsync::Cmd>>,
    pub prod: Arc<std::sync::Mutex<crate::production::Shared>>,
    pub prod_tx: std::sync::mpsc::Sender<Vec<String>>,
    pub update: Arc<std::sync::Mutex<crate::update::State>>,
    pub start_hidden: bool,
    pub settings_tab: Option<usize>,
    pub tasks_open: bool,
}

/// Сколько виджет, поднятый щелчком по значку в трее, держится поверх окон после того, как курсор ушёл.
const PEEK: Duration = Duration::from_secs(5);

pub struct App {
    pub cfg: AppConfig,
    saved: AppConfig,
    save_at: Option<Instant>,
    m3: M3,
    m3_key: String,
    /// Последняя запись config.json не удалась — окно настроек показывает предупреждение
    pub save_failed: bool,
    // Ошибка загрузки запрещает и отложенную, и финальную запись конкретного файла.
    pub config_blocked: bool,
    pub notes_blocked: bool,
    pub notes_retry_error: Option<String>,
    /// Щелчок по значку в трее: до этого времени виджет поверх всех окон и не тусклый (иначе виджет на рабочем
    /// столе под окнами и в «Призраке» на щелчок никак не отзывался)
    peek_until: Option<Instant>,
    /// Задачи не записались на диск — окно задач об этом говорит.
    pub notes_save_failed: bool,
    /// Настройки, по которым виджет рисуется сейчас (режим, уровень и вид текущего состояния), и его палитра
    eff: AppConfig,
    wm3: M3,
    wm3_key: String,
    /// Что активно на экране при авто-переключении: рабочий стол или приложение
    auto_state: crate::contexts::State,
    auto_checked: Instant,
    fonts_family: String,
    /// Система (WinAPI, трей, звук, горячие клавиши); в тестах — подделка
    pub(crate) os: Box<dyn Os>,
    /// Папка данных: config.json, notes.json, pomodoro.json
    data: std::path::PathBuf,
    pub(crate) hooks: Hooks,
    show_signal: Arc<AtomicBool>,
    widget_visible: bool,
    /// Корневое окно сжато в прозрачную точку: виджет скрыт или режим «Отдельные карточки»
    root_tiny: bool,
    /// Где кнопка «Вернуть клики» в окне виджета (точки окна); есть только при «кликах сквозь виджет»
    restore_btn: Option<egui::Rect>,
    /// когда живой тест последний раз записал состояние (WCW_TEST_STATE)
    test_state_at: Option<Instant>,
    /// Окно-точка уведено за экран: у окна 1×1 Windows рисовала рамку — на экране был виден кружок
    root_parked: bool,
    /// Когда в последний раз поправляли размер окна под содержимое (смена масштаба монитора)
    size_fix_at: Option<Instant>,
    card_size_fix: std::collections::HashMap<crate::view_cards::Card, Instant>,
    hwnd: isize,
    applied: Applied,
    last_pos: Option<egui::Pos2>,
    positioned: bool,
    last_size: egui::Vec2,
    started: Instant,
    pending_rescue: bool,
    settings: SettingsUi,
    pub(crate) workspace: crate::navigation::Workspace,
    /// Задачи пользователя (notes.json) и отложенная запись
    pub notes: NotesData,
    notes_save_at: Option<Instant>,
    /// Выбранный день и месяц, который показывают сетки
    pub selected: NaiveDate,
    pub month: (i32, u32),
    /// Режим календаря, выбор месяца / года и начало последнего перехода (с направлением)
    pub nav: crate::calnav::Nav,
    cal_anim: Option<(Instant, f32)>,
    /// День, на который выделение сдвигается само в полночь
    today: NaiveDate,
    tasks_ui: TasksUi,
    /// Таймер Pomodoro и история сессий (pomodoro.json)
    pomo: crate::pomodoro::State,
    pomo_history: Vec<crate::pomodoro::Session>,
    pomo_saved: crate::pomodoro::State,
    pub reminders: crate::reminders::Reminders,
    /// Бейджи, раскрытые в карточку, и момент, когда курсор в последний раз был над виджетом
    expanded: std::collections::HashSet<crate::view_cards::Card>,
    last_inside: Instant,
    /// Уменьшение виджета, чтобы он помещался на экране (1 — не нужно)
    fit: f32,
    hotkeys_saved: Vec<String>,
    /// Идёт запись сочетания в настройках: свои глобальные клавиши отпущены (иначе нажатие ловит Windows,
    /// а не поле записи). Продлевается каждый кадр, пока поле ждёт нажатия.
    hotkeys_paused_until: Option<Instant>,
    pub update: std::sync::Arc<std::sync::Mutex<crate::update::State>>,
    /// Окна отдельных карточек: HWND и применённое к нему стекло
    card_glass: std::collections::HashMap<crate::view_cards::Card, (isize, bool, String)>,
    /// Куда программа сама поставила окно карточки и дошло ли оно туда (см. `card_moved`)
    card_place: std::collections::HashMap<crate::view_cards::Card, (egui::Pos2, Option<Instant>)>,
    /// Нажатие на свёрнутый бейдж: окно сразу начинает переноситься; если оно не сдвинулось — это был клик
    badge_press: Option<(crate::view_cards::Card, egui::Pos2, Instant)>,
    test_arranged: bool,
    test_menu: bool,
    /// Сколько шагов WCW_TEST_STEPS уже выполнено
    steps_done: usize,
    /// Действия трея из шагов живого прогона — обрабатываются вместе с настоящими
    test_tray: Vec<TrayAction>,
    /// Идёт ли фоновая проверка новой версии (включается и выключается вместе с настройкой)
    updates_running: bool,
    /// Внешние календари: общий с фоновым потоком список событий и канал команд
    pub cal: std::sync::Arc<std::sync::Mutex<crate::calsync::Shared>>,
    cal_tx: Option<std::sync::mpsc::Sender<crate::calsync::Cmd>>,
    cal_saved: (Vec<config::CalendarSource>, u64),
    pub(crate) external: Vec<crate::agenda::ExtEvent>,
    /// Производственный календарь: ответы сервиса, канал фонового потока и готовая карта особых дней
    pub prod: Arc<std::sync::Mutex<crate::production::Shared>>,
    prod_tx: std::sync::mpsc::Sender<Vec<String>>,
    special: Arc<crate::production::Special>,
    special_key: String,
    external_version: u64,
    reminders_checked: Option<Instant>,
    /// Число и тема панели задач, с которыми нарисован значок трея, и когда тему проверяли
    tray_icon: Option<(u32, bool)>,
    tray_checked: Option<Instant>,
}

impl App {
    /// `cfg` — настройки, уже прочитанные в `main` для размеров окна (файл читается при запуске один раз).
    pub fn new(cc: &eframe::CreationContext<'_>, cfg: AppConfig, config_blocked: bool, start_hidden: bool, settings_tab: Option<usize>) -> Self {
        platform::repair_autostart();
        i18n::set_lang(&cfg.language);
        cc.egui_ctx.set_fonts(fonts::build(&cfg.fonts.family));
        let ctx = cc.egui_ctx.clone();
        let show_signal = Arc::new(AtomicBool::new(false));
        let (flag, c) = (show_signal.clone(), ctx.clone());
        platform::listen_second_instance(move || {
            flag.store(true, Ordering::Relaxed);
            c.request_repaint();
        });
        let update = Arc::new(std::sync::Mutex::new(crate::update::State::default()));
        let cal = Arc::new(std::sync::Mutex::new(crate::calsync::Shared::default()));
        let prod = Arc::new(std::sync::Mutex::new(crate::production::Shared::default()));
        let prod_country = if !config_blocked && cfg.calendar.production.enabled { cfg.calendar.production.countries.clone() } else { vec![] };
        let os = RealOs { tray: std::cell::RefCell::new(Tray::new(ctx.clone(), cfg.window.locked, cfg.window.click_through)), hotkeys: Some(crate::hotkeys::Hotkeys::spawn(ctx.clone(), cfg.hotkeys.list())) };
        let data = config::data_dir();
        let (notes, notes_blocked) = tasks::load();
        let mut app = Self::from_parts(Parts {
            // Пустой список из резервных настроек не должен очищать кэш календарей.
            cal_tx: (!config_blocked).then(|| crate::calsync::spawn(ctx.clone(), cal.clone(), cfg.calendar.sources.clone(), cfg.calendar.sync_minutes)),
            prod_tx: crate::production::spawn(ctx, prod.clone(), prod_country),
            notes,
            pomo: load_pomodoro(&data),
            cfg,
            data,
            os: Box::new(os),
            hooks: Hooks::from_env(),
            hwnd: platform::hwnd_of(cc),
            show_signal,
            cal,
            prod,
            update,
            start_hidden,
            settings_tab,
            tasks_open: std::env::args().any(|a| a == "--tasks"),
        });
        app.config_blocked = config_blocked;
        app.notes_blocked = notes_blocked;
        if config_blocked || notes_blocked {
            app.navigate(crate::navigation::Destination::Settings);
        }
        app
    }

    /// Сборка приложения из готовых частей (в программе их даёт `new`, в тестах — свои).
    pub(crate) fn from_parts(p: Parts) -> Self {
        let cfg = p.cfg;
        let today = chrono::Local::now().date_naive();
        let keys = cfg.hotkeys.list();
        let expanded = p.hooks.expand.as_ref().map(|v| crate::card_menu::CARDS.into_iter().filter(|k| v.split(',').any(|x| x == k.key())).collect()).unwrap_or_default();
        Self {
            m3: M3::build(&cfg.theme.seed_color, true),
            m3_key: String::new(),
            save_failed: false,
            config_blocked: false,
            notes_blocked: false,
            notes_retry_error: None,
            peek_until: None,
            notes_save_failed: false,
            eff: cfg.clone(),
            wm3: M3::build(&cfg.theme.seed_color, true),
            wm3_key: String::new(),
            auto_state: Default::default(),
            auto_checked: Instant::now(),
            fonts_family: cfg.fonts.family.clone(),
            saved: cfg.clone(),
            cal_saved: (cfg.calendar.sources.clone(), cfg.calendar.sync_minutes),
            cfg,
            save_at: None,
            os: p.os,
            data: p.data,
            hooks: p.hooks,
            show_signal: p.show_signal,
            widget_visible: !p.start_hidden,
            root_tiny: false,
            restore_btn: None,
            test_state_at: None,
            root_parked: false,
            size_fix_at: None,
            card_size_fix: Default::default(),
            hwnd: p.hwnd,
            applied: Applied::default(),
            card_glass: Default::default(),
            card_place: Default::default(),
            badge_press: None,
            test_arranged: false,
            test_menu: false,
            steps_done: 0,
            test_tray: vec![],
            updates_running: false,
            hotkeys_saved: keys,
            hotkeys_paused_until: None,
            update: p.update,
            last_pos: None,
            positioned: false,
            last_size: egui::Vec2::ZERO,
            started: Instant::now(),
            pending_rescue: false,
            settings: SettingsUi::default(),
            workspace: crate::navigation::Workspace::new(p.settings_tab, p.tasks_open),
            notes: p.notes,
            notes_save_at: None,
            selected: today,
            month: (today.year(), today.month()),
            nav: crate::calnav::Nav::new(today),
            cal_anim: None,
            today,
            tasks_ui: TasksUi::default(),
            pomo: p.pomo.0.clone(),
            pomo_saved: p.pomo.0,
            pomo_history: p.pomo.1,
            reminders: Default::default(),
            expanded,
            last_inside: Instant::now(),
            fit: 1.0,
            cal_tx: p.cal_tx,
            cal: p.cal,
            external: vec![],
            prod_tx: p.prod_tx,
            prod: p.prod,
            special: Default::default(),
            special_key: String::from("-"),
            external_version: 0,
            reminders_checked: None,
            tray_icon: None,
            tray_checked: None,
        }
    }

    /// «Проверять новую версию»: проверка запускается и останавливается сразу, а не после перезапуска программы.
    /// Поток проверки держит состояние слабой ссылкой — новое состояние останавливает старый поток.
    fn sync_updates(&mut self, ctx: &egui::Context) {
        let enabled = !self.config_blocked && self.cfg.check_updates;
        if self.updates_running != enabled {
            let mut old = self.update.lock().unwrap();
            old.auto_install = false;
            let installed = old.installed.clone();
            drop(old);
            self.updates_running = enabled;
            self.update = Arc::new(std::sync::Mutex::new(crate::update::State { installed, ..Default::default() }));
            if self.updates_running {
                self.os.spawn_update_checker(ctx, self.update.clone());
            }
        }
        self.update.lock().unwrap().auto_install = enabled && self.cfg.auto_install;
    }

    /// Где лежит config.json (показывается в настройках).
    pub fn config_path(&self) -> std::path::PathBuf {
        self.data.join("config.json")
    }

    /// Папка данных программы.
    pub fn data_dir(&self) -> &std::path::Path {
        &self.data
    }

    pub fn retry_config(&mut self, ctx: &egui::Context) -> Result<(), String> {
        self.cfg = config::retry_read(&self.config_path(), AppConfig::from_json)?;
        if self.cal_tx.is_none() {
            let calendar = &self.cfg.calendar;
            self.cal_saved = (calendar.sources.clone(), calendar.sync_minutes);
            self.cal_tx = Some(crate::calsync::spawn(ctx.clone(), self.cal.clone(), calendar.sources.clone(), calendar.sync_minutes));
        }
        self.config_blocked = false;
        self.save_at = None;
        self.saved = self.cfg.clone();
        self.os.set_lang(&self.cfg.language);
        Ok(())
    }

    pub fn retry_notes(&mut self) -> Result<(), String> {
        self.notes = config::retry_read(&self.data.join("notes.json"), tasks::parse)?;
        self.notes_blocked = false;
        self.notes_retry_error = None;
        self.notes_save_at = None;
        Ok(())
    }

    fn save_config(&mut self) {
        if !self.config_blocked {
            self.save_failed = !config::save_to(&self.config_path(), &self.cfg);
        }
        self.save_at = None;
    }

    fn save_notes(&mut self) {
        if !self.notes_blocked {
            self.notes_save_failed = !tasks::save_to(&self.data.join("notes.json"), &self.notes);
        }
        self.notes_save_at = None;
    }

    fn save_now(&mut self) {
        self.save_config();
        self.save_notes();
    }

    /// Пересчёт темы при смене внешнего вида или системной темы.
    fn update_theme(&mut self, ctx: &egui::Context) {
        let system_dark = ctx.system_theme().map(|t| t == egui::Theme::Dark).unwrap_or(true);
        let dark = match self.cfg.theme.mode.as_str() {
            "light" => false,
            "dark" => true,
            _ => system_dark,
        };
        let key = format!("{dark}|{}", self.cfg.theme.seed_color);
        if key != self.m3_key {
            self.m3 = M3::build(&self.cfg.theme.seed_color, dark);
            self.m3_key = key;
            crate::theme::apply_settings_style(ctx, &self.m3);
        }
        let wkey = format!("{dark}|{}", self.eff.theme.seed_color);
        if wkey != self.wm3_key {
            self.wm3 = M3::build(&self.eff.theme.seed_color, dark);
            self.wm3_key = wkey;
        }
        if self.cfg.fonts.family != self.fonts_family {
            self.fonts_family = self.cfg.fonts.family.clone();
            ctx.set_fonts(fonts::build(&self.fonts_family));
        }
    }

    /// Изменения настроек: запись на диск с задержкой.
    fn sync_config(&mut self) {
        if self.cfg != self.saved {
            self.os.set_lang(&self.cfg.language);
            self.saved = self.cfg.clone();
            self.save_at = Some(Instant::now() + Duration::from_millis(400));
        }
        if self.save_at.is_some_and(|t| Instant::now() >= t) {
            self.save_config();
        }
        // Горячие клавиши: смена сочетаний в настройках и сработавшие нажатия
        let paused = self.hotkeys_paused_until.is_some_and(|t| Instant::now() < t);
        let keys = if paused { vec![] } else { self.cfg.hotkeys.list() };
        // часы перерисовываются каждую секунду — после записи сочетания клавиши займутся снова сами
        if keys != self.hotkeys_saved {
            self.os.hotkeys_update(keys.clone());
            self.hotkeys_saved = keys;
        }
        for i in self.os.hotkeys_pressed() {
            match i {
                0 => self.cycle_mode(),
                1 => {
                    self.open_tasks(self.today);
                }
                _ => {
                    if self.cfg.pomodoro.enabled {
                        self.act(Action::Pomodoro(crate::pomodoro::Cmd::Toggle));
                    }
                }
            }
        }
        // Список календарей изменился — сообщаем фоновому потоку
        let cal_now = (self.cfg.calendar.sources.clone(), self.cfg.calendar.sync_minutes);
        if cal_now != self.cal_saved {
            if let Some(tx) = &self.cal_tx {
                let _ = tx.send(crate::calsync::Cmd::Config(cal_now.0.clone(), cal_now.1));
                self.cal_saved = cal_now;
            }
        }
        // Производственный календарь: карта особых дней пересчитывается при смене настроек, года или данных
        let p = &self.cfg.calendar.production;
        let countries = if !self.config_blocked && p.enabled { p.countries.clone() } else { vec![] };
        let en = self.cfg.language == "en";
        let head = format!("{}|{}|", p.enabled, countries.join(","));
        let key = format!("{head}{}|{}|{en}|{}", p.show_shortened, self.today.year(), self.prod.lock().unwrap().version);
        if key != self.special_key {
            if !self.special_key.starts_with(&head) {
                let _ = self.prod_tx.send(countries.clone());
            }
            let years = self.today.year() - 1..=self.today.year() + 1;
            let map = crate::production::merge(&countries, years, &self.prod.lock().unwrap(), p.show_shortened, en);
            self.special = Arc::new(map);
            self.special_key = key;
        }
        // Фоновый поток загрузил события — берём свежий список
        let version = self.cal.lock().unwrap().version;
        if version != self.external_version {
            self.external = crate::calsync::all_events(&self.cal);
            self.external_version = version;
        }
        if self.notes_save_at.is_some_and(|t| Instant::now() >= t) {
            self.save_notes();
        }
    }

    /// Зажата клавиша, возвращающая виджет при «кликах сквозь» (настройка `window.reveal_key`).
    fn reveal_held(&self) -> bool {
        self.os.reveal_down(&self.cfg.window.reveal_key)
    }

    /// Виджет поднят щелчком по значку в трее и ещё не опустился.
    fn peeking(&self) -> bool {
        self.peek_until.is_some_and(|t| Instant::now() < t)
    }

    /// Уровень окна виджета: из настроек, а пока виджет поднят щелчком по трею — поверх всех окон.
    fn window_level(&self) -> &str {
        if self.peeking() { "top" } else { &self.eff.window.level }
    }

    /// Курсор над виджетом в тусклом состоянии «Призрака»?
    fn ghost_dimmed(&self) -> bool {
        let Some(when) = self.cfg.window.ghost_mode() else { return false };
        if self.peeking() {
            return false;
        }
        // зажатая клавиша (Ctrl по умолчанию) при «кликах сквозь» возвращает виджет (как в Material HUD)
        if when == "always" && self.reveal_held() {
            return false;
        }
        let over = self.os.cursor_over(self.hwnd);
        match when {
            "always" => true,
            "away" => !over,
            _ => over,
        }
    }

    /// Применяет к окну «клики сквозь», уровень окна, стекло и язык трея — только при изменении.
    fn apply_window(&mut self, ctx: &egui::Context, dimmed: bool) {
        let w = &self.cfg.window;
        // окно-точка мышь не ловит
        // при «кликах сквозь» окно ловит мышь только над кнопкой «Вернуть клики» (курсор проверяем сами:
        // сквозное окно событий мыши не получает)
        let over_btn = w.click_through && (self.reveal_held() || self.restore_btn.is_some_and(|r| cursor_over_rect(&*self.os, ctx, self.hwnd, r)));
        if w.click_through {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let pass = (w.click_through && !over_btn) || self.root_tiny;
        if self.applied.passthrough != Some(pass) {
            ctx.send_viewport_cmd(ViewportCommand::MousePassthrough(pass));
            self.applied.passthrough = Some(pass);
        }
        if self.applied.click_through != Some(w.click_through) {
            self.os.tray(TrayCmd::ClickThrough(w.click_through));
            self.applied.click_through = Some(w.click_through);
        }
        if self.applied.locked != Some(w.locked) {
            self.os.tray(TrayCmd::Locked(w.locked));
            self.applied.locked = Some(w.locked);
        }
        // поднятый щелчком по трею виджет держится, пока курсор над ним, и опускается через PEEK после
        if self.peeking() {
            if self.os.cursor_over(self.hwnd) {
                self.peek_until = Some(Instant::now() + PEEK);
            }
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        let level = self.window_level().to_string();
        if self.applied.level != level {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(match level.as_str() {
                "desktop" => WindowLevel::AlwaysOnBottom,
                "normal" => WindowLevel::Normal,
                _ => WindowLevel::AlwaysOnTop,
            }));
            if level == "top" {
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            self.applied.level = level;
        }
        // Стекло включено всегда; прозрачным виджет становится только в тусклом состоянии «Призрака»
        let glass = (self.cfg.theme.backdrop && self.cfg.theme.panel_glass && !dimmed && !self.root_tiny, self.cfg.theme.panel_corners.clone());
        if self.applied.glass.as_ref() != Some(&glass) {
            self.os.set_glass(self.hwnd, glass.0, &glass.1);
            self.applied.glass = Some(glass);
        }
        if self.applied.lang != self.cfg.language {
            self.os.tray(TrayCmd::Lang(self.cfg.language == "en"));
            self.applied.lang = self.cfg.language.clone();
        }
    }

    /// «Показать / скрыть виджет». Само окно показывает и прячет `sync_root_visibility`.
    fn set_visible(&mut self, ctx: &egui::Context, on: bool) {
        self.widget_visible = on;
        // «Показать виджет» включает и состояние, в котором он был выключен
        if on {
            let state = self.state();
            crate::contexts::look_mut(&mut self.cfg, state).enabled = true;
        }
        ctx.request_repaint();
    }

    fn free_mode(&self) -> bool {
        self.eff.view.mode == "free"
    }

    /// Текущее состояние виджета: на рабочем столе или поверх приложений.
    pub fn state(&self) -> crate::contexts::State {
        crate::contexts::current(&self.cfg, self.auto_state)
    }

    fn look(&self) -> &config::Look {
        crate::contexts::look(&self.cfg, self.state())
    }

    /// Корневое окно нужно, когда виджет показан и режим — не «Отдельные карточки». Когда не нужно, оно НЕ
    /// прячется, а сжимается в прозрачную точку без мыши. Причина: кадры скрытого окна eframe 0.37 рисует в обход
    /// обычного пути (`check_redraw_requests`), и в таком кадре нельзя создать новое окно — появление карточки,
    /// окна настроек или напоминания закрывало программу с «the user callback was never called» (crash.log 01.12).
    fn sync_root_visibility(&mut self, _ctx: &egui::Context) {
        self.root_tiny = !(self.widget_visible && self.look().enabled && !self.free_mode());
        // виджет снова нужен — вернуть окно с края экрана на сохранённое место
        if !self.root_tiny && self.root_parked {
            self.root_parked = false;
            self.positioned = false;
            self.last_size = egui::Vec2::ZERO;
        }
    }

    fn handle_tray(&mut self, ctx: &egui::Context) {
        let mut actions = std::mem::take(&mut self.test_tray);
        actions.extend(self.os.tray_actions());
        for a in actions {
            match a {
                // щелчок по значку: показать и поднять поверх окон на время PEEK
                TrayAction::Show => {
                    self.set_visible(ctx, true);
                    self.peek_until = Some(Instant::now() + PEEK);
                }
                TrayAction::Settings => self.navigate(crate::navigation::Destination::Settings),
                TrayAction::Menu(id) => self.menu_action(&id),
                TrayAction::Calendar => self.open_tasks(self.today),
                // скрытый в текущем состоянии («Показывать на рабочем столе» выключено) виджет — тоже скрытый:
                // раньше первое нажатие «прятало» и без того невидимый виджет и ничего не меняло на экране
                TrayAction::Toggle => {
                    let shown = self.widget_visible && self.look().enabled;
                    self.set_visible(ctx, !shown);
                }
                TrayAction::Lock => self.cfg.window.locked = !self.cfg.window.locked,
                TrayAction::ClickThrough => self.cfg.window.click_through = !self.cfg.window.click_through,
                TrayAction::Rescue => self.pending_rescue = true,
                TrayAction::Autostart => {
                    if let Err(e) = self.os.set_autostart(!self.os.autostart_enabled()) {
                        self.settings.notify(crate::i18n::tv("Не удалось изменить автозапуск. {e}", &[("e", &e)]));
                        self.navigate(crate::navigation::Destination::Settings);
                    }
                    self.os.tray(TrayCmd::Autostart(self.os.autostart_enabled()));
                }
                TrayAction::Quit => {
                    self.save_now();
                    self.os.exit();
                    return;
                }
            }
        }
        // Повторный запуск программы: показать виджет и открыть настройки
        if self.show_signal.swap(false, Ordering::Relaxed) {
            self.set_visible(ctx, true);
            self.navigate(crate::navigation::Destination::Settings);
        }
    }

    /// «Вернуть виджет на экран»: показать, снять закрепление и «клики сквозь», поставить в правый верхний угол.
    fn rescue(&mut self, ctx: &egui::Context) {
        // отдельные карточки возвращаются в исходный ряд
        self.cfg.card_windows.clear();
        self.cfg.window.locked = false;
        self.cfg.window.click_through = false;
        self.set_visible(ctx, true);
        self.reset_position(ctx);
    }

    fn reset_position(&mut self, ctx: &egui::Context) {
        let monitor = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1920.0, 1080.0));
        let size = self.last_size.max(vec2(200.0, 100.0));
        let p = pos2((monitor.x - size.x - 24.0).max(0.0), 24.0);
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(p));
        self.cfg.window.x = Some(p.x);
        self.cfg.window.y = Some(p.y);
        self.last_pos = Some(p);
    }

    fn widget_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, dimmed: bool) {
        let now = chrono::Utc::now();
        let local_now = chrono::Local::now().naive_local();
        // Новый день — выделение переходит на сегодня
        if local_now.date() != self.today {
            if self.selected == self.today {
                self.selected = local_now.date();
                self.month = (self.selected.year(), self.selected.month());
            }
            self.today = local_now.date();
        }
        let snap = self.snapshot();
        // календарь листается или меняет вид — кадры до конца перехода
        if self.cal_anim().0 < 1.0 {
            ctx.request_repaint();
        }
        // Pomodoro: время фазы вышло — следующая фаза и сигнал
        let now_ms = now.timestamp_millis();
        if self.cfg.pomodoro.enabled {
            let rules = self.pomo_rules();
            if let Some(ev) = self.pomo.tick(rules, now_ms, &mut self.pomo_history) {
                self.pomo_phase_ended(ev);
            }
        }
        if self.pomo != self.pomo_saved {
            save_pomodoro(&self.data, &self.pomo, &self.pomo_history);
            self.pomo_saved = self.pomo.clone();
        }
        if self.root_tiny {
            let dot = vec2(1.0, 1.0);
            if self.last_size != dot {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(dot));
                self.last_size = dot;
            }
            if !self.root_parked {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(-30000.0, -30000.0)));
                self.root_parked = true;
            }
            // корневое окно не нужно: «Отдельные карточки» — или виджет скрыт, тогда скрыты и все его окна, таймер тоже
            let kinds = if self.free_mode() { view::free_cards(&self.cfg, self.pomo.phase == crate::pomodoro::Phase::Idle) } else { vec![] };
            self.cards_ui(ctx, kinds, &snap, now, local_now, now_ms);
            return;
        }
        let scene = view::build(ctx, &Input { cfg: &self.eff, m3: &self.wm3, now, local_now, en: self.cfg.language == "en", snap: &snap, selected: self.selected, month: self.month, nav: self.nav, anim: self.cal_anim(), pomo: &self.pomo, now_ms, expanded: &self.expanded });
        // Виджет больше экрана уменьшается целиком, чтобы помещаться (с небольшим запасом под панель задач)
        let monitor = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1920.0, 1080.0));
        let look = self.look().clone();
        let zoom = look.scale / 100.0;
        let fit = ((monitor.x - 16.0) / (scene.size.x * zoom)).min((monitor.y - 64.0) / (scene.size.y * zoom)).clamp(0.4, 1.0);
        self.fit = (fit * 100.0).floor() / 100.0 * zoom;
        let mut scene = scene;
        if (self.fit - 1.0).abs() > 0.001 {
            let tr = egui::emath::TSTransform::new(egui::Vec2::ZERO, self.fit);
            for s in &mut scene.shapes {
                s.transform(tr);
            }
            for (r, _) in &mut scene.hits {
                *r = tr * *r;
            }
            scene.size = (scene.size * self.fit).ceil();
        }
        // Значок «клики сквозь виджет» (как в Material HUD) в пустом скруглении правого нижнего угла: виден всегда;
        // при «кликах сквозь» только он ловит мышь. Не тускнеет вместе с виджетом — рисуется отдельно, поверх.
        let through = self.cfg.window.click_through;
        let (inset, radius) = if self.eff.view.mode == "pill" { (0.0, 0.0) } else { (view::MARGIN, self.eff.layout.radius) };
        let center = if self.eff.view.mode == "pill" && !self.eff.compact.vertical {
            // капсула в строку низкая: значок — в её правом поле, по центру высоты (поле шире значка)
            pos2(scene.size.x - 12.0, scene.size.y / 2.0)
        } else {
            view::badge_center(scene.size, inset, radius)
        };
        let r = egui::Rect::from_center_size(center, vec2(view::BADGE_R * 2.0, view::BADGE_R * 2.0));
        let hover = cursor_over_rect(&*self.os, ctx, self.hwnd, r);
        let btn_shapes = view::touch_badge(center, through, &self.wm3, hover);
        view::add_toggle_hits(&mut scene.hits, center, through);
        self.restore_btn = Some(r);
        // Размер окна — по содержимому. Если окно оказалось другого размера (перенесли на монитор с другим масштабом:
        // точек в окне стало больше или меньше), поправляем — не чаще двух раз в секунду и не во время перетаскивания.
        let actual = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size()));
        let off = actual.is_some_and(|a| (a - scene.size).length() > 1.5) && !self.os.left_button_down() && self.size_fix_at.is_none_or(|t| t.elapsed() > Duration::from_millis(500));
        if (scene.size - self.last_size).length() > 0.5 || off {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(scene.size));
            self.last_size = scene.size;
            if off {
                self.size_fix_at = Some(Instant::now());
            }
        }
        let mut painter = ui.painter().clone();
        let opacity = look.opacity / 100.0 * if dimmed { self.cfg.window.ghost_opacity / 100.0 } else { 1.0 };
        if opacity < 1.0 {
            painter.set_opacity(opacity);
        }
        // Общая подложка: подкраска всей стеклянной панели под карточками (углы — как у окна)
        let panel = self.cfg.theme.panel_opacity / 100.0;
        if panel > 0.0 {
            let radius = match self.cfg.theme.panel_corners.as_str() {
                "square" => 0,
                "small" => 4,
                _ => 8,
            };
            painter.rect_filled(egui::Rect::from_min_size(egui::Pos2::ZERO, scene.size), radius, crate::theme::alpha(self.wm3.surface, panel));
        }
        painter.extend(scene.shapes);
        ui.painter().extend(btn_shapes);
        // Ручка внизу общей подложки (как у отдельных карточек): при «только за ручку» виджет тянется только за неё.
        // Она стоит в нижнем поле виджета (MARGIN), поэтому место под неё не нужно. У мини-бейджа ручки нет.
        let handle_only = self.cfg.window.drag_handle && self.eff.view.mode != "pill";
        let handle = (handle_only && !self.cfg.window.locked).then(|| view::widget_handle(scene.size));
        if let Some(h) = handle {
            let col = if self.wm3.dark { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 217) } else { egui::Color32::from_rgba_unmultiplied(0, 0, 0, 153) };
            let inside = self.os.cursor_over(self.hwnd);
            // капсула отдельно от карточек: в нижнем поле, в 4 px под ними (поле — 10 px, MARGIN в view.rs)
            let bar = egui::Rect::from_min_size(pos2(h.center().x - 18.0, scene.size.y - 6.0), vec2(36.0, 5.0));
            painter.rect_filled(bar, 3, crate::theme::alpha(col, if inside { 1.0 } else { 0.4 }));
        }
        // Раскрытые бейджи сами сворачиваются, когда курсор ушёл с виджета на шесть секунд
        if !self.expanded.is_empty() {
            if self.os.cursor_over(self.hwnd) {
                self.last_inside = Instant::now();
            } else if self.last_inside.elapsed() > Duration::from_secs(6) {
                self.expanded.clear();
            }
            ctx.request_repaint_after(Duration::from_millis(500));
        }

        // Живой функциональный тест (scripts/live-test.ps1): WCW_TEST_STATE=<файл> — состояние виджета и его
        // кнопки в экранных пикселях, чтобы скрипт кликал настоящей мышью в нужное место
        if let Some(path) = self.hooks.state_file.clone() {
            if self.test_state_at.is_none_or(|t| t.elapsed() > Duration::from_millis(200)) {
                self.test_state_at = Some(Instant::now());
                let ppp = ctx.pixels_per_point();
                let origin = ctx.input(|i| i.viewport().inner_rect.map(|r| r.min)).unwrap_or(egui::Pos2::ZERO);
                let mut out = format!("ghost\t{:?}\tover={}\tmode={}\n", self.cfg.window.ghost_mode(), self.os.cursor_over(self.hwnd), self.eff.view.mode) + &format!("dimmed\t{dimmed}\nclick_through\t{}\nexpanded\t{:?}\nsize\t{}\t{}\n", self.cfg.window.click_through, self.expanded.iter().map(|k| k.key()).collect::<Vec<_>>(), scene.size.x * ppp, scene.size.y * ppp);
                for (r, a) in &scene.hits {
                    let (a0, a1) = ((origin + r.min.to_vec2()) * ppp, (origin + r.max.to_vec2()) * ppp);
                    out += &format!("hit\t{a:?}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\n", a0.x, a0.y, a1.x, a1.y);
                }
                let _ = std::fs::write(&path, out);
            }
        }
        // Клик по кнопке, дню сетки или флажку задачи; по свободному месту — перетаскивание.
        // Оно начинается сразу по нажатию: после сдвига на несколько px Windows перенос уже не начинает.
        let area = egui::Rect::from_min_size(egui::Pos2::ZERO, scene.size);
        let pointer = ctx.input(|i| i.pointer.interact_pos());
        let hit = pointer.and_then(|p| scene.hits.iter().find(|(r, _)| r.contains(p)).map(|(_, a)| a.clone()));
        let over_handle = handle.is_some_and(|h| pointer.is_some_and(|p| h.contains(p)));
        if over_handle {
            ctx.set_cursor_icon(if self.os.left_button_down() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        } else if hit.is_some() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        // Правая кнопка — меню быстрых настроек
        if ctx.input(|i| i.pointer.secondary_pressed()) && pointer.is_some_and(|p| area.contains(p)) {
            self.os.show_context_menu(self.hwnd, &self.context_menu(None));
        }
        if ctx.input(|i| i.pointer.primary_pressed()) {
            match (hit, pointer) {
                _ if over_handle => ctx.send_viewport_cmd(ViewportCommand::StartDrag),
                (Some(action), _) => self.act(action),
                (None, Some(p)) if !self.cfg.window.locked && !handle_only && area.contains(p) => ctx.send_viewport_cmd(ViewportCommand::StartDrag),
                _ => {}
            }
        }
        // Одна группа переходов за границей всей панели, независимо от раскладки её колонок.
        if self.eff.view.mode != "pill" && self.eff.view.show_clocks
            && (!self.eff.badges.clocks.on || self.expanded.contains(&crate::view_cards::Card::Clocks)) {
            if let Some(anchor) = ctx.input(|i| i.viewport().outer_rect) {
                let level = match self.window_level() {
                    "desktop" => WindowLevel::AlwaysOnBottom,
                    "normal" => WindowLevel::Normal,
                    _ => WindowLevel::AlwaysOnTop,
                };
                let bar = crate::navigation::Shortcuts {
                    anchor, level, opacity, scale: self.fit.clamp(0.85, 1.5),
                    pass: through && !self.reveal_held(),
                    work: self.os.work_area(self.hwnd).map(|w| w.map(|n| n / ctx.pixels_per_point())),
                };
                if let Some(dest) = bar.show(ctx, &self.wm3) {
                    self.act(Action::Navigate(dest));
                }
            }
        }
        // таймер отдельным окном рядом с виджетом
        let kinds = if self.pomo_window_shown() { vec![crate::view_cards::Card::Pomodoro] } else { vec![] };
        self.cards_ui(ctx, kinds, &snap, now, local_now, now_ms);
    }

    /// Режим «Отдельные карточки»: каждая карточка — своё прозрачное окно со своим стеклом; тянется мышью,
    /// положение запоминается в `cardWindows`.
    fn cards_ui(&mut self, ctx: &egui::Context, kinds: Vec<crate::view_cards::Card>, snap: &Snapshot, now: chrono::DateTime<chrono::Utc>, local_now: chrono::NaiveDateTime, now_ms: i64) {
        use crate::view_cards::Card;
        if !self.widget_visible || !self.look().enabled {
            return;
        }
        let look_opacity = self.look().opacity / 100.0;
        let zoom = self.look().scale / 100.0;
        let monitor = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1920.0, 1080.0));
        let en = self.cfg.language == "en";
        let mut actions: Vec<Action> = vec![];
        let mut moved: Vec<(Card, egui::Pos2)> = vec![];
        let mut menu_for: Option<(isize, Card)> = None;
        let mut any_inside = false;
        // живой тест (WCW_TEST_STATE): карточки и их кнопки в экранных пикселях — в файл `<…>.cards`
        let test_path = self.hooks.state_file.clone();
        let mut test_lines: Vec<String> = vec![];
        for (i, kind) in kinds.iter().copied().enumerate() {
            let mut scene = view::build_card(ctx, &Input { cfg: &self.eff, m3: &self.wm3, now, local_now, en, snap, selected: self.selected, month: self.month, nav: self.nav, anim: self.cal_anim(), pomo: &self.pomo, now_ms, expanded: &self.expanded }, kind);
            if (zoom - 1.0).abs() > 0.001 {
                let tr = egui::emath::TSTransform::new(egui::Vec2::ZERO, zoom);
                for s in &mut scene.shapes {
                    s.transform(tr);
                }
                for (r, _) in &mut scene.hits {
                    *r = tr * *r;
                }
                scene.size = (scene.size * zoom).ceil();
            }
            let through = self.cfg.window.click_through;
            let card_hwnd0 = self.card_glass.get(&kind).map_or(0, |e| e.0);
            // свёрнутый бейдж — в отведённом для значка месте, иначе — в пустом скруглении угла карточки
            let (badge_on, badge_vertical) = crate::view_cards::badge_state(&self.eff, kind);
            let center = if badge_on && !self.expanded.contains(&kind) {
                crate::view_cards::badge_toggle_at(scene.size, badge_vertical)
            } else {
                view::badge_center(scene.size, 0.0, view::window_corner(&self.cfg))
            };
            let r = egui::Rect::from_center_size(center, vec2(view::BADGE_R * 2.0, view::BADGE_R * 2.0));
            let hover = cursor_over_rect(&*self.os, ctx, card_hwnd0, r);
            let btn_shapes = view::touch_badge(center, through, &self.wm3, hover);
            view::add_toggle_hits(&mut scene.hits, center, through);
            // при «кликах сквозь» мышь ловят только значок и зажатая клавиша
            let card_pass = through && !hover && !self.reveal_held();
            if through {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            // несдвинутые карточки стоят в ряд от правого верхнего угла
            let saved = self.cfg.card_windows.get(kind.key()).copied().unwrap_or_default();
            let pos = match (saved.x, saved.y) {
                (Some(x), Some(y)) if x > -monitor.x && x < monitor.x * 3.0 && y > -200.0 && y < monitor.y * 3.0 => pos2(x, y),
                _ => pos2((monitor.x - 24.0 - 370.0 * (i as f32 + 1.0)).max(0.0), 24.0),
            };
            // у каждой карточки свой уровень: отмеченные «поверх всех окон» — сверху, остальные — как виджет
            let level = match config::card_level(&self.cfg.cards_on_top, kind.key(), self.window_level()) {
                "desktop" => WindowLevel::AlwaysOnBottom,
                "normal" => WindowLevel::Normal,
                _ => WindowLevel::AlwaysOnTop,
            };
            let title = format!("Windows Time Widget · {}", kind.key());
            let builder = egui::ViewportBuilder::default()
                .with_title(&title)
                .with_transparent(true)
                .with_decorations(false)
                .with_taskbar(false)
                .with_resizable(false)
                .with_window_level(level)
                .with_mouse_passthrough(card_pass)
                .with_inner_size(scene.size)
                .with_position(pos);
            // «Призрак» у каждой карточки свой: тусклой становится та, над которой (или не над которой) курсор
            let card_hwnd = self.card_glass.get(&kind).map_or(0, |e| e.0);
            let w = &self.cfg.window;
            let dimmed = !self.peeking() && w.ghost_mode().is_some_and(|when| if when == "always" { !self.reveal_held() } else { self.os.cursor_over(card_hwnd) != (when == "away") });
            let card_opacity = look_opacity * if dimmed { w.ghost_opacity / 100.0 } else { 1.0 };
            let glass_want = (self.cfg.theme.backdrop && !dimmed, self.cfg.theme.panel_corners.clone());
            // Программа сама сменила место окна («Собрать в ряд», сброс) — ждём, пока окно туда дойдёт
            let place = self.card_place.entry(kind).or_insert((pos, Some(Instant::now())));
            if (place.0 - pos).length() > 0.5 {
                *place = (pos, Some(Instant::now()));
            }
            let settling = place.1;
            let mut settled = false;
            let locked = self.cfg.window.locked;
            let panel = self.cfg.theme.panel_opacity / 100.0;
            let panel_color = crate::theme::alpha(self.wm3.surface, panel);
            let size = scene.size;
            // Свёрнутый бейдж тянется за себя целиком; раскрытая карточка — за ручку сверху (или за любое место)
            let collapsed = crate::view_cards::badge_state(&self.cfg, kind).0 && !self.expanded.contains(&kind);
            // ручка есть и у бейджа: за неё он тянется, а клик по самому бейджу только раскрывает его
            let handle_only = self.cfg.window.drag_handle;
            let handle = (!locked && handle_only).then(|| view::card_handle(size));
            let handle_col = if self.wm3.dark { egui::Color32::from_rgba_unmultiplied(255, 255, 255, 217) } else { egui::Color32::from_rgba_unmultiplied(0, 0, 0, 153) };
            let mut press = self.badge_press.filter(|b| b.0 == kind);
            let mut clock_anchor = None;
            let mut wrong_size = false;
            crate::app::show_child(ctx, egui::ViewportId::from_hash_of(("card", kind.key())), builder, |ui, _class| {
                let vctx = ui.ctx().clone();
                if kind == Card::Clocks && !collapsed {
                    clock_anchor = vctx.input(|i| i.viewport().outer_rect).map(|r| (r, vctx.pixels_per_point()));
                }
                let mut painter = ui.painter().clone();
                if card_opacity < 1.0 {
                    painter.set_opacity(card_opacity);
                }
                if panel > 0.0 {
                    painter.rect_filled(egui::Rect::from_min_size(egui::Pos2::ZERO, size), 8, panel_color);
                }
                painter.extend(scene.shapes.clone());
                ui.painter().extend(btn_shapes.clone());
                let area = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                let pointer = vctx.input(|i| i.pointer.interact_pos());
                let inside = vctx.input(|i| i.pointer.has_pointer());
                if inside {
                    any_inside = true;
                }
                // ручка: видна слабо и проявляется, когда курсор над карточкой
                if let Some(h) = handle {
                    let bar = view::handle_bar(h);
                    painter.rect_filled(bar, 3, crate::theme::alpha(handle_col, if inside { 1.0 } else { 0.4 }));
                }
                let over_handle = handle.is_some_and(|h| pointer.is_some_and(|p| h.contains(p)));
                let hit = pointer.and_then(|p| scene.hits.iter().find(|(r, _)| r.contains(p)).map(|(_, a)| a.clone()));
                let grab = if self.os.left_button_down() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab };
                if over_handle || (collapsed && !locked && !handle_only && hit.is_some()) {
                    vctx.set_cursor_icon(grab);
                } else if hit.is_some() {
                    vctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                } else if !locked && !handle_only && pointer.is_some_and(|p| area.contains(p)) {
                    // свободное место карточки — за него её тянут
                    vctx.set_cursor_icon(grab);
                }
                if vctx.input(|i| i.pointer.secondary_pressed()) && pointer.is_some_and(|p| area.contains(p)) {
                    menu_for = Some((self.os.find_window(&title), kind));
                }
                let at = vctx.input(|i| i.viewport().outer_rect.map(|r| r.min));
                if test_path.is_some() {
                    let ppp = vctx.pixels_per_point();
                    let origin = vctx.input(|i| i.viewport().inner_rect.map(|r| r.min)).unwrap_or(egui::Pos2::ZERO);
                    test_lines.push(format!("card	{}	dimmed={dimmed}	collapsed={collapsed}	size={}x{}	hwnd={card_hwnd}	found={}	over={}	at={:?}", kind.key(), size.x * ppp, size.y * ppp, self.os.find_window(&title), self.os.cursor_over(card_hwnd), origin * ppp));
                    for (r, a) in &scene.hits {
                        let (a0, a1) = ((origin + r.min.to_vec2()) * ppp, (origin + r.max.to_vec2()) * ppp);
                        test_lines.push(format!("hit	{}	{a:?}	{:.0}	{:.0}	{:.0}	{:.0}", kind.key(), a0.x, a0.y, a1.x, a1.y));
                    }
                }
                // окно карточки не того размера (другой масштаб монитора) — поправим после кадра
                wrong_size = vctx.input(|i| i.viewport().inner_rect.map(|r| r.size())).is_some_and(|a| (a - size).length() > 1.5) && !self.os.left_button_down();
                if vctx.input(|i| i.pointer.primary_pressed()) {
                    match (hit, pointer) {
                        _ if over_handle => vctx.send_viewport_cmd(ViewportCommand::StartDrag),
                        // свёрнутый бейдж: сразу переносим окно, а клик (раскрыть) — если окно не сдвинулось
                        (Some(Action::ExpandBadge(_)), _) if collapsed && !locked && !handle_only => {
                            if let Some(at) = at {
                                press = Some((kind, at, Instant::now()));
                            }
                            vctx.send_viewport_cmd(ViewportCommand::StartDrag);
                        }
                        (Some(a), _) => actions.push(a),
                        (None, Some(p)) if !locked && !handle_only && area.contains(p) => vctx.send_viewport_cmd(ViewportCommand::StartDrag),
                        _ => {}
                    }
                }
                if let (Some((_, start, t)), Some(now_at)) = (press, at) {
                    if !self.os.left_button_down() && t.elapsed() > Duration::from_millis(40) {
                        if (now_at - start).length() <= 3.0 {
                            actions.push(Action::ExpandBadge(kind));
                        }
                        press = None;
                    }
                }
                // новое положение запоминаем, когда кнопку отпустили
                if let Some(p) = at {
                    match card_moved(pos, p, vctx.input(|i| i.pointer.any_down()), settling.map(|t| t.elapsed())) {
                        CardMove::Settled => settled = true,
                        CardMove::Dragged => moved.push((kind, p)),
                        CardMove::Wait => {}
                    }
                }
            });
            if let Some((anchor, ppp)) = clock_anchor {
                let bar = crate::navigation::Shortcuts {
                    anchor, level, opacity: card_opacity, scale: (zoom * self.eff.card_scale.clocks / 100.0).clamp(0.85, 1.5),
                    pass: through && !self.reveal_held(),
                    work: self.os.work_area(card_hwnd).map(|w| w.map(|n| n / ppp)),
                };
                if let Some(dest) = bar.show(ctx, &self.wm3) {
                    actions.push(Action::Navigate(dest));
                }
            }
            if wrong_size && self.card_size_fix.get(&kind).is_none_or(|t| t.elapsed() > Duration::from_millis(500)) {
                ctx.send_viewport_cmd_to(egui::ViewportId::from_hash_of(("card", kind.key())), ViewportCommand::InnerSize(size));
                self.card_size_fix.insert(kind, Instant::now());
            }
            match press {
                Some(p) => self.badge_press = Some(p),
                None if self.badge_press.is_some_and(|b| b.0 == kind) => self.badge_press = None,
                None => {}
            }
            if let (true, Some(place)) = (settled, self.card_place.get_mut(&kind)) {
                place.1 = None;
            }
            // стекло у окна карточки: HWND находим по заголовку, применяем один раз и при смене настроек
            let entry = self.card_glass.get(&kind).cloned();
            if entry.as_ref().is_none_or(|(h, on, corners)| *h == 0 || (*on, corners) != (glass_want.0, &glass_want.1)) {
                let hwnd = self.os.find_window(&title);
                if hwnd != 0 {
                    self.os.set_glass(hwnd, glass_want.0, &glass_want.1);
                    self.card_glass.insert(kind, (hwnd, glass_want.0, glass_want.1.clone()));
                }
            }
        }
        // окна карточек, которые скрыли, при следующем показе создаются заново — их стекло нужно применить снова
        let shown = kinds;
        self.card_glass.retain(|k, _| shown.contains(k));
        self.card_place.retain(|k, _| shown.contains(k));
        for (kind, p) in moved {
            self.cfg.card_windows.insert(kind.key().to_string(), config::CardPos { x: Some(p.x.round()), y: Some(p.y.round()) });
        }
        for a in actions {
            self.act(a);
        }
        if let Some(path) = &test_path {
            let _ = std::fs::write(format!("{path}.cards"), test_lines.join("\n"));
        }
        if let Some((hwnd, card)) = menu_for {
            self.os.show_context_menu(hwnd, &self.context_menu(Some(card)));
        }
        if !self.expanded.is_empty() {
            if any_inside {
                self.last_inside = Instant::now();
            } else if self.last_inside.elapsed() > Duration::from_secs(6) {
                self.expanded.clear();
            }
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    /// Запоминаем позицию окна виджета после перетаскивания.
    fn track_position(&mut self, ctx: &egui::Context) {
        if !self.positioned {
            self.positioned = true;
            match (self.cfg.window.x, self.cfg.window.y) {
                (Some(x), Some(y)) => {
                    // окно могло остаться за пределами экрана после смены мониторов
                    let monitor = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1920.0, 1080.0));
                    if x > monitor.x * 3.0 || y > monitor.y * 3.0 || x < -monitor.x || y < -200.0 {
                        self.reset_position(ctx);
                    } else {
                        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(x, y)));
                        self.last_pos = Some(pos2(x, y));
                    }
                }
                _ => self.reset_position(ctx),
            }
            return;
        }
        // окно-точка стоит там, где был виджет; его место не сохраняем и не поправляем
        if self.root_tiny {
            return;
        }
        let Some(rect) = ctx.input(|i| i.viewport().outer_rect) else { return };
        let p = rect.min;
        let dragging = ctx.input(|i| i.pointer.any_down());
        // Виджет вырос (другой режим, раскрытый бейдж) или его бросили у края — возвращаем целиком на экран
        if !dragging && !self.free_mode() {
            if let Some(work) = self.os.work_area(self.hwnd) {
                let k = ctx.pixels_per_point();
                let to = platform::keep_on_screen([p.x, p.y], [rect.width(), rect.height()], work.map(|v| v / k));
                if (to[0] - p.x).abs() > 1.0 || (to[1] - p.y).abs() > 1.0 {
                    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(to[0], to[1])));
                    return;
                }
            }
        }
        if !dragging && self.last_pos.is_none_or(|l| (l - p).length() > 1.0) {
            self.last_pos = Some(p);
            self.cfg.window.x = Some(p.x.round());
            self.cfg.window.y = Some(p.y.round());
        }
    }
}

impl App {
    /// Логика кадра до рисования (`eframe::App::logic`).
    pub(crate) fn frame_logic(&mut self, ctx: &egui::Context) {
        // Авто-переключение: что сейчас активно — рабочий стол или приложение
        if self.cfg.view.auto_switch && self.auto_checked.elapsed() >= Duration::from_millis(250) {
            self.auto_checked = Instant::now();
            let (class, own) = self.os.foreground();
            if let Some(s) = crate::contexts::classify(&class, own) {
                self.auto_state = s;
            }
        }
        let after = |t: Option<f32>| t.is_some_and(|t| self.started.elapsed().as_secs_f32() > t);
        // Проверка «Собрать в ряд» без мыши: WCW_TEST_ARRANGE=<секунд после запуска>
        if !self.test_arranged && after(self.hooks.arrange_after) {
            self.test_arranged = true;
            self.cfg.card_windows.clear();
        }
        self.eff = crate::contexts::effective(&self.cfg, self.state());
        // Debug: WCW_TEST_PANIC_AFTER=<сек> — паника в главном потоке (проверка crash.log и перезапуска)
        #[cfg(debug_assertions)]
        if after(self.hooks.panic_after) {
            panic!("test panic (WCW_TEST_PANIC_AFTER)");
        }
        // Проверка меню правого клика без мыши: WCW_TEST_MENU_AFTER=<секунд> — открыть то же меню тем же вызовом,
        // что и правая кнопка (у отдельных карточек — меню карточки часов); пункт выбирают клавиатурой
        if !self.test_menu && after(self.hooks.menu_after) {
            self.test_menu = true;
            if self.free_mode() {
                let h = self.os.find_window("Windows Time Widget · clocks");
                self.os.show_context_menu(h, &self.context_menu(Some(crate::view_cards::Card::Clocks)));
            } else {
                self.os.show_context_menu(self.hwnd, &self.context_menu(None));
            }
        }
        if let Some(f) = &self.hooks.quit_file {
            if std::path::Path::new(f).exists() {
                self.test_tray.push(TrayAction::Quit);
            }
            ctx.request_repaint_after(Duration::from_millis(300));
        }
        let elapsed = self.started.elapsed().as_secs_f32();
        while let Some((_, cmd)) = self.hooks.steps.get(self.steps_done).filter(|(t, _)| elapsed > *t).cloned() {
            self.steps_done += 1;
            crate::crash_log(&format!("test step: {cmd}"));
            self.test_step(&cmd);
        }
        // шаги ждут своего времени, даже если виджету самому перерисовываться незачем
        if self.steps_done < self.hooks.steps.len() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        self.handle_tray(ctx);
        self.sync_updates(ctx);
        // пока виджет скрыт, ui() не вызывается — а окно настроек живёт внутри него
        self.sync_root_visibility(ctx);
        self.sync_config();
        if self.save_at.is_some() || self.notes_save_at.is_some() {
            ctx.request_repaint_after(Duration::from_millis(450));
        }
    }

    /// Кадр: виджет, окна настроек, задач и напоминаний (`eframe::App::ui`).
    pub(crate) fn frame_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        // WCW_DEBUG_REPAINT=1 — печатать, что будит перерисовку (поиск лишней нагрузки на процессор)
        if self.hooks.debug_repaint {
            eprintln!("{:>8.3} {:?}", self.started.elapsed().as_secs_f64(), ctx.repaint_causes());
        }
        // закрытие корневого окна (Alt+F4) прячет виджет, приложение остаётся в трее
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.set_visible(&ctx, false);
        }
        self.update_theme(&ctx);
        // Значок трея — листок календаря с сегодняшним числом; число и тему панели задач проверяем раз в 30 секунд
        if self.tray_checked.is_none_or(|t| t.elapsed() >= Duration::from_secs(30)) {
            self.tray_checked = Some(Instant::now());
            // WCW_TRAY_DAY — подменить число для проверки снимком (двузначные числа)
            let day = self.hooks.tray_day.unwrap_or_else(|| chrono::Local::now().day());
            let want = (day, self.os.light_taskbar());
            if self.tray_icon != Some(want) {
                self.os.tray(TrayCmd::CalendarIcon(want.0, want.1));
                self.tray_icon = Some(want);
            }
        }
        // Фоновый шум Pomodoro: пока таймер идёт (по настройке — только во время фокуса)
        let p = &self.cfg.pomodoro;
        let ambient = p.enabled && p.ambient != "off" && self.pomo.running && (!p.ambient_only_focus || self.pomo.phase.is_focus());
        self.os.set_ambient(if ambient { &p.ambient } else { "off" }, p.ambient_volume / 100.0);
        let dimmed = self.ghost_dimmed();
        self.apply_window(&ctx, dimmed);
        if std::mem::take(&mut self.pending_rescue) {
            self.rescue(&ctx);
        }
        self.track_position(&ctx);
        self.widget_ui(ui, &ctx, dimmed);
        if self.workspace.open {
            let mut open = true;
            crate::taskswin::show(&ctx, self, &mut open);
            self.workspace.open = open;
        }
        // Напоминания: проверка раз в 10 секунд, карточки — в своём окне в углу экрана
        let n = &self.cfg.notifications;
        if n.enabled && self.reminders_checked.is_none_or(|t| t.elapsed() >= Duration::from_secs(10)) {
            self.reminders_checked = Some(Instant::now());
            let snap = self.snapshot();
            let quiet = crate::reminders::is_dnd(n.dnd_until, chrono::Utc::now().timestamp_millis());
            let added = self.reminders.check(&snap, self.cfg.calendar.local_enabled, chrono::Local::now().naive_local(), n.lead_minutes, n.at_start, quiet);
            if added > 0 && n.sound {
                self.os.beep();
            }
        }
        if !self.cfg.notifications.enabled {
            self.reminders.dismiss_all();
        }
        crate::notifywin::show(&ctx, self);
        ctx.request_repaint_after(Duration::from_millis(next_frame_ms(&self.cfg, chrono::Utc::now())));
    }
}

/// Через сколько мс следующий кадр: к началу следующей секунды (или минуты, если секунды скрыты).
/// «Призрак» дополнительно опрашивает курсор: окно с «кликами сквозь» мышь не получает.
fn next_frame_ms(cfg: &AppConfig, now: chrono::DateTime<chrono::Utc>) -> u64 {
    use chrono::Timelike;
    let ms = now.timestamp_subsec_millis() as u64;
    let mut wait = 1000 - ms.min(999);
    if !cfg.format.show_seconds {
        wait += (59 - now.second().min(59) as u64) * 1000;
    }
    if cfg.window.ghost_mode().is_some() {
        wait = wait.min(150);
    }
    if cfg.view.auto_switch {
        wait = wait.min(250);
    }
    wait + 5
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.frame_logic(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.frame_ui(ui);
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_now();
    }
}

/// Паника egui «окно пропустило кадр»: eframe не смог создать дочернее окно или его OpenGL-контекст (во время
/// игры, при сбросе видеодрайвера) и не вызвал его `ui`. Раньше от неё закрывалась вся программа.
pub const SKIPPED_VIEWPORT: &str = "the user callback was never called";

pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| payload.downcast_ref::<String>().cloned()).unwrap_or_default()
}

/// Дочернее окно (настройки, задачи, напоминание, карточка). Если окно не создалось, оно пропускает кадр
/// и пробует снова через секунду, а программа продолжает работать.
pub fn show_child<T>(ctx: &egui::Context, id: egui::ViewportId, builder: egui::ViewportBuilder, add: impl FnMut(&mut egui::Ui, egui::ViewportClass) -> T) -> Option<T> {
    // WCW_TEST_SKIP_VIEWPORT=<n> — первые n кадров каждого дочернего окна «не создаются», как при сбое OpenGL
    show_child_in(ctx, id, builder, skip_from(std::env::var("WCW_TEST_SKIP_VIEWPORT").ok()), &crate::crash_log_limited, add)
}

fn skip_from(v: Option<String>) -> Option<u32> {
    v.and_then(|v| v.parse::<u32>().ok())
}

static SKIPS: std::sync::Mutex<Vec<(egui::ViewportId, u32)>> = std::sync::Mutex::new(Vec::new());

/// Пропустить ли этот кадр окна `id` (проверка сбоя создания окна): первые `n` кадров каждого окна.
fn skip_frame(id: egui::ViewportId, n: u32) -> bool {
    let mut skips = SKIPS.lock().unwrap_or_else(|e| e.into_inner());
    let i = skips.iter().position(|s| s.0 == id).unwrap_or_else(|| {
        skips.push((id, 0));
        skips.len() - 1
    });
    let skip = skips[i].1 < n;
    if skip {
        skips[i].1 += 1;
    }
    skip
}

fn should_skip(id: egui::ViewportId, skip: Option<u32>) -> bool {
    skip.is_some_and(|n| skip_frame(id, n))
}

/// `show_child` с явными «сколько кадров пропустить» и записью в журнал.
fn show_child_in<T>(ctx: &egui::Context, id: egui::ViewportId, builder: egui::ViewportBuilder, skip: Option<u32>, log: &dyn Fn(&str), mut add: impl FnMut(&mut egui::Ui, egui::ViewportClass) -> T) -> Option<T> {
    let mut out = None;
    show_child_dyn(ctx, id, builder, skip, log, &mut |ui, class| out = Some(add(ui, class)));
    out
}

/// `show_child_in` без обобщений: перехват сбоя создания окна считается один раз, а не для каждого окна.
fn show_child_dyn(ctx: &egui::Context, id: egui::ViewportId, builder: egui::ViewportBuilder, skip: Option<u32>, log: &dyn Fn(&str), add: &mut dyn FnMut(&mut egui::Ui, egui::ViewportClass)) {
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if should_skip(id, skip) {
            std::panic::panic_any(format!("test: {SKIPPED_VIEWPORT}"));
        }
        ctx.show_viewport_immediate(id, builder, |ui, class| add(ui, class))
    }));
    if let Err(e) = r {
        if !panic_message(&*e).contains(SKIPPED_VIEWPORT) {
            std::panic::resume_unwind(e);
        }
        log(&format!("window {id:?} was not created, frame skipped"));
        ctx.request_repaint_after(Duration::from_secs(1));
    }
}

/// Курсор над областью `r` (точки окна `hwnd`).
fn cursor_over_rect(os: &dyn Os, ctx: &egui::Context, hwnd: isize, r: egui::Rect) -> bool {
    let ppp = ctx.pixels_per_point();
    os.cursor_in(hwnd).is_some_and(|(x, y)| r.contains(pos2(x / ppp, y / ppp)))
}

impl App {
    pub fn m3(&self) -> &M3 {
        &self.m3
    }
    /// «Вернуть виджет на экран» из окна настроек: выполняется в кадре корневого окна.
    pub fn request_rescue(&mut self) {
        self.pending_rescue = true;
    }
    pub fn tray_set_autostart(&self, on: bool) {
        self.os.tray(TrayCmd::Autostart(on));
    }
    /// Задачи и внешние события для повестки.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot { notes: self.notes.clone(), external: self.external.clone(), special: self.special.clone() }
    }
    /// Список задач изменился: записать на диск с небольшой задержкой.
    pub fn notes_changed(&mut self) {
        self.reminders_checked = None;
        self.notes_save_at = Some(Instant::now() + Duration::from_millis(400));
    }
    /// Переход календаря: доля пройденного (0…1, за 220 мс) и направление.
    fn cal_anim(&self) -> (f32, f32) {
        self.cal_anim.map_or((1.0, 0.0), |(at, dir)| ((at.elapsed().as_secs_f32() / 0.22).min(1.0), dir))
    }
    pub(crate) fn navigate(&mut self, destination: crate::navigation::Destination) {
        self.workspace.go(destination);
        self.workspace.raise = true;
    }

    pub(crate) fn reveal_widget(&mut self, ctx: &egui::Context) {
        self.set_visible(ctx, true);
        self.peek_until = Some(Instant::now() + PEEK);
        ctx.request_repaint_of(egui::ViewportId::ROOT);
    }

    pub fn open_tasks(&mut self, day: NaiveDate) {
        self.nav.apply(crate::calnav::Cmd::Select(day), self.today, &mut self.selected, &mut self.month);
        self.navigate(crate::navigation::Destination::Calendar);
        self.tasks_ui.focus();
    }
    /// Меню правой кнопки: строит `menu::build` по настройкам и тому, что сейчас на экране.
    /// `card` — правый клик по окну отдельной карточки: «Вид» и «Масштаб» — для неё.
    fn context_menu(&self, card: Option<crate::view_cards::Card>) -> Vec<MenuEntry> {
        let up = self.update.lock().unwrap().clone();
        let st = crate::menu::MenuState {
            mode: self.eff.view.mode.clone(),
            state: self.state(),
            dnd_until: self.dnd_on().then(|| self.dnd_label()),
            update: up.newer.then(|| up.latest.clone()),
        };
        crate::menu::build(&self.cfg, card, &st)
    }

    /// Пункт меню правой кнопки: настройки меняет `menu::apply`, окна и вопросы — здесь.
    /// Шаг живого прогона (WCW_TEST_STEPS): то же, что делают трей, меню и таймер, — настоящими вызовами системы.
    fn test_step(&mut self, cmd: &str) {
        let (name, arg) = cmd.split_once(':').unwrap_or((cmd, ""));
        match name {
            "tray" => self.test_tray.extend(tray_action_named(arg)),
            "menu" => self.menu_action(arg),
            "url" => self.os.open_url(arg),
            "folder" => self.os.open_folder(&self.data),
            "beep" => self.os.beep(),
            // сигнал — на нулевой громкости: путь воспроизведения проходит целиком, но ничего не слышно
            "chime" => self.os.play_chime(arg, 0.0),
            // меню без окна (не показывается)
            "menu0" => self.os.show_context_menu(0, &[]),
            // фон — на самой малой громкости, которую программа не считает тишиной (1%)
            "ambient" => self.os.set_ambient(arg, 0.01),
            "confirm" => {
                let _ = self.os.confirm(self.hwnd, "Windows Time Widget", arg);
            }
            "update" => self.os.check_update(&egui::Context::default(), self.update.clone()),
            "hotkeys" => self.cfg.hotkeys.cycle_mode = arg.to_string(),
            "set" => {
                let mut v = serde_json::to_value(&self.cfg).unwrap_or_default();
                let (path, val) = arg.split_once('=').unwrap_or((arg, ""));
                if let Some(slot) = v.pointer_mut(path) {
                    *slot = serde_json::from_str(val).unwrap_or(serde_json::Value::String(val.into()));
                }
                self.cfg = serde_json::from_value(v).unwrap_or_else(|_| self.cfg.clone());
            }
            _ => crate::crash_log(&format!("test step: unknown «{cmd}»")),
        }
    }

    fn menu_action(&mut self, id: &str) {
        use crate::menu::Effect;
        let state = self.state();
        for effect in crate::menu::apply(&mut self.cfg, id, state).unwrap_or_default() {
            match effect {
                Effect::CollapseBadges => self.expanded.clear(),
                Effect::OpenCalendar => self.open_tasks(self.today),
                Effect::OpenSettings => self.navigate(crate::navigation::Destination::Settings),
                Effect::OpenUpdate => {
                    let url = self.update.lock().unwrap().url.clone();
                    self.os.open_url(if url.is_empty() { crate::update::RELEASES } else { &url });
                }
                Effect::Dnd(kind) => self.set_dnd(kind),
                Effect::ConfirmResetAll => {
                    use crate::i18n::t;
                    if self.os.confirm(self.hwnd, &t("Сбросить все настройки?"), &t("Вид и поведение виджета вернутся к исходным. Города, календари, задачи, чек-лист и язык останутся.")) {
                        self.cfg = self.cfg.reset_keeping_data();
                        // поле шрифта в открытом окне настроек иначе показывало бы старое семейство
                        self.settings.forget_edits();
                        self.expanded.clear();
                        self.pending_rescue = true;
                    }
                }
            }
        }
    }

    /// Состояние таймера Pomodoro (для окон задач и настроек).
    pub fn pomo(&self) -> &crate::pomodoro::State {
        &self.pomo
    }

    pub(crate) fn rename_focus(&mut self, before: &str, after: &str) {
        if self.pomo.task == before {
            self.pomo.task = after.to_string();
        }
    }

    fn pomo_rules(&self) -> crate::pomodoro::Rules {
        let p = &self.cfg.pomodoro;
        crate::pomodoro::Rules { profile: crate::pomodoro::profile(&p.profile_id), auto_start_breaks: p.auto_start_breaks, auto_start_work: p.auto_start_work }
    }

    /// Фаза Pomodoro закончилась: звуковой сигнал (если не выключен).
    fn pomo_phase_ended(&mut self, _ev: crate::pomodoro::PhaseEnded) {
        let p = &self.cfg.pomodoro;
        self.os.play_chime(&p.sound, p.sound_volume / 100.0);
    }

    /// Статистика фокуса за неделю (вкладка «Pomodoro»).
    pub fn pomo_stats(&self) -> crate::pomodoro::Stats {
        use chrono::TimeZone;
        let day_of = |ms: i64| chrono::Local.timestamp_millis_opt(ms).single().map_or(self.today, |t| t.date_naive());
        crate::pomodoro::stats(&self.pomo_history, self.today, day_of)
    }

    pub fn clear_pomo_history(&mut self) {
        self.pomo_history.clear();
        save_pomodoro(&self.data, &self.pomo, &self.pomo_history);
    }

    /// Отдельное окно таймера (`pomodoro.display = detached`) вне режима «Отдельные карточки».
    fn pomo_window_shown(&self) -> bool {
        let p = &self.cfg.pomodoro;
        p.enabled && p.display == "detached" && !self.free_mode() && (p.show_when_idle || self.pomo.phase != crate::pomodoro::Phase::Idle)
    }

    /// Синхронизировать внешние календари сейчас.
    pub fn sync_calendars(&self) {
        if let Some(tx) = &self.cal_tx {
            let _ = tx.send(crate::calsync::Cmd::Refresh);
        }
    }

    /// Следующий режим виджета по кругу (горячая клавиша).
    fn cycle_mode(&mut self) {
        const MODES: [&str; 6] = ["pill", "agenda", "month", "split", "cards", "free"];
        let i = MODES.iter().position(|m| *m == self.eff.view.mode).unwrap_or(2);
        let state = self.state();
        crate::contexts::set_mode(&mut self.cfg, state, MODES[(i + 1) % MODES.len()]);
        self.expanded.clear();
    }

    /// «Не беспокоить»: `hour`, `day` или выключить. Карточки на экране при включении убираются.
    pub fn set_dnd(&mut self, kind: &str) {
        use chrono::TimeZone;
        let end = crate::reminders::dnd_end(kind, chrono::Local::now().naive_local());
        self.cfg.notifications.dnd_until = end.and_then(|e| chrono::Local.from_local_datetime(&e).earliest()).map_or(0, |e| e.timestamp_millis());
        if end.is_some() {
            self.reminders.dismiss_all();
        }
    }

    pub fn dnd_on(&self) -> bool {
        crate::reminders::is_dnd(self.cfg.notifications.dnd_until, chrono::Utc::now().timestamp_millis())
    }

    /// Время окончания «Не беспокоить» для подписи: «15:20».
    pub fn dnd_label(&self) -> String {
        use chrono::TimeZone;
        chrono::Local.timestamp_millis_opt(self.cfg.notifications.dnd_until).single().map(|t| crate::agenda::format_hm(t.naive_local(), self.cfg.format.hour12)).unwrap_or_default()
    }

    /// Поле записи сочетания ждёт нажатия: отпустить свои глобальные клавиши на ближайшие полсекунды.
    pub fn pause_hotkeys(&mut self) {
        self.hotkeys_paused_until = Some(Instant::now() + Duration::from_millis(500));
    }

    /// Какие горячие клавиши удалось занять (по порядку: режим, быстрый ввод, Pomodoro).
    pub fn hotkeys_ok(&self) -> Vec<bool> {
        self.os.hotkeys_ok()
    }

    /// Действие по клику в виджете.
    pub(crate) fn act(&mut self, action: Action) {
        match action {
            Action::SelectDay(day) => {
                self.nav.apply(crate::calnav::Cmd::Select(day), self.today, &mut self.selected, &mut self.month);
            }
            Action::Cal(cmd) => {
                let dir = self.nav.apply(cmd, self.today, &mut self.selected, &mut self.month);
                self.cal_anim = Some((Instant::now(), dir));
            }
            Action::ToggleDone { base, id, day } => {
                tasks::toggle_done(&mut self.notes, base, &id, day);
                self.notes_changed();
            }
            Action::OpenTasks(day) => self.open_tasks(day),
            Action::Navigate(dest) => self.navigate(dest),
            Action::ToggleCheck(id) => {
                if let Some(it) = self.cfg.checklist.items.iter_mut().find(|x| x.id == id) {
                    it.done = !it.done;
                }
            }
            Action::ExpandBadge(kind) => {
                self.expanded.insert(kind);
                self.last_inside = Instant::now();
            }
            Action::CollapseBadge(kind) => {
                self.expanded.remove(&kind);
            }
            Action::ToggleClicks => self.cfg.window.click_through = !self.cfg.window.click_through,
            Action::FocusTask(title) => {
                let rules = self.pomo_rules();
                self.pomo.start_task(&title, rules, chrono::Utc::now().timestamp_millis());
            }
            Action::Pomodoro(cmd) => {
                let rules = self.pomo_rules();
                let now = chrono::Utc::now().timestamp_millis();
                if let Some(ev) = self.pomo.command(cmd, rules, now, &mut self.pomo_history) {
                    self.pomo_phase_ended(ev);
                }
            }
        }
    }
    pub fn take_tasks_ui(&mut self) -> TasksUi {
        std::mem::take(&mut self.tasks_ui)
    }
    pub fn put_tasks_ui(&mut self, s: TasksUi) {
        self.tasks_ui = s;
    }
    pub fn take_settings(&mut self) -> SettingsUi {
        std::mem::take(&mut self.settings)
    }
    pub fn put_settings(&mut self, s: SettingsUi) {
        self.settings = s;
    }
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
struct PomodoroFile {
    state: crate::pomodoro::State,
    history: Vec<crate::pomodoro::Session>,
}

fn pomodoro_path(data: &std::path::Path) -> std::path::PathBuf {
    data.join("pomodoro.json")
}

/// Состояние таймера и история переживают перезапуск: остаток считается по отметкам времени.
fn load_pomodoro(data: &std::path::Path) -> (crate::pomodoro::State, Vec<crate::pomodoro::Session>) {
    let f: PomodoroFile = std::fs::read_to_string(pomodoro_path(data)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    (f.state, f.history)
}

fn save_pomodoro(data: &std::path::Path, state: &crate::pomodoro::State, history: &[crate::pomodoro::Session]) {
    // в файле — последние 2000 сессий: этого хватает на годы, а файл не растёт бесконечно
    let from = history.len().saturating_sub(2000);
    let file = PomodoroFile { state: state.clone(), history: history[from..].to_vec() };
    let path = pomodoro_path(data);
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, serde_json::to_string(&file).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod card_tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn programmatic_move_is_not_taken_for_a_drag() {
        let (row, old) = (pos2(1500.0, 24.0), pos2(300.0, 600.0));
        // «Собрать в ряд»: окно ещё на старом месте — его положение не сохраняем
        assert_eq!(card_moved(row, old, false, Some(Duration::from_millis(30))), CardMove::Wait);
        assert_eq!(card_moved(row, pos2(1500.4, 24.0), false, Some(Duration::from_millis(60))), CardMove::Settled);
        // окно упёрлось в край экрана и точно не встало — не ждём вечно
        assert_eq!(card_moved(row, pos2(1480.0, 24.0), false, Some(Duration::from_secs(2))), CardMove::Settled);
        // обычная жизнь: стоит на месте, тянут, отпустили в новом месте
        assert_eq!(card_moved(row, row, false, None), CardMove::Wait);
        assert_eq!(card_moved(row, pos2(900.0, 300.0), true, None), CardMove::Wait);
        assert_eq!(card_moved(row, pos2(900.0, 300.0), false, None), CardMove::Dragged);
    }
}

/// Сборка `App` для тестов: настройки и задачи — в памяти, файлы — во временной папке, система — подделка,
/// которая записывает вызовы (никаких окон, трея, звука, реестра, горячих клавиш и сети).
#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
pub(crate) mod testkit {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::sync::mpsc::{channel, Receiver};

    #[derive(Default)]
    pub struct FakeOs {
        /// Курсор в точках окна (для всех окон одинаково)
        pub cursor: Cell<Option<(f32, f32)>>,
        pub over: Cell<bool>,
        pub ctrl: Cell<bool>,
        pub left: Cell<bool>,
        pub fg: RefCell<(String, bool)>,
        pub work: Cell<Option<[f32; 4]>>,
        pub window: Cell<isize>,
        pub confirm: Cell<bool>,
        pub autostart: Cell<bool>,
        pub autostart_err: RefCell<Option<String>>,
        pub light: Cell<bool>,
        pub tray_queue: RefCell<Vec<TrayAction>>,
        pub pressed: RefCell<Vec<usize>>,
        pub ok: RefCell<Vec<bool>>,
        pub calls: RefCell<Vec<String>>,
        pub trays: RefCell<Vec<TrayCmd>>,
        /// Открытые меню правой кнопки: окно и идентификаторы пунктов
        pub menus: RefCell<Vec<(isize, Vec<String>)>>,
        /// Состояния, которые держат запущенные фоновые проверки версии (живы, пока их держит приложение)
        pub checkers: RefCell<Vec<std::sync::Weak<std::sync::Mutex<crate::update::State>>>>,
    }

    impl FakeOs {
        fn log(&self, s: String) {
            self.calls.borrow_mut().push(s);
        }
        /// Был ли вызов, начинающийся с `prefix`.
        pub fn called(&self, prefix: &str) -> bool {
            self.calls.borrow().iter().any(|c| c.starts_with(prefix))
        }
        pub fn count(&self, prefix: &str) -> usize {
            self.calls.borrow().iter().filter(|c| c.starts_with(prefix)).count()
        }
    }

    pub struct Shared(pub Rc<FakeOs>);

    impl Os for Shared {
        fn cursor_in(&self, _hwnd: isize) -> Option<(f32, f32)> {
            self.0.cursor.get()
        }
        fn cursor_over(&self, _hwnd: isize) -> bool {
            self.0.over.get()
        }
        fn reveal_down(&self, key: &str) -> bool {
            key != "none" && self.0.ctrl.get()
        }
        fn left_button_down(&self) -> bool {
            self.0.left.get()
        }
        fn foreground(&self) -> (String, bool) {
            self.0.fg.borrow().clone()
        }
        fn work_area(&self, _hwnd: isize) -> Option<[f32; 4]> {
            self.0.work.get()
        }
        fn find_window(&self, _title: &str) -> isize {
            self.0.window.get()
        }
        fn set_glass(&self, hwnd: isize, on: bool, corners: &str) {
            self.0.log(format!("glass {hwnd} {on} {corners}"));
        }
        fn show_context_menu(&self, hwnd: isize, entries: &[MenuEntry]) {
            fn ids(e: &[MenuEntry], out: &mut Vec<String>) {
                for x in e {
                    match x {
                        MenuEntry::Item(id, _) | MenuEntry::Check(id, _, _) => out.push(id.clone()),
                        MenuEntry::Sub(_, sub) => ids(sub, out),
                        MenuEntry::Sep | MenuEntry::Label(_) => {}
                    }
                }
            }
            let mut out = vec![];
            ids(entries, &mut out);
            self.0.menus.borrow_mut().push((hwnd, out));
        }
        fn confirm(&self, _hwnd: isize, title: &str, _text: &str) -> bool {
            self.0.log(format!("confirm {title}"));
            self.0.confirm.get()
        }
        fn open_url(&self, url: &str) {
            self.0.log(format!("url {url}"));
        }
        fn open_folder(&self, path: &std::path::Path) {
            self.0.log(format!("folder {}", path.display()));
        }
        fn beep(&self) {
            self.0.log("beep".into());
        }
        fn light_taskbar(&self) -> bool {
            self.0.light.get()
        }
        fn autostart_enabled(&self) -> bool {
            self.0.log("autostart?".into());
            self.0.autostart.get()
        }
        fn set_autostart(&self, on: bool) -> Result<(), String> {
            self.0.log(format!("autostart {on}"));
            match self.0.autostart_err.borrow().clone() {
                Some(e) => Err(e),
                None => {
                    self.0.autostart.set(on);
                    Ok(())
                }
            }
        }
        fn play_chime(&self, kind: &str, _volume: f32) {
            self.0.log(format!("chime {kind}"));
        }
        fn set_ambient(&self, kind: &str, _volume: f32) {
            self.0.log(format!("ambient {kind}"));
        }
        fn check_update(&self, _ctx: &egui::Context, _state: Arc<std::sync::Mutex<crate::update::State>>) {
            self.0.log("update".into());
        }
        fn spawn_update_checker(&self, _ctx: &egui::Context, state: Arc<std::sync::Mutex<crate::update::State>>) {
            self.0.log("update-thread".into());
            self.0.checkers.borrow_mut().push(Arc::downgrade(&state));
        }
        fn set_lang(&self, lang: &str) {
            self.0.log(format!("lang {lang}"));
        }
        fn tray_actions(&self) -> Vec<TrayAction> {
            std::mem::take(&mut *self.0.tray_queue.borrow_mut())
        }
        fn tray(&self, cmd: TrayCmd) {
            self.0.trays.borrow_mut().push(cmd);
        }
        fn hotkeys_update(&self, keys: Vec<String>) {
            self.0.log(format!("hotkeys {}", keys.join(",")));
        }
        fn hotkeys_pressed(&self) -> Vec<usize> {
            std::mem::take(&mut *self.0.pressed.borrow_mut())
        }
        fn hotkeys_ok(&self) -> Vec<bool> {
            self.0.ok.borrow().clone()
        }
        fn exit(&self) {
            self.0.log("exit".into());
        }
    }

    /// Всё, что тест видит снаружи приложения.
    pub struct Kit {
        pub os: Rc<FakeOs>,
        pub cal_rx: Receiver<crate::calsync::Cmd>,
        pub prod_rx: Receiver<Vec<String>>,
        pub dir: std::path::PathBuf,
        pub signal: Arc<AtomicBool>,
    }

    pub fn app(name: &str) -> (App, Kit) {
        app_with(name, AppConfig::default(), NotesData::default())
    }

    pub fn app_with(name: &str, cfg: AppConfig, notes: NotesData) -> (App, Kit) {
        let os = Rc::new(FakeOs::default());
        let (cal_tx, cal_rx) = channel();
        let (prod_tx, prod_rx) = channel();
        let dir = config::test_dir(name);
        let signal = Arc::new(AtomicBool::new(false));
        let app = App::from_parts(Parts {
            cfg,
            notes,
            pomo: Default::default(),
            data: dir.clone(),
            os: Box::new(Shared(os.clone())),
            hooks: Hooks::default(),
            hwnd: 7,
            show_signal: signal.clone(),
            cal: Default::default(),
            cal_tx: Some(cal_tx),
            prod: Default::default(),
            prod_tx,
            update: Default::default(),
            start_hidden: false,
            settings_tab: None,
            tasks_open: false,
        });
        (app, Kit { os, cal_rx, prod_rx, dir, signal })
    }

    /// Шрифты программы (значки, полужирный) — без них egui не знает семейств, которыми рисуют окна.
    pub fn fonts() -> egui::FontDefinitions {
        static F: std::sync::OnceLock<egui::FontDefinitions> = std::sync::OnceLock::new();
        F.get_or_init(|| fonts::build("Segoe UI")).clone()
    }

    /// Окно для проверок мышью и клавиатурой (egui_kittest) без настоящего окна.
    pub fn harness<'a, S: 'a>(state: S, size: [f32; 2], f: impl FnMut(&mut egui::Ui, &mut S) + 'a) -> egui_kittest::Harness<'a, S> {
        egui_kittest::Harness::builder()
            .with_size(size)
            .with_accessibility_check(false)
            .allow_missing_glyphs()
            .with_max_steps(64)
            .with_context_setup(|ctx| ctx.set_fonts(fonts()))
            .build_ui_state(f, state)
    }

    impl App {
        pub fn tasks_open_for_test(&self) -> bool {
            self.workspace.open && !self.workspace.in_settings()
        }
        pub fn workspace_open_flag_for_test(&mut self, open: bool) {
            self.workspace.open = open;
        }
        pub fn pomo_history_for_test(&mut self) -> &mut Vec<crate::pomodoro::Session> {
            &mut self.pomo_history
        }
        pub fn settings_open_for_test(&self) -> bool {
            self.workspace.open && self.workspace.in_settings()
        }
    }

    /// Нажатие кнопки мыши в точке (в кадре `step`).
    pub fn press_at(h: &egui_kittest::Harness<'_, impl Sized>, pos: egui::Pos2, button: egui::PointerButton) {
        h.event(egui::Event::PointerMoved(pos));
        h.event(egui::Event::PointerButton { pos, button, pressed: true, modifiers: Default::default() });
        h.event(egui::Event::PointerButton { pos, button, pressed: false, modifiers: Default::default() });
    }
}


#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod app_tests {
    use super::testkit::{self, press_at, Kit};
    use super::*;
    use crate::view_cards::Card;
    use egui::PointerButton;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    type H = Harness<'static, App>;

    /// Кадр приложения так, как его зовёт eframe: `logic`, затем `ui`.
    fn harness(app: App) -> H {
        testkit::harness(app, [1600.0, 1000.0], |ui, app| {
            let mut f = eframe::Frame::_new_kittest();
            let ctx = ui.ctx().clone();
            eframe::App::logic(app, &ctx, &mut f);
            eframe::App::ui(app, ui, &mut f);
        })
    }

    fn past() -> Instant {
        Instant::now().checked_sub(Duration::from_secs(60)).unwrap()
    }

    fn commands(h: &H) -> Vec<ViewportCommand> {
        h.output().viewport_output.get(&egui::ViewportId::ROOT).map(|v| v.commands.clone()).unwrap_or_default()
    }

    fn with(name: &str, f: impl FnOnce(&mut AppConfig)) -> (App, Kit) {
        let mut c = AppConfig::default();
        f(&mut c);
        testkit::app_with(name, c, Default::default())
    }

    #[test]
    fn every_mode_draws_and_window_state_reaches_the_system() {
        for mode in ["pill", "agenda", "month", "split", "cards", "free"] {
            for vertical in [false, true] {
                let (app, k) = with(&format!("app-mode-{mode}-{vertical}"), |c| {
                    c.view.mode = mode.into();
                    c.compact.vertical = vertical;
                    c.theme.panel_opacity = 30.0;
                    c.window.drag_handle = true;
                });
                let mut h = harness(app);
                h.run_steps(3);
                // трей и стекло получают состояние окна один раз, а не каждый кадр
                let trays = k.os.trays.borrow().clone();
                assert!(trays.contains(&TrayCmd::Locked(false)) && trays.contains(&TrayCmd::ClickThrough(false)) && trays.contains(&TrayCmd::Lang(false)));
                assert!(trays.iter().any(|t| matches!(t, TrayCmd::CalendarIcon(..))));
                assert_eq!(k.os.count("glass 7"), 1, "{mode}");
                assert_eq!(h.state().root_tiny, mode == "free");
            }
        }
    }

    #[test]
    fn locked_files_survive_delayed_save_and_quit_until_reloaded() {
        use std::os::windows::fs::OpenOptionsExt;
        let (mut app, k) = testkit::app("locked-at-start");
        let config = app.config_path();
        let notes = k.dir.join("notes.json");
        let missing = k.dir.join("missing.json");
        let original = r#"{"2026-12-17":[{"id":"demo","text":"Call"}]}"#;
        std::fs::write(&notes, original).unwrap();
        std::fs::write(&config, r#"{"language":"en"}"#).unwrap();
        let lock = |p: &std::path::Path| std::fs::OpenOptions::new().read(true).share_mode(0).open(p).unwrap();
        let locks = (lock(&notes), lock(&config));
        let (cfg, cfg_err) = config::load_from(&config, &missing);
        let (items, notes_err) = tasks::load_from(&notes, &missing);
        app.cfg = cfg;
        app.notes = items;
        app.config_blocked = cfg_err.is_some();
        app.notes_blocked = notes_err.is_some();
        assert!(notes_err.unwrap().contains("Копия не создана"));
        assert!(app.config_blocked && app.notes_blocked);
        assert!(app.retry_notes().is_err() && app.retry_config(&egui::Context::default()).is_err());
        drop(locks);
        app.saved = app.cfg.clone();
        app.save_at = Some(past());
        app.notes_save_at = Some(past());
        app.sync_config();
        app.save_now();
        assert_eq!(std::fs::read_to_string(&notes).unwrap(), original);
        assert_eq!(std::fs::read_to_string(&config).unwrap(), r#"{"language":"en"}"#);
        app.retry_notes().unwrap();
        assert!(app.config_blocked && !app.notes_blocked);
        app.notes.get_mut("2026-12-17").unwrap()[0].done = true;
        app.save_now();
        assert!(tasks::load_from(&notes, &missing).0["2026-12-17"][0].done);
        app.retry_config(&egui::Context::default()).unwrap();
        assert_eq!(app.cfg.language, "en");
        assert!(!app.config_blocked);
    }

    #[test]
    fn settings_are_saved_after_a_pause_and_language_follows() {
        let (app, k) = testkit::app("app-save");
        let mut h = harness(app);
        h.state_mut().cfg.language = "en".into();
        h.step();
        assert!(k.os.called("lang en"));
        assert!(!k.dir.join("config.json").exists(), "запись — с задержкой");
        h.state_mut().save_at = Some(past());
        h.step();
        let saved = std::fs::read_to_string(k.dir.join("config.json")).unwrap();
        assert_eq!(AppConfig::from_json(&saved).unwrap().language, "en");
        assert!(!h.state().save_failed);
        // задачи
        h.state_mut().notes_changed();
        h.state_mut().notes_save_at = Some(past());
        h.step();
        assert!(k.dir.join("notes.json").exists());
        // папки нет — запись не удалась, окно настроек об этом скажет
        h.state_mut().data = k.dir.join("нет").join("такой");
        h.state_mut().cfg.language = "ru".into();
        h.step();
        h.state_mut().save_at = Some(past());
        h.step();
        assert!(h.state().save_failed);
    }

    #[test]
    fn hotkeys_change_and_fire() {
        let (app, k) = with("app-hotkeys", |c| c.pomodoro.enabled = true);
        let mut h = harness(app);
        h.state_mut().cfg.hotkeys.quick_add = "Ctrl+Alt+J".into();
        h.step();
        assert!(k.os.called("hotkeys Ctrl+Alt+W,Ctrl+Alt+J,Ctrl+Alt+P"));
        // запись сочетания в настройках: свои клавиши отпущены, потом заняты снова
        h.state_mut().pause_hotkeys();
        h.step();
        assert!(k.os.called("hotkeys "));
        h.state_mut().hotkeys_paused_until = Some(Instant::now() - Duration::from_millis(1));
        h.step();
        assert_eq!(k.os.count("hotkeys Ctrl+Alt+W,Ctrl+Alt+J,Ctrl+Alt+P"), 2);
        let mode = h.state().eff.view.mode.clone();
        *k.os.pressed.borrow_mut() = vec![0, 1, 2];
        h.step();
        assert_ne!(h.state().cfg.view.mode, mode, "следующий режим");
        assert!(h.state().tasks_open_for_test());
        assert!(h.state().pomo.running, "Pomodoro запущен");
        // выключенный Pomodoro горячей клавишей не запускается
        h.state_mut().cfg.pomodoro.enabled = false;
        h.state_mut().pomo = Default::default();
        *k.os.pressed.borrow_mut() = vec![2];
        h.step();
        assert!(!h.state().pomo.running);
        *k.os.ok.borrow_mut() = vec![true, false];
        assert_eq!(h.state().hotkeys_ok(), [true, false]);
    }

    #[test]
    fn calendars_and_production_calendar_follow_settings() {
        let (app, k) = with("app-cal", |c| c.calendar.production.enabled = false);
        let mut h = harness(app);
        let _ = k.prod_rx.try_iter().count();
        h.state_mut().cfg.calendar.sources.push(crate::config::CalendarSource { id: "s".into(), name: "S".into(), url: "https://x.test/a.ics".into(), enabled: true });
        h.step();
        assert!(k.cal_rx.try_iter().any(|c| matches!(c, crate::calsync::Cmd::Config(list, _) if list.len() == 1)));
        h.state().sync_calendars();
        assert!(k.cal_rx.try_iter().any(|c| matches!(c, crate::calsync::Cmd::Refresh)));
        // производственный календарь: страна уходит фоновому потоку, особые дни считаются
        h.state_mut().cfg.calendar.production.enabled = true;
        h.state_mut().cfg.calendar.production.countries = vec!["ru".into()];
        h.step();
        assert_eq!(k.prod_rx.try_iter().last(), Some(vec!["ru".to_string()]));
        assert!(!h.state().special.is_empty());
        // только «сокращённые дни» — фоновому потоку писать незачем
        h.state_mut().cfg.calendar.production.show_shortened = !h.state().cfg.calendar.production.show_shortened;
        h.step();
        assert_eq!(k.prod_rx.try_iter().count(), 0);
        h.state_mut().cfg.calendar.production.enabled = false;
        h.step();
        assert_eq!(k.prod_rx.try_iter().last(), Some(vec![]));
        assert!(h.state().special.is_empty());
        // фоновый поток загрузил события
        {
            let app = h.state();
            let mut s = app.cal.lock().unwrap();
            let t = chrono::Local::now().naive_local();
            s.events.insert("s".into(), vec![crate::agenda::ExtEvent { id: "e".into(), source_id: "s".into(), title: "E".into(), start: t, end: t, all_day: false, description: String::new(), location: String::new(), url: String::new() }]);
            s.version += 1;
        }
        h.step();
        assert_eq!(h.state().external.len(), 1);
    }

    #[test]
    fn ghost_dims_by_cursor_and_ctrl_brings_it_back() {
        let (mut app, k) = testkit::app("app-ghost");
        assert!(!app.ghost_dimmed(), "без «Призрака» не тусклый");
        app.cfg.window.ghost = true;
        app.cfg.window.ghost_when = "away".into();
        assert!(app.ghost_dimmed());
        k.os.over.set(true);
        assert!(!app.ghost_dimmed());
        app.cfg.window.ghost_when = "hover".into();
        assert!(app.ghost_dimmed());
        app.cfg.window.click_through = true;
        assert!(app.ghost_dimmed(), "клики сквозь — всегда тусклый");
        k.os.ctrl.set(true);
        assert!(!app.ghost_dimmed(), "Ctrl возвращает");
        app.cfg.window.reveal_key = "none".into();
        assert!(app.ghost_dimmed(), "клавиша выключена — виджет остаётся тусклым");
    }

    #[test]
    fn click_through_lets_mouse_pass_except_over_the_button() {
        let (app, k) = with("app-through", |c| {
            c.window.click_through = true;
            c.window.level = "normal".into();
        });
        let mut h = harness(app);
        h.step();
        let r = h.state().restore_btn.unwrap();
        assert_eq!(h.state().applied.passthrough, Some(true));
        // курсор над значком — окно ловит мышь, чтобы его можно было нажать
        k.os.cursor.set(Some((r.center().x, r.center().y)));
        h.step();
        assert_eq!(h.state().applied.passthrough, Some(false));
        k.os.cursor.set(None);
        k.os.ctrl.set(true);
        h.step();
        assert_eq!(h.state().applied.passthrough, Some(false));
        assert_eq!(h.state().applied.level, "normal");
        // нажатие на значок выключает «клики сквозь»
        press_at(&h, r.center(), PointerButton::Primary);
        h.run_steps(3);
        assert!(!h.state().cfg.window.click_through);
        h.state_mut().cfg.window.level = "desktop".into();
        h.state_mut().cfg.theme.backdrop = false;
        h.step();
        assert_eq!(h.state().applied.level, "desktop");
        assert!(k.os.called("glass 7 false"));
    }

    #[test]
    fn tray_menu_actions() {
        let (app, k) = testkit::app("app-tray");
        let mut h = harness(app);
        h.step();
        let send = |h: &mut H, a: TrayAction| {
            k.os.tray_queue.borrow_mut().push(a);
            h.step();
        };
        send(&mut h, TrayAction::Settings);
        assert!(h.state().settings_open_for_test());
        h.state_mut().workspace.open = false;
        send(&mut h, TrayAction::Calendar);
        assert!(h.state().tasks_open_for_test());
        h.state_mut().workspace.open = false;
        send(&mut h, TrayAction::Lock);
        assert!(h.state().cfg.window.locked);
        send(&mut h, TrayAction::ClickThrough);
        assert!(h.state().cfg.window.click_through);
        send(&mut h, TrayAction::Rescue);
        assert!(!h.state().cfg.window.locked && !h.state().cfg.window.click_through, "«Вернуть на экран» снимает закрепление и клики сквозь");
        send(&mut h, TrayAction::Menu("m:handle".into()));
        assert_ne!(h.state().cfg.window.drag_handle, AppConfig::default().window.drag_handle);
        send(&mut h, TrayAction::Toggle);
        assert!(!h.state().widget_visible);
        send(&mut h, TrayAction::Show);
        assert!(h.state().widget_visible);
        send(&mut h, TrayAction::Autostart);
        assert!(k.os.autostart.get());
        assert!(k.os.trays.borrow().contains(&TrayCmd::Autostart(true)));
        *k.os.autostart_err.borrow_mut() = Some("denied".into());
        send(&mut h, TrayAction::Autostart);
        assert!(h.state().settings_open_for_test() && k.os.autostart.get());
        h.state_mut().workspace.open = false;
        // второй запуск программы показывает виджет и открывает настройки
        h.state_mut().widget_visible = false;
        k.signal.store(true, Ordering::Relaxed);
        h.step();
        assert!(h.state().widget_visible && h.state().settings_open_for_test());
        // «Выход» записывает всё и выходит
        h.state_mut().cfg.language = "en".into();
        send(&mut h, TrayAction::Quit);
        assert!(k.os.called("exit"));
        let saved = std::fs::read_to_string(k.dir.join("config.json")).unwrap();
        assert_eq!(AppConfig::from_json(&saved).unwrap().language, "en");
        assert!(k.dir.join("notes.json").exists());
    }

    #[test]
    fn tray_toggle_shows_a_widget_hidden_in_this_state() {
        // виджет выключен для текущего состояния («Показывать на рабочем столе» выключено): первое нажатие
        // «Показать / скрыть» должно его показать, а не «спрятать» и без того невидимый
        let (app, k) = with("app-toggle", |c| c.contexts.desktop.enabled = false);
        let mut h = harness(app);
        h.step();
        assert!(h.state().root_tiny, "на экране ничего нет");
        k.os.tray_queue.borrow_mut().push(TrayAction::Toggle);
        h.step();
        assert!(h.state().widget_visible && h.state().look().enabled);
        assert!(!h.state().root_tiny, "виджет показан");
        k.os.tray_queue.borrow_mut().push(TrayAction::Toggle);
        h.step();
        assert!(!h.state().widget_visible);
    }

    #[test]
    fn tray_click_raises_a_desktop_ghost_widget_for_a_while() {
        // виджет на рабочем столе (под окнами) и тусклый «Призрак»: щелчок по значку в трее поднимает его поверх
        // окон в полную яркость, пока курсор над ним и ещё PEEK после
        let (app, k) = with("app-peek", |c| {
            c.window.level = "desktop".into();
            c.window.ghost = true;
            c.window.ghost_when = "away".into();
        });
        let mut h = harness(app);
        h.step();
        assert_eq!(h.state().applied.level, "desktop");
        assert!(h.state().ghost_dimmed());
        k.os.tray_queue.borrow_mut().push(TrayAction::Show);
        h.step();
        assert_eq!(h.state().applied.level, "top", "поверх окон");
        assert!(!h.state().ghost_dimmed(), "не тусклый");
        // курсор над виджетом продлевает подъём
        h.state_mut().peek_until = Some(Instant::now() + Duration::from_millis(50));
        k.os.over.set(true);
        h.step();
        assert!(h.state().peek_until.unwrap() > Instant::now() + Duration::from_secs(4));
        // время вышло — обратно на рабочий стол
        k.os.over.set(false);
        h.state_mut().peek_until = Some(Instant::now());
        h.step();
        assert_eq!(h.state().applied.level, "desktop");
        assert!(h.state().ghost_dimmed());
    }

    #[test]
    fn window_position_is_restored_kept_on_screen_and_remembered() {
        // сохранённое место
        let (app, _k) = with("app-pos", |c| {
            c.window.x = Some(300.0);
            c.window.y = Some(200.0);
        });
        let mut h = harness(app);
        h.step();
        assert_eq!(h.state().last_pos, Some(pos2(300.0, 200.0)));
        // окно перетащили — новое место запоминается
        h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().outer_rect = Some(egui::Rect::from_min_size(pos2(410.4, 220.0), vec2(300.0, 200.0)));
        h.step();
        assert_eq!((h.state().cfg.window.x, h.state().cfg.window.y), (Some(410.0), Some(220.0)));
        // окно у края рабочей области возвращается целиком на экран
        _k.os.work.set(Some([0.0, 0.0, 500.0, 400.0]));
        h.step();
        assert!(commands(&h).iter().any(|c| matches!(c, ViewportCommand::OuterPosition(p) if p.x <= 200.0)));
        // место за пределами экрана (сменились мониторы) — в правый верхний угол
        let (app, _k) = with("app-pos2", |c| {
            c.window.x = Some(99999.0);
            c.window.y = Some(10.0);
        });
        let mut h = harness(app);
        h.step();
        assert_eq!(h.state().last_pos.unwrap().y, 24.0);
        let (app, _k) = testkit::app("app-pos3");
        let mut h = harness(app);
        h.step();
        assert_eq!(h.state().last_pos.unwrap().y, 24.0, "первый запуск — правый верхний угол");
    }

    #[test]
    fn clock_shortcuts_open_the_shared_workspace_without_changing_day() {
        for (label, page) in [
            ("Планировщик", crate::navigation::Page::Day),
            ("Часовые пояса", crate::navigation::Page::Zones),
            ("Настройки", crate::navigation::Page::Settings(0)),
        ] {
            let (mut app, _k) = testkit::app("app-clock-links");
            let selected = app.today + chrono::Duration::days(2);
            app.selected = selected;
            let mut h = testkit::harness(app, [114.0, 32.0], |ui, app| {
                if let Some(dest) = crate::navigation::shortcuts(ui, &app.wm3) {
                    app.act(Action::Navigate(dest));
                }
            });
            h.get_by_label(label).click();
            h.run();
            assert!(h.state().workspace.open);
            assert_eq!(h.state().workspace.page(), page);
            assert_eq!(h.state().selected, selected);
        }
    }

    #[test]
    fn widget_clicks_drag_and_right_click_menu() {
        let (app, k) = with("app-click", |c| {
            c.window.drag_handle = false;
            c.view.mode = "month".into();
        });
        let mut h = harness(app);
        h.step();
        let size = h.state().last_size;
        // правая кнопка — меню быстрых настроек
        press_at(&h, pos2(5.0, 5.0), PointerButton::Secondary);
        h.run_steps(3);
        assert_eq!(k.os.menus.borrow().last().map(|m| m.0), Some(7));
        // свободное место — перенос окна
        let empty = pos2(size.x - 3.0, 3.0);
        h.event(egui::Event::PointerMoved(empty));
        h.event(egui::Event::PointerButton { pos: empty, button: PointerButton::Primary, pressed: true, modifiers: Default::default() });
        h.step();
        assert!(commands(&h).contains(&ViewportCommand::StartDrag));
        h.event(egui::Event::PointerButton { pos: empty, button: PointerButton::Primary, pressed: false, modifiers: Default::default() });
        h.step();
        // закреплённый виджет не тянется
        h.state_mut().cfg.window.locked = true;
        h.step();
        h.event(egui::Event::PointerButton { pos: empty, button: PointerButton::Primary, pressed: true, modifiers: Default::default() });
        h.step();
        assert!(!commands(&h).contains(&ViewportCommand::StartDrag));
        h.event(egui::Event::PointerButton { pos: empty, button: PointerButton::Primary, pressed: false, modifiers: Default::default() });
        h.step();
        // «только за ручку»: тянется за ручку внизу
        h.state_mut().cfg.window.locked = false;
        h.state_mut().cfg.window.drag_handle = true;
        h.step();
        let handle = view::widget_handle(h.state().last_size).center();
        k.os.left.set(true);
        h.event(egui::Event::PointerMoved(handle));
        h.event(egui::Event::PointerButton { pos: handle, button: PointerButton::Primary, pressed: true, modifiers: Default::default() });
        h.step();
        assert!(commands(&h).contains(&ViewportCommand::StartDrag));
        k.os.left.set(false);
        h.event(egui::Event::PointerButton { pos: handle, button: PointerButton::Primary, pressed: false, modifiers: Default::default() });
        h.step();
        // курсор над кнопкой — рука
        let r = h.state().restore_btn.unwrap();
        h.event(egui::Event::PointerMoved(r.center()));
        h.step();
        assert_eq!(h.output().platform_output.cursor_icon, egui::CursorIcon::PointingHand);
    }

    #[test]
    fn expanded_badges_collapse_when_the_cursor_is_away() {
        let (app, k) = with("app-expand", |c| {
            c.view.mode = "month".into();
            c.badges.clocks.on = true;
        });
        let mut h = harness(app);
        h.state_mut().act(Action::ExpandBadge(Card::Clocks));
        h.step();
        k.os.over.set(true);
        h.step();
        assert!(!h.state().expanded.is_empty());
        k.os.over.set(false);
        h.state_mut().last_inside = past();
        h.step();
        assert!(h.state().expanded.is_empty());
        h.state_mut().act(Action::ExpandBadge(Card::Clocks));
        h.state_mut().act(Action::CollapseBadge(Card::Clocks));
        assert!(h.state().expanded.is_empty());
    }

    #[test]
    fn free_cards_windows_drag_glass_menu_and_badges() {
        let (app, k) = with("app-free", |c| {
            c.view.mode = "free".into();
            c.view.show_checklist = true;
            c.badges.calendar.on = true;
            c.window.drag_handle = false;
            c.theme.panel_opacity = 20.0;
            c.window.ghost = true;
            c.card_windows.insert("clocks".into(), crate::config::CardPos { x: Some(100.0), y: Some(100.0) });
        });
        let state = k.dir.join("state.txt");
        let mut app = app;
        app.hooks.state_file = Some(state.display().to_string());
        k.os.window.set(42);
        let mut h = harness(app);
        h.run_steps(3);
        assert!(k.os.called("glass 42"), "стекло на окне карточки");
        assert!(std::fs::read_to_string(format!("{}.cards", state.display())).unwrap().contains("card\tclocks"));
        // правая кнопка по карточке — меню этой карточки
        let clocks = h.get_by_label("Windows Time Widget · clocks").rect();
        press_at(&h, clocks.center() + vec2(0.0, 20.0), PointerButton::Secondary);
        h.run_steps(3);
        assert_eq!(k.os.menus.borrow().last().map(|m| m.0), Some(42));
        // окно карточки перетащили: место сохраняется
        h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().outer_rect = Some(egui::Rect::from_min_size(pos2(640.0, 480.0), vec2(300.0, 200.0)));
        for p in h.state_mut().card_place.values_mut() {
            p.1 = None;
        }
        h.step();
        let saved = h.state().cfg.card_windows.get("clocks").copied().unwrap();
        assert_eq!((saved.x, saved.y), (Some(640.0), Some(480.0)));
        // «Собрать в ряд» — окна едут на места по умолчанию; пока едут, старое место не сохраняется
        h.state_mut().cfg.card_windows.clear();
        h.step();
        // (в тесте все окна карточек — одно окно, поэтому смотрим только на часы, которые программа переставила)
        assert!(!h.state().cfg.card_windows.contains_key("clocks"));
        // свёрнутый бейдж: нажатие начинает перенос, отпускание на месте — раскрывает
        let cal = h.get_by_label("Windows Time Widget · calendar").rect();
        let at = h.state().card_place.get(&Card::Calendar).unwrap().0;
        h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().outer_rect = Some(egui::Rect::from_min_size(at, vec2(100.0, 100.0)));
        k.os.left.set(true);
        let p = cal.center() + vec2(0.0, 10.0);
        h.event(egui::Event::PointerMoved(p));
        h.event(egui::Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Default::default() });
        h.step();
        h.step();
        k.os.left.set(false);
        std::thread::sleep(Duration::from_millis(50));
        h.event(egui::Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Default::default() });
        h.step();
        h.step();
        assert!(h.state().expanded.contains(&Card::Calendar) || h.state().badge_press.is_none());
        // курсор ушёл с карточек — раскрытые бейджи сворачиваются
        h.state_mut().expanded.insert(Card::Calendar);
        h.state_mut().last_inside = past();
        h.event(egui::Event::PointerGone);
        h.step();
        h.step();
        assert!(h.state().expanded.is_empty());
        // карточки скрыли — стекло к новым окнам применится заново
        h.state_mut().widget_visible = false;
        h.step();
        h.state_mut().cfg.view.mode = "month".into();
        h.state_mut().widget_visible = true;
        h.step();
        assert!(h.state().card_glass.is_empty());
    }

    #[test]
    fn detached_pomodoro_window_and_ambient_sound() {
        let (app, k) = with("app-pomo", |c| {
            c.view.mode = "month".into();
            c.pomodoro.enabled = true;
            c.pomodoro.display = "detached".into();
            c.pomodoro.show_when_idle = true;
            c.pomodoro.ambient = "rain".into();
            c.contexts.desktop.scale = 150.0;
            c.contexts.desktop.opacity = 80.0;
        });
        let mut h = harness(app);
        h.step();
        assert!(h.query_by_label("Windows Time Widget · pomodoro").is_some());
        h.state_mut().act(Action::Pomodoro(crate::pomodoro::Cmd::Toggle));
        h.step();
        assert!(k.os.called("ambient rain"));
        assert!(k.dir.join("pomodoro.json").exists(), "таймер переживает перезапуск");
        let (state, _) = load_pomodoro(&k.dir);
        assert!(state.running);
        // фаза закончилась — сигнал
        h.state_mut().pomo.started_at -= 100 * 60_000;
        h.step();
        assert!(k.os.called("chime"));
        h.state_mut().act(Action::FocusTask("Отчёт".into()));
        assert!(h.state().pomo.is_task("Отчёт"));
    }

    #[test]
    fn reminders_beep_and_go_away_when_turned_off() {
        let t = chrono::Local::now().naive_local() + chrono::Duration::minutes(3);
        let mut notes = NotesData::default();
        let mut n = tasks::Note { id: "n1".into(), text: "Встреча".into(), ..Default::default() };
        n.time = Some(t.format("%H:%M").to_string());
        tasks::add(&mut notes, t.date(), n);
        let mut c = AppConfig::default();
        c.notifications.enabled = true;
        c.notifications.sound = true;
        c.notifications.lead_minutes = 10;
        let (app, k) = testkit::app_with("app-remind", c, notes);
        let mut h = harness(app);
        h.step();
        assert_eq!(h.state().reminders.cards.len(), 1);
        assert!(k.os.called("beep"));
        h.state_mut().cfg.notifications.enabled = false;
        h.step();
        assert!(h.state().reminders.cards.is_empty());
    }

    #[test]
    fn calendar_transition_runs_frames_in_the_window() {
        let (app, _k) = testkit::app("app-cal-anim");
        let mut h = harness(app);
        let month = h.state().month;
        h.state_mut().act(Action::Cal(crate::calnav::Cmd::Next));
        h.step();
        assert_ne!(h.state().month, month);
        assert!(h.state().cal_anim().0 < 1.0, "переход ещё идёт — окно перерисовывается");
    }

    #[test]
    fn closing_the_root_window_hides_the_widget() {
        let (app, _k) = testkit::app("app-close");
        let mut h = harness(app);
        h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().events.push(egui::ViewportEvent::Close);
        h.step();
        assert!(!h.state().widget_visible);
        assert!(commands(&h).contains(&ViewportCommand::CancelClose));
    }

    #[test]
    fn clicks_in_the_widget_do_their_action() {
        let (mut app, _k) = testkit::app("app-act");
        let d = NaiveDate::from_ymd_opt(2026, 3, 15).unwrap();
        app.act(Action::SelectDay(d));
        assert_eq!((app.selected, app.month), (d, (2026, 3)));
        app.act(Action::Cal(crate::calnav::Cmd::Next));
        assert_eq!(app.month, (2026, 4));
        app.act(Action::Cal(crate::calnav::Cmd::Prev));
        app.act(Action::Cal(crate::calnav::Cmd::Prev));
        assert_eq!(app.month, (2026, 2));
        app.act(Action::Cal(crate::calnav::Cmd::Today));
        assert_eq!(app.selected, app.today);
        // переход календаря начался и закончится сам
        let (t, dir) = app.cal_anim();
        assert!(t < 1.0 && dir == 0.0);
        app.act(Action::Cal(crate::calnav::Cmd::Mode(crate::calnav::Mode::Week)));
        assert_eq!(app.nav.mode, crate::calnav::Mode::Week);
        app.cal_anim = Some((Instant::now() - Duration::from_secs(1), 1.0));
        assert_eq!(app.cal_anim(), (1.0, 1.0));
        tasks::add(&mut app.notes, d, tasks::Note { id: "t".into(), text: "T".into(), ..Default::default() });
        app.act(Action::ToggleDone { base: d, id: "t".into(), day: d });
        assert!(app.notes[&tasks::date_key(d)][0].done);
        assert!(app.notes_save_at.is_some());
        app.act(Action::OpenTasks(d));
        assert!(app.tasks_open_for_test() && app.selected == d);
        app.cfg.checklist.items.push(crate::config::ChecklistItem { id: "c".into(), text: "C".into(), done: false });
        app.act(Action::ToggleCheck("c".into()));
        assert!(app.cfg.checklist.items[0].done);
        app.act(Action::ToggleCheck("нет".into()));
        app.act(Action::ToggleClicks);
        assert!(app.cfg.window.click_through);
    }

    #[test]
    fn right_click_menu_items() {
        let (mut app, k) = testkit::app("app-menu");
        app.expanded.insert(Card::Clocks);
        app.menu_action("v:clocks:full:list");
        assert!(app.expanded.is_empty());
        app.menu_action("m:calendar");
        assert!(app.tasks_open_for_test());
        app.menu_action("m:settings");
        assert!(app.settings_open_for_test());
        app.menu_action("m:update");
        assert!(k.os.called(&format!("url {}", crate::update::RELEASES)));
        app.update.lock().unwrap().url = "https://github.com/x/releases/tag/v9".into();
        app.menu_action("m:update");
        assert!(k.os.called("url https://github.com/x/releases/tag/v9"));
        app.menu_action("m:dnd:hour");
        assert!(app.dnd_on());
        assert!(app.dnd_label().contains(':'));
        app.menu_action("m:dnd:off");
        assert!(!app.dnd_on());
        app.menu_action("нет такого");
        // сброс — только после подтверждения; данные и поле шрифта в настройках
        app.cfg.window.locked = true;
        app.menu_action("r:all");
        assert!(app.cfg.window.locked, "не подтвердили — ничего не сброшено");
        k.os.confirm.set(true);
        app.cfg.clocks.push(crate::config::ClockEntry { id: "k".into(), time_zone: "Asia/Tokyo".into(), label: String::new() });
        app.settings.font_query_for_test(Some("Старый шрифт".into()));
        app.menu_action("r:all");
        assert!(!app.cfg.window.locked && app.pending_rescue);
        assert_eq!(app.cfg.clocks.last().unwrap().time_zone, "Asia/Tokyo");
        assert_eq!(app.settings.font_query_for_test(None), None, "поле шрифта забыло старое значение");
        // меню содержит пункт обновления, когда есть новая версия
        app.update.lock().unwrap().newer = true;
        app.update.lock().unwrap().latest = "9.0.0".into();
        assert!(!app.context_menu(Some(Card::Clocks)).is_empty());
    }

    #[test]
    fn mode_cycle_wraps_around() {
        let (mut app, _k) = testkit::app("app-cycle");
        app.eff.view.mode = "free".into();
        app.cycle_mode();
        assert_eq!(app.cfg.view.mode, "pill");
        app.eff.view.mode = "непонятный".into();
        app.cycle_mode();
        assert_eq!(app.cfg.view.mode, "split", "неизвестный режим считается сеткой месяца");
    }

    #[test]
    fn update_check_follows_the_setting_without_restart() {
        let (app, k) = with("app-updates", |c| c.check_updates = false);
        let mut h = harness(app);
        h.step();
        assert!(!k.os.called("update-thread"), "выключено — не проверяет");
        h.state_mut().cfg.check_updates = true;
        h.step();
        assert_eq!(k.os.count("update-thread"), 1, "включили — проверка началась сразу");
        assert!(k.os.checkers.borrow()[0].upgrade().is_some());
        h.step();
        assert_eq!(k.os.count("update-thread"), 1);
        h.state_mut().cfg.check_updates = false;
        h.step();
        assert!(k.os.checkers.borrow()[0].upgrade().is_none(), "выключили — поток проверки отпущен и останавливается");
    }

    #[test]
    fn theme_follows_mode_and_fonts_reload() {
        let (mut app, _k) = testkit::app("app-theme");
        let ctx = egui::Context::default();
        ctx.set_fonts(testkit::fonts());
        for (mode, dark) in [("light", false), ("dark", true), ("system", true)] {
            app.cfg.theme.mode = mode.into();
            app.update_theme(&ctx);
            assert_eq!(app.m3.dark, dark, "{mode}");
        }

        app.cfg.fonts.family = "Arial".into();
        app.update_theme(&ctx);
        assert_eq!(app.fonts_family, "Arial");
    }

    #[test]
    fn pomodoro_file_round_trip_keeps_last_2000_sessions() {
        let dir = config::test_dir("app-pomo-file");
        let s = crate::pomodoro::Session { start: 1, end: 2, ms: 1, title: String::new() };
        save_pomodoro(&dir, &Default::default(), &vec![s; 2100]);
        assert_eq!(load_pomodoro(&dir).1.len(), 2000);
        let (mut app, _k) = testkit::app("app-pomo-clear");
        app.pomo_history.push(crate::pomodoro::Session { start: 0, end: 0, ms: 60_000, title: "x".into() });
        assert_eq!(app.pomo_stats().days.len(), 7);
        app.clear_pomo_history();
        assert!(app.pomo_history.is_empty());
    }

    #[test]
    fn next_frame_waits_for_the_next_second_or_minute() {
        let mut c = AppConfig::default();
        let t = chrono::DateTime::parse_from_rfc3339("2026-12-03T10:00:30.250Z").unwrap().with_timezone(&chrono::Utc);
        c.format.show_seconds = true;
        assert_eq!(next_frame_ms(&c, t), 755);
        c.format.show_seconds = false;
        assert_eq!(next_frame_ms(&c, t), 750 + 29_000 + 5);
        c.view.auto_switch = true;
        assert_eq!(next_frame_ms(&c, t), 255);
        c.window.ghost = true;
        assert_eq!(next_frame_ms(&c, t), 155);
    }

    #[test]
    fn auto_switch_follows_the_active_window() {
        let (app, k) = with("app-auto", |c| {
            c.view.auto_switch = true;
            c.view.app_mode = "pill".into();
        });
        *k.os.fg.borrow_mut() = ("Notepad".into(), false);
        let mut h = harness(app);
        h.state_mut().auto_checked = past();
        h.step();
        assert_eq!(h.state().state(), crate::contexts::State::App);
        assert_eq!(h.state().eff.view.mode, "pill");
    }

    #[test]
    fn test_hooks_from_environment() {
        let h = Hooks::from_env();
        assert_eq!(h.arrange_after, std::env::var("WCW_TEST_ARRANGE").ok().and_then(|v| v.parse().ok()));
        let (mut app, k) = testkit::app("app-hooks");
        app.hooks = Hooks { arrange_after: Some(0.0), menu_after: Some(0.0), debug_repaint: true, tray_day: Some(31), expand: None, ..Default::default() };
        app.cfg.card_windows.insert("clocks".into(), Default::default());
        let state = k.dir.join("state.txt");
        app.hooks.state_file = Some(state.display().to_string());
        let mut h = harness(app);
        h.step();
        assert!(h.state().cfg.card_windows.is_empty(), "WCW_TEST_ARRANGE");
        assert_eq!(k.os.menus.borrow().len(), 1, "WCW_TEST_MENU_AFTER");
        assert!(k.os.trays.borrow().contains(&TrayCmd::CalendarIcon(31, false)));
        assert!(std::fs::read_to_string(&state).unwrap().starts_with("ghost"));
        // то же меню у отдельных карточек
        let (mut app, k) = with("app-hooks2", |c| c.view.mode = "free".into());
        app.hooks.menu_after = Some(0.0);
        let mut h = harness(app);
        h.step();
        assert_eq!(k.os.menus.borrow().len(), 1);
        // бейджи, раскрытые при старте
        let (mut p, _k) = parts("app-hooks3");
        p.hooks.expand = Some("clocks,calendar".into());
        let app = App::from_parts(p);
        assert_eq!(app.expanded.len(), 2);
    }

    fn parts(name: &str) -> (Parts, Kit) {
        let (app, k) = testkit::app(name);
        let p = Parts {
            cfg: app.cfg.clone(),
            notes: Default::default(),
            pomo: Default::default(),
            data: k.dir.clone(),
            os: Box::new(testkit::Shared(k.os.clone())),
            hooks: Default::default(),
            hwnd: 0,
            show_signal: Default::default(),
            cal: Default::default(),
            cal_tx: app.cal_tx.clone(),
            prod: Default::default(),
            prod_tx: app.prod_tx.clone(),
            update: Default::default(),
            start_hidden: true,
            settings_tab: Some(3),
            tasks_open: true,
        };
        (p, k)
    }

    #[test]
    fn combined_start_flags_open_one_workspace_on_requested_settings_page() {
        let (p, _k) = parts("app-start");
        let app = App::from_parts(p);
        assert!(!app.widget_visible && app.settings_open_for_test() && !app.tasks_open_for_test());
        assert_eq!(app.workspace.page(), crate::navigation::Page::Settings(3));
        assert!(app.config_path().ends_with("config.json"));
        assert_eq!(eframe::App::clear_color(&app, &egui::Visuals::dark()), [0.0; 4]);
    }

    #[test]
    fn on_exit_saves_everything() {
        let (mut app, k) = testkit::app("app-exit");
        app.cfg.language = "en".into();
        eframe::App::on_exit(&mut app, None);
        assert!(std::fs::read_to_string(k.dir.join("config.json")).unwrap().contains("\"en\""));
    }

    #[cfg(debug_assertions)]
    #[test]
    fn debug_panic_hook() {
        let (mut app, _k) = testkit::app("app-panic");
        app.hooks.panic_after = Some(0.0);
        let ctx = egui::Context::default();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.frame_logic(&ctx)));
        assert!(panic_message(&*r.unwrap_err()).contains("WCW_TEST_PANIC_AFTER"));
    }

    #[test]
    fn child_window_that_failed_skips_a_frame() {
        let ctx = egui::Context::default();
        let log = std::cell::RefCell::new(vec![]);
        let id = egui::ViewportId::from_hash_of("test-skip");
        let mut shown = 0;
        let mut out = ctx.run_ui(Default::default(), |ui| {
            let r = show_child_in(ui.ctx(), id, egui::ViewportBuilder::default(), Some(1), &|s: &str| log.borrow_mut().push(s.to_string()), |_, _| shown += 1);
            assert!(r.is_none());
            let r = show_child_in(ui.ctx(), id, egui::ViewportBuilder::default(), Some(1), &|s: &str| log.borrow_mut().push(s.to_string()), |_, _| shown += 1);
            assert!(r.is_some());
        });
        out.textures_delta.clear();
        assert_eq!(shown, 1);
        assert!(log.borrow()[0].contains("frame skipped"));
        // другие паники не глотаются
        let r = std::panic::catch_unwind(|| {
            let ctx = egui::Context::default();
            let _ = ctx.run_ui(Default::default(), |ui| {
                show_child_in(ui.ctx(), egui::ViewportId::from_hash_of("p"), egui::ViewportBuilder::default(), None, &|_: &str| {}, |_, _| panic!("другая"));
            });
        });
        assert_eq!(panic_message(&*r.unwrap_err()), "другая");
        assert_eq!(panic_message(&String::from("s")), "s");
        assert_eq!(panic_message(&5), "");
    }

    #[test]
    fn real_system_queries_are_safe_to_ask() {
        // только чтение: курсор, клавиши, активное окно, тема панели задач, автозапуск — ничего не меняется
        let os = RealOs { tray: Default::default(), hotkeys: None };
        let _ = (os.cursor_in(0), os.cursor_over(0), os.reveal_down("ctrl"), os.left_button_down(), os.foreground(), os.work_area(0));
        let _ = (os.find_window("нет такого окна wcw-test"), os.light_taskbar(), os.autostart_enabled());
        assert!(os.tray_actions().is_empty());
        os.tray(TrayCmd::Locked(true));
        os.hotkeys_update(vec![]);
        assert!(os.hotkeys_pressed().is_empty() && os.hotkeys_ok().is_empty());
        os.set_ambient("off", 0.0);
        os.set_lang("ru");
    }

    #[test]
    fn panel_corners_follow_the_setting() {
        for corners in ["square", "small", "round"] {
            let (app, _k) = with(&format!("app-corners-{corners}"), |c| {
                c.theme.panel_opacity = 40.0;
                c.theme.panel_corners = corners.into();
            });
            let mut h = harness(app);
            h.run_steps(2);
            assert_eq!(h.state().cfg.theme.panel_corners, corners);
        }
    }

    #[test]
    fn taskbar_and_own_windows_do_not_flip_auto_state() {
        let (app, k) = with("app-auto-keep", |c| {
            c.view.auto_switch = true;
        });
        *k.os.fg.borrow_mut() = ("Notepad".into(), false);
        let mut h = harness(app);
        h.state_mut().auto_checked = past();
        h.step();
        assert_eq!(h.state().state(), crate::contexts::State::App);
        // щелчок по панели задач или по своему окну состояние не меняет
        for fg in [("Shell_TrayWnd", false), ("Anything", true)] {
            *k.os.fg.borrow_mut() = (fg.0.into(), fg.1);
            h.state_mut().auto_checked = past();
            h.step();
            assert_eq!(h.state().state(), crate::contexts::State::App, "{fg:?}");
        }
    }

    #[test]
    fn tray_icon_is_redrawn_only_when_day_or_theme_changes() {
        let (app, k) = testkit::app("app-tray-icon");
        let mut h = harness(app);
        h.step();
        let icons = || k.os.trays.borrow().iter().filter(|t| matches!(t, TrayCmd::CalendarIcon(..))).count();
        assert_eq!(icons(), 1);
        h.state_mut().tray_checked = None;
        h.step();
        assert_eq!(icons(), 1, "то же число и та же тема — значок не перерисовывается");
        k.os.light.set(!k.os.light.get());
        h.state_mut().tray_checked = None;
        h.step();
        assert_eq!(icons(), 2, "тема панели задач сменилась");
    }

    #[test]
    fn pomodoro_file_that_cannot_be_written_is_skipped_without_a_crash() {
        let dir = config::test_dir("app-pomo-nowrite").join("нет такой папки");
        save_pomodoro(&dir, &Default::default(), &[]);
        assert!(!pomodoro_path(&dir).exists());
    }

    #[test]
    fn dragging_a_collapsed_badge_moves_it_instead_of_expanding() {
        let (app, k) = with("app-badge-drag", |c| {
            c.view.mode = "free".into();
            c.badges.calendar.on = true;
            c.window.drag_handle = false;
        });
        let mut h = harness(app);
        h.run_steps(3);
        let cal = h.get_by_label("Windows Time Widget · calendar").rect();
        let at = h.state().card_place.get(&Card::Calendar).unwrap().0;
        let root = |h: &mut egui_kittest::Harness<'_, App>, r: Option<egui::Rect>| h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().outer_rect = r;
        // окно не сообщило своё положение — нажатие не запоминается, перенос всё равно начинается
        root(&mut h, None);
        let p = cal.center() + vec2(0.0, 10.0);
        k.os.left.set(true);
        h.event(egui::Event::PointerMoved(p));
        h.event(egui::Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Default::default() });
        h.step();
        assert!(h.state().badge_press.is_none());
        k.os.left.set(false);
        h.event(egui::Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Default::default() });
        h.step();
        // нажали, окно уехало на 40 px, отпустили — это перенос, бейдж не раскрывается
        root(&mut h, Some(egui::Rect::from_min_size(at, vec2(100.0, 100.0))));
        k.os.left.set(true);
        h.event(egui::Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Default::default() });
        h.step();
        assert!(h.state().badge_press.is_some());
        root(&mut h, Some(egui::Rect::from_min_size(at + vec2(40.0, 0.0), vec2(100.0, 100.0))));
        k.os.left.set(false);
        std::thread::sleep(Duration::from_millis(50));
        h.event(egui::Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Default::default() });
        h.step();
        h.step();
        assert!(!h.state().expanded.contains(&Card::Calendar), "перенос — не клик");
        assert!(h.state().badge_press.is_none());
    }


    #[test]
    fn service_calendar_data_reaches_the_widget() {
        use chrono::Datelike;
        let (mut app, _k) = testkit::app("app-production");
        app.cfg.calendar.production.enabled = true;
        app.cfg.calendar.production.countries = vec!["ru".into()];
        let year = app.today.year();
        let first = chrono::NaiveDate::from_ymd_opt(year, 1, 1).unwrap();
        let days: Vec<chrono::NaiveDate> = first.iter_days().take_while(|d| d.year() == year).collect();
        let plain = crate::production::classify_year(year, "ru", None, true);
        // будний день не праздник — по данным сервиса он выходной (перенос)
        let moved = *days.iter().find(|d| d.month() >= 2 && d.weekday().num_days_from_monday() < 5 && !plain.contains_key(d)).unwrap();
        let codes: String = days.iter().map(|d| if *d == moved || d.weekday().num_days_from_monday() >= 5 || plain.contains_key(d) { '1' } else { '0' }).collect();
        {
            let mut p = app.prod.lock().unwrap();
            p.codes.insert(format!("ru-{year}"), (codes, 0));
            p.version += 1;
        }
        let ctx = egui::Context::default();
        ctx.set_fonts(testkit::fonts());
        app.frame_logic(&ctx);
        assert_eq!(app.snapshot().special.get(&moved).map(|i| i.kind), Some(crate::production::DayKind::DayOff));
    }

    #[test]
    fn do_not_disturb_shows_its_end_time_in_the_menu() {
        let (mut app, _k) = testkit::app("app-dnd-menu");
        app.cfg.notifications.dnd_until = chrono::Utc::now().timestamp_millis() + 3_600_000;
        assert!(app.dnd_on());
        let label = app.dnd_label();
        fn texts(e: &[MenuEntry], out: &mut Vec<String>) {
            for x in e {
                match x {
                    MenuEntry::Item(_, t) | MenuEntry::Check(_, t, _) | MenuEntry::Label(t) => out.push(t.clone()),
                    MenuEntry::Sub(t, sub) => {
                        out.push(t.clone());
                        texts(sub, out);
                    }
                    MenuEntry::Sep => {}
                }
            }
        }
        let mut all = vec![];
        texts(&app.context_menu(None), &mut all);
        assert!(all.iter().any(|t| t.contains(&label)), "в меню видно, до скольки «Не беспокоить»: {label}");
    }


    #[test]
    fn system_mode_follows_a_light_windows_theme() {
        let (mut app, _k) = testkit::app("app-theme-light");
        app.cfg.theme.mode = "system".into();
        let ctx = egui::Context::default();
        ctx.set_fonts(testkit::fonts());
        let mut out = ctx.run_ui(egui::RawInput { system_theme: Some(egui::Theme::Light), ..Default::default() }, |_| {});
        out.textures_delta.clear();
        assert_eq!(ctx.system_theme(), Some(egui::Theme::Light));
        app.fonts_family = app.cfg.fonts.family.clone();
        app.update_theme(&ctx);
        assert!(!app.m3.dark, "«как в системе» при светлой Windows — светлая тема");
    }


    #[test]
    fn test_hooks_are_read_from_variables() {
        let vars = |k: &str| match k {
            "WCW_TEST_STATE" => Some("s.txt".to_string()),
            "WCW_TEST_ARRANGE" => Some("2.5".into()),
            "WCW_TRAY_DAY" => Some("31".into()),
            "WCW_DEBUG_REPAINT" => Some(String::new()),
            "WCW_SETTINGS_HEIGHT" => Some("не число".into()),
            _ => None,
        };
        let h = Hooks::from_vars(&vars);
        assert_eq!((h.state_file.as_deref(), h.arrange_after, h.tray_day, h.debug_repaint, h.settings_height), (Some("s.txt"), Some(2.5), Some(31), true, None));
        assert_eq!((skip_from(Some("3".into())), skip_from(Some("x".into())), skip_from(None)), (Some(3), None, None));
    }

    #[test]
    fn viewport_skips_survive_a_panic_and_count_per_window() {
        let _ = std::thread::spawn(|| {
            let _g = SKIPS.lock().unwrap();
            panic!("падение потока в тесте");
        })
        .join();
        let id = egui::ViewportId::from_hash_of("skip-frame-test");
        assert!(skip_frame(id, 2) && skip_frame(id, 2), "первые два кадра пропускаются");
        assert!(!skip_frame(id, 2), "дальше окно показывается");
    }


    #[test]
    fn window_size_is_fixed_after_a_scale_change_at_most_twice_a_second() {
        let (mut app, k) = testkit::app("app-size-fix");
        let state = k.dir.join("state.txt");
        app.hooks.state_file = Some(state.display().to_string());
        app.expanded.insert(Card::Clocks);
        let mut h = harness(app);
        h.run_steps(2);
        // окно оказалось не того размера (перенесли на монитор с другим масштабом)
        h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().inner_rect = Some(egui::Rect::from_min_size(pos2(100.0, 50.0), vec2(10.0, 10.0)));
        h.state_mut().test_state_at = None;
        h.step();
        let first = h.state().size_fix_at;
        assert!(first.is_some(), "размер поправлен");
        h.step();
        assert_eq!(h.state().size_fix_at, first, "второй раз — не раньше чем через полсекунды");
        // файл состояния для живого теста: раскрытые бейджи и области кнопок в экранных точках, со сдвигом окна
        let text = std::fs::read_to_string(&state).unwrap();
        assert!(text.contains("expanded\t[\"clocks\"]"), "{text}");
    }

    #[test]
    fn card_state_lines_use_the_card_window_position() {
        let (mut app, k) = with("app-card-origin", |c| c.view.mode = "free".into());
        let state = k.dir.join("state.txt");
        app.hooks.state_file = Some(state.display().to_string());
        let mut h = harness(app);
        h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().inner_rect = Some(egui::Rect::from_min_size(pos2(300.0, 200.0), vec2(200.0, 100.0)));
        h.run_steps(3);
        let text = std::fs::read_to_string(format!("{}.cards", state.display())).unwrap();
        assert!(text.contains("at=[300"), "{text}");
    }


    #[test]
    fn detached_timer_shows_while_running_and_hides_with_the_widget() {
        let (app, _k) = with("app-pomo-idle", |c| {
            c.view.mode = "month".into();
            c.pomodoro.enabled = true;
            c.pomodoro.display = "detached".into();
            c.pomodoro.show_when_idle = false;
        });
        let mut h = harness(app);
        h.step();
        assert!(h.query_by_label("Windows Time Widget · pomodoro").is_none(), "таймер не запущен — окна нет");
        h.state_mut().act(Action::Pomodoro(crate::pomodoro::Cmd::Toggle));
        h.run_steps(3);
        assert!(h.state().pomo.running);
        assert!(h.query_by_label("Windows Time Widget · pomodoro").is_some(), "запущен — окно таймера есть");
        // виджет на рабочем столе скрыли — скрыто и окно таймера
        h.state_mut().cfg.contexts.desktop.enabled = false;
        h.run_steps(3);
        assert!(h.state().root_tiny);
        assert!(h.query_by_label("Windows Time Widget · pomodoro").is_none());
    }

    #[test]
    fn light_theme_draws_dark_handles() {
        for mode in ["month", "free"] {
            let (app, _k) = with(&format!("app-light-{mode}"), |c| {
                c.view.mode = mode.into();
                c.theme.mode = "light".into();
                c.window.drag_handle = true;
            });
            let mut h = harness(app);
            h.run_steps(3);
            assert!(!h.state().wm3.dark, "{mode}");
        }
    }


    #[test]
    fn live_run_steps_drive_the_real_paths() {
        assert_eq!(parse_steps("1.5:tray:Lock; 3:beep;x:skip;bad"), vec![(1.5, "tray:Lock".to_string()), (3.0, "beep".to_string())]);
        for n in ["Show", "Settings", "Calendar", "Toggle", "Lock", "ClickThrough", "Rescue", "Autostart", "Quit"] {
            assert!(tray_action_named(n).is_some(), "{n}");
        }
        assert!(tray_action_named("Nope").is_none());
        let (mut app, k) = testkit::app("app-steps");
        app.hooks.steps = parse_steps("0:tray:Lock;0:menu:m:handle;0:url:https://example.com/x;0:folder;0:beep;0:chime:gong;0:ambient:rain;0:confirm:вопрос;0:update;0:hotkeys:Ctrl+Alt+F9;0:set:/pomodoro/enabled=true;0:set:/language=en;0:set:/нет=1;0:set:/language=5;0:menu0;0:непонятно;1000:beep");
        let locked = app.cfg.window.locked;
        let mut h = harness(app);
        h.step();
        let st = h.state();
        assert_eq!(st.steps_done, 16, "шаг на 1000-й секунде ещё не наступил");
        assert_ne!(st.cfg.window.locked, locked, "трей: «Закрепить позицию»");
        assert!(st.cfg.pomodoro.enabled && st.cfg.language == "en");
        assert_eq!(st.cfg.hotkeys.cycle_mode, "Ctrl+Alt+F9");
        // файл WCW_TEST_QUIT появился — программа выходит штатно
        let quit = k.dir.join("quit");
        h.state_mut().hooks.quit_file = Some(quit.display().to_string());
        h.step();
        assert!(!k.os.called("exit"));
        std::fs::write(&quit, "").unwrap();
        h.step();
        assert!(k.os.called("exit"));
        for call in ["url https://example.com/x", "folder", "beep", "chime gong", "ambient rain", "confirm Windows Time Widget", "update"] {
            assert!(k.os.called(call), "{call}");
        }
    }

}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod app_tests_more {
    use super::testkit::{self, press_at};
    use super::*;
    use crate::view_cards::Card;
    use egui::PointerButton;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;

    type H = Harness<'static, App>;

    fn harness(app: App) -> H {
        testkit::harness(app, [1600.0, 1000.0], |ui, app| {
            app.frame_logic(&ui.ctx().clone());
            app.frame_ui(ui);
        })
    }

    fn root(h: &mut H) -> &mut egui::ViewportInfo {
        h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap()
    }

    #[test]
    fn at_midnight_the_selection_moves_to_the_new_day() {
        let (mut app, _k) = testkit::app("more-midnight");
        let yesterday = app.today.pred_opt().unwrap();
        app.today = yesterday;
        app.selected = yesterday;
        let mut h = harness(app);
        h.step();
        let today = chrono::Local::now().date_naive();
        assert_eq!((h.state().today, h.state().selected), (today, today));
        // выбранный вручную другой день остаётся выбранным
        let (mut app, _k) = testkit::app("more-midnight2");
        let other = NaiveDate::from_ymd_opt(2020, 1, 1).unwrap();
        app.today = yesterday;
        app.selected = other;
        let mut h = harness(app);
        h.step();
        assert_eq!(h.state().selected, other);
    }

    #[test]
    fn window_size_is_fixed_after_a_monitor_scale_change() {
        let (app, _k) = testkit::app("more-size");
        let mut h = harness(app);
        h.step();
        root(&mut h).inner_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(10.0, 10.0)));
        h.step();
        assert!(h.state().size_fix_at.is_some());
        // окно у края, но целиком в рабочей области — не двигается, место запоминается
        let (app, k) = testkit::app("more-size2");
        let mut h = harness(app);
        h.step();
        k.os.work.set(Some([0.0, 0.0, 1920.0, 1080.0]));
        root(&mut h).outer_rect = Some(egui::Rect::from_min_size(pos2(100.0, 100.0), vec2(200.0, 100.0)));
        h.step();
        assert_eq!(h.state().cfg.window.x, Some(100.0));
        // пока кнопка мыши зажата (окно тянут), место не запоминается
        let p = pos2(1500.0, 900.0);
        h.event(egui::Event::PointerMoved(p));
        h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Middle, pressed: true, modifiers: Default::default() });
        h.step();
        root(&mut h).outer_rect = Some(egui::Rect::from_min_size(pos2(300.0, 300.0), vec2(200.0, 100.0)));
        h.step();
        assert_eq!(h.state().cfg.window.x, Some(100.0));
    }

    /// Отдельные карточки: значок «кликов сквозь», уровни, ручка, клик по кнопке, размер, «доехало».
    #[test]
    fn free_cards_levels_handle_actions_size_and_settling() {
        let mut c = AppConfig::default();
        c.view.mode = "free".into();
        c.window.level = "normal".into();
        c.window.click_through = true;
        c.window.locked = true;
        c.badges.calendar.on = true;
        c.window.drag_handle = false;
        c.cards_on_top.toggle("clocks");
        let (app, k) = testkit::app_with("more-cards", c, Default::default());
        let mut h = harness(app);
        h.run_steps(2);
        // закреплённый свёрнутый бейдж по клику просто раскрывается
        let cal = h.get_by_label("Windows Time Widget · calendar").rect();
        press_at(&h, cal.center() + vec2(0.0, 10.0), PointerButton::Primary);
        h.run_steps(3);
        assert!(h.state().expanded.contains(&Card::Calendar));
        // курсор над кнопкой раскрытой карточки — рука; клик мимо кнопок у закреплённой — ничего
        let cal = h.get_by_label("Windows Time Widget · calendar").rect();
        for x in 1..20 {
            h.event(egui::Event::PointerMoved(cal.min + vec2(20.0 * x as f32, 60.0)));
            h.step();
        }
        press_at(&h, cal.min + vec2(3.0, 3.0), PointerButton::Primary);
        h.run_steps(3);
        // ручка сверху: перенос окна
        h.state_mut().cfg.window.locked = false;
        h.state_mut().cfg.window.drag_handle = true;
        h.state_mut().cfg.window.click_through = false;
        h.run_steps(2);
        // (в тесте окна карточек встроены в одно окно: точки сцены карточки отсчитываются от его угла)
        let mut dragged = false;
        for x in (4..240).step_by(8) {
            let p = pos2(x as f32, 5.0);
            h.event(egui::Event::PointerMoved(p));
            h.event(egui::Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: true, modifiers: Default::default() });
            h.step();
            dragged |= h.output().viewport_output.values().any(|v| v.commands.contains(&ViewportCommand::StartDrag));
            h.event(egui::Event::PointerButton { pos: p, button: PointerButton::Primary, pressed: false, modifiers: Default::default() });
            h.step();
        }
        assert!(dragged, "за ручку карточка тянется");
        // окно карточки не того размера — поправляется
        root(&mut h).inner_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, vec2(10.0, 10.0)));
        h.step();
        assert!(!h.state().card_size_fix.is_empty());
        // окно доехало до места, куда его поставила программа
        let want = h.state().card_place.get(&Card::Clocks).unwrap().0;
        h.state_mut().card_place.get_mut(&Card::Clocks).unwrap().1 = Some(Instant::now());
        root(&mut h).outer_rect = Some(egui::Rect::from_min_size(want, vec2(10.0, 10.0)));
        h.step();
        assert_eq!(h.state().card_place.get(&Card::Clocks).unwrap().1, None);
        assert!(k.os.count("glass") >= 1);
    }

    #[test]
    fn pomodoro_skip_ends_the_phase_with_a_signal() {
        let (mut app, k) = testkit::app("more-skip");
        app.cfg.pomodoro.enabled = true;
        app.act(Action::Pomodoro(crate::pomodoro::Cmd::Toggle));
        app.act(Action::Pomodoro(crate::pomodoro::Cmd::Skip));
        assert!(k.os.called("chime"));
    }
}
