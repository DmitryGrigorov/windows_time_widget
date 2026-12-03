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

pub struct App {
    pub cfg: AppConfig,
    saved: AppConfig,
    save_at: Option<Instant>,
    m3: M3,
    m3_key: String,
    /// Последняя запись config.json не удалась — окно настроек показывает предупреждение
    pub save_failed: bool,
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
    tray: Option<Tray>,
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
    settings_open: bool,
    /// Задачи пользователя (notes.json) и отложенная запись
    pub notes: NotesData,
    notes_save_at: Option<Instant>,
    /// Выбранный день и месяц, который показывают сетки
    pub selected: NaiveDate,
    pub month: (i32, u32),
    /// День, на который выделение сдвигается само в полночь
    today: NaiveDate,
    tasks_ui: TasksUi,
    tasks_open: bool,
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
    hotkeys: crate::hotkeys::Hotkeys,
    hotkeys_saved: Vec<String>,
    pub update: std::sync::Arc<std::sync::Mutex<crate::update::State>>,
    /// Окна отдельных карточек: HWND и применённое к нему стекло
    card_glass: std::collections::HashMap<crate::view_cards::Card, (isize, bool, String)>,
    /// Куда программа сама поставила окно карточки и дошло ли оно туда (см. `card_moved`)
    card_place: std::collections::HashMap<crate::view_cards::Card, (egui::Pos2, Option<Instant>)>,
    /// Нажатие на свёрнутый бейдж: окно сразу начинает переноситься; если оно не сдвинулось — это был клик
    badge_press: Option<(crate::view_cards::Card, egui::Pos2, Instant)>,
    test_arranged: bool,
    test_menu: bool,
    /// Внешние календари: общий с фоновым потоком список событий и канал команд
    pub cal: std::sync::Arc<std::sync::Mutex<crate::calsync::Shared>>,
    cal_tx: std::sync::mpsc::Sender<crate::calsync::Cmd>,
    cal_saved: (Vec<config::CalendarSource>, u64),
    external: Vec<crate::agenda::ExtEvent>,
    /// Производственный календарь: ответы сервиса, канал фонового потока и готовая карта особых дней
    pub prod: Arc<std::sync::Mutex<crate::production::Shared>>,
    prod_tx: std::sync::mpsc::Sender<String>,
    special: Arc<crate::production::Special>,
    special_key: String,
    external_version: u64,
    reminders_checked: Option<Instant>,
    /// Число и тема панели задач, с которыми нарисован значок трея, и когда тему проверяли
    tray_icon: Option<(u32, bool)>,
    tray_checked: Option<Instant>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, start_hidden: bool, settings_tab: Option<usize>) -> Self {
        let cfg = config::load();
        i18n::set_lang(&cfg.language);
        cc.egui_ctx.set_fonts(fonts::build(&cfg.fonts.family));
        let show_signal = Arc::new(AtomicBool::new(false));
        {
            let flag = show_signal.clone();
            let ctx = cc.egui_ctx.clone();
            platform::listen_second_instance(move || {
                flag.store(true, Ordering::Relaxed);
                ctx.request_repaint();
            });
        }
        let tray = Tray::new(cc.egui_ctx.clone(), cfg.window.locked, cfg.window.click_through);
        let today = chrono::Local::now().date_naive();
        let pomo = load_pomodoro();
        let update = std::sync::Arc::new(std::sync::Mutex::new(crate::update::State::default()));
        if cfg.check_updates {
            crate::update::spawn(cc.egui_ctx.clone(), update.clone());
        }
        let cal = std::sync::Arc::new(std::sync::Mutex::new(crate::calsync::Shared::default()));
        let (cfg_sources, cfg_minutes) = (cfg.calendar.sources.clone(), cfg.calendar.sync_minutes);
        let keys = cfg.hotkeys.list();
        let prod = Arc::new(std::sync::Mutex::new(crate::production::Shared::default()));
        let prod_country = if cfg.calendar.production.enabled { cfg.calendar.production.country.clone() } else { String::new() };
        Self {
            m3: M3::build(&cfg.theme.seed_color, true),
            m3_key: String::new(),
            save_failed: false,
            notes_save_failed: false,
            eff: cfg.clone(),
            wm3: M3::build(&cfg.theme.seed_color, true),
            wm3_key: String::new(),
            auto_state: Default::default(),
            auto_checked: Instant::now(),
            fonts_family: cfg.fonts.family.clone(),
            saved: cfg.clone(),
            cfg,
            save_at: None,
            tray,
            show_signal,
            widget_visible: !start_hidden,
            root_tiny: false,
            restore_btn: None,
            test_state_at: None,
            root_parked: false,
            size_fix_at: None,
            card_size_fix: Default::default(),
            hwnd: platform::hwnd_of(cc),
            applied: Applied::default(),
            card_glass: Default::default(),
            card_place: Default::default(),
            badge_press: None,
            test_arranged: false,
            test_menu: false,
            hotkeys: crate::hotkeys::Hotkeys::spawn(cc.egui_ctx.clone(), keys.clone()),
            hotkeys_saved: keys,
            update,
            last_pos: None,
            positioned: false,
            last_size: egui::Vec2::ZERO,
            started: Instant::now(),
            pending_rescue: false,
            settings: SettingsUi::with_tab(settings_tab.unwrap_or(0)),
            settings_open: settings_tab.is_some(),
            notes: tasks::load(),
            notes_save_at: None,
            selected: today,
            month: (today.year(), today.month()),
            today,
            tasks_ui: TasksUi::default(),
            tasks_open: std::env::args().any(|a| a == "--tasks"),
            pomo: pomo.0.clone(),
            pomo_saved: pomo.0,
            pomo_history: pomo.1,
            reminders: Default::default(),
            // WCW_TEST_EXPAND=clocks,calendar — раскрыть бейджи при старте (проверка снимком без мыши)
            expanded: std::env::var("WCW_TEST_EXPAND").map(|v| crate::card_menu::CARDS.into_iter().filter(|k| v.split(',').any(|x| x == k.key())).collect()).unwrap_or_default(),
            last_inside: Instant::now(),
            fit: 1.0,
            cal_tx: crate::calsync::spawn(cc.egui_ctx.clone(), cal.clone(), cfg_sources.clone(), cfg_minutes),
            cal,
            cal_saved: (cfg_sources, cfg_minutes),
            external: vec![],
            prod_tx: crate::production::spawn(cc.egui_ctx.clone(), prod.clone(), prod_country.clone()),
            prod,
            special: Default::default(),
            special_key: String::from("-"),
            external_version: 0,
            reminders_checked: None,
            tray_icon: None,
            tray_checked: None,
        }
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
            i18n::set_lang(&self.cfg.language);
            self.saved = self.cfg.clone();
            self.save_at = Some(Instant::now() + Duration::from_millis(400));
        }
        if self.save_at.is_some_and(|t| Instant::now() >= t) {
            self.save_failed = !config::save(&self.cfg);
            self.save_at = None;
        }
        // Горячие клавиши: смена сочетаний в настройках и сработавшие нажатия
        let keys = self.cfg.hotkeys.list();
        if keys != self.hotkeys_saved {
            self.hotkeys.update(keys.clone());
            self.hotkeys_saved = keys;
        }
        let pressed: Vec<usize> = self.hotkeys.rx.try_iter().collect();
        for i in pressed {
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
            let _ = self.cal_tx.send(crate::calsync::Cmd::Config(cal_now.0.clone(), cal_now.1));
            self.cal_saved = cal_now;
        }
        // Производственный календарь: карта особых дней пересчитывается при смене настроек, года или данных
        let p = &self.cfg.calendar.production;
        let key = format!("{}|{}|{}|{}|{}", p.enabled, p.country, p.show_shortened, self.today.year(), self.prod.lock().unwrap().version);
        if key != self.special_key {
            let country = if p.enabled { p.country.clone() } else { String::new() };
            if !self.special_key.starts_with(&format!("{}|{}|", p.enabled, p.country)) {
                let _ = self.prod_tx.send(country.clone());
            }
            let mut map = crate::production::Special::new();
            if p.enabled {
                let shared = self.prod.lock().unwrap();
                for year in self.today.year() - 1..=self.today.year() + 1 {
                    let codes = shared.codes.get(&format!("{country}-{year}")).map(|c| c.0.as_str());
                    map.extend(crate::production::classify_year(year, &country, codes, p.show_shortened));
                }
            }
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
            self.notes_save_failed = !tasks::save(&self.notes);
            self.notes_save_at = None;
        }
    }

    /// Курсор над виджетом в тусклом состоянии «Призрака»?
    fn ghost_dimmed(&self) -> bool {
        let Some(when) = self.cfg.window.ghost_mode() else { return false };
        // зажатый Ctrl при «кликах сквозь» возвращает виджет (как в Material HUD)
        if when == "always" && platform::ctrl_down() {
            return false;
        }
        let over = platform::cursor_over(self.hwnd);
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
        let over_btn = w.click_through && (platform::ctrl_down() || self.restore_btn.is_some_and(|r| cursor_over_rect(ctx, self.hwnd, r)));
        if w.click_through {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let pass = (w.click_through && !over_btn) || self.root_tiny;
        if self.applied.passthrough != Some(pass) {
            ctx.send_viewport_cmd(ViewportCommand::MousePassthrough(pass));
            self.applied.passthrough = Some(pass);
        }
        if self.applied.click_through != Some(w.click_through) {
            if let Some(tr) = &self.tray {
                tr.set_click_through(w.click_through);
            }
            self.applied.click_through = Some(w.click_through);
        }
        if self.applied.locked != Some(w.locked) {
            if let Some(tr) = &self.tray {
                tr.set_locked(w.locked);
            }
            self.applied.locked = Some(w.locked);
        }
        if self.applied.level != self.eff.window.level {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(match self.eff.window.level.as_str() {
                "desktop" => WindowLevel::AlwaysOnBottom,
                "normal" => WindowLevel::Normal,
                _ => WindowLevel::AlwaysOnTop,
            }));
            self.applied.level = self.eff.window.level.clone();
        }
        // Стекло включено всегда; прозрачным виджет становится только в тусклом состоянии «Призрака»
        let glass = (self.cfg.theme.backdrop && self.cfg.theme.panel_glass && !dimmed && !self.root_tiny, self.cfg.theme.panel_corners.clone());
        if self.applied.glass.as_ref() != Some(&glass) {
            platform::set_glass(self.hwnd, glass.0, &glass.1);
            self.applied.glass = Some(glass);
        }
        if self.applied.lang != self.cfg.language {
            if let Some(tr) = &mut self.tray {
                tr.set_lang(self.cfg.language == "en");
            }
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
        let actions: Vec<TrayAction> = match &self.tray {
            Some(t) => t.rx.try_iter().collect(),
            None => vec![],
        };
        for a in actions {
            match a {
                TrayAction::Show => self.set_visible(ctx, true),
                TrayAction::Settings => self.settings_open = true,
                TrayAction::Menu(id) => self.menu_action(&id),
                TrayAction::Calendar => self.open_tasks(self.today),
                TrayAction::Toggle => self.set_visible(ctx, !self.widget_visible),
                TrayAction::Lock => self.cfg.window.locked = !self.cfg.window.locked,
                TrayAction::ClickThrough => self.cfg.window.click_through = !self.cfg.window.click_through,
                TrayAction::Rescue => self.pending_rescue = true,
                TrayAction::Autostart => {
                    let _ = platform::set_autostart(!platform::autostart_enabled());
                    if let Some(tr) = &self.tray {
                        tr.set_autostart(platform::autostart_enabled());
                    }
                }
                TrayAction::Quit => {
                    let _ = config::save(&self.cfg);
                    let _ = tasks::save(&self.notes);
                    std::process::exit(0);
                }
            }
        }
        // Повторный запуск программы: показать виджет и открыть настройки
        if self.show_signal.swap(false, Ordering::Relaxed) {
            self.set_visible(ctx, true);
            self.settings_open = true;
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
        // Pomodoro: время фазы вышло — следующая фаза и сигнал
        let now_ms = now.timestamp_millis();
        if self.cfg.pomodoro.enabled {
            let rules = self.pomo_rules();
            if let Some(ev) = self.pomo.tick(rules, now_ms, &mut self.pomo_history) {
                self.pomo_phase_ended(ev);
            }
        }
        if self.pomo != self.pomo_saved {
            save_pomodoro(&self.pomo, &self.pomo_history);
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
            let kinds = if self.free_mode() { view::free_cards(&self.cfg) } else if self.pomo_window_shown() { vec![crate::view_cards::Card::Pomodoro] } else { vec![] };
            self.cards_ui(ctx, kinds, &snap, now, local_now, now_ms);
            return;
        }
        let scene = view::build(ctx, &Input { cfg: &self.eff, m3: &self.wm3, now, local_now, en: self.cfg.language == "en", snap: &snap, selected: self.selected, month: self.month, pomo: &self.pomo, now_ms, expanded: &self.expanded });
        // Виджет больше экрана уменьшается целиком, чтобы помещаться (с небольшим запасом под панель задач)
        let monitor = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1920.0, 1080.0));
        let look = self.look().clone();
        let zoom = look.scale / 100.0;
        let fit = ((monitor.x - 16.0) / (scene.size.x * zoom)).min((monitor.y - 64.0) / (scene.size.y * zoom)).min(1.0).max(0.4);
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
        let hover = cursor_over_rect(ctx, self.hwnd, r);
        let btn_shapes = view::touch_badge(center, through, &self.wm3, hover);
        view::add_toggle_hits(&mut scene.hits, center, through);
        self.restore_btn = Some(r);
        // Размер окна — по содержимому. Если окно оказалось другого размера (перенесли на монитор с другим масштабом:
        // точек в окне стало больше или меньше), поправляем — не чаще двух раз в секунду и не во время перетаскивания.
        let actual = ctx.input(|i| i.viewport().inner_rect.map(|r| r.size()));
        let off = actual.is_some_and(|a| (a - scene.size).length() > 1.5) && !platform::left_button_down() && self.size_fix_at.is_none_or(|t| t.elapsed() > Duration::from_millis(500));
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
            let inside = platform::cursor_over(self.hwnd);
            // капсула отдельно от карточек: в нижнем поле, в 4 px под ними (поле — 10 px, MARGIN в view.rs)
            let bar = egui::Rect::from_min_size(pos2(h.center().x - 18.0, scene.size.y - 6.0), vec2(36.0, 5.0));
            painter.rect_filled(bar, 3, crate::theme::alpha(col, if inside { 1.0 } else { 0.4 }));
        }
        // Раскрытые бейджи сами сворачиваются, когда курсор ушёл с виджета на шесть секунд
        if !self.expanded.is_empty() {
            if platform::cursor_over(self.hwnd) {
                self.last_inside = Instant::now();
            } else if self.last_inside.elapsed() > Duration::from_secs(6) {
                self.expanded.clear();
            }
            ctx.request_repaint_after(Duration::from_millis(500));
        }

        // Живой функциональный тест (scripts/live-test.ps1): WCW_TEST_STATE=<файл> — состояние виджета и его
        // кнопки в экранных пикселях, чтобы скрипт кликал настоящей мышью в нужное место
        if let Ok(path) = std::env::var("WCW_TEST_STATE") {
            if self.test_state_at.is_none_or(|t| t.elapsed() > Duration::from_millis(200)) {
                self.test_state_at = Some(Instant::now());
                let ppp = ctx.pixels_per_point();
                let origin = ctx.input(|i| i.viewport().inner_rect.map(|r| r.min)).unwrap_or(egui::Pos2::ZERO);
                let mut out = format!("ghost\t{:?}\tover={}\tmode={}\n", self.cfg.window.ghost_mode(), platform::cursor_over(self.hwnd), self.eff.view.mode) + &format!("dimmed\t{dimmed}\nclick_through\t{}\nexpanded\t{:?}\nsize\t{}\t{}\n", self.cfg.window.click_through, self.expanded.iter().map(|k| k.key()).collect::<Vec<_>>(), scene.size.x * ppp, scene.size.y * ppp);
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
            ctx.set_cursor_icon(if platform::left_button_down() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        } else if hit.is_some() {
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        // Правая кнопка — меню быстрых настроек
        if ctx.input(|i| i.pointer.secondary_pressed()) && pointer.is_some_and(|p| area.contains(p)) {
            platform::show_context_menu(self.hwnd, &self.context_menu(None));
        }
        if ctx.input(|i| i.pointer.primary_pressed()) {
            match (hit, pointer) {
                _ if over_handle => ctx.send_viewport_cmd(ViewportCommand::StartDrag),
                (Some(action), _) => self.act(action),
                (None, Some(p)) if !self.cfg.window.locked && !handle_only && area.contains(p) => ctx.send_viewport_cmd(ViewportCommand::StartDrag),
                _ => {}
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
        let test_path = std::env::var("WCW_TEST_STATE").ok();
        let mut test_lines: Vec<String> = vec![];
        for (i, kind) in kinds.iter().copied().enumerate() {
            let mut scene = view::build_card(ctx, &Input { cfg: &self.eff, m3: &self.wm3, now, local_now, en, snap, selected: self.selected, month: self.month, pomo: &self.pomo, now_ms, expanded: &self.expanded }, kind);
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
            let hover = cursor_over_rect(ctx, card_hwnd0, r);
            let btn_shapes = view::touch_badge(center, through, &self.wm3, hover);
            view::add_toggle_hits(&mut scene.hits, center, through);
            // при «кликах сквозь» мышь ловят только значок и зажатый Ctrl
            let card_pass = through && !hover && !platform::ctrl_down();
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
            let level = match config::card_level(&self.cfg.cards_on_top, kind.key(), &self.eff.window.level) {
                "desktop" => WindowLevel::AlwaysOnBottom,
                "normal" => WindowLevel::Normal,
                _ => WindowLevel::AlwaysOnTop,
            };
            let title = format!("World Clock Widget · {}", kind.key());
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
            let dimmed = w.ghost_mode().is_some_and(|when| if when == "always" { !platform::ctrl_down() } else { platform::cursor_over(card_hwnd) != (when == "away") });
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
            let mut wrong_size = false;
            crate::app::show_child(ctx, egui::ViewportId::from_hash_of(("card", kind.key())), builder, |ui, _class| {
                let vctx = ui.ctx().clone();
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
                let grab = if platform::left_button_down() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab };
                if over_handle || (collapsed && !locked && !handle_only && hit.is_some()) {
                    vctx.set_cursor_icon(grab);
                } else if hit.is_some() {
                    vctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                } else if !locked && !handle_only && pointer.is_some_and(|p| area.contains(p)) {
                    // свободное место карточки — за него её тянут
                    vctx.set_cursor_icon(grab);
                }
                if vctx.input(|i| i.pointer.secondary_pressed()) && pointer.is_some_and(|p| area.contains(p)) {
                    menu_for = Some((platform::find_window(&title), kind));
                }
                let at = vctx.input(|i| i.viewport().outer_rect.map(|r| r.min));
                if test_path.is_some() {
                    let ppp = vctx.pixels_per_point();
                    let origin = vctx.input(|i| i.viewport().inner_rect.map(|r| r.min)).unwrap_or(egui::Pos2::ZERO);
                    test_lines.push(format!("card	{}	dimmed={dimmed}	collapsed={collapsed}	size={}x{}	hwnd={card_hwnd}	found={}	over={}	at={:?}", kind.key(), size.x * ppp, size.y * ppp, platform::find_window(&title), platform::cursor_over(card_hwnd), origin * ppp));
                    for (r, a) in &scene.hits {
                        let (a0, a1) = ((origin + r.min.to_vec2()) * ppp, (origin + r.max.to_vec2()) * ppp);
                        test_lines.push(format!("hit	{}	{a:?}	{:.0}	{:.0}	{:.0}	{:.0}", kind.key(), a0.x, a0.y, a1.x, a1.y));
                    }
                }
                // окно карточки не того размера (другой масштаб монитора) — поправим после кадра
                wrong_size = vctx.input(|i| i.viewport().inner_rect.map(|r| r.size())).is_some_and(|a| (a - size).length() > 1.5) && !platform::left_button_down();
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
                    if !platform::left_button_down() && t.elapsed() > Duration::from_millis(40) {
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
            if wrong_size && self.card_size_fix.get(&kind).is_none_or(|t| t.elapsed() > Duration::from_millis(500)) {
                ctx.send_viewport_cmd_to(egui::ViewportId::from_hash_of(("card", kind.key())), ViewportCommand::InnerSize(size));
                self.card_size_fix.insert(kind, Instant::now());
            }
            match press {
                Some(p) => self.badge_press = Some(p),
                None if self.badge_press.is_some_and(|b| b.0 == kind) => self.badge_press = None,
                None => {}
            }
            if settled {
                if let Some(place) = self.card_place.get_mut(&kind) {
                    place.1 = None;
                }
            }
            // стекло у окна карточки: HWND находим по заголовку, применяем один раз и при смене настроек
            let entry = self.card_glass.get(&kind).cloned();
            if entry.as_ref().is_none_or(|(h, on, corners)| *h == 0 || (*on, corners) != (glass_want.0, &glass_want.1)) {
                let hwnd = platform::find_window(&title);
                if hwnd != 0 {
                    platform::set_glass(hwnd, glass_want.0, &glass_want.1);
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
            platform::show_context_menu(hwnd, &self.context_menu(Some(card)));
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
            if let Some(work) = platform::work_area(self.hwnd) {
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

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Авто-переключение: что сейчас активно — рабочий стол или приложение
        if self.cfg.view.auto_switch && self.auto_checked.elapsed() >= Duration::from_millis(250) {
            self.auto_checked = Instant::now();
            let (class, own) = platform::foreground();
            if let Some(s) = crate::contexts::classify(&class, own) {
                self.auto_state = s;
            }
        }
        // Проверка «Собрать в ряд» без мыши: WCW_TEST_ARRANGE=<секунд после запуска>
        if !self.test_arranged && std::env::var("WCW_TEST_ARRANGE").ok().and_then(|v| v.parse::<f32>().ok()).is_some_and(|t| self.started.elapsed().as_secs_f32() > t) {
            self.test_arranged = true;
            self.cfg.card_windows.clear();
        }
        self.eff = crate::contexts::effective(&self.cfg, self.state());
        // Debug: WCW_TEST_PANIC_AFTER=<сек> — паника в главном потоке (проверка crash.log и перезапуска)
        #[cfg(debug_assertions)]
        if std::env::var("WCW_TEST_PANIC_AFTER").ok().and_then(|v| v.parse::<f32>().ok()).is_some_and(|t| self.started.elapsed().as_secs_f32() > t) {
            panic!("test panic (WCW_TEST_PANIC_AFTER)");
        }
        // Проверка меню правого клика без мыши: WCW_TEST_MENU_AFTER=<секунд> — открыть то же меню тем же вызовом,
        // что и правая кнопка (у отдельных карточек — меню карточки часов); пункт выбирают клавиатурой
        if !self.test_menu && std::env::var("WCW_TEST_MENU_AFTER").ok().and_then(|v| v.parse::<f32>().ok()).is_some_and(|t| self.started.elapsed().as_secs_f32() > t) {
            self.test_menu = true;
            if self.free_mode() {
                let h = platform::find_window("World Clock Widget · clocks");
                platform::show_context_menu(h, &self.context_menu(Some(crate::view_cards::Card::Clocks)));
            } else {
                platform::show_context_menu(self.hwnd, &self.context_menu(None));
            }
        }
        self.handle_tray(ctx);
        // пока виджет скрыт, ui() не вызывается — а окно настроек живёт внутри него
        self.sync_root_visibility(ctx);
        self.sync_config();
        if self.save_at.is_some() || self.notes_save_at.is_some() {
            ctx.request_repaint_after(Duration::from_millis(450));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // WCW_DEBUG_REPAINT=1 — печатать, что будит перерисовку (поиск лишней нагрузки на процессор)
        if std::env::var_os("WCW_DEBUG_REPAINT").is_some() {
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
            use chrono::Datelike;
            // WCW_TRAY_DAY — подменить число для проверки снимком (двузначные числа)
            let day = std::env::var("WCW_TRAY_DAY").ok().and_then(|d| d.parse().ok()).unwrap_or_else(|| chrono::Local::now().day());
            let want = (day, platform::light_taskbar());
            if self.tray_icon != Some(want) {
                if let Some(tr) = &self.tray {
                    tr.set_calendar_icon(want.0, want.1);
                }
                self.tray_icon = Some(want);
            }
        }
        // Фоновый шум Pomodoro: пока таймер идёт (по настройке — только во время фокуса)
        let p = &self.cfg.pomodoro;
        let ambient = p.enabled && p.ambient != "off" && self.pomo.running && (!p.ambient_only_focus || self.pomo.phase.is_focus());
        crate::sound::set_ambient(if ambient { &p.ambient } else { "off" }, p.ambient_volume / 100.0);
        let dimmed = self.ghost_dimmed();
        self.apply_window(&ctx, dimmed);
        if std::mem::take(&mut self.pending_rescue) {
            self.rescue(&ctx);
        }
        self.track_position(&ctx);
        self.widget_ui(ui, &ctx, dimmed);
        if self.settings_open {
            let mut open = true;
            crate::settings::show(&ctx, self, &mut open);
            self.settings_open = open;
        }
        if self.tasks_open {
            let mut open = true;
            crate::taskswin::show(&ctx, self, &mut open);
            self.tasks_open = open;
        }
        // Напоминания: проверка раз в 10 секунд, карточки — в своём окне в углу экрана
        let n = &self.cfg.notifications;
        if n.enabled && self.reminders_checked.is_none_or(|t| t.elapsed() >= Duration::from_secs(10)) {
            self.reminders_checked = Some(Instant::now());
            let snap = self.snapshot();
            let quiet = crate::reminders::is_dnd(n.dnd_until, chrono::Utc::now().timestamp_millis());
            let added = self.reminders.check(&snap, self.cfg.calendar.local_enabled, chrono::Local::now().naive_local(), n.lead_minutes, n.at_start, quiet);
            if added > 0 && n.sound {
                platform::beep();
            }
        }
        if !self.cfg.notifications.enabled {
            self.reminders.dismiss_all();
        }
        crate::notifywin::show(&ctx, self);

        // Часы: следующий кадр — к началу следующей секунды (или минуты, если секунды скрыты).
        // «Призрак» дополнительно опрашивает курсор: окно с «кликами сквозь» мышь не получает.
        let now = chrono::Utc::now();
        let ms = now.timestamp_subsec_millis() as u64;
        let mut wait = 1000 - ms.min(999);
        if !self.cfg.format.show_seconds {
            use chrono::Timelike;
            wait += (59 - now.second() as u64) * 1000;
        }
        if self.cfg.window.ghost_mode().is_some() {
            wait = wait.min(150);
        }
        if self.cfg.view.auto_switch {
            wait = wait.min(250);
        }
        ctx.request_repaint_after(Duration::from_millis(wait + 5));
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = config::save(&self.cfg);
        let _ = tasks::save(&self.notes);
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
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // WCW_TEST_SKIP_VIEWPORT=<n> — первые n кадров каждого дочернего окна «не создаются», как при сбое OpenGL
        if let Some(n) = std::env::var("WCW_TEST_SKIP_VIEWPORT").ok().and_then(|v| v.parse::<u32>().ok()) {
            static SKIPS: std::sync::Mutex<Vec<(egui::ViewportId, u32)>> = std::sync::Mutex::new(Vec::new());
            let mut skips = SKIPS.lock().unwrap_or_else(|e| e.into_inner());
            let i = skips.iter().position(|s| s.0 == id).unwrap_or_else(|| {
                skips.push((id, 0));
                skips.len() - 1
            });
            if skips[i].1 < n {
                skips[i].1 += 1;
                drop(skips);
                std::panic::panic_any(format!("test: {SKIPPED_VIEWPORT}"));
            }
        }
        ctx.show_viewport_immediate(id, builder, add)
    })) {
        Ok(v) => Some(v),
        Err(e) if panic_message(&*e).contains(SKIPPED_VIEWPORT) => {
            crate::crash_log_limited(&format!("window {id:?} was not created, frame skipped"));
            ctx.request_repaint_after(Duration::from_secs(1));
            None
        }
        Err(e) => std::panic::resume_unwind(e),
    }
}

/// Курсор над областью `r` (точки окна `hwnd`).
fn cursor_over_rect(ctx: &egui::Context, hwnd: isize, r: egui::Rect) -> bool {
    let ppp = ctx.pixels_per_point();
    platform::cursor_in(hwnd).is_some_and(|(x, y)| r.contains(pos2(x / ppp, y / ppp)))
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
        if let Some(tr) = &self.tray {
            tr.set_autostart(on);
        }
    }
    /// Задачи и внешние события для повестки.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot { notes: self.notes.clone(), external: self.external.clone(), special: self.special.clone() }
    }
    /// Список задач изменился: записать на диск с небольшой задержкой.
    pub fn notes_changed(&mut self) {
        self.notes_save_at = Some(Instant::now() + Duration::from_millis(400));
    }
    pub fn open_tasks(&mut self, day: NaiveDate) {
        self.selected = day;
        self.month = (day.year(), day.month());
        self.tasks_open = true;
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
    fn menu_action(&mut self, id: &str) {
        use crate::menu::Effect;
        let state = self.state();
        for effect in crate::menu::apply(&mut self.cfg, id, state).unwrap_or_default() {
            match effect {
                Effect::CollapseBadges => self.expanded.clear(),
                Effect::OpenCalendar => self.open_tasks(self.today),
                Effect::OpenSettings => self.settings_open = true,
                Effect::OpenUpdate => {
                    let url = self.update.lock().unwrap().url.clone();
                    platform::open_url(if url.is_empty() { crate::update::RELEASES } else { &url });
                }
                Effect::Dnd(kind) => self.set_dnd(kind),
                Effect::ConfirmResetAll => {
                    use crate::i18n::t;
                    if platform::confirm(self.hwnd, &t("Сбросить все настройки?"), &t("Вид и поведение виджета вернутся к исходным. Города, календари, задачи, чек-лист и язык останутся.")) {
                        self.cfg = self.cfg.reset_keeping_data();
                        self.expanded.clear();
                        self.pending_rescue = true;
                    }
                }
            }
        }
    }

    fn pomo_rules(&self) -> crate::pomodoro::Rules {
        let p = &self.cfg.pomodoro;
        crate::pomodoro::Rules { profile: crate::pomodoro::profile(&p.profile_id), auto_start_breaks: p.auto_start_breaks, auto_start_work: p.auto_start_work }
    }

    /// Фаза Pomodoro закончилась: звуковой сигнал (если не выключен).
    fn pomo_phase_ended(&mut self, _ev: crate::pomodoro::PhaseEnded) {
        let p = &self.cfg.pomodoro;
        crate::sound::play_chime(&p.sound, p.sound_volume / 100.0);
    }

    /// Статистика фокуса за неделю (вкладка «Pomodoro»).
    pub fn pomo_stats(&self) -> crate::pomodoro::Stats {
        use chrono::TimeZone;
        let day_of = |ms: i64| chrono::Local.timestamp_millis_opt(ms).single().map_or(self.today, |t| t.date_naive());
        crate::pomodoro::stats(&self.pomo_history, self.today, day_of)
    }

    pub fn clear_pomo_history(&mut self) {
        self.pomo_history.clear();
        save_pomodoro(&self.pomo, &self.pomo_history);
    }

    /// Отдельное окно таймера (`pomodoro.display = detached`) вне режима «Отдельные карточки».
    fn pomo_window_shown(&self) -> bool {
        let p = &self.cfg.pomodoro;
        p.enabled && p.display == "detached" && !self.free_mode() && (p.show_when_idle || self.pomo.phase != crate::pomodoro::Phase::Idle)
    }

    /// Синхронизировать внешние календари сейчас.
    pub fn sync_calendars(&self) {
        let _ = self.cal_tx.send(crate::calsync::Cmd::Refresh);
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

    /// Какие горячие клавиши удалось занять (по порядку: режим, быстрый ввод, Pomodoro).
    pub fn hotkeys_ok(&self) -> Vec<bool> {
        self.hotkeys.ok.lock().unwrap().clone()
    }

    /// Действие по клику в виджете.
    fn act(&mut self, action: Action) {
        match action {
            Action::SelectDay(day) => {
                self.selected = day;
                self.month = (day.year(), day.month());
            }
            Action::PrevMonth => self.month = crate::calendar::add_months(self.month.0, self.month.1, -1),
            Action::NextMonth => self.month = crate::calendar::add_months(self.month.0, self.month.1, 1),
            Action::ThisMonth => {
                self.selected = self.today;
                self.month = (self.today.year(), self.today.month());
            }
            Action::ToggleDone { base, id, day } => {
                tasks::toggle_done(&mut self.notes, base, &id, day);
                self.notes_changed();
            }
            Action::OpenTasks(day) => self.open_tasks(day),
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

fn pomodoro_path() -> std::path::PathBuf {
    config::data_dir().join("pomodoro.json")
}

/// Состояние таймера и история переживают перезапуск: остаток считается по отметкам времени.
fn load_pomodoro() -> (crate::pomodoro::State, Vec<crate::pomodoro::Session>) {
    let f: PomodoroFile = std::fs::read_to_string(pomodoro_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    (f.state, f.history)
}

fn save_pomodoro(state: &crate::pomodoro::State, history: &[crate::pomodoro::Session]) {
    // в файле — последние 2000 сессий: этого хватает на годы, а файл не растёт бесконечно
    let from = history.len().saturating_sub(2000);
    let file = PomodoroFile { state: state.clone(), history: history[from..].to_vec() };
    let path = pomodoro_path();
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, serde_json::to_string(&file).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

#[cfg(test)]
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
