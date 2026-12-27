//! Настройки. Имена и вложенность полей — как в `config.json` версии на Electron (camelCase), поэтому её файл
//! читается как есть: незнакомые поля пропускаются, недостающие берутся из значений по умолчанию.
//! Своя папка — `%APPDATA%\WorldClockWidgetNative`; при первом запуске настройки переносятся из версии на Electron.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ClockEntry {
    pub id: String,
    pub time_zone: String,
    pub label: String,
}

impl Default for ClockEntry {
    fn default() -> Self {
        Self { id: String::new(), time_zone: "UTC".into(), label: String::new() }
    }
}

/// Основные часы: показывать ли, своя подпись и свой пояс ('' — системный).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Local {
    pub show: bool,
    pub label: String,
    pub time_zone: String,
}

impl Default for Local {
    fn default() -> Self {
        Self { show: true, label: String::new(), time_zone: String::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Format {
    pub hour12: bool,
    pub show_seconds: bool,
    pub show_date: bool,
    pub show_diff: bool,
    pub show_day_night: bool,
    pub show_city: bool,
}

impl Default for Format {
    fn default() -> Self {
        Self { hour12: false, show_seconds: true, show_date: true, show_diff: true, show_day_night: true, show_city: true }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Layout {
    /// column | row | grid
    pub mode: String,
    pub grid_columns: u32,
    pub emphasize_main: bool,
    pub gap: f32,
    pub padding: f32,
    pub radius: f32,
}

impl Default for Layout {
    fn default() -> Self {
        Self { mode: "column".into(), grid_columns: 2, emphasize_main: true, gap: 8.0, padding: 16.0, radius: 24.0 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Theme {
    /// system | light | dark
    pub mode: String,
    /// Исходный цвет Material You (hex)
    pub seed_color: String,
    /// Плотность подкраски карточек, 0..100
    pub bg_opacity: f32,
    pub text_opacity: f32,
    /// Плотность подкраски общей подложки — самой стеклянной панели под карточками, 0..100
    pub panel_opacity: f32,
    /// Углы общей подложки (их рисует Windows): round — обычные, small — малые, square — прямые
    pub panel_corners: String,
    /// Стекло: Windows размывает то, что за окном. Просто прозрачных виджетов нет — выключателя в интерфейсе не будет.
    pub backdrop: bool,
    /// Общая подложка основного виджета: стекло (размытие всего окна) или прозрачная — тогда между карточками
    /// видно то, что за виджетом, а карточки остаются только подкрашенными
    pub panel_glass: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Self { mode: "system".into(), seed_color: "#3F51B5".into(), bg_opacity: 55.0, text_opacity: 100.0, panel_opacity: 0.0, panel_corners: "round".into(), backdrop: true, panel_glass: true }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FontSpec {
    pub size: f32,
    pub weight: u32,
}

impl Default for FontSpec {
    fn default() -> Self {
        Self { size: 13.0, weight: 500 }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fonts {
    pub family: String,
    pub main: FontSpec,
    pub secondary: FontSpec,
    pub label: FontSpec,
}

impl Default for Fonts {
    fn default() -> Self {
        Self {
            family: "Roboto".into(),
            main: FontSpec { size: 56.0, weight: 300 },
            secondary: FontSpec { size: 30.0, weight: 400 },
            label: FontSpec { size: 13.0, weight: 500 },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WindowCfg {
    /// desktop | normal | top
    pub level: String,
    /// Позиция закреплена (клики и правая кнопка работают)
    pub locked: bool,
    /// Клики проходят сквозь виджет
    pub click_through: bool,
    pub ghost: bool,
    /// away — тусклый, пока курсор в стороне; hover — под курсором
    pub ghost_when: String,
    pub ghost_opacity: f32,
    /// Клавиша, которая, пока зажата, возвращает виджет при «кликах сквозь»:
    /// ctrl | shift | alt | rctrl | ralt | capslock | none
    pub reveal_key: String,
    /// Отдельные карточки тянутся только за ручку сверху (бейдж — за себя целиком)
    pub drag_handle: bool,
    pub x: Option<f32>,
    pub y: Option<f32>,
}

/// Допустимые значения `WindowCfg::reveal_key`.
pub const REVEAL_KEYS: [&str; 7] = ["ctrl", "shift", "alt", "rctrl", "ralt", "capslock", "none"];

impl WindowCfg {
    /// Когда виджет тусклый: `None` — никогда, `away` / `hover` — по курсору, `always` — всегда
    /// (при «кликах сквозь виджет», с непрозрачностью «Призрака»).
    pub fn ghost_mode(&self) -> Option<&str> {
        if self.click_through {
            // при «кликах сквозь» виджет всегда прозрачный (просьба пользователя 02.12): навести курсор на него
            // всё равно незачем — мышь проходит насквозь
            Some("always")
        } else if self.ghost {
            Some(self.ghost_when.as_str())
        } else {
            None
        }
    }
}

impl Default for WindowCfg {
    fn default() -> Self {
        Self { level: "desktop".into(), locked: false, click_through: false, ghost: false, ghost_when: "away".into(), ghost_opacity: 20.0, reveal_key: "ctrl".into(), drag_handle: true, x: None, y: None }
    }
}

/// Положение окна отдельной карточки.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardPos {
    pub x: Option<f32>,
    pub y: Option<f32>,
}

/// Вид виджета в одном из двух состояний («на рабочем столе» / «поверх приложений»).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Look {
    /// Показывать ли виджет в этом состоянии
    pub enabled: bool,
    /// Свой цвет палитры; пусто — из темы
    pub seed_color: String,
    /// Своя непрозрачность фона карточек; -1 — из темы
    pub bg_opacity: f32,
    /// Непрозрачность всего виджета, %
    pub opacity: f32,
    /// Масштаб, %
    pub scale: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self { enabled: true, seed_color: String::new(), bg_opacity: -1.0, opacity: 100.0, scale: 100.0 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Contexts {
    pub desktop: Look,
    pub app: Look,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CardsOnTop {
    pub clocks: bool,
    pub calendar: bool,
    pub pomodoro: bool,
    pub checklist: bool,
}

impl CardsOnTop {
    pub fn get(&self, key: &str) -> bool {
        match key {
            "clocks" => self.clocks,
            "calendar" => self.calendar,
            "pomodoro" => self.pomodoro,
            "checklist" => self.checklist,
            _ => false,
        }
    }

    pub fn toggle(&mut self, key: &str) {
        match key {
            "clocks" => self.clocks = !self.clocks,
            "calendar" => self.calendar = !self.calendar,
            "pomodoro" => self.pomodoro = !self.pomodoro,
            "checklist" => self.checklist = !self.checklist,
            _ => {}
        }
    }
}

const CARD_KEYS: [&str; 4] = ["clocks", "calendar", "pomodoro", "checklist"];

impl AppConfig {
    /// Карточка поверх всех окон: отмечена сама или весь виджет «Поверх всех окон» — это одна и та же настройка.
    pub fn card_on_top(&self, key: &str) -> bool {
        self.window.level == "top" || self.cards_on_top.get(key)
    }

    /// Кнопка «Поверх всех окон» рядом с флажками: нажата, когда сверху все четыре карточки.
    pub fn all_cards_on_top(&self) -> bool {
        CARD_KEYS.iter().all(|k| self.card_on_top(k))
    }

    /// Нажать / отжать «Поверх всех окон»: отмечает все четыре флажка или снимает все (и уровень «поверх всех»).
    pub fn set_all_cards_on_top(&mut self, on: bool) {
        self.cards_on_top = CardsOnTop { clocks: on, calendar: on, pomodoro: on, checklist: on };
        if !on && self.window.level == "top" {
            self.window.level = "desktop".into();
        }
    }

    /// Флажок одной карточки. Если весь виджет был «Поверх всех окон», снятый флажок опускает только эту карточку.
    pub fn toggle_card_on_top(&mut self, key: &str) {
        if self.window.level == "top" {
            self.window.level = "desktop".into();
            self.cards_on_top = CardsOnTop { clocks: true, calendar: true, pomodoro: true, checklist: true };
        }
        self.cards_on_top.toggle(key);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CardScale {
    pub clocks: f32,
    pub calendar: f32,
    pub pomodoro: f32,
    pub checklist: f32,
}

impl Default for CardScale {
    fn default() -> Self {
        Self { clocks: 100.0, calendar: 100.0, pomodoro: 100.0, checklist: 100.0 }
    }
}

impl CardScale {
    pub fn get(&self, key: &str) -> f32 {
        match key {
            "clocks" => self.clocks,
            "calendar" => self.calendar,
            "pomodoro" => self.pomodoro,
            "checklist" => self.checklist,
            _ => 100.0,
        }
    }

    pub fn set(&mut self, key: &str, v: f32) {
        let v = v.clamp(50.0, 200.0);
        match key {
            "clocks" => self.clocks = v,
            "calendar" => self.calendar = v,
            "pomodoro" => self.pomodoro = v,
            "checklist" => self.checklist = v,
            _ => {}
        }
    }
}

/// Уровень окна отдельной карточки: отмеченная «поверх всех окон» — всегда сверху, остальные — как окно виджета.
pub fn card_level<'a>(on_top: &CardsOnTop, key: &str, window_level: &'a str) -> &'a str {
    if on_top.get(key) {
        "top"
    } else {
        window_level
    }
}

/// Что и как показывает виджет.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ViewCfg {
    /// agenda — часы и повестка; month — часы и сетка месяца; split — часы, сетка и дела дня
    pub mode: String,
    /// below — календарь под часами; side — справа от них
    pub blocks: String,
    /// today | 3days | week
    pub agenda_horizon: String,
    pub show_clocks: bool,
    pub show_calendar: bool,
    /// Чек-лист — в раскладке «Карточки в ряд»
    pub show_checklist: bool,
    /// Авто-переключение: открыт рабочий стол — виджет на нём, активно приложение — поверх окон
    pub auto_switch: bool,
    /// Режим поверх приложений при авто-переключении; same — как на рабочем столе
    pub app_mode: String,
    /// Отдельные карточки: часы крупными карточками (cards) или компактным списком (list)
    pub free_clocks: String,
    /// Отдельные карточки: Pomodoro полной карточкой (full) или простым кольцом (simple)
    pub free_pomodoro: String,
    /// Календарь в «Карточках в ряд» и «Отдельных карточках»: сетка месяца (month) или повестка (agenda)
    pub cards_calendar: String,
}

impl ViewCfg {
    /// Календарь карточкой — повесткой, а не сеткой месяца («Карточки в ряд», «Отдельные карточки»).
    pub fn mode_calendar_agenda(&self) -> bool {
        self.cards_calendar == "agenda"
    }
}

impl Default for ViewCfg {
    fn default() -> Self {
        Self { mode: "month".into(), blocks: "below".into(), agenda_horizon: "3days".into(), show_clocks: true, show_calendar: true, show_checklist: true, auto_switch: false, app_mode: "pill".into(), free_clocks: "cards".into(), free_pomodoro: "full".into(), cards_calendar: "month".into() }
    }
}

/// Мини-бейдж: капсула в одну строку со своим списком поясов.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CompactCfg {
    /// Свой список поясов; `timeZone: "local"` — основной пояс
    pub zones: Vec<ClockEntry>,
    /// single — только рабочая зона, all — все из списка
    pub display: String,
    pub active_id: String,
    pub font_size: f32,
    pub show_seconds: bool,
    pub show_date: bool,
    pub show_next_event: bool,
    pub show_week: bool,
    pub show_tasks: bool,
    /// Части столбиком (вертикальный бейдж) вместо одной строки
    pub vertical: bool,
}

impl Default for CompactCfg {
    fn default() -> Self {
        Self {
            zones: vec![ClockEntry { id: "m-local".into(), time_zone: "local".into(), label: String::new() }, ClockEntry { id: "m-moscow".into(), time_zone: "Europe/Moscow".into(), label: String::new() }],
            display: "single".into(),
            active_id: "m-local".into(),
            font_size: 18.0,
            show_seconds: true,
            show_date: true,
            show_next_event: true,
            show_week: true,
            show_tasks: true,
            vertical: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PomodoroCfg {
    pub enabled: bool,
    /// Показывать карточку таймера, даже когда он не запущен
    pub show_when_idle: bool,
    pub profile_id: String,
    pub auto_start_breaks: bool,
    pub auto_start_work: bool,
    /// Сигнал конца этапа: gong | bell | system | none
    pub sound: String,
    /// Громкость сигнала, %
    pub sound_volume: f32,
    /// Фоновый шум: off | white | pink | brown | rain | tick
    pub ambient: String,
    pub ambient_volume: f32,
    /// Фон только во время фокуса (на перерывах тишина)
    pub ambient_only_focus: bool,
    /// embedded — блок в виджете; detached — отдельное окно таймера
    pub display: String,
}

impl Default for PomodoroCfg {
    fn default() -> Self {
        Self { enabled: false, show_when_idle: true, profile_id: "classic".into(), auto_start_breaks: true, auto_start_work: false, sound: "gong".into(), sound_volume: 60.0, ambient: "off".into(), ambient_volume: 35.0, ambient_only_focus: true, display: "embedded".into() }
    }
}

/// Вид «Бейдж» у карточки: самый компактный вид, по клику раскрывается в карточку.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Badge {
    pub on: bool,
    pub vertical: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClockBadge {
    pub on: bool,
    pub vertical: bool,
    pub seconds: bool,
    pub city: bool,
    /// Дата под временем: число, день недели, месяц — что включено
    pub date: bool,
    pub weekday: bool,
    pub month: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CalendarBadge {
    pub on: bool,
    pub vertical: bool,
    pub weekday: bool,
    pub month: bool,
    pub year: bool,
    /// Точка «есть дела сегодня»
    pub dot: bool,
}

impl Default for CalendarBadge {
    fn default() -> Self {
        Self { on: false, vertical: false, weekday: true, month: false, year: false, dot: true }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Badges {
    pub clocks: ClockBadge,
    pub calendar: CalendarBadge,
    pub pomodoro: Badge,
    pub checklist: Badge,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChecklistItem {
    pub id: String,
    pub text: String,
    pub done: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Checklist {
    pub items: Vec<ChecklistItem>,
    pub hide_done: bool,
}

/// Глобальные горячие клавиши (запись как в версии на Electron: «Ctrl+Alt+W»); пусто — не назначено.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Hotkeys {
    /// Следующий режим виджета
    pub cycle_mode: String,
    /// Окно задач с курсором в поле быстрого ввода
    pub quick_add: String,
    /// Pomodoro: старт / пауза
    pub pomodoro_toggle: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self { cycle_mode: "Ctrl+Alt+W".into(), quick_add: "Ctrl+Alt+N".into(), pomodoro_toggle: "Ctrl+Alt+P".into() }
    }
}

impl Hotkeys {
    pub fn list(&self) -> Vec<String> {
        vec![self.cycle_mode.clone(), self.quick_add.clone(), self.pomodoro_toggle.clone()]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NotificationsCfg {
    pub enabled: bool,
    /// За сколько минут до начала напомнить (0 — не напоминать заранее)
    pub lead_minutes: i64,
    /// Напомнить в момент начала
    pub at_start: bool,
    pub sound: bool,
    /// «Не беспокоить» до этого момента (мс Unix, как у версии на Electron); 0 — выключено
    pub dnd_until: i64,
}

impl Default for NotificationsCfg {
    fn default() -> Self {
        Self { enabled: true, lead_minutes: 10, at_start: true, sound: true, dnd_until: 0 }
    }
}

/// Внешний календарь: секретная ссылка .ics (только чтение).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CalendarSource {
    pub id: String,
    pub name: String,
    pub url: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CalendarCfg {
    pub show_week_numbers: bool,
    /// Дни соседних месяцев в сетке
    pub show_adjacent: bool,
    /// Встроенный планировщик (задачи в notes.json)
    pub local_enabled: bool,
    pub sources: Vec<CalendarSource>,
    /// Период синхронизации внешних календарей, минут
    pub sync_minutes: u64,
    /// Список дел выбранного дня под сеткой месяца
    pub show_day_list: bool,
    pub production: Production,
    pub work: crate::planner::Workday,
    /// None использует исходный набор часов. Пустой список означает, что все города удалены.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comparison_cities: Option<Vec<ClockEntry>>,
}

/// Производственный календарь: праздники, переносы и сокращённые дни (isdayoff.ru; другие страны — Nager.Date).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Production {
    pub enabled: bool,
    /// Коды стран (ISO 3166-1, строчные), праздники которых показываются вместе
    pub countries: Vec<String>,
    /// Одна страна — как было до выбора нескольких; читается только для переноса в `countries`
    #[serde(skip_serializing_if = "String::is_empty")]
    pub country: String,
    pub show_shortened: bool,
}

impl Default for Production {
    fn default() -> Self {
        Self { enabled: true, countries: vec!["ru".into()], country: String::new(), show_shortened: true }
    }
}

impl Default for CalendarCfg {
    fn default() -> Self {
        Self { show_week_numbers: true, show_adjacent: true, local_enabled: true, sources: vec![], sync_minutes: 30, show_day_list: true, production: Production::default(), work: Default::default(), comparison_cities: None }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    /// ru | en
    pub language: String,
    pub local: Local,
    pub clocks: Vec<ClockEntry>,
    pub format: Format,
    pub layout: Layout,
    pub theme: Theme,
    pub fonts: Fonts,
    pub window: WindowCfg,
    pub view: ViewCfg,
    pub calendar: CalendarCfg,
    pub compact: CompactCfg,
    pub pomodoro: PomodoroCfg,
    pub notifications: NotificationsCfg,
    pub badges: Badges,
    pub checklist: Checklist,
    /// Режим «Отдельные карточки»: положение окна каждой карточки (clocks, calendar, pomodoro, checklist)
    pub card_windows: std::collections::BTreeMap<String, CardPos>,
    /// Режим «Отдельные карточки»: какие карточки всегда поверх всех окон (остальные — на уровне окна виджета)
    pub cards_on_top: CardsOnTop,
    /// Масштаб каждой карточки, % — во всех раскладках (Split View, «Карточки в ряд», отдельные окна)
    pub card_scale: CardScale,
    pub hotkeys: Hotkeys,
    pub check_updates: bool,
    /// Старые версии обещали только уведомления. Для существующих настроек требуется согласие.
    #[serde(default)]
    pub auto_install: bool,
    pub contexts: Contexts,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            language: "ru".into(),
            local: Local::default(),
            clocks: vec![ClockEntry { id: "c-moscow".into(), time_zone: "Europe/Moscow".into(), label: String::new() }],
            format: Format::default(),
            layout: Layout::default(),
            theme: Theme::default(),
            fonts: Fonts::default(),
            window: WindowCfg::default(),
            view: ViewCfg::default(),
            calendar: CalendarCfg::default(),
            compact: CompactCfg::default(),
            pomodoro: PomodoroCfg::default(),
            notifications: NotificationsCfg::default(),
            badges: Badges::default(),
            checklist: Checklist::default(),
            card_windows: Default::default(),
            cards_on_top: Default::default(),
            card_scale: Default::default(),
            hotkeys: Hotkeys::default(),
            check_updates: true,
            auto_install: true,
            contexts: Contexts::default(),
        }
    }
}

impl AppConfig {
    /// Разбор JSON с подстановкой значений по умолчанию и приведением к допустимым значениям.
    pub fn from_json(text: &str) -> Result<Self, String> {
        // файл, сохранённый Блокнотом или PowerShell, начинается с BOM — serde_json его не принимает
        let mut cfg: AppConfig = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        cfg.normalize();
        Ok(cfg)
    }

    /// Сброс настроек: вид и поведение — по умолчанию; города, основной пояс и язык остаются.
    pub fn reset_keeping_data(&self) -> Self {
        Self { language: self.language.clone(), local: self.local.clone(), clocks: self.clocks.clone(), calendar: self.calendar.clone(), checklist: self.checklist.clone(), ..Self::default() }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// То же, что `normalizeConfig` у версии на Electron: чужой или испорченный файл не должен сломать виджет.
    pub fn normalize(&mut self) {
        if self.language != "en" {
            self.language = "ru".into();
        }
        self.clocks.retain(|c| crate::timecore::is_valid_zone(&c.time_zone));
        for (i, c) in self.clocks.iter_mut().enumerate() {
            if c.id.is_empty() {
                c.id = format!("z-{i}");
            }
        }
        if !self.local.time_zone.is_empty() && !crate::timecore::is_valid_zone(&self.local.time_zone) {
            self.local.time_zone.clear();
        }
        let l = &mut self.layout;
        if !matches!(l.mode.as_str(), "column" | "row" | "grid") {
            l.mode = "column".into();
        }
        l.grid_columns = l.grid_columns.clamp(1, 6);
        l.gap = l.gap.clamp(0.0, 40.0);
        l.padding = l.padding.clamp(4.0, 48.0);
        l.radius = l.radius.clamp(0.0, 48.0);
        let t = &mut self.theme;
        if !matches!(t.mode.as_str(), "system" | "light" | "dark") {
            t.mode = "system".into();
        }
        if crate::theme::parse_hex(&t.seed_color).is_none() {
            t.seed_color = Theme::default().seed_color;
        }
        t.bg_opacity = t.bg_opacity.clamp(0.0, 100.0);
        t.text_opacity = t.text_opacity.clamp(10.0, 100.0);
        t.panel_opacity = t.panel_opacity.clamp(0.0, 100.0);
        if !matches!(t.panel_corners.as_str(), "round" | "small" | "square") {
            t.panel_corners = "round".into();
        }
        let f = &mut self.fonts;
        if f.family.trim().is_empty() {
            f.family = Fonts::default().family;
        }
        for (spec, min, max) in [(&mut f.main, 16.0, 200.0), (&mut f.secondary, 12.0, 120.0), (&mut f.label, 9.0, 32.0)] {
            spec.size = spec.size.clamp(min, max);
            spec.weight = spec.weight.clamp(100, 900);
        }
        let v = &mut self.view;
        if !matches!(v.mode.as_str(), "pill" | "agenda" | "month" | "split" | "cards" | "free") {
            v.mode = "month".into();
        }
        if v.blocks != "side" {
            v.blocks = "below".into();
        }
        if !matches!(v.agenda_horizon.as_str(), "today" | "3days" | "week") {
            v.agenda_horizon = "3days".into();
        }
        // старые настройки: одна страна → список
        let p = &mut self.calendar.production;
        let old = std::mem::take(&mut p.country).to_lowercase();
        if crate::production::known(&old) && !p.countries.contains(&old) {
            p.countries = vec![old];
        }
        let mut seen = std::collections::HashSet::new();
        p.countries = p.countries.iter().map(|c| c.trim().to_lowercase()).filter(|c| crate::production::known(c) && seen.insert(c.clone())).collect();
        let v = &mut self.view;
        if !matches!(v.app_mode.as_str(), "same" | "pill" | "agenda" | "month" | "split" | "cards" | "free") {
            v.app_mode = "pill".into();
        }
        if v.free_clocks != "list" {
            v.free_clocks = "cards".into();
        }
        if v.free_pomodoro != "simple" {
            v.free_pomodoro = "full".into();
        }
        if v.cards_calendar != "agenda" {
            v.cards_calendar = "month".into();
        }
        for l in [&mut self.contexts.desktop, &mut self.contexts.app] {
            l.opacity = l.opacity.clamp(20.0, 100.0);
            l.scale = l.scale.clamp(50.0, 200.0);
            l.bg_opacity = if l.bg_opacity < 0.0 { -1.0 } else { l.bg_opacity.min(100.0) };
            if !l.seed_color.is_empty() && !(l.seed_color.len() == 7 && l.seed_color.starts_with('#') && l.seed_color[1..].chars().all(|c| c.is_ascii_hexdigit())) {
                l.seed_color.clear();
            }
        }
        for k in ["clocks", "calendar", "pomodoro", "checklist"] {
            let v = self.card_scale.get(k);
            self.card_scale.set(k, if v.is_finite() { v } else { 100.0 });
        }
        let pm = &mut self.pomodoro;
        if !matches!(pm.sound.as_str(), "gong" | "bell" | "system" | "none") {
            pm.sound = "gong".into();
        }
        if !matches!(pm.ambient.as_str(), "off" | "white" | "pink" | "brown" | "rain" | "tick") {
            pm.ambient = "off".into();
        }
        if pm.display != "detached" {
            pm.display = "embedded".into();
        }
        pm.sound_volume = pm.sound_volume.clamp(0.0, 100.0);
        pm.ambient_volume = pm.ambient_volume.clamp(0.0, 100.0);
        if !crate::pomodoro::PROFILES.iter().any(|p| p.id == self.pomodoro.profile_id) {
            self.pomodoro.profile_id = "classic".into();
        }
        self.notifications.lead_minutes = self.notifications.lead_minutes.clamp(0, 120);
        self.checklist.items.retain(|i| !i.text.trim().is_empty());
        for (i, it) in self.checklist.items.iter_mut().enumerate() {
            if it.id.is_empty() {
                it.id = format!("ck-{i}");
            }
        }
        // Источники без ссылки (например, CalDAV из версии на Electron — он сюда ещё не перенесён) пропускаются
        self.calendar.sources.retain(|s| !s.url.trim().is_empty());
        for (i, s) in self.calendar.sources.iter_mut().enumerate() {
            if s.id.is_empty() {
                s.id = format!("cal-{i}");
            }
        }
        self.calendar.work.normalize();
        if let Some(cities) = &mut self.calendar.comparison_cities {
            let mut seen = std::collections::HashSet::new();
            cities.retain(|c| crate::timecore::is_valid_zone(&c.time_zone) && seen.insert(c.time_zone.clone()));
        }
        self.calendar.sync_minutes = self.calendar.sync_minutes.clamp(5, 24 * 60);
        let cm = &mut self.compact;
        cm.zones.retain(|z| z.time_zone == "local" || crate::timecore::is_valid_zone(&z.time_zone));
        if cm.zones.is_empty() {
            cm.zones = CompactCfg::default().zones;
        }
        if cm.display != "all" {
            cm.display = "single".into();
        }
        if !cm.zones.iter().any(|z| z.id == cm.active_id) {
            cm.active_id = cm.zones[0].id.clone();
        }
        cm.font_size = cm.font_size.clamp(10.0, 48.0);
        let w = &mut self.window;
        if !matches!(w.level.as_str(), "desktop" | "normal" | "top") {
            w.level = "desktop".into();
        }
        if w.ghost_when != "hover" {
            w.ghost_when = "away".into();
        }
        w.ghost_opacity = w.ghost_opacity.clamp(5.0, 80.0);
        if !REVEAL_KEYS.contains(&w.reveal_key.as_str()) {
            w.reveal_key = "ctrl".into();
        }
    }
}

/// Новый id вида `<prefix>-<время>`, которого ещё нет в списке (`taken`): два добавления в одну миллисекунду
/// раньше давали одинаковые id, и правка или удаление одного задевали другой.
pub fn unique_id(prefix: &str, taken: &dyn Fn(&str) -> bool) -> String {
    let base = format!("{prefix}-{:x}", chrono::Utc::now().timestamp_millis());
    let (mut id, mut n) = (base.clone(), 0);
    while taken(&id) {
        n += 1;
        id = format!("{base}-{n}");
    }
    id
}

/// `%APPDATA%`. В тестах — своя временная папка: тесты никогда не трогают настоящие данные пользователя.
pub fn appdata() -> PathBuf {
    #[cfg(test)]
    return std::env::temp_dir().join(format!("wcw-test-appdata-{}", std::process::id()));
    #[cfg(not(test))]
    appdata_from(std::env::var_os("APPDATA"))
}

/// `%APPDATA%` из значения переменной; её нет — текущая папка.
#[cfg_attr(not(test), allow(dead_code))]
fn appdata_from(v: Option<std::ffi::OsString>) -> PathBuf {
    v.map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// Папка данных: `%APPDATA%\WorldClockWidgetNative`.
pub fn data_dir() -> PathBuf {
    let dir = appdata().join("WorldClockWidgetNative");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

/// `config.json` версии на Electron — оттуда настройки переносятся при первом запуске.
fn electron_config_path() -> PathBuf {
    appdata().join("World Clock Widget").join("config.json")
}

/// Загрузка: свой файл → настройки версии на Electron → значения по умолчанию.
pub fn load() -> (AppConfig, bool) {
    let (cfg, error) = load_from(&config_path(), &electron_config_path());
    let blocked = error.is_some();
    if let Some(e) = error {
        crate::crash_log(&format!("config.json не прочитан, взяты значения по умолчанию: {e}"));
    }
    (cfg, blocked)
}

/// При ошибке чтения запрещаем запись до успешной повторной загрузки.
pub(crate) fn load_from(path: &Path, electron: &Path) -> (AppConfig, Option<String>) {
    // битый или нечитаемый файл не затираем умолчаниями молча: копия остаётся рядом, причина — в crash.log
    match read_own(path).and_then(|text| text.map(|t| AppConfig::from_json(&t)).transpose()) {
        Ok(Some(cfg)) => (cfg, None),
        Err(e) => {
            (AppConfig::default(), Some(backup_error(path, e)))
        }
        Ok(None) => {
            let cfg = std::fs::read_to_string(electron).ok().and_then(|t| AppConfig::from_json(&t).ok()).unwrap_or_default();
            save_to(path, &cfg);
            (cfg, None)
        }
    }
}

/// Чтение своего файла данных. `Ok(None)` — файла нет (первый запуск: можно создать новый);
/// `Err` — файл есть, но не прочитан (не UTF-8, занят) — его нельзя затирать как отсутствующий.
/// Занятый файл (OneDrive, антивирус) пробуем прочитать ещё пару раз.
pub fn read_own(path: &Path) -> Result<Option<String>, String> {
    use std::io::ErrorKind;
    let mut last = String::new();
    for attempt in 0..3 {
        match std::fs::read_to_string(path) {
            Ok(text) => return Ok(Some(text)),
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) if e.kind() == ErrorKind::InvalidData => return Err(e.to_string()),
            Err(e) => last = e.to_string(),
        }
        if attempt < 2 {
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }
    Err(last)
}

/// Копия непрочитанного файла рядом — `<имя>.json.bad`.
pub fn backup_error(path: &Path, reason: String) -> String {
    let backup = path.with_extension("json.bad");
    match std::fs::copy(path, &backup) {
        Ok(_) => format!("{reason}. Копия сохранена в {}", backup.display()),
        Err(e) => format!("{reason}. Копия не создана ({e})"),
    }
}

/// Повторное чтение никогда не создаёт новый файл вместо пропавшего.
pub fn retry_read<T>(path: &Path, parse: impl FnOnce(&str) -> Result<T, String>) -> Result<T, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    parse(&text)
}

/// Атомарная запись: во временный файл, затем переименование.
/// Записать настройки. `false` — записать не удалось (нет прав на папку и т.п.): программа об этом говорит,
/// а не теряет изменения молча. (Программа пишет через `save_to` в папку данных `App`.)
#[cfg_attr(not(test), allow(dead_code))]
pub fn save(cfg: &AppConfig) -> bool {
    save_to(&config_path(), cfg)
}

pub(crate) fn save_to(path: &Path, cfg: &AppConfig) -> bool {
    write_atomic(path, &cfg.to_json())
}

/// Атомарная запись файла данных: во временный `<имя>.json.tmp`, затем переименование —
/// сбой посреди записи не оставляет обрезанный файл. `false` — записать не удалось.
pub fn write_atomic(path: &Path, text: &str) -> bool {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, path).is_ok()
}

/// Пустая временная папка для тестов чтения и записи файлов (настоящие данные программы не трогаются).
#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
pub fn test_dir(name: &str) -> PathBuf {
    remove_stale_test_dirs();
    let dir = std::env::temp_dir().join(format!("wcw-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Папки `wcw-test-*` прошлых запусков тестов (старше часа) — удалить, чтобы они не копились во временной папке.
/// Свежие не трогаются: их может прямо сейчас использовать другой запуск тестов.
#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
fn remove_stale_test_dirs() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else { return };
        for e in entries.flatten() {
            let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age.as_secs() > 3600);
            if old && e.file_name().to_string_lossy().starts_with("wcw-test-") {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    });
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn config_with_bom_is_read() {
        // так файл сохраняют Блокнот и PowerShell 5: без поддержки BOM все настройки молча сбрасывались
        let cfg = AppConfig::from_json("\u{feff}{\"window\":{\"ghost\":true,\"ghostWhen\":\"away\"}}").unwrap();
        assert_eq!(cfg.window.ghost_mode(), Some("away"));
    }

    #[test]
    fn old_single_country_becomes_the_list() {
        let cfg = AppConfig::from_json(r#"{"calendar":{"production":{"country":"KZ"}}}"#).unwrap();
        assert_eq!(cfg.calendar.production.countries, vec!["kz"]);
        let cfg = AppConfig::from_json(r#"{"calendar":{"production":{"country":"xx","countries":["de"," DE ","zz"]}}}"#).unwrap();
        assert_eq!(cfg.calendar.production.countries, vec!["de"], "незнакомые и повторы убираются");
    }

    #[test]
    fn reveal_key_defaults_to_ctrl_and_unknown_is_repaired() {
        assert_eq!(AppConfig::default().window.reveal_key, "ctrl");
        let cfg = AppConfig::from_json(r#"{"window":{"revealKey":"alt"}}"#).unwrap();
        assert_eq!(cfg.window.reveal_key, "alt");
        let cfg = AppConfig::from_json(r#"{"window":{"revealKey":"F13"}}"#).unwrap();
        assert_eq!(cfg.window.reveal_key, "ctrl");
    }

    #[test]
    fn click_through_brings_ghost() {
        let mut w = WindowCfg { ghost: false, click_through: false, ..Default::default() };
        assert_eq!(w.ghost_mode(), None);
        w.click_through = true;
        assert_eq!(w.ghost_mode(), Some("always"));
        w.ghost = true;
        w.ghost_when = "hover".into();
        assert_eq!(w.ghost_mode(), Some("always"), "клики сквозь — всегда прозрачный");
        w.click_through = false;
        assert_eq!(w.ghost_mode(), Some("hover"), "без них — свой режим «Призрака»");
    }

    #[test]
    fn empty_json_gives_defaults_without_install_consent() {
        let cfg = AppConfig::from_json("{}").unwrap();
        assert_eq!(cfg, AppConfig { auto_install: false, ..AppConfig::default() });
    }

    #[test]
    fn reads_electron_config_and_ignores_unknown_fields() {
        // Фрагмент настоящего config.json версии на Electron: лишние разделы и поля должны пропускаться
        let text = r##"{
            "version": 1,
            "language": "en",
            "local": { "show": false, "label": "Хелсинки", "timeZone": "" },
            "clocks": [{ "id": "c-moscow", "timeZone": "Europe/Moscow", "label": "" }, { "id": "x", "timeZone": "Asia/Tokyo", "label": "Офис" }],
            "format": { "hour12": true, "showSeconds": false, "showDate": true, "showDiff": true, "showDayNight": false, "showCity": false },
            "layout": { "mode": "grid", "gridColumns": 3, "emphasizeMain": false, "cardStyle": "combined", "equalColumns": true, "gap": 12, "padding": 20, "radius": 16 },
            "theme": { "mode": "dark", "seedColor": "#009688", "bgOpacity": 35, "textOpacity": 90, "blur": 16, "backdrop": true, "textShadow": 0 },
            "fonts": { "family": "Segoe UI", "main": { "size": 64, "weight": 700 }, "secondary": { "size": 32, "weight": 600 }, "label": { "size": 14, "weight": 500 } },
            "window": { "level": "top", "locked": true, "clickThrough": false, "ghost": true, "ghostWhen": "hover", "ghostOpacity": 30, "dragHandle": true, "x": 1200, "y": 48 },
            "pomodoro": { "enabled": false },
            "badges": { "clocks": { "on": false } }
        }"##;
        let cfg = AppConfig::from_json(text).unwrap();
        assert_eq!(cfg.language, "en");
        assert!(!cfg.local.show);
        assert_eq!(cfg.clocks.len(), 2);
        assert_eq!(cfg.clocks[1].label, "Офис");
        assert!(cfg.format.hour12 && !cfg.format.show_seconds && !cfg.format.show_city);
        assert_eq!((cfg.layout.mode.as_str(), cfg.layout.grid_columns, cfg.layout.gap), ("grid", 3, 12.0));
        assert_eq!((cfg.theme.mode.as_str(), cfg.theme.seed_color.as_str(), cfg.theme.bg_opacity), ("dark", "#009688", 35.0));
        assert_eq!((cfg.fonts.family.as_str(), cfg.fonts.main.size, cfg.fonts.main.weight), ("Segoe UI", 64.0, 700));
        assert_eq!((cfg.window.level.as_str(), cfg.window.locked, cfg.window.x, cfg.window.y), ("top", true, Some(1200.0), Some(48.0)));
        assert_eq!((cfg.window.ghost, cfg.window.ghost_when.as_str()), (true, "hover"));
        // разделы, которых в файле нет, берутся по умолчанию
        assert_eq!((cfg.view.mode.as_str(), cfg.calendar.local_enabled), ("month", true));
    }

    #[test]
    fn normalize_repairs_bad_values() {
        let text = r##"{
            "language": "de",
            "local": { "timeZone": "Mars/Olympus" },
            "clocks": [{ "id": "", "timeZone": "Europe/Berlin" }, { "id": "bad", "timeZone": "Nowhere/City" }],
            "layout": { "mode": "spiral", "gridColumns": 99, "gap": -5, "padding": 500, "radius": 999 },
            "theme": { "mode": "neon", "seedColor": "red", "bgOpacity": 250, "textOpacity": 0 },
            "fonts": { "family": "  ", "main": { "size": 1, "weight": 5 } },
            "window": { "level": "orbit", "ghostWhen": "sometimes", "ghostOpacity": 0 }
        }"##;
        let cfg = AppConfig::from_json(text).unwrap();
        assert_eq!(cfg.language, "ru");
        assert_eq!(cfg.local.time_zone, "");
        assert_eq!(cfg.clocks.len(), 1);
        assert_eq!(cfg.clocks[0].id, "z-0");
        assert_eq!((cfg.layout.mode.as_str(), cfg.layout.grid_columns, cfg.layout.gap, cfg.layout.padding, cfg.layout.radius), ("column", 6, 0.0, 48.0, 48.0));
        assert_eq!((cfg.theme.mode.as_str(), cfg.theme.seed_color.as_str(), cfg.theme.bg_opacity, cfg.theme.text_opacity), ("system", "#3F51B5", 100.0, 10.0));
        assert_eq!((cfg.fonts.family.as_str(), cfg.fonts.main.size, cfg.fonts.main.weight), ("Roboto", 16.0, 100));
        assert_eq!((cfg.window.level.as_str(), cfg.window.ghost_when.as_str(), cfg.window.ghost_opacity), ("desktop", "away", 5.0));
        let pill = AppConfig::from_json(r##"{ "view": { "mode": "pill" }, "compact": { "zones": [{ "id": "a", "timeZone": "Nowhere/X" }, { "id": "b", "timeZone": "Asia/Tokyo" }], "activeId": "zzz", "display": "some", "fontSize": 500 } }"##).unwrap();
        assert_eq!((pill.view.mode.as_str(), pill.compact.zones.len(), pill.compact.active_id.as_str(), pill.compact.display.as_str(), pill.compact.font_size), ("pill", 1, "b", "single", 48.0));
        let b = AppConfig::from_json(r##"{ "view": { "mode": "cards" }, "badges": { "clocks": { "on": true, "vertical": true, "seconds": true }, "calendar": { "on": true } }, "checklist": { "items": [{ "id": "", "text": "Раз", "done": true }, { "id": "x", "text": "  " }], "hideDone": true } }"##).unwrap();
        assert_eq!(b.view.mode, "cards");
        assert!(b.badges.clocks.on && b.badges.clocks.vertical && b.badges.clocks.seconds && !b.badges.clocks.city);
        assert!(b.badges.calendar.on && b.badges.calendar.weekday && b.badges.calendar.dot && !b.badges.calendar.month, "недостающие поля бейджа — по умолчанию");
        assert_eq!((b.checklist.items.len(), b.checklist.items[0].id.as_str(), b.checklist.hide_done), (1, "ck-0", true));
        let odd = AppConfig::from_json(r##"{ "view": { "mode": "spiral", "blocks": "tabs", "agendaHorizon": "year", "showCalendar": false } }"##).unwrap();
        assert_eq!((odd.view.mode.as_str(), odd.view.blocks.as_str(), odd.view.agenda_horizon.as_str(), odd.view.show_calendar), ("month", "below", "3days", false));
        // отдельные карточки: положения окон из файла версии на Electron (пустой объект — «ещё не двигали»)
        let free = AppConfig::from_json(r##"{ "view": { "mode": "free" }, "cardWindows": { "clocks": { "x": 100, "y": 50 }, "calendar": {} } }"##).unwrap();
        assert_eq!(free.view.mode, "free");
        assert_eq!(free.card_windows["clocks"], CardPos { x: Some(100.0), y: Some(50.0) });
        assert_eq!(free.card_windows["calendar"], CardPos::default());
    }

    #[test]
    fn json_roundtrip_keeps_everything() {
        let mut cfg = AppConfig::default();
        cfg.window.x = Some(10.0);
        cfg.clocks.push(ClockEntry { id: "t".into(), time_zone: "Asia/Tokyo".into(), label: "Токио".into() });
        assert_eq!(AppConfig::from_json(&cfg.to_json()).unwrap(), cfg);
    }

    #[test]
    fn reset_keeps_cities_and_language() {
        let mut cfg = AppConfig { language: "en".into(), ..Default::default() };
        cfg.local.time_zone = "Europe/Helsinki".into();
        cfg.clocks.push(ClockEntry { id: "t".into(), time_zone: "Asia/Tokyo".into(), label: String::new() });
        cfg.theme.bg_opacity = 13.0;
        cfg.layout.mode = "grid".into();
        cfg.window.locked = true;
        cfg.window.x = Some(5.0);
        let r = cfg.reset_keeping_data();
        assert_eq!((r.language.as_str(), r.local.time_zone.as_str(), r.clocks.len()), ("en", "Europe/Helsinki", 2));
        assert_eq!((r.theme.bg_opacity, r.layout.mode.as_str(), r.window.locked, r.window.x), (55.0, "column", false, None));
    }

    #[test]
    fn broken_json_is_an_error_not_a_panic() {
        assert!(AppConfig::from_json("{ not json").is_err());
    }

    #[test]
    fn one_card_can_stay_on_top_while_others_lie_on_the_desktop() {
        let cfg = AppConfig::from_json(r##"{ "cardsOnTop": { "pomodoro": true } }"##).unwrap();
        assert_eq!(card_level(&cfg.cards_on_top, "pomodoro", "desktop"), "top");
        assert_eq!(card_level(&cfg.cards_on_top, "clocks", "desktop"), "desktop");
        assert_eq!(card_level(&cfg.cards_on_top, "calendar", "normal"), "normal");
        assert_eq!(card_level(&cfg.cards_on_top, "checklist", "top"), "top", "весь виджет поверх окон — карточка тоже");
        let mut on = cfg.cards_on_top;
        on.toggle("clocks");
        on.toggle("pomodoro");
        on.toggle("неизвестная");
        assert_eq!(on, CardsOnTop { clocks: true, ..Default::default() });
        // сохраняется и читается обратно
        let mut cfg = cfg;
        cfg.cards_on_top = on;
        let back = AppConfig::from_json(&serde_json::to_string(&cfg).unwrap()).unwrap();
        assert_eq!(back.cards_on_top, on);
    }

    #[test]
    fn all_on_top_button_and_four_checkboxes_are_one_setting() {
        let mut cfg = AppConfig::default();
        cfg.window.level = "desktop".into();
        assert!(!cfg.all_cards_on_top());
        // кнопка «Поверх всех окон» отмечает все четыре
        cfg.set_all_cards_on_top(true);
        assert!(["clocks", "calendar", "pomodoro", "checklist"].iter().all(|k| cfg.card_on_top(k)));
        assert!(cfg.all_cards_on_top());
        // снятый флажок отжимает кнопку
        cfg.toggle_card_on_top("calendar");
        assert!(!cfg.all_cards_on_top());
        assert!(!cfg.card_on_top("calendar") && cfg.card_on_top("clocks"));
        // отметили обратно все четыре по одному — кнопка снова нажата
        cfg.toggle_card_on_top("calendar");
        assert!(cfg.all_cards_on_top());
        cfg.set_all_cards_on_top(false);
        assert_eq!(cfg.cards_on_top, CardsOnTop::default());
        // уровень виджета «Поверх всех окон» — все четыре отмечены
        cfg.window.level = "top".into();
        assert!(cfg.all_cards_on_top());
        // снять одну — опускается только она, остальные остаются сверху
        cfg.toggle_card_on_top("pomodoro");
        assert_eq!(cfg.window.level, "desktop");
        assert!(!cfg.card_on_top("pomodoro") && cfg.card_on_top("clocks") && cfg.card_on_top("checklist"));
        // отжать кнопку при уровне «поверх всех» — всё на рабочий стол
        cfg.window.level = "top".into();
        cfg.set_all_cards_on_top(false);
        assert_eq!(cfg.window.level, "desktop");
        assert!(!cfg.card_on_top("clocks"));
    }

    #[test]
    fn first_run_takes_electron_settings_and_saves_its_own_file() {
        let dir = test_dir("cfg-first");
        let own = dir.join("config.json");
        let electron = dir.join("electron.json");
        std::fs::write(&electron, "{\"language\":\"en\",\"unknownField\":1}").unwrap();
        let (cfg, err) = load_from(&own, &electron);
        assert!(err.is_none());
        assert_eq!(cfg.language, "en");
        assert!(own.exists(), "свой файл создан сразу");
        // дальше свой файл главнее: правка версии на Electron уже ничего не меняет
        std::fs::write(&electron, "{\"language\":\"ru\"}").unwrap();
        assert_eq!(load_from(&own, &electron).0.language, "en");
    }

    #[test]
    fn update_install_requires_opt_in_for_preexisting_settings() {
        let cfg = AppConfig::from_json(r#"{"checkUpdates":true}"#).unwrap();
        assert!(cfg.check_updates && !cfg.auto_install);
        assert!(AppConfig::from_json(&AppConfig::default().to_json()).unwrap().auto_install);
    }

    #[test]
    fn without_any_file_defaults_are_written() {
        let dir = test_dir("cfg-none");
        let own = dir.join("config.json");
        let (cfg, err) = load_from(&own, &dir.join("missing.json"));
        assert!(err.is_none());
        assert_eq!(cfg.to_json(), AppConfig::default().to_json());
        assert!(own.exists());
    }

    #[test]
    fn broken_file_is_kept_as_bad_and_not_overwritten() {
        let dir = test_dir("cfg-broken");
        let own = dir.join("config.json");
        std::fs::write(&own, "{ not json").unwrap();
        let (cfg, err) = load_from(&own, &dir.join("missing.json"));
        assert!(err.is_some(), "причина ошибки возвращается для crash.log");
        assert_eq!(cfg.to_json(), AppConfig::default().to_json());
        assert_eq!(std::fs::read_to_string(own.with_extension("json.bad")).unwrap(), "{ not json");
        assert_eq!(std::fs::read_to_string(&own).unwrap(), "{ not json", "сам файл не затёрт умолчаниями");
    }

    #[test]
    fn file_with_bom_is_loaded_from_disk() {
        let dir = test_dir("cfg-bom");
        let own = dir.join("config.json");
        std::fs::write(&own, "\u{feff}{\"language\":\"en\"}").unwrap();
        let (cfg, err) = load_from(&own, &dir.join("missing.json"));
        assert!(err.is_none());
        assert_eq!(cfg.language, "en");
        assert!(!own.with_extension("json.bad").exists());
    }

    #[test]
    fn save_then_load_keeps_settings_and_leaves_no_temp_file() {
        let dir = test_dir("cfg-save");
        let own = dir.join("config.json");
        let mut cfg = AppConfig { language: "en".into(), ..Default::default() };
        cfg.window.ghost = true;
        assert!(save_to(&own, &cfg));
        assert!(!own.with_extension("json.tmp").exists());
        let (back, _) = load_from(&own, &dir.join("missing.json"));
        assert_eq!(back.to_json(), cfg.to_json());
    }

    #[test]
    fn file_not_in_utf8_is_kept_as_bad_and_not_overwritten() {
        let dir = test_dir("cfg-ansi");
        let own = dir.join("config.json");
        // «Москва» в cp1251 — так сохраняет Блокнот в кодировке ANSI
        let bytes = b"{\"language\":\"\xcc\xee\xf1\xea\xe2\xe0\"}".to_vec();
        std::fs::write(&own, &bytes).unwrap();
        std::fs::write(dir.join("electron.json"), "{\"language\":\"en\"}").unwrap();
        let (cfg, err) = load_from(&own, &dir.join("electron.json"));
        assert!(err.is_some());
        assert_eq!(cfg.language, AppConfig::default().language, "настройки версии на Electron не подставляются");
        assert_eq!(std::fs::read(&own).unwrap(), bytes, "сам файл не затёрт");
        assert_eq!(std::fs::read(own.with_extension("json.bad")).unwrap(), bytes);
    }

    #[cfg(windows)]
    #[test]
    fn locked_file_is_not_overwritten() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = test_dir("cfg-locked");
        let own = dir.join("config.json");
        std::fs::write(&own, "{\"language\":\"en\"}").unwrap();
        let lock = std::fs::OpenOptions::new().read(true).share_mode(0).open(&own).unwrap();
        let (_, err) = load_from(&own, &dir.join("missing.json"));
        assert!(err.is_some(), "занятый файл — ошибка, а не «первый запуск»");
        drop(lock);
        assert_eq!(std::fs::read_to_string(&own).unwrap(), "{\"language\":\"en\"}");
    }

    #[test]
    fn failed_atomic_write_keeps_the_previous_file() {
        let dir = test_dir("atomic");
        let path = dir.join("cache.json");
        assert!(write_atomic(&path, "{\"v\":1}"));
        // вместо временного файла — папка: запись не удаётся, прежний файл цел
        std::fs::create_dir(path.with_extension("json.tmp")).unwrap();
        assert!(!write_atomic(&path, "{\"v\":2}"));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"v\":1}");
    }

    #[test]
    fn save_reports_failure_instead_of_losing_changes_silently() {
        let dir = test_dir("cfg-fail");
        assert!(!save_to(&dir.join("нет такой папки").join("config.json"), &AppConfig::default()));
    }

    #[test]
    fn data_lives_in_its_own_folder_and_tests_never_see_the_real_one() {
        let dir = data_dir();
        assert!(dir.ends_with("WorldClockWidgetNative") && dir.is_dir());
        assert!(dir.starts_with(std::env::temp_dir()), "в тестах — временная папка, не %APPDATA% пользователя");
        assert_eq!(config_path(), dir.join("config.json"));
        assert!(electron_config_path().ends_with(Path::new("World Clock Widget").join("config.json")));
        let (mut cfg, blocked) = load();
        assert!(!blocked);
        cfg.language = "en".into();
        assert!(save(&cfg));
        assert_eq!(load().0.language, "en");
        // битый файл: умолчания, копия .bad и запись в crash.log
        std::fs::write(config_path(), "{ broken").unwrap();
        assert_eq!(load().0.language, "ru");
        assert!(config_path().with_extension("json.bad").exists());
        assert!(std::fs::read_to_string(dir.join("crash.log")).unwrap().contains("config.json не прочитан"));
    }

    #[test]
    fn normalize_repairs_every_choice_field() {
        let mut c = AppConfig::default();
        c.theme.panel_corners = "zigzag".into();
        c.view.app_mode = "orbit".into();
        c.view.free_clocks = "x".into();
        c.view.free_pomodoro = "x".into();
        c.view.cards_calendar = "x".into();
        c.calendar.production.countries = vec!["mars".into(), "KZ".into(), "kz".into(), "ru".into()];
        c.contexts.desktop.seed_color = "#12345".into();
        c.contexts.app.seed_color = "#ABCDEF".into();
        c.contexts.app.bg_opacity = -7.0;
        c.contexts.desktop.bg_opacity = 300.0;
        c.card_scale.clocks = f32::NAN;
        c.card_scale.calendar = 10.0;
        c.pomodoro.sound = "trumpet".into();
        c.pomodoro.ambient = "jungle".into();
        c.pomodoro.display = "x".into();
        c.pomodoro.profile_id = "nope".into();
        c.pomodoro.sound_volume = 500.0;
        c.notifications.lead_minutes = 9999;
        c.calendar.sources = vec![CalendarSource { url: "https://x/a.ics".into(), ..Default::default() }, CalendarSource { id: "b".into(), url: "  ".into(), ..Default::default() }];
        c.calendar.sync_minutes = 1;
        c.compact.zones = vec![ClockEntry { id: "z".into(), time_zone: "Nowhere/X".into(), label: String::new() }];
        c.normalize();
        assert_eq!(c.theme.panel_corners, "round");
        assert_eq!((c.view.app_mode.as_str(), c.view.free_clocks.as_str(), c.view.free_pomodoro.as_str(), c.view.cards_calendar.as_str()), ("pill", "cards", "full", "month"));
        assert!(!c.view.mode_calendar_agenda());
        assert_eq!(c.calendar.production.countries, vec!["kz", "ru"], "незнакомые и повторы убраны");
        assert_eq!((c.contexts.desktop.seed_color.as_str(), c.contexts.app.seed_color.as_str()), ("", "#ABCDEF"));
        assert_eq!((c.contexts.app.bg_opacity, c.contexts.desktop.bg_opacity), (-1.0, 100.0));
        assert_eq!((c.card_scale.get("clocks"), c.card_scale.get("calendar"), c.card_scale.get("нет")), (100.0, 50.0, 100.0));
        assert_eq!((c.pomodoro.sound.as_str(), c.pomodoro.ambient.as_str(), c.pomodoro.display.as_str(), c.pomodoro.profile_id.as_str(), c.pomodoro.sound_volume), ("gong", "off", "embedded", "classic", 100.0));
        assert_eq!(c.notifications.lead_minutes, 120);
        assert_eq!(c.calendar.sources.len(), 1, "источник без ссылки отброшен");
        assert_eq!(c.calendar.sources[0].id, "cal-0");
        assert_eq!(c.calendar.sync_minutes, 5);
        assert_eq!(c.compact.zones, CompactCfg::default().zones, "без единой годной зоны — зоны по умолчанию");
    }

    #[test]
    fn per_card_settings_by_name() {
        let mut c = AppConfig::default();
        for k in ["clocks", "calendar", "pomodoro", "checklist"] {
            c.card_scale.set(k, 150.0);
            assert_eq!(c.card_scale.get(k), 150.0);
            assert!(!c.cards_on_top.get(k));
        }
        c.card_scale.set("нет", 150.0);
        assert!(!c.cards_on_top.get("нет"));
        c.card_scale.set("clocks", 999.0);
        assert_eq!(c.card_scale.get("clocks"), 200.0);
        c.view.cards_calendar = "agenda".into();
        assert!(c.view.mode_calendar_agenda());
        assert_eq!(c.hotkeys.list().len(), 3);
    }

    #[test]
    fn normalize_keeps_valid_alternatives() {
        let mut c = AppConfig::default();
        c.view.blocks = "side".into();
        c.view.free_clocks = "list".into();
        c.view.free_pomodoro = "simple".into();
        c.view.cards_calendar = "agenda".into();
        c.pomodoro.display = "detached".into();
        c.compact.display = "all".into();
        c.checklist.items = vec![ChecklistItem { id: "mine".into(), text: "Пункт".into(), done: false }];
        c.calendar.sources = vec![CalendarSource { id: "cal-x".into(), url: "https://x/a.ics".into(), ..Default::default() }];
        let before = c.to_json();
        c.normalize();
        assert_eq!(c.to_json(), before, "допустимые значения нормализация не трогает");
    }

    #[test]
    fn new_ids_never_repeat() {
        let mut ids: Vec<String> = vec![];
        for _ in 0..5 {
            let id = unique_id("ck", &|x| ids.iter().any(|i| i == x));
            assert!(id.starts_with("ck-"));
            ids.push(id);
        }
        let mut uniq = ids.clone();
        uniq.dedup();
        assert_eq!(uniq.len(), 5, "пять добавлений подряд — пять разных id");
        // занятые id пропускаются по порядку
        assert!(unique_id("x", &|x| !x.ends_with("-2")).ends_with("-2"));
    }

    #[test]
    fn without_appdata_the_current_folder_is_used() {
        assert_eq!(appdata_from(None), PathBuf::from("."));
        assert_eq!(appdata_from(Some("D:\\Data".into())), PathBuf::from("D:\\Data"));
    }
}
