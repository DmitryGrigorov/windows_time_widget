//! Windows-специфика: трей, автозапуск, единственный экземпляр, курсор над окном, стекло.
//! Решения (какой пункт меню, какие углы, куда ставить окно) вынесены в отдельные функции с тестами;
//! вызовы Windows, которые что-то показывают или меняют (значок в трее, меню, звук, реестр), — тонкая обёртка.
use crate::i18n::t;
use std::sync::mpsc::{channel, Receiver, Sender};
use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

/* ───────────────────────────── трей ───────────────────────────── */

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayAction {
    /// Пункт меню правой кнопки по виджету (идентификатор пункта)
    Menu(String),
    /// Клик по значку: показать виджет, если скрыт
    Show,
    Settings,
    Calendar,
    Lock,
    ClickThrough,
    Rescue,
    Toggle,
    Autostart,
    Quit,
}

/// Пункты меню трея — отдельно от самого значка, чтобы подписи и флажки проверялись без значка в трее.
struct TrayMenu {
    menu: Menu,
    settings: MenuItem,
    calendar: MenuItem,
    lock: CheckMenuItem,
    click_through: MenuItem,
    through_on: std::cell::Cell<bool>,
    rescue: MenuItem,
    toggle: MenuItem,
    autostart: CheckMenuItem,
    quit: MenuItem,
    lang_en: Option<bool>,
}

impl TrayMenu {
    fn new(locked: bool, click_through: bool, autostart: bool) -> Self {
        let menu = Menu::new();
        let m = Self {
            settings: MenuItem::with_id("settings", t("Настройки…"), true, None),
            calendar: MenuItem::with_id("calendar", t("Календарь и заметки…"), true, None),
            rescue: MenuItem::with_id("rescue", t("Вернуть виджет на экран"), true, None),
            toggle: MenuItem::with_id("toggle", t("Показать / скрыть виджет"), true, None),
            lock: CheckMenuItem::with_id("lock", t("Закрепить позицию"), true, locked, None),
            // обычный пункт: состояние видно по подписи («Вернуть клики»); у флажка при нажатии мелькала галочка
            click_through: MenuItem::with_id("through", t("Клики сквозь виджет"), true, None),
            through_on: std::cell::Cell::new(false),
            autostart: CheckMenuItem::with_id("autostart", t("Автозапуск с Windows"), true, autostart, None),
            quit: MenuItem::with_id("quit", t("Выход"), true, None),
            lang_en: None,
            menu,
        };
        // новые пункты в новом меню добавляются всегда (ошибка — только если пункт уже есть в меню)
        let _ = m
            .menu
            .append_items(&[
                &m.calendar,
                &m.settings,
                &PredefinedMenuItem::separator(),
                &m.toggle,
                &m.rescue,
                &PredefinedMenuItem::separator(),
                &m.lock,
                &m.click_through,
                &PredefinedMenuItem::separator(),
                &m.autostart,
                &PredefinedMenuItem::separator(),
                &m.quit,
            ]);
        m.set_click_through(click_through);
        m
    }

    fn set_locked(&self, v: bool) {
        if self.lock.is_checked() != v {
            self.lock.set_checked(v);
        }
    }

    /// «Клики сквозь виджет» ↔ «Вернуть клики»: включённое состояние видно по самой подписи, флажок не нужен.
    fn set_click_through(&self, v: bool) {
        self.through_on.set(v);
        self.click_through.set_text(t(if v { "Вернуть клики" } else { "Клики сквозь виджет" }));
    }

    /// Переводит подписи, если язык поменялся. true — подписи обновлены.
    fn set_lang(&mut self, en: bool) -> bool {
        if self.lang_en == Some(en) {
            return false;
        }
        self.lang_en = Some(en);
        self.settings.set_text(t("Настройки…"));
        self.calendar.set_text(t("Календарь и заметки…"));
        self.rescue.set_text(t("Вернуть виджет на экран"));
        self.toggle.set_text(t("Показать / скрыть виджет"));
        self.lock.set_text(t("Закрепить позицию"));
        self.set_click_through(self.through_on.get());
        self.autostart.set_text(t("Автозапуск с Windows"));
        self.quit.set_text(t("Выход"));
        true
    }
}

/// Действие по идентификатору пункта меню (трея или меню правой кнопки). None — чужой пункт.
fn menu_action(id: &str) -> Option<TrayAction> {
    Some(match id {
        "settings" => TrayAction::Settings,
        "calendar" => TrayAction::Calendar,
        "rescue" => TrayAction::Rescue,
        "toggle" => TrayAction::Toggle,
        "lock" => TrayAction::Lock,
        "through" => TrayAction::ClickThrough,
        "autostart" => TrayAction::Autostart,
        "quit" => TrayAction::Quit,
        // пункты меню правого клика (m:, v:, s:, r: — см. menu.rs)
        id if crate::menu::is_menu_id(id) => TrayAction::Menu(id.to_string()),
        _ => return None,
    })
}

/// Левый клик по значку (по отпусканию кнопки) показывает виджет; прочие события значка не нужны.
fn icon_action(e: &TrayIconEvent) -> Option<TrayAction> {
    matches!(e, TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }).then_some(TrayAction::Show)
}

/// События меню приходят в обработчик на главном потоке — пересылаем в канал и будим UI.
fn menu_handler(tx: Sender<TrayAction>, ctx: egui::Context) -> impl Fn(MenuEvent) + Send + Sync + 'static {
    let tx = std::sync::Mutex::new(tx);
    move |e: MenuEvent| {
        if let Some(a) = menu_action(e.id().as_ref()) {
            let _ = tx.lock().unwrap().send(a);
            ctx.request_repaint();
        }
    }
}

fn icon_handler(tx: Sender<TrayAction>, ctx: egui::Context) -> impl Fn(TrayIconEvent) + Send + Sync + 'static {
    let tx = std::sync::Mutex::new(tx);
    move |e: TrayIconEvent| {
        if let Some(a) = icon_action(&e) {
            let _ = tx.lock().unwrap().send(a);
            ctx.request_repaint();
        }
    }
}

pub struct Tray {
    icon: TrayIcon,
    items: TrayMenu,
    pub rx: Receiver<TrayAction>,
}

pub fn icon_rgba(bytes: &[u8]) -> (Vec<u8>, u32, u32) {
    let img = image::load_from_memory(bytes).expect("icon").into_rgba8();
    let (w, h) = img.dimensions();
    (img.into_raw(), w, h)
}

/// Панель задач светлая? (`SystemUsesLightTheme`; по нему цвет рамки и цифр значка трея)
pub fn light_taskbar() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    winreg::RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme"))
        .is_ok_and(|v| v == 1)
}

/// Размер маленького значка при текущем масштабе экрана (16 при 100 %, 32 при 200 %).
pub fn small_icon_size() -> u32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON};
    (unsafe { GetSystemMetrics(SM_CXSMICON) } as u32).clamp(16, 64)
}

/// Покрытие текста (0..255) в квадрате `size`: жирный Segoe UI, по центру прямоугольника `rect` (лево, верх,
/// право, низ). Рисует Windows (GDI) со сглаживанием — так цифры значка такие же, как остальной текст системы.
pub fn text_mask(size: u32, text: &str, px: f32, rect: [i32; 4]) -> Vec<u8> {
    text_mask_on(unsafe { windows_sys::Win32::Graphics::Gdi::CreateCompatibleDC(std::ptr::null_mut()) }, size, text, px, rect)
}

/// `text_mask` на готовом контексте рисования `dc` (нулевой — GDI исчерпан: пустая маска). Контекст освобождается здесь.
fn text_mask_on(dc: windows_sys::Win32::Graphics::Gdi::HDC, size: u32, text: &str, px: f32, rect: [i32; 4]) -> Vec<u8> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::*;
    let mut mask = vec![0u8; (size * size) as usize];
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = size as i32;
        info.bmiHeader.biHeight = -(size as i32); // сверху вниз
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        // нет памяти под рисование (GDI исчерпан) — пустая маска: значок без числа, но без сбоя
        let bmp = if dc.is_null() { std::ptr::null_mut() } else { CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0) };
        if bmp.is_null() || bits.is_null() {
            if !dc.is_null() { DeleteDC(dc); }
            return mask;
        }
        let old_bmp = SelectObject(dc, bmp as _);
        let face = wide("Segoe UI");
        let font = CreateFontW(-(px.round() as i32), 0, 0, 0, FW_BOLD as i32, 0, 0, 0, 1, 0, 0, ANTIALIASED_QUALITY as u32, 0, face.as_ptr());
        let old_font = SelectObject(dc, font as _);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0x00FF_FFFF);
        let w: Vec<u16> = text.encode_utf16().collect();
        let mut r = RECT { left: rect[0], top: rect[1], right: rect[2], bottom: rect[3] };
        DrawTextW(dc, w.as_ptr(), w.len() as i32, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOCLIP);
        GdiFlush();
        let px_data = std::slice::from_raw_parts(bits as *const u8, (size * size * 4) as usize);
        for (i, m) in mask.iter_mut().enumerate() {
            // белый текст на чёрном: яркость зелёного канала = покрытие
            *m = px_data[i * 4 + 1];
        }
        SelectObject(dc, old_font);
        SelectObject(dc, old_bmp);
        DeleteObject(font as _);
        DeleteObject(bmp as _);
        DeleteDC(dc);
    }
    mask
}

/// Значок трея не создался — записать причину.
fn tray_failed(e: tray_icon::Error) {
    crate::crash_log(&format!("tray icon not created: {e}"));
}

/// Значок трея (RGBA) размера `size` с числом `day`.
pub fn calendar_icon_rgba(size: u32, day: u32, light: bool) -> Vec<u8> {
    // число — по центру листка
    let (x, y, w, h, _, _) = crate::tray_draw::page(size);
    let s = size as f32 / 32.0;
    let rect = [x as i32, (y + 0.5 * s).round() as i32, (x + w).round() as i32, (y + h + 0.5 * s).round() as i32];
    let mask = text_mask(size, &day.to_string(), crate::tray_draw::digit_px(size, day), rect);
    crate::tray_draw::draw(size, light, &mask)
}

/// Значок трея — листок календаря с числом `day`.
pub fn calendar_icon(day: u32, light: bool) -> Option<tray_icon::Icon> {
    // проверка снимком: WCW_TRAY_PNG=<файл.png> — сохранить нарисованный значок
    calendar_icon_sized(small_icon_size(), day, light, std::env::var_os("WCW_TRAY_PNG"))
}

fn calendar_icon_sized(size: u32, day: u32, light: bool, save_to: Option<std::ffi::OsString>) -> Option<tray_icon::Icon> {
    let rgba = calendar_icon_rgba(size, day, light);
    if let Some(path) = save_to {
        if let Some(img) = image::RgbaImage::from_raw(size, size, rgba.clone()) {
            let _ = img.save(path);
        }
    }
    tray_icon::Icon::from_rgba(rgba, size, size).ok()
}

impl Tray {
    /// Значок с числом: день или тема панели задач сменились.
    pub fn set_calendar_icon(&self, day: u32, light: bool) {
        // значок не нарисовался — остаётся прежний (а не пропадает)
        calendar_icon(day, light).into_iter().for_each(|icon| {
            let _ = self.icon.set_icon(Some(icon));
        });
    }

    /// Создаётся после старта цикла событий (в окне на главном потоке).
    pub fn new(ctx: egui::Context, locked: bool, click_through: bool) -> Option<Self> {
        let items = TrayMenu::new(locked, click_through, autostart_enabled());
        // без картинки Windows значок не создаёт — картинка нужна уже при сборке (своя, из программы)
        let (rgba, w, h) = icon_rgba(include_bytes!("../assets/tray.png"));
        let builder = TrayIconBuilder::new().with_menu(Box::new(items.menu.clone())).with_menu_on_left_click(false).with_tooltip("Windows Time Widget");
        let built = tray_icon::Icon::from_rgba(rgba, w, h).into_iter().fold(builder, |b, icon| b.with_icon(icon)).build();
        // не создан (например, Проводник ещё не запустился) — программа работает дальше без значка, причина — в журнале
        built.map_err(tray_failed).ok().map(|icon| Self::wire(icon, items, ctx))
    }

    /// Подключить обработчики меню и щелчков к созданному значку.
    fn wire(icon: TrayIcon, items: TrayMenu, ctx: egui::Context) -> Self {
        let (tx, rx) = channel();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(menu_handler(tx.clone(), ctx.clone()))));
        TrayIconEvent::set_event_handler(Some(icon_handler(tx, ctx)));
        Self { icon, items, rx }
    }

    pub fn set_locked(&self, v: bool) {
        self.items.set_locked(v);
    }

    pub fn set_click_through(&self, v: bool) {
        self.items.set_click_through(v);
    }

    pub fn set_autostart(&self, v: bool) {
        self.items.autostart.set_checked(v);
    }

    /// Переводит подписи, если язык поменялся.
    pub fn set_lang(&mut self, en: bool) {
        self.items.set_lang(en);
        let _ = self.icon.set_tooltip(Some("Windows Time Widget"));
    }
}

/* ───────────────────────────── меню правой кнопки ───────────────────────────── */

/// Пункт нативного меню. Идентификаторы начинаются с «m:» — так обработчик трея узнаёт их и пересылает в приложение.
pub enum MenuEntry {
    Item(String, String),
    Check(String, String, bool),
    Sep,
    Sub(String, Vec<MenuEntry>),
    /// Подпись-заголовок без действия
    Label(String),
}

fn fill_menu(append: &dyn Fn(&dyn tray_icon::menu::IsMenuItem), entries: &[MenuEntry]) {
    use tray_icon::menu::Submenu;
    for e in entries {
        match e {
            MenuEntry::Item(id, label) => append(&MenuItem::with_id(id.as_str(), label, true, None)),
            MenuEntry::Check(id, label, on) => append(&CheckMenuItem::with_id(id.as_str(), label, true, *on, None)),
            MenuEntry::Sep => append(&PredefinedMenuItem::separator()),
            MenuEntry::Label(label) => append(&MenuItem::new(label, false, None)),
            MenuEntry::Sub(label, items) => {
                let sub = Submenu::new(label, true);
                fill_menu(&|i| drop(sub.append(i)), items);
                append(&sub);
            }
        }
    }
}

fn build_menu(entries: &[MenuEntry]) -> Menu {
    let menu = Menu::new();
    fill_menu(&|i| drop(menu.append(i)), entries);
    menu
}

/// Показать меню у курсора. Меню нативное: окно виджета подогнано под содержимое, своё меню обрезалось бы краем.
pub fn show_context_menu(hwnd: isize, entries: &[MenuEntry]) {
    use tray_icon::menu::ContextMenu;
    if hwnd == 0 {
        return;
    }
    let menu = build_menu(entries);
    unsafe {
        menu.show_context_menu_for_hwnd(hwnd, None);
    }
}

/* ───────────────────────────── автозапуск ───────────────────────────── */

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Имя записи автозапуска. У тестовой копии (WCW_INSTANCE) — своё: она не трогает автозапуск пользователя.
fn run_name() -> String {
    run_name_with(std::env::var("WCW_INSTANCE").ok().as_deref())
}

fn run_name_with(instance: Option<&str>) -> String {
    instance.map_or_else(|| "WorldClockWidgetNative".to_string(), |i| format!("WorldClockWidgetNative.{i}"))
}

pub fn autostart_enabled() -> bool {
    autostart_command().is_some()
}

/// Команда автозапуска: путь в кавычках (в нём бывают пробелы) и `--autostart`.
fn autostart_value(exe: &std::path::Path) -> String {
    format!("\"{}\" --autostart", exe.display())
}

/// Путь программы из команды автозапуска: `"C:\…\WindowsTimeWidget-0.0.7.exe" --autostart` → путь.
fn autostart_path(value: &str) -> Option<std::path::PathBuf> {
    let v = value.trim();
    let path = match v.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or(rest),
        None => v.split(" --").next().unwrap_or(v),
    };
    (!path.trim().is_empty()).then(|| std::path::PathBuf::from(path.trim()))
}

/// Автозапуск указывает на файл, которого больше нет (выпуски называются `WindowsTimeWidget-<версия>.exe`: после
/// перехода на новую версию запись вела на удалённый старый файл, а переключатель всё равно показывал «вкл.»).
fn autostart_is_stale(value: &str, exists: &dyn Fn(&std::path::Path) -> bool) -> bool {
    autostart_path(value).is_some_and(|p| !exists(&p))
}

/// Текущая команда автозапуска из реестра (только чтение).
fn autostart_command() -> Option<String> {
    use winreg::enums::HKEY_CURRENT_USER;
    winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_KEY).and_then(|k| k.get_value::<String, _>(run_name())).ok()
}

/// При запуске: автозапуск включён, но ведёт на удалённый файл — переписать на эту программу. Копию, запущенную
/// рядом (например, тестовую из `target`), запись не перехватывает: она меняется, только если прежнего файла нет.
pub fn repair_autostart() {
    if autostart_command().is_some_and(|v| autostart_is_stale(&v, &|p| p.exists())) {
        let _ = set_autostart(true);
    }
}

/// Выключить автозапуск, которого и так нет, — не ошибка.
fn missing_is_ok(r: std::io::Result<()>) -> Result<(), String> {
    match r {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

/// Запись в HKCU\…\Run. Виджет при автозапуске показывается как обычно (скрытый старт — только `--hidden`).
pub fn set_autostart(on: bool) -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    write_autostart(winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE), std::env::current_exe(), on, &run_name())
}

/// Записать или удалить автозапуск в открытом ключе `Run`. Ошибки (ключ не открылся, нет прав, неизвестен путь
/// программы) — текстом для окна настроек.
fn write_autostart(key: std::io::Result<winreg::RegKey>, exe: std::io::Result<std::path::PathBuf>, on: bool, name: &str) -> Result<(), String> {
    let key = key.map_err(|e| e.to_string())?;
    if on {
        let exe = exe.map_err(|e| e.to_string())?;
        key.set_value(name, &autostart_value(&exe)).map_err(|e| e.to_string())
    } else {
        missing_is_ok(key.delete_value(name))
    }
}

/* ───────────────────────────── единственный экземпляр ───────────────────────────── */

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Имена объектов «единственный экземпляр». WCW_INSTANCE — отдельное имя для тестовых запусков, чтобы они
/// не мешали рабочей копии пользователя и не будили её.
fn instance_name(kind: &str) -> String {
    instance_name_with(kind, std::env::var("WCW_INSTANCE").ok().as_deref())
}

fn instance_name_with(kind: &str, instance: Option<&str>) -> String {
    let suffix = instance.map(|s| format!(".{s}")).unwrap_or_default();
    format!("Local\\WorldClockWidgetNative.{kind}{suffix}")
}

/// Подождать завершения процесса `pid` (не дольше `ms`).
pub fn wait_process(pid: u32, ms: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !h.is_null() {
            WaitForSingleObject(h, ms);
            CloseHandle(h);
        }
    }
}

/// Windows завершает сеанс (выход, перезагрузка) — перезапускаться не нужно.
pub fn session_ending() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SHUTTINGDOWN};
    unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 }
}

/// true — мы первый экземпляр. Иначе просим первый показать виджет и выходим.
pub fn claim_single_instance() -> bool {
    claim_named(&instance_name("SingleInstance"), &instance_name("Show"))
}

fn claim_named(mutex: &str, show: &str) -> bool {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::{CreateMutexW, OpenEventW, SetEvent, EVENT_MODIFY_STATE};
    unsafe {
        let _m = CreateMutexW(std::ptr::null(), 0, wide(mutex).as_ptr()); // живёт до конца процесса
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        let ev = OpenEventW(EVENT_MODIFY_STATE, 0, wide(show).as_ptr());
        if !ev.is_null() {
            SetEvent(ev);
        }
        false
    }
}

/// Поток ждёт сигнала от повторного запуска и вызывает `on_signal`.
pub fn listen_second_instance(on_signal: impl Fn() + Send + 'static) {
    listen_named(&instance_name("Show"), Box::new(on_signal));
}

fn listen_named(show: &str, on_signal: Box<dyn Fn() + Send>) {
    use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};
    let ev = unsafe { CreateEventW(std::ptr::null(), 0, 0, wide(show).as_ptr()) } as usize;
    if ev == 0 {
        return;
    }
    std::thread::spawn(move || loop {
        unsafe { WaitForSingleObject(ev as _, INFINITE) };
        on_signal();
    });
}

/* ───────────────────────────── окно ───────────────────────────── */

/// Курсор над прямоугольником окна. Нужен «Призраку» и окну с «кликами сквозь»: такое окно мышь не получает.
/// Курсор относительно левого верхнего угла окна, в физических пикселях (`None` — окна нет).
pub fn cursor_in(hwnd: isize) -> Option<(f32, f32)> {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect};
    if hwnd == 0 {
        return None;
    }
    unsafe {
        let mut p = POINT { x: 0, y: 0 };
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        (GetCursorPos(&mut p) != 0 && GetWindowRect(hwnd as _, &mut r) != 0).then(|| ((p.x - r.left) as f32, (p.y - r.top) as f32))
    }
}

pub fn cursor_over(hwnd: isize) -> bool {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect};
    if hwnd == 0 {
        return false;
    }
    unsafe {
        let mut p = POINT { x: 0, y: 0 };
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetCursorPos(&mut p) != 0 && GetWindowRect(hwnd as _, &mut r) != 0 && rect_contains((p.x, p.y), [r.left, r.top, r.right, r.bottom])
    }
}

/// Точка внутри прямоугольника [левый, верхний, правый, нижний) — правый и нижний края не входят, как у окон Windows.
fn rect_contains(p: (i32, i32), r: [i32; 4]) -> bool {
    p.0 >= r[0] && p.0 < r[2] && p.1 >= r[1] && p.1 < r[3]
}

/// Активное окно: имя его класса и принадлежит ли оно этой программе (для авто-переключения).
pub fn foreground() -> (String, bool) {
    window_info(unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() } as isize)
}

/// Класс окна и принадлежит ли оно этому процессу (нет окна — пусто).
fn window_info(h: isize) -> (String, bool) {
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetWindowThreadProcessId};
    if h == 0 {
        return (String::new(), false);
    }
    unsafe {
        let mut buf = [0u16; 256];
        let n = GetClassNameW(h as _, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        let mut pid = 0u32;
        GetWindowThreadProcessId(h as _, &mut pid);
        (String::from_utf16_lossy(&buf[..n]), pid == GetCurrentProcessId())
    }
}

/// Левая кнопка мыши нажата прямо сейчас (по системе, а не по событиям окна: во время переноса окна
/// Windows забирает мышь себе, и окно может не узнать, что кнопку отпустили).
pub fn left_button_down() -> bool {
    key_down(windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_LBUTTON)
}

/// Код клавиши для настройки «Клавиша, возвращающая виджет» (`config::REVEAL_KEYS`); `none` и незнакомое — None.
pub fn reveal_vk(key: &str) -> Option<u16> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    Some(match key {
        "ctrl" => VK_CONTROL,
        "shift" => VK_SHIFT,
        "alt" => VK_MENU,
        "rctrl" => VK_RCONTROL,
        "ralt" => VK_RMENU,
        "capslock" => VK_CAPITAL,
        _ => return None,
    })
}

/// Выбранная клавиша зажата прямо сейчас: при «кликах сквозь» она возвращает виджету мышь (как Ctrl в Material HUD).
pub fn reveal_down(key: &str) -> bool {
    reveal_vk(key).is_some_and(key_down)
}

fn key_down(vk: u16) -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

/// Вопрос «Да / Нет» в системном окне. true — «Да».
pub fn confirm(hwnd: isize, title: &str, text: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONQUESTION, MB_TOPMOST, MB_YESNO};
    let (title, text) = (wide(title), wide(text));
    unsafe { MessageBoxW(hwnd as _, text.as_ptr(), title.as_ptr(), MB_YESNO | MB_ICONQUESTION | MB_TOPMOST) == IDYES }
}

/// Рабочая область монитора, на котором стоит окно (без панели задач), в пикселях: лево, верх, право, низ.
pub fn work_area(hwnd: isize) -> Option<[f32; 4]> {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    if hwnd == 0 {
        return None;
    }
    unsafe {
        let mon = MonitorFromWindow(hwnd as _, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        (GetMonitorInfoW(mon, &mut info) != 0).then_some([info.rcWork.left as f32, info.rcWork.top as f32, info.rcWork.right as f32, info.rcWork.bottom as f32])
    }
}

/// Куда поставить окно, чтобы оно целиком было в рабочей области: сдвиг только на вылезшую часть;
/// окно больше области прижимается к её левому верхнему углу.
pub fn keep_on_screen(pos: [f32; 2], size: [f32; 2], work: [f32; 4]) -> [f32; 2] {
    let x = pos[0].min(work[2] - size[0]).max(work[0]);
    let y = pos[1].min(work[3] - size[1]).max(work[1]);
    [x, y]
}

pub fn hwnd_of(h: &impl raw_window_handle::HasWindowHandle) -> isize {
    match h.window_handle().map(|w| w.as_raw()) {
        Ok(raw_window_handle::RawWindowHandle::Win32(w)) => w.hwnd.get(),
        _ => 0,
    }
}

#[repr(C)]
struct AccentPolicy {
    state: i32,
    flags: i32,
    gradient: u32,
    animation: i32,
}

#[repr(C)]
struct WinCompAttrData {
    attrib: i32,
    data: *mut core::ffi::c_void,
    size: usize,
}

type SetWca = unsafe extern "system" fn(hwnd: *mut core::ffi::c_void, data: *mut WinCompAttrData) -> i32;

/// Адрес функции `name` из системной библиотеки `dll` (нет библиотеки или функции — None).
fn proc_addr(dll: &str, name: &std::ffi::CStr) -> Option<usize> {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    unsafe {
        let lib = LoadLibraryW(wide(dll).as_ptr());
        if lib.is_null() {
            return None;
        }
        GetProcAddress(lib, name.as_ptr() as *const u8).map(|f| f as usize)
    }
}

/// `SetWindowCompositionAttribute` — недокументированная, но стабильная с Windows 10 функция user32 (ею пользуется
/// сама оболочка Windows). В библиотеке импорта её нет, поэтому адрес берётся во время работы.
fn set_wca() -> Option<SetWca> {
    static F: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    let addr = *F.get_or_init(|| proc_addr("user32.dll", c"SetWindowCompositionAttribute"));
    addr.map(|a| unsafe { std::mem::transmute::<usize, SetWca>(a) })
}

const WCA_ACCENT_POLICY: i32 = 19;
const ACCENT_DISABLED: i32 = 0;
const ACCENT_ENABLE_BLURBEHIND: i32 = 3;
const DWMWCP_DEFAULT: i32 = 0;
const DWMWCP_DONOTROUND: i32 = 1;
const DWMWCP_ROUND: i32 = 2;
const DWMWCP_ROUNDSMALL: i32 = 3;

/// Углы окна скругляет система, вариантов три: прямые, малые (около 4 px) и обычные (около 8 px).
/// Без стекла — как решит Windows.
fn corner_pref(glass: bool, corners: &str) -> i32 {
    match (glass, corners) {
        (false, _) => DWMWCP_DEFAULT,
        (true, "square") => DWMWCP_DONOTROUND,
        (true, "small") => DWMWCP_ROUNDSMALL,
        _ => DWMWCP_ROUND,
    }
}

/// «Стекло»: Windows размывает то, что находится за окном (обои, другие окна), и скругляет углы окна.
/// Проверено опытами на версии Electron: размытие всегда занимает всё окно целиком, обрезать его по форме нельзя,
/// свой радиус углов задать нельзя (около 8 px на Windows 11; на Windows 10 углы прямые). Поэтому окно и есть панель.
pub fn set_glass(hwnd: isize, on: bool, corners: &str) {
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE};
    if hwnd == 0 {
        return;
    }
    unsafe {
        let mut policy = AccentPolicy { state: if on { ACCENT_ENABLE_BLURBEHIND } else { ACCENT_DISABLED }, flags: 0, gradient: 0, animation: 0 };
        let mut data = WinCompAttrData { attrib: WCA_ACCENT_POLICY, data: &mut policy as *mut _ as *mut _, size: std::mem::size_of::<AccentPolicy>() };
        // функция есть во всех Windows 10/11; нет её — стекла просто не будет
        let f = set_wca();
        f.map(|f| f(hwnd as *mut _, &mut data));
        let pref = corner_pref(on, corners);
        DwmSetWindowAttribute(hwnd as *mut _, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &pref as *const _ as *const _, 4);
    }
}

/// Ссылка для браузера: только http/https без пробелов. Иначе через `url.dll` открылся бы и файл, и программа.
fn is_web_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"));
    rest.is_some_and(|r| !r.is_empty()) && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Программа, которой открываются ссылки и папки. WCW_TEST_LAUNCHER — подменить её в живом тесте безвредной
/// (браузер и Проводник тогда не открываются, а путь запуска проверяется целиком).
fn launcher(program: &str) -> std::process::Command {
    std::process::Command::new(std::env::var("WCW_TEST_LAUNCHER").unwrap_or_else(|_| program.to_string()))
}

fn url_command(url: &str) -> Option<std::process::Command> {
    is_web_url(url).then(|| {
        let mut c = launcher("rundll32");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    })
}

/// Открыть ссылку в браузере по умолчанию (только http/https: остальное молча не открывается).
pub fn open_url(url: &str) {
    if let Some(mut c) = url_command(url) {
        let _ = c.spawn();
    }
}

/// Системный звуковой сигнал (конец фазы Pomodoro, напоминание).
pub fn beep() {
    unsafe {
        windows_sys::Win32::System::Diagnostics::Debug::MessageBeep(0x40);
    }
}

/// Окно этого процесса по заголовку (для окон отдельных карточек: стекло и меню требуют HWND).
pub fn find_window(title: &str) -> isize {
    find_window_in(0, title, &|pid| pid == std::process::id())
}

/// Окно с заголовком `title` среди дочерних `parent` (0 — верхнего уровня), чей процесс подходит `mine`.
fn find_window_in(parent: isize, title: &str, mine: &dyn Fn(u32) -> bool) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId};
    // окна с тем же заголовком бывают и у другой копии программы (тестовой, портативной) — перебираем все,
    // пока не найдётся своё: иначе карточка теряла своё окно («Призрак» и стекло у неё не работали)
    let title = wide(title);
    let mut prev = std::ptr::null_mut();
    unsafe {
        loop {
            let hwnd = FindWindowExW(parent as _, prev, std::ptr::null(), title.as_ptr());
            if hwnd.is_null() {
                return 0;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if mine(pid) {
                return hwnd as isize;
            }
            prev = hwnd;
        }
    }
}

fn folder_command(path: &std::path::Path) -> std::process::Command {
    let mut c = launcher("explorer");
    c.arg(path);
    c
}

/// Открыть папку в Проводнике.
pub fn open_folder(path: &std::path::Path) {
    let _ = folder_command(path).spawn();
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod screen_tests {
    use super::keep_on_screen;

    #[test]
    fn window_is_pulled_back_only_by_the_part_that_sticks_out() {
        let work = [0.0, 0.0, 2560.0, 1400.0];
        assert_eq!(keep_on_screen([100.0, 100.0], [600.0, 500.0], work), [100.0, 100.0], "целиком на экране — не трогаем");
        assert_eq!(keep_on_screen([2336.0, 24.0], [632.0, 549.0], work), [1928.0, 24.0], "вылез вправо");
        assert_eq!(keep_on_screen([100.0, 1200.0], [600.0, 500.0], work), [100.0, 900.0], "вылез вниз, под панель задач");
        assert_eq!(keep_on_screen([-50.0, -20.0], [600.0, 500.0], work), [0.0, 0.0]);
        // второй монитор справа: его область начинается не с нуля
        assert_eq!(keep_on_screen([4300.0, 10.0], [400.0, 300.0], [2560.0, 0.0, 4480.0, 1040.0]), [4080.0, 10.0]);
        assert_eq!(keep_on_screen([10.0, 10.0], [3000.0, 300.0], work), [0.0, 10.0], "шире экрана — к левому краю");
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;
    use tray_icon::menu::MenuItemKind;

    #[test]
    fn every_reveal_key_has_a_key_code_except_none() {
        for key in crate::config::REVEAL_KEYS {
            assert_eq!(reveal_vk(key).is_some(), key != "none", "{key}");
        }
        assert_eq!(reveal_vk("ctrl"), Some(windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_CONTROL));
        assert_eq!(reveal_vk("непонятно"), None);
    }

    /// Невидимое окно только для сообщений (HWND_MESSAGE): на экране его нет, удаляется в конце теста.
    struct MsgWindow(isize);

    impl MsgWindow {
        fn new(title: &str) -> Self {
            use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, HWND_MESSAGE};
            let h = unsafe { CreateWindowExW(0, wide("STATIC").as_ptr(), wide(title).as_ptr(), 0, 0, 0, 0, 0, HWND_MESSAGE, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null()) };
            assert!(!h.is_null());
            Self(h as isize)
        }
    }

    impl Drop for MsgWindow {
        fn drop(&mut self) {
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(self.0 as _) };
        }
    }

    #[test]
    fn tray_menu_items_and_states() {
        let mut m = TrayMenu::new(true, true, false);
        let items = m.menu.items();
        let ids: Vec<String> = items.iter().map(|k| k.id().as_ref().to_string()).collect();
        let order: Vec<&str> = ids.iter().map(|s| s.as_str()).filter(|s| menu_action(s).is_some()).collect();
        assert_eq!(order, ["calendar", "settings", "toggle", "rescue", "lock", "through", "autostart", "quit"]);
        assert_eq!(items.len(), 12, "с разделителями");
        assert_eq!(items.iter().filter(|k| matches!(k, MenuItemKind::Predefined(_))).count(), 4);
        // включённые «клики сквозь» видны по подписи (это обычный пункт, не флажок)
        assert_eq!(m.click_through.text(), t("Вернуть клики"));
        assert!(m.lock.is_checked());
        assert!(!m.autostart.is_checked());
        m.set_locked(false);
        assert!(!m.lock.is_checked());
        m.set_locked(false);
        assert!(!m.lock.is_checked(), "повтор ничего не меняет");
        m.set_click_through(false);
        assert_eq!(m.click_through.text(), t("Клики сквозь виджет"));
        // язык: подписи обновляются один раз на смену, состояние «кликов сквозь» сохраняется
        m.set_click_through(true);
        assert!(m.set_lang(true));
        assert!(!m.set_lang(true));
        assert_eq!(m.click_through.text(), t("Вернуть клики"));
        assert!(m.set_lang(false));
        assert_eq!(items[0].as_menuitem().unwrap().text(), t("Календарь и заметки…"));
    }

    #[test]
    fn menu_ids_become_actions() {
        for (id, a) in [
            ("settings", TrayAction::Settings),
            ("calendar", TrayAction::Calendar),
            ("rescue", TrayAction::Rescue),
            ("toggle", TrayAction::Toggle),
            ("lock", TrayAction::Lock),
            ("through", TrayAction::ClickThrough),
            ("autostart", TrayAction::Autostart),
            ("quit", TrayAction::Quit),
        ] {
            assert_eq!(menu_action(id), Some(a));
        }
        for id in ["m:mode", "v:clock", "s:1.25", "r:x"] {
            assert_eq!(menu_action(id), Some(TrayAction::Menu(id.into())), "пункт меню правого клика доходит до приложения");
        }
        assert_eq!(menu_action("x:unknown"), None);
        assert_eq!(menu_action(""), None);
    }

    #[test]
    fn handlers_forward_actions_to_the_channel() {
        use tray_icon::dpi::PhysicalPosition;
        use tray_icon::{Rect, TrayIconId};
        let ctx = egui::Context::default();
        let (tx, rx) = channel();
        let menu = menu_handler(tx.clone(), ctx.clone());
        menu(MenuEvent { id: "quit".into() });
        menu(MenuEvent { id: "чужой".into() });
        menu(MenuEvent { id: "m:settings".into() });
        let icon = icon_handler(tx, ctx);
        let click = |button, button_state| TrayIconEvent::Click { id: TrayIconId::new("t"), position: PhysicalPosition::default(), rect: Rect::default(), button, button_state };
        icon(click(MouseButton::Left, MouseButtonState::Down));
        icon(click(MouseButton::Right, MouseButtonState::Up));
        icon(click(MouseButton::Left, MouseButtonState::Up));
        icon(TrayIconEvent::Enter { id: TrayIconId::new("t"), position: PhysicalPosition::default(), rect: Rect::default() });
        let got: Vec<TrayAction> = rx.try_iter().collect();
        assert_eq!(got, [TrayAction::Quit, TrayAction::Menu("m:settings".into()), TrayAction::Show], "левый клик — по отпусканию, остальное не действие");
    }

    #[test]
    fn context_menu_is_built_from_entries() {
        let entries = vec![
            MenuEntry::Label("Заголовок".into()),
            MenuEntry::Item("m:a".into(), "Пункт".into()),
            MenuEntry::Check("m:b".into(), "Флажок".into(), true),
            MenuEntry::Sep,
            MenuEntry::Sub("Ещё".into(), vec![MenuEntry::Item("m:c".into(), "Внутри".into()), MenuEntry::Sep]),
        ];
        let menu = build_menu(&entries);
        let items = menu.items();
        assert_eq!(items.len(), 5);
        let label = items[0].as_menuitem().unwrap();
        assert!(!label.is_enabled(), "заголовок не нажимается");
        assert_eq!(label.text(), "Заголовок");
        assert_eq!(items[1].id().as_ref(), "m:a");
        assert!(items[2].as_check_menuitem().unwrap().is_checked());
        assert!(matches!(items[3], MenuItemKind::Predefined(_)));
        let MenuItemKind::Submenu(sub) = &items[4] else { panic!("подменю") };
        assert_eq!(sub.text(), "Ещё");
        assert_eq!(sub.items().len(), 2);
        assert_eq!(sub.items()[0].id().as_ref(), "m:c");
        // без окна меню не показывается
        show_context_menu(0, &entries);
    }

    #[test]
    fn icons_and_digit_masks() {
        let (rgba, w, h) = icon_rgba(include_bytes!("../assets/icon.png"));
        assert_eq!((w, h), (256, 256));
        assert_eq!(rgba.len(), 256 * 256 * 4);
        let (_, tw, th) = icon_rgba(include_bytes!("../assets/tray.png"));
        assert!(tw > 0 && th > 0);
        let size = small_icon_size();
        assert!((16..=64).contains(&size));
        let mask = text_mask(32, "7", 20.0, [0, 0, 32, 32]);
        assert_eq!(mask.len(), 32 * 32);
        assert!(mask.iter().filter(|m| **m > 128).count() > 10, "цифра нарисована");
        assert!(mask[0] == 0 && mask[31] == 0, "углы пустые");
        assert!(text_mask(0, "7", 20.0, [0, 0, 0, 0]).is_empty());
        let icon = calendar_icon_rgba(32, 17, true);
        assert_eq!(icon.len(), 32 * 32 * 4);
        // на светлой панели цифры тёмные
        let dark_digit = icon.chunks(4).any(|p| p[3] == 255 && p[0] < 0x40 && p[1] < 0x40);
        assert!(dark_digit);
        let png = std::env::temp_dir().join(format!("wcw-tray-{}.png", std::process::id()));
        assert!(calendar_icon_sized(20, 3, false, Some(png.clone().into_os_string())).is_some());
        assert_eq!(image::open(&png).unwrap().into_rgba8().dimensions(), (20, 20), "снимок значка сохранён");
        let _ = std::fs::remove_file(&png);
        assert!(calendar_icon(5, light_taskbar()).is_some());
    }

    /// Таблица значков для чисел 0..=31 размером 16, 20, 24 и 32 на тёмной и светлой панели —
    /// чтобы посмотреть глазами: `WCW_TRAY_SHEET=<файл.png> cargo test tray_sheet` (иначе — во временную папку).
    #[test]
    fn tray_sheet() {
        let sizes = [16u32, 20, 24, 32];
        let cell = 40u32;
        let (cols, rows) = (32u32, sizes.len() as u32 * 2);
        let mut sheet = image::RgbaImage::from_pixel(cols * cell, rows * cell, image::Rgba([0, 0, 0, 0]));
        for (si, &size) in sizes.iter().enumerate() {
            for (li, light) in [false, true].into_iter().enumerate() {
                let row = si as u32 * 2 + li as u32;
                let bg = if light { [238, 238, 242, 255] } else { [32, 32, 36, 255] };
                for day in 0..32u32 {
                    let icon = super::calendar_icon_rgba(size, day, light);
                    let (ox, oy) = (day * cell + (cell - size) / 2, row * cell + (cell - size) / 2);
                    for yy in 0..cell {
                        for xx in 0..cell {
                            sheet.put_pixel(day * cell + xx, row * cell + yy, image::Rgba(bg));
                        }
                    }
                    for yy in 0..size {
                        for xx in 0..size {
                            let i = ((yy * size + xx) * 4) as usize;
                            let a = icon[i + 3] as f32 / 255.0;
                            let px = sheet.get_pixel_mut(ox + xx, oy + yy);
                            for c in 0..3 {
                                px.0[c] = (icon[i + c] as f32 * a + px.0[c] as f32 * (1.0 - a)).round() as u8;
                            }
                        }
                    }
                }
            }
        }
        let path = std::env::var_os("WCW_TRAY_SHEET").map(std::path::PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join(format!("wcw-tray-sheet-{}.png", std::process::id())));
        sheet.save(&path).unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() > 1000);
    }

    #[test]
    fn autostart_command_and_errors() {
        assert_eq!(autostart_value(std::path::Path::new(r"C:\Program Files\W\w.exe")), r#""C:\Program Files\W\w.exe" --autostart"#);
        assert_eq!(missing_is_ok(Ok(())), Ok(()));
        assert_eq!(missing_is_ok(Err(std::io::ErrorKind::NotFound.into())), Ok(()), "выключить несуществующий — не ошибка");
        assert!(missing_is_ok(Err(std::io::ErrorKind::PermissionDenied.into())).is_err());
        // только чтение реестра
        let _ = autostart_enabled();
        let _ = light_taskbar();
    }

    #[test]
    fn single_instance_wakes_the_first_copy() {
        assert_eq!(instance_name_with("Show", None), "Local\\WorldClockWidgetNative.Show");
        assert_eq!(instance_name_with("Show", Some("t1")), "Local\\WorldClockWidgetNative.Show.t1");
        assert!(instance_name("SingleInstance").starts_with("Local\\WorldClockWidgetNative.SingleInstance"));
        assert_eq!(wide("ab"), [97, 98, 0]);
        let tag = format!("wcw-test-{}", std::process::id());
        let (mutex, show) = (instance_name_with("SingleInstance", Some(&tag)), instance_name_with("Show", Some(&tag)));
        let (tx, rx) = channel();
        listen_named(&show, Box::new(move || {
            let _ = tx.send(());
        }));
        assert!(claim_named(&mutex, &show), "первая копия");
        assert!(!claim_named(&mutex, &show), "вторая копия уступает");
        assert!(rx.recv_timeout(std::time::Duration::from_secs(5)).is_ok(), "первая копия получила сигнал «показать виджет»");
        // вторая копия, когда первая ещё не слушает: сигнал некуда послать, но копия всё равно уступает
        let (m2, s2) = (format!("{mutex}.2"), format!("{show}.2"));
        assert!(claim_named(&m2, &s2));
        assert!(!claim_named(&m2, &s2));
        // имя занято объектом другого типа — событие не создаётся, слушать нечего
        listen_named(&mutex, Box::new(|| panic!("не должно вызываться")));
    }

    #[test]
    fn process_and_session_queries() {
        // своё же завершение не ждём дольше заданного, несуществующий процесс — сразу
        let t = std::time::Instant::now();
        wait_process(std::process::id(), 10);
        wait_process(u32::MAX - 3, 10_000);
        assert!(t.elapsed() < std::time::Duration::from_secs(2));
        assert!(!session_ending());
        let _ = left_button_down();
        let _ = reveal_down("ctrl");
        assert!(!reveal_down("none"));
        let _ = foreground();
    }

    #[test]
    fn hidden_window_queries() {
        assert_eq!(cursor_in(0), None);
        assert!(!cursor_over(0));
        assert_eq!(work_area(0), None);
        assert_eq!(window_info(0), (String::new(), false));
        let w = MsgWindow::new("wcw-test-window");
        assert!(cursor_in(w.0).is_some());
        assert!(!cursor_over(w.0), "у окна без размера курсора над ним не бывает");
        let (class, mine) = window_info(w.0);
        assert!(class.eq_ignore_ascii_case("static") && mine);
        let a = work_area(w.0).unwrap();
        assert!(a[2] > a[0] && a[3] > a[1]);
        set_glass(0, true, "round");
        set_glass(w.0, true, "small");
        set_glass(w.0, false, "small");
    }

    #[test]
    fn own_window_is_found_among_same_titles() {
        use windows_sys::Win32::UI::WindowsAndMessaging::HWND_MESSAGE;
        let title = format!("wcw-test-find-{}", std::process::id());
        let (a, b) = (MsgWindow::new(&title), MsgWindow::new(&title));
        let parent = HWND_MESSAGE as isize;
        let first = find_window_in(parent, &title, &|_| true);
        assert!(first == a.0 || first == b.0);
        // «чужое» окно с тем же заголовком пропускается
        let other = if first == a.0 { b.0 } else { a.0 };
        let seen = std::cell::Cell::new(0);
        let found = find_window_in(parent, &title, &|_| {
            seen.set(seen.get() + 1);
            seen.get() == 2
        });
        assert_eq!(found, other);
        assert_eq!(find_window_in(parent, &title, &|_| false), 0, "своего нет");
        assert!([a.0, b.0].contains(&find_window(&title)), "своё окно находится и без родителя");
    }

    #[test]
    fn window_handles() {
        use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
        struct Win(isize);
        impl HasWindowHandle for Win {
            fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
                match std::num::NonZeroIsize::new(self.0) {
                    Some(h) => Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(h))) }),
                    None => Err(HandleError::Unavailable),
                }
            }
        }
        assert_eq!(hwnd_of(&Win(42)), 42);
        assert_eq!(hwnd_of(&Win(0)), 0);
    }

    #[test]
    fn glass_corners_and_system_functions() {
        assert_eq!(corner_pref(false, "square"), DWMWCP_DEFAULT);
        assert_eq!(corner_pref(true, "square"), DWMWCP_DONOTROUND);
        assert_eq!(corner_pref(true, "small"), DWMWCP_ROUNDSMALL);
        assert_eq!(corner_pref(true, "round"), DWMWCP_ROUND);
        assert_eq!(corner_pref(true, "что-то"), DWMWCP_ROUND);
        assert!(set_wca().is_some(), "SetWindowCompositionAttribute есть в user32");
        assert_eq!(proc_addr("нет-такой-библиотеки.dll", c"X"), None);
        assert_eq!(proc_addr("user32.dll", c"NoSuchFunctionHere"), None);
    }

    #[test]
    fn only_web_links_are_opened() {
        let c = url_command("https://github.com/x").unwrap();
        assert_eq!(c.get_program(), "rundll32");
        assert_eq!(c.get_args().collect::<Vec<_>>(), ["url.dll,FileProtocolHandler", "https://github.com/x"]);
        assert!(url_command("HTTP://example.com").is_some());
        for bad in ["", "https://", "file:///C:/Windows/System32/calc.exe", "C:\\Windows\\notepad.exe", "javascript:alert(1)", "https://a b", "https://a\nb", "mailto:x@y"] {
            assert!(url_command(bad).is_none(), "{bad:?}");
        }
        open_url("not a link");
        let f = folder_command(std::path::Path::new(r"C:\Temp"));
        assert_eq!(f.get_program(), "explorer");
        assert_eq!(f.get_args().collect::<Vec<_>>(), [r"C:\Temp"]);
    }

    #[test]
    fn autostart_pointing_to_a_removed_exe_is_detected() {
        let v = autostart_value(std::path::Path::new(r"C:\Apps\WindowsTimeWidget-0.0.7.exe"));
        assert_eq!(autostart_path(&v), Some(std::path::PathBuf::from(r"C:\Apps\WindowsTimeWidget-0.0.7.exe")));
        assert_eq!(autostart_path(r"C:\Apps\w.exe --autostart"), Some(std::path::PathBuf::from(r"C:\Apps\w.exe")), "без кавычек");
        assert_eq!(autostart_path("  "), None);
        assert!(autostart_is_stale(&v, &|_| false), "старого файла нет — пора переписать");
        assert!(!autostart_is_stale(&v, &|_| true), "файл на месте — запись не трогаем");
        assert!(!autostart_is_stale("", &|_| false));
        // чтение настоящей записи ничего не меняет
        assert_eq!(autostart_enabled(), autostart_command().is_some());
    }

    #[test]
    fn point_in_window_rect_excludes_right_and_bottom_edges() {
        let r = [10, 20, 110, 70];
        assert!(rect_contains((10, 20), r));
        assert!(rect_contains((109, 69), r));
        for p in [(9, 30), (110, 30), (50, 19), (50, 70)] {
            assert!(!rect_contains(p, r), "{p:?}");
        }
    }

    #[test]
    fn number_mask_without_a_drawing_context_is_empty() {
        // GDI исчерпан (контекст не создан) — значок рисуется без числа, без сбоя
        let mask = text_mask_on(std::ptr::null_mut(), 16, "7", 10.0, [0, 0, 16, 16]);
        assert_eq!(mask.len(), 256);
        assert!(mask.iter().all(|&m| m == 0));
    }

    #[test]
    fn test_copies_use_their_own_autostart_entry() {
        assert_eq!(run_name_with(None), "WorldClockWidgetNative");
        assert_eq!(run_name_with(Some("livetest-1")), "WorldClockWidgetNative.livetest-1");
        assert!(run_name().starts_with("WorldClockWidgetNative"));
    }

    #[test]
    fn without_a_tray_icon_the_program_goes_on() {
        // значок не создался (Проводник ещё не запущен и т.п.) — трея нет, но и сбоя нет
        tray_failed(tray_icon::Error::NotMainThread);
        assert!(std::fs::read_to_string(crate::config::data_dir().join("crash.log")).unwrap().contains("tray icon not created"));
    }

    #[test]
    fn autostart_errors_are_reported_not_swallowed() {
        // запись — под своим тестовым именем: автозапуск пользователя не трогается
        let name = format!("WorldClockWidgetNative.unit-test-{}", std::process::id());
        let denied = || Err(std::io::Error::other("нет доступа"));
        assert_eq!(write_autostart(denied(), Ok("w.exe".into()), true, &name), Err("нет доступа".to_string()));
        // ключ открыт только для чтения: записать нельзя — ошибка, а не тихий успех
        let read_only = || winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey(RUN_KEY);
        assert!(write_autostart(read_only(), Ok("w.exe".into()), true, &name).is_err());
        assert!(write_autostart(read_only(), Ok("w.exe".into()), false, &name).is_err() || read_only().unwrap().get_value::<String, _>(&name).is_err());
        assert_eq!(write_autostart(read_only(), Err(std::io::Error::other("путь неизвестен")), true, &name), Err("путь неизвестен".to_string()));
        // включить, выключить, выключить ещё раз (записи уже нет — не ошибка)
        let writable = || winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).open_subkey_with_flags(RUN_KEY, winreg::enums::KEY_SET_VALUE | winreg::enums::KEY_QUERY_VALUE);
        assert_eq!(write_autostart(writable(), Ok(r"C:\w.exe".into()), true, &name), Ok(()));
        assert_eq!(read_only().unwrap().get_value::<String, _>(&name).unwrap(), autostart_value(std::path::Path::new(r"C:\w.exe")));
        assert_eq!(write_autostart(writable(), Ok("w.exe".into()), false, &name), Ok(()));
        assert_eq!(write_autostart(writable(), Ok("w.exe".into()), false, &name), Ok(()));
        assert!(read_only().unwrap().get_value::<String, _>(&name).is_err());
    }
}
