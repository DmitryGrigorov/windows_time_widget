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

/// «Ctrl+Alt+W» → (модификаторы, код клавиши). Без модификатора или с неизвестной клавишей — None.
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
                        } else if let Some(n) = k.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=24).contains(n)) {
                            0x70 + n - 1
                        } else {
                            return None;
                        }
                    }
                });
            }
        }
    }
    // одна клавиша без модификатора перехватывала бы обычный ввод во всех программах
    (mods != 0).then_some(())?;
    Some((mods | MOD_NOREPEAT, key?))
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
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG};
        let (tx, rx) = channel();
        let thread_id = Arc::new(Mutex::new(0u32));
        let shared = Arc::new(Mutex::new(list));
        let ok = Arc::new(Mutex::new(vec![]));
        let (tid, sh, okc) = (thread_id.clone(), shared.clone(), ok.clone());
        std::thread::spawn(move || unsafe {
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
                let mut msg: MSG = std::mem::zeroed();
                // до команды «список изменился» (WM_APP) обрабатываем нажатия
                loop {
                    if GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) <= 0 {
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
        use windows_sys::Win32::UI::WindowsAndMessaging::PostThreadMessageW;
        *self.list.lock().unwrap() = list;
        let tid = *self.thread_id.lock().unwrap();
        if tid != 0 {
            unsafe {
                PostThreadMessageW(tid, WM_APP, 0, 0);
            }
        }
    }
}

#[cfg(test)]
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
        assert_eq!(parse("Ctrl+Alt"), None, "нет клавиши");
        assert_eq!(parse("Ctrl+A+B"), None, "две клавиши");
        assert_eq!(parse("Ctrl+F25"), None);
        assert_eq!(parse("Ctrl+Ю"), None);
        assert_eq!(parse("Ctrl++"), None);
    }
}
