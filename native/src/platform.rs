//! Windows-специфика: трей, автозапуск, единственный экземпляр, курсор над окном, стекло.
use crate::i18n::t;
use std::sync::mpsc::{channel, Receiver};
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

pub struct Tray {
    icon: TrayIcon,
    settings: MenuItem,
    calendar: MenuItem,
    lock: CheckMenuItem,
    click_through: CheckMenuItem,
    through_on: std::cell::Cell<bool>,
    rescue: MenuItem,
    toggle: MenuItem,
    autostart: CheckMenuItem,
    quit: MenuItem,
    pub rx: Receiver<TrayAction>,
    lang_en: Option<bool>,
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
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::*;
    let mut mask = vec![0u8; (size * size) as usize];
    unsafe {
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        if dc.is_null() {
            return mask;
        }
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = size as i32;
        info.bmiHeader.biHeight = -(size as i32); // сверху вниз
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            DeleteDC(dc);
            return mask;
        }
        let old_bmp = SelectObject(dc, bmp as _);
        let face: Vec<u16> = "Segoe UI".encode_utf16().chain(Some(0)).collect();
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
    let size = small_icon_size();
    let rgba = calendar_icon_rgba(size, day, light);
    // проверка снимком: WCW_TRAY_PNG=<файл.png> — сохранить нарисованный значок
    if let Ok(path) = std::env::var("WCW_TRAY_PNG") {
        if let Some(img) = image::RgbaImage::from_raw(size, size, rgba.clone()) {
            let _ = img.save(path);
        }
    }
    tray_icon::Icon::from_rgba(rgba, size, size).ok()
}

impl Tray {
    /// Значок с числом: день или тема панели задач сменились.
    pub fn set_calendar_icon(&self, day: u32, light: bool) {
        if let Some(icon) = calendar_icon(day, light) {
            let _ = self.icon.set_icon(Some(icon));
        }
    }

    /// Создаётся после старта цикла событий (в окне на главном потоке).
    pub fn new(ctx: egui::Context, locked: bool, click_through: bool) -> Option<Self> {
        let settings = MenuItem::with_id("settings", t("Настройки…"), true, None);
        let calendar = MenuItem::with_id("calendar", t("Календарь и заметки…"), true, None);
        let rescue = MenuItem::with_id("rescue", t("Вернуть виджет на экран"), true, None);
        let toggle = MenuItem::with_id("toggle", t("Показать / скрыть виджет"), true, None);
        let lock = CheckMenuItem::with_id("lock", t("Закрепить позицию"), true, locked, None);
        let through = CheckMenuItem::with_id("through", t("Клики сквозь виджет"), true, click_through, None);
        let autostart = CheckMenuItem::with_id("autostart", t("Автозапуск с Windows"), true, autostart_enabled(), None);
        let quit = MenuItem::with_id("quit", t("Выход"), true, None);
        let menu = Menu::new();
        menu.append_items(&[
            &calendar,
            &settings,
            &PredefinedMenuItem::separator(),
            &toggle,
            &rescue,
            &PredefinedMenuItem::separator(),
            &lock,
            &through,
            &PredefinedMenuItem::separator(),
            &autostart,
            &PredefinedMenuItem::separator(),
            &quit,
        ])
        .ok()?;
        let (rgba, w, h) = icon_rgba(include_bytes!("../assets/tray.png"));
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip(t("Мировое время"))
            .with_icon(tray_icon::Icon::from_rgba(rgba, w, h).ok()?)
            .build()
            .ok()?;

        // События трея приходят в обработчики на главном потоке — пересылаем в канал и будим UI.
        let (tx, rx) = channel();
        let tx_menu = std::sync::Mutex::new(tx.clone());
        let c1 = ctx.clone();
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            let a = match e.id().as_ref() {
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
                _ => return,
            };
            let _ = tx_menu.lock().unwrap().send(a);
            c1.request_repaint();
        })));
        let tx_icon = std::sync::Mutex::new(tx);
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                let _ = tx_icon.lock().unwrap().send(TrayAction::Show);
                ctx.request_repaint();
            }
        }));
        Some(Self { icon, settings, calendar, lock, click_through: through, through_on: std::cell::Cell::new(false), rescue, toggle, autostart, quit, rx, lang_en: None })
    }

    pub fn set_locked(&self, v: bool) {
        if self.lock.is_checked() != v {
            self.lock.set_checked(v);
        }
    }

    /// «Клики сквозь виджет» ↔ «Вернуть клики»: включённое состояние видно по самой подписи, флажок не нужен.
    pub fn set_click_through(&self, v: bool) {
        self.through_on.set(v);
        self.click_through.set_checked(false);
        self.click_through.set_text(t(if v { "Вернуть клики" } else { "Клики сквозь виджет" }));
    }

    pub fn set_autostart(&self, v: bool) {
        self.autostart.set_checked(v);
    }

    /// Переводит подписи, если язык поменялся.
    pub fn set_lang(&mut self, en: bool) {
        if self.lang_en == Some(en) {
            return;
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
        let _ = self.icon.set_tooltip(Some(t("Мировое время")));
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

/// Показать меню у курсора. Меню нативное: окно виджета подогнано под содержимое, своё меню обрезалось бы краем.
pub fn show_context_menu(hwnd: isize, entries: &[MenuEntry]) {
    use tray_icon::menu::ContextMenu;
    if hwnd == 0 {
        return;
    }
    let menu = Menu::new();
    fill_menu(&|i| drop(menu.append(i)), entries);
    unsafe {
        menu.show_context_menu_for_hwnd(hwnd, None);
    }
}

/* ───────────────────────────── автозапуск ───────────────────────────── */

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "WorldClockWidgetNative";

pub fn autostart_enabled() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN_KEY).and_then(|k| k.get_value::<String, _>(RUN_NAME)).is_ok()
}

/// Запись в HKCU\…\Run: старт тихо, сразу в трей (`--autostart`).
pub fn set_autostart(on: bool) -> Result<(), String> {
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    let key = winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(RUN_KEY, KEY_SET_VALUE).map_err(|e| e.to_string())?;
    if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        key.set_value(RUN_NAME, &format!("\"{}\" --autostart", exe.display())).map_err(|e| e.to_string())
    } else {
        match key.delete_value(RUN_NAME) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

/* ───────────────────────────── единственный экземпляр ───────────────────────────── */

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Имена объектов «единственный экземпляр». WCW_INSTANCE — отдельное имя для тестовых запусков, чтобы они
/// не мешали рабочей копии пользователя и не будили её.
fn instance_name(kind: &str) -> String {
    let suffix = std::env::var("WCW_INSTANCE").map(|s| format!(".{s}")).unwrap_or_default();
    format!("Local\\WorldClockWidgetNative.{kind}{suffix}")
}

/// true — мы первый экземпляр. Иначе просим первый показать виджет и выходим.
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

pub fn claim_single_instance() -> bool {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::{CreateMutexW, OpenEventW, SetEvent, EVENT_MODIFY_STATE};
    unsafe {
        let name = wide(&instance_name("SingleInstance"));
        let _m = CreateMutexW(std::ptr::null(), 0, name.as_ptr()); // живёт до конца процесса
        if GetLastError() != ERROR_ALREADY_EXISTS {
            return true;
        }
        let ev = OpenEventW(EVENT_MODIFY_STATE, 0, wide(&instance_name("Show")).as_ptr());
        if !ev.is_null() {
            SetEvent(ev);
        }
        false
    }
}

/// Поток ждёт сигнала от повторного запуска и вызывает `on_signal`.
pub fn listen_second_instance(on_signal: impl Fn() + Send + 'static) {
    use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};
    let ev = unsafe { CreateEventW(std::ptr::null(), 0, 0, wide(&instance_name("Show")).as_ptr()) } as usize;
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
        GetCursorPos(&mut p) != 0 && GetWindowRect(hwnd as _, &mut r) != 0 && p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
    }
}

/// Активное окно: имя его класса и принадлежит ли оно этой программе (для авто-переключения).
pub fn foreground() -> (String, bool) {
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let h = GetForegroundWindow();
        if h.is_null() {
            return (String::new(), false);
        }
        let mut buf = [0u16; 256];
        let n = GetClassNameW(h, buf.as_mut_ptr(), buf.len() as i32).max(0) as usize;
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, &mut pid);
        (String::from_utf16_lossy(&buf[..n]), pid == GetCurrentProcessId())
    }
}

/// Левая кнопка мыши нажата прямо сейчас (по системе, а не по событиям окна: во время переноса окна
/// Windows забирает мышь себе, и окно может не узнать, что кнопку отпустили).
pub fn left_button_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    unsafe { (GetAsyncKeyState(VK_LBUTTON as i32) as u16 & 0x8000) != 0 }
}

/// Ctrl зажат прямо сейчас: при «кликах сквозь» он возвращает виджету мышь (как в Material HUD).
pub fn ctrl_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
    unsafe { (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0 }
}

/// Вопрос «Да / Нет» в системном окне. true — «Да».
pub fn confirm(hwnd: isize, title: &str, text: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONQUESTION, MB_TOPMOST, MB_YESNO};
    let w = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (title, text) = (w(title), w(text));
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
        (GetMonitorInfoW(mon, &mut info) != 0).then(|| [info.rcWork.left as f32, info.rcWork.top as f32, info.rcWork.right as f32, info.rcWork.bottom as f32])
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

/// `SetWindowCompositionAttribute` — недокументированная, но стабильная с Windows 10 функция user32 (ею пользуется
/// сама оболочка Windows). В библиотеке импорта её нет, поэтому адрес берётся во время работы.
fn set_wca() -> Option<SetWca> {
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    static F: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
    let addr = *F.get_or_init(|| unsafe {
        let lib = LoadLibraryW(wide("user32.dll").as_ptr());
        if lib.is_null() {
            return None;
        }
        GetProcAddress(lib, c"SetWindowCompositionAttribute".as_ptr() as *const u8).map(|f| f as usize)
    });
    addr.map(|a| unsafe { std::mem::transmute::<usize, SetWca>(a) })
}

const WCA_ACCENT_POLICY: i32 = 19;
const ACCENT_DISABLED: i32 = 0;
const ACCENT_ENABLE_BLURBEHIND: i32 = 3;
const DWMWCP_DEFAULT: i32 = 0;
const DWMWCP_DONOTROUND: i32 = 1;
const DWMWCP_ROUND: i32 = 2;
const DWMWCP_ROUNDSMALL: i32 = 3;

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
        if let Some(f) = set_wca() {
            f(hwnd as *mut _, &mut data);
        }
        // углы окна скругляет система, вариантов три: прямые, малые (около 4 px) и обычные (около 8 px)
        let pref: i32 = match (on, corners) {
            (false, _) => DWMWCP_DEFAULT,
            (true, "square") => DWMWCP_DONOTROUND,
            (true, "small") => DWMWCP_ROUNDSMALL,
            _ => DWMWCP_ROUND,
        };
        DwmSetWindowAttribute(hwnd as *mut _, DWMWA_WINDOW_CORNER_PREFERENCE as u32, &pref as *const _ as *const _, 4);
    }
}

/// Открыть ссылку в браузере по умолчанию (вызывающий проверяет, что это http/https).
pub fn open_url(url: &str) {
    let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
}

/// Системный звуковой сигнал (конец фазы Pomodoro, напоминание).
pub fn beep() {
    unsafe {
        windows_sys::Win32::System::Diagnostics::Debug::MessageBeep(0x40);
    }
}

/// Окно этого процесса по заголовку (для окон отдельных карточек: стекло и меню требуют HWND).
pub fn find_window(title: &str) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId};
    // окна с тем же заголовком бывают и у другой копии программы (тестовой, портативной) — перебираем все,
    // пока не найдётся своё: иначе карточка теряла своё окно («Призрак» и стекло у неё не работали)
    let title = wide(title);
    let mut prev = std::ptr::null_mut();
    unsafe {
        loop {
            let hwnd = FindWindowExW(std::ptr::null_mut(), prev, std::ptr::null(), title.as_ptr());
            if hwnd.is_null() {
                return 0;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == std::process::id() {
                return hwnd as isize;
            }
            prev = hwnd;
        }
    }
}

/// Открыть папку в Проводнике.
pub fn open_folder(path: &std::path::Path) {
    let _ = std::process::Command::new("explorer").arg(path).spawn();
}

#[cfg(test)]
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
mod tray_icon_tests {
    /// Таблица значков для чисел 0..=31 размером 16, 20, 24 и 32 на тёмной и светлой панели:
    /// `WCW_TRAY_SHEET=<файл.png> cargo test tray_sheet -- --ignored`.
    #[test]
    #[ignore]
    fn tray_sheet() {
        let Ok(path) = std::env::var("WCW_TRAY_SHEET") else { return };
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
        sheet.save(path).unwrap();
    }
}
