//! Глобальные горячие клавиши (работают, когда активно любое приложение). Сочетания записаны как в версии на
//! Electron: «Ctrl+Alt+W». Регистрация — `RegisterHotKey` в отдельном потоке со своим циклом сообщений.
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};

const MOD_ALT: u32 = 0x0001;
const MOD_CONTROL: u32 = 0x0002;
const MOD_SHIFT: u32 = 0x0004;
const MOD_WIN: u32 = 0x0008;
/// Удержание клавиши не повторяет действие
const MOD_NOREPEAT: u32 = 0x4000;

/// «Ctrl+Alt+W» → (модификаторы, код клавиши). Без модификатора (кроме F1–F24) или с неизвестной клавишей — None.
pub fn parse(acc: &str) -> Option<(u32, u32)> {
    let mut mods = 0;
    let mut key = None;
    for part in acc.split('+').map(|p| p.trim().to_lowercase()) {
        match part.as_str() {
            "" => return None,
            "ctrl" | "control" | "commandorcontrol" | "cmdorctrl" => mods |= MOD_CONTROL,
            "alt" | "option" => mods |= MOD_ALT,
            "shift" => mods |= MOD_SHIFT,
            "super" | "win" | "meta" => mods |= MOD_WIN,
            k => {
                if key.is_some() {
                    return None;
                }
                key = Some(match k {
                    "space" => 0x20,
                    "enter" | "return" => 0x0D,
                    "tab" => 0x09,
                    "esc" | "escape" => 0x1B,
                    "up" => 0x26,
                    "down" => 0x28,
                    "left" => 0x25,
                    "right" => 0x27,
                    "home" => 0x24,
                    "end" => 0x23,
                    "pageup" => 0x21,
                    "pagedown" => 0x22,
                    "insert" => 0x2D,
                    "delete" => 0x2E,
                    _ => {
                        let b = k.as_bytes();
                        if b.len() == 1 && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit()) {
                            b[0].to_ascii_uppercase() as u32
                        } else {
                            let n = k.strip_prefix('f')?.parse::<u32>().ok().filter(|n| (1..=24).contains(n))?;
                            0x70 + n - 1
                        }
                    }
                });
            }
        }
    }
    let key = key?;
    // одна клавиша без модификатора перехватывала бы обычный ввод во всех программах; F1–F24 — можно
    (mods != 0 || (0x70..=0x87).contains(&key)).then_some(())?;
    Some((mods | MOD_NOREPEAT, key))
}

/// Нажатие в поле записи сочетания → запись «Ctrl+Alt+W». None — так назначить нельзя (только модификатор,
/// буква без модификатора, незнакомая клавиша).
pub fn from_key(key: egui::Key, m: egui::Modifiers) -> Option<String> {
    use egui::Key as K;
    let name = match key {
        K::ArrowUp => "Up".to_string(),
        K::ArrowDown => "Down".into(),
        K::ArrowLeft => "Left".into(),
        K::ArrowRight => "Right".into(),
        K::Space => "Space".into(),
        K::Enter => "Enter".into(),
        K::Tab => "Tab".into(),
        K::Home => "Home".into(),
        K::End => "End".into(),
        K::PageUp => "PageUp".into(),
        K::PageDown => "PageDown".into(),
        K::Insert => "Insert".into(),
        K::Delete => "Delete".into(),
        // буквы, цифры (Num0 → «0») и F1–F24
        k => k.name().trim_start_matches("Num").to_string(),
    };
    let mut parts: Vec<&str> = vec![];
    if m.ctrl || m.command {
        parts.push("Ctrl");
    }
    if m.alt {
        parts.push("Alt");
    }
    if m.shift {
        parts.push("Shift");
    }
    parts.push(&name);
    let acc = parts.join("+");
    parse(&acc).map(|_| acc)
}

/// Как показать сочетание: «Ctrl + Alt + W».
pub fn display(acc: &str) -> String {
    acc.split('+').map(str::trim).collect::<Vec<_>>().join(" + ")
}

pub struct Hotkeys {
    thread_id: Arc<Mutex<u32>>,
    list: Arc<Mutex<Vec<String>>>,
    /// Какие сочетания удалось занять (нет — уже заняты другой программой или записаны неверно)
    pub ok: Arc<Mutex<Vec<bool>>>,
    /// Номер сработавшего сочетания в списке
    pub rx: Receiver<usize>,
}

const WM_HOTKEY: u32 = 0x0312;
const WM_APP: u32 = 0x8000;

impl Hotkeys {
    pub fn spawn(ctx: egui::Context, list: Vec<String>) -> Self {
        use windows_sys::Win32::System::Threading::GetCurrentThreadId;
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey};
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, PeekMessageW, MSG, PM_NOREMOVE};
        let (tx, rx) = channel();
        let thread_id = Arc::new(Mutex::new(0u32));
        let shared = Arc::new(Mutex::new(list));
        let ok = Arc::new(Mutex::new(vec![]));
        let (tid, sh, okc) = (thread_id.clone(), shared.clone(), ok.clone());
        std::thread::spawn(move || unsafe {
            let mut msg: MSG = std::mem::zeroed();
            // очередь сообщений потока — до того, как о нём узнают: иначе `update` в первые мгновения (или при
            // пустом списке) уходил в никуда, и новые сочетания не занимались до перезапуска
            PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
            *tid.lock().unwrap() = GetCurrentThreadId();
            let mut count = 0;
            loop {
                for id in 0..count {
                    UnregisterHotKey(std::ptr::null_mut(), id as i32 + 1);
                }
                let list = sh.lock().unwrap().clone();
                count = list.len();
                let result: Vec<bool> = list.iter().enumerate().map(|(i, acc)| parse(acc).is_some_and(|(m, k)| RegisterHotKey(std::ptr::null_mut(), i as i32 + 1, m, k) != 0)).collect();
                *okc.lock().unwrap() = result;
                ctx.request_repaint();
                // до команды «список изменился» (WM_APP) обрабатываем нажатия; WM_QUIT — освободить сочетания и выйти
                loop {
                    if GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) <= 0 {
                        for id in 0..count {
                            UnregisterHotKey(std::ptr::null_mut(), id as i32 + 1);
                        }
                        return;
                    }
                    if msg.message == WM_HOTKEY {
                        let _ = tx.send(msg.wParam.saturating_sub(1));
                        ctx.request_repaint();
                    } else if msg.message == WM_APP {
                        break;
                    }
                }
            }
        });
        Self { thread_id, list: shared, ok, rx }
    }

    /// Сочетания в настройках изменились — занять заново.
    pub fn update(&self, list: Vec<String>) {
        *self.list.lock().unwrap() = list;
        self.post(WM_APP);
    }

    fn post(&self, message: u32) {
        let tid = *self.thread_id.lock().unwrap();
        if tid != 0 {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW(tid, message, 0, 0);
            }
        }
    }
}

impl Drop for Hotkeys {
    /// Поток освобождает сочетания и завершается.
    fn drop(&mut self) {
        self.post(windows_sys::Win32::UI::WindowsAndMessaging::WM_QUIT);
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn parses_electron_accelerators() {
        assert_eq!(parse("Ctrl+Alt+W"), Some((MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'W' as u32)));
        assert_eq!(parse("ctrl + shift + f5"), Some((MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, 0x74)));
        assert_eq!(parse("CommandOrControl+Alt+N"), Some((MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 'N' as u32)));
        assert_eq!(parse("Alt+Space"), Some((MOD_ALT | MOD_NOREPEAT, 0x20)));
        assert_eq!(parse("Super+1"), Some((MOD_WIN | MOD_NOREPEAT, '1' as u32)));
        assert_eq!(parse("Ctrl+F24").map(|x| x.1), Some(0x87));
    }

    #[test]
    fn rejects_unsafe_or_broken_combinations() {
        assert_eq!(parse(""), None, "пусто — не назначено");
        assert_eq!(parse("W"), None, "без модификатора перехватывался бы обычный ввод");
        assert_eq!(parse("Ctrl+W+F9"), None, "две клавиши");
        assert_eq!(parse("Ctrl+Alt"), None, "нет клавиши");
        assert_eq!(parse("Ctrl+A+B"), None, "две клавиши");
        assert_eq!(parse("Ctrl+F25"), None);
        assert_eq!(parse("Ctrl+Ю"), None);
        assert_eq!(parse("Ctrl++"), None);
        assert_eq!(parse("Ctrl+F0"), None);
        assert_eq!(parse("Ctrl+Fx"), None);
    }

    #[test]
    fn lone_function_key_is_allowed() {
        assert_eq!(parse("F9"), Some((MOD_NOREPEAT, 0x78)));
        assert_eq!(parse("Space"), None, "пробел без модификатора — обычный ввод");
    }

    #[test]
    fn recorded_key_presses_become_accelerators() {
        use egui::{Key, Modifiers};
        let ctrl_alt = Modifiers { ctrl: true, alt: true, ..Default::default() };
        assert_eq!(from_key(Key::W, ctrl_alt).as_deref(), Some("Ctrl+Alt+W"));
        assert_eq!(from_key(Key::Q, Modifiers::ALT).as_deref(), Some("Alt+Q"));
        assert_eq!(from_key(Key::Num5, Modifiers::COMMAND).as_deref(), Some("Ctrl+5"));
        assert_eq!(from_key(Key::F9, Modifiers::NONE).as_deref(), Some("F9"));
        assert_eq!(from_key(Key::ArrowUp, Modifiers::SHIFT).as_deref(), Some("Shift+Up"));
        assert_eq!(from_key(Key::PageDown, Modifiers::CTRL).as_deref(), Some("Ctrl+PageDown"));
        assert_eq!(from_key(Key::W, Modifiers::NONE), None, "буква без модификатора");
        assert_eq!(from_key(Key::Minus, Modifiers::CTRL), None, "клавиши, которых нет в разборе");
        for k in [Key::Space, Key::Enter, Key::Tab, Key::Home, Key::End, Key::PageUp, Key::Insert, Key::Delete, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight] {
            let acc = from_key(k, Modifiers::ALT).unwrap();
            assert!(parse(&acc).is_some(), "{acc}");
        }
        assert_eq!(display("Ctrl+Alt+W"), "Ctrl + Alt + W");
    }

    #[test]
    fn named_keys() {
        for (name, vk) in [
            ("Space", 0x20),
            ("Enter", 0x0D),
            ("Return", 0x0D),
            ("Tab", 0x09),
            ("Esc", 0x1B),
            ("Escape", 0x1B),
            ("Up", 0x26),
            ("Down", 0x28),
            ("Left", 0x25),
            ("Right", 0x27),
            ("Home", 0x24),
            ("End", 0x23),
            ("PageUp", 0x21),
            ("PageDown", 0x22),
            ("Insert", 0x2D),
            ("Delete", 0x2E),
            ("F1", 0x70),
        ] {
            assert_eq!(parse(&format!("Ctrl+{name}")).map(|x| x.1), Some(vk), "{name}");
        }
        assert_eq!(parse("Control+Option+Shift+Win+Meta+A").map(|x| x.0), Some(MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_WIN | MOD_NOREPEAT));
        assert_eq!(parse("CmdOrCtrl+B").map(|x| x.0), Some(MOD_CONTROL | MOD_NOREPEAT));
    }

    /// Проверяем регистрацию, конфликт, передачу нажатий и освобождение сочетания.
    #[test]
    fn thread_registers_reports_and_releases() {
        use std::time::{Duration, Instant};
        use windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW;
        // Между освобождением и повторной регистрацией клавишу может перехватить
        // другой запуск тестов на этом рабочем столе.
        let lock = std::fs::File::options().create(true).truncate(false).write(true)
            .open(std::env::temp_dir().join("wcw-hotkeys-test.lock")).unwrap();
        lock.lock().unwrap();
        let wait = |cond: &dyn Fn() -> bool| {
            let t = Instant::now();
            while !cond() {
                assert!(t.elapsed() < Duration::from_secs(5), "поток сочетаний не ответил");
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        let ctx = egui::Context::default();
        let (first, rare) = (13..=24).rev().find_map(|key| {
            let chord = format!("Ctrl+Alt+Shift+F{key}");
            let candidate = Hotkeys::spawn(ctx.clone(), vec![chord.clone(), "W".into()]);
            wait(&|| candidate.ok.lock().unwrap().len() == 2);
            let registered = candidate.ok.lock().unwrap()[0];
            registered.then_some((candidate, chord))
        }).expect("Windows не разрешила зарегистрировать ни одного тестового сочетания");
        assert_eq!(*first.ok.lock().unwrap(), [true, false], "без модификатора — неверно");
        // второй поток того же процесса занять то же сочетание не может — так видна «занятость другой программой»
        let second = Hotkeys::spawn(ctx.clone(), vec![rare.clone()]);
        wait(&|| second.ok.lock().unwrap().len() == 1);
        assert_eq!(*second.ok.lock().unwrap(), [false]);
        // нажатие (подделанное сообщение) приходит номером в списке
        let tid = *first.thread_id.lock().unwrap();
        unsafe { PostThreadMessageW(tid, WM_HOTKEY, 1, 0) };
        assert_eq!(first.rx.recv_timeout(Duration::from_secs(5)), Ok(0));
        // посторонние сообщения не мешают
        unsafe { PostThreadMessageW(tid, WM_APP + 1, 0, 0) };
        // новый список: прежнее сочетание освобождается
        first.update(vec![]);
        wait(&|| first.ok.lock().unwrap().is_empty());
        second.update(vec![rare.clone()]);
        wait(&|| *second.ok.lock().unwrap() == [true]);
        drop(first);
        drop(second);
        // после закрытия сочетание свободно снова
        let third = Hotkeys::spawn(ctx, vec![rare.clone()]);
        wait(&|| {
            let free = *third.ok.lock().unwrap() == [true];
            if !free {
                // закрытый поток мог ещё не успеть освободить — пробуем снова
                third.update(vec![rare.clone()]);
                std::thread::sleep(Duration::from_millis(20));
            }
            free
        });
    }
}
