//! Проверка новой версии: только уведомление, ничего не скачивается и не устанавливается. Раз в шесть часов
//! спрашивается последний выпуск на GitHub и сравнивается с версией программы. Телеметрии нет.
use std::sync::{Arc, Mutex};
use std::time::Duration;

const API: &str = "https://api.github.com/repos/DmitryGrigorov/windows_time_widget/releases/latest";
pub const RELEASES: &str = "https://github.com/DmitryGrigorov/windows_time_widget/releases";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub checking: bool,
    /// Последняя версия на GitHub ('' — ещё не проверяли)
    pub latest: String,
    pub newer: bool,
    pub url: String,
    pub error: String,
}

/// Числа версии: «v2.0.0-alpha.3» → [2, 0, 0] (метка предварительного выпуска не учитывается).
fn parse(v: &str) -> Vec<u32> {
    v.trim().trim_start_matches(['v', 'V']).split(['-', '+']).next().unwrap_or("").split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    let (a, b) = (parse(latest), parse(current));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

/// Ответ GitHub → (версия, ссылка на страницу выпуска). Ссылка принимается только на github.com.
pub fn parse_release(json: &str) -> Result<(String, String), String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let tag = v.get("tag_name").and_then(|t| t.as_str()).filter(|t| !t.is_empty()).ok_or("в ответе нет версии")?;
    let url = v.get("html_url").and_then(|u| u.as_str()).filter(|u| u.starts_with("https://github.com/")).unwrap_or(RELEASES);
    Ok((tag.trim_start_matches(['v', 'V']).to_string(), url.to_string()))
}

fn check(state: &Arc<Mutex<State>>, ctx: &egui::Context) {
    state.lock().unwrap().checking = true;
    ctx.request_repaint();
    let result = crate::calsync::fetch(API).and_then(|text| parse_release(&text));
    let mut s = state.lock().unwrap();
    s.checking = false;
    match result {
        Ok((latest, url)) => {
            s.newer = is_newer(&latest, env!("CARGO_PKG_VERSION"));
            s.latest = latest;
            s.url = url;
            s.error.clear();
        }
        Err(e) => s.error = e,
    }
    drop(s);
    ctx.request_repaint();
}

/// Фоновая проверка: через минуту после запуска и затем раз в шесть часов.
pub fn spawn(ctx: egui::Context, state: Arc<Mutex<State>>) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(60));
        loop {
            check(&state, &ctx);
            std::thread::sleep(Duration::from_secs(6 * 3600));
        }
    });
}

/// Проверить сейчас (кнопка в настройках).
pub fn check_now(ctx: egui::Context, state: Arc<Mutex<State>>) {
    std::thread::spawn(move || check(&state, &ctx));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison() {
        assert!(is_newer("2.0.1", "2.0.0"));
        assert!(is_newer("v2.1", "2.0.9"));
        assert!(is_newer("10.0.0", "9.9.9"));
        assert!(!is_newer("2.0.0", "2.0.0"));
        assert!(!is_newer("1.1.4", "2.0.0-alpha.3"), "старая версия на GitHub не предлагается");
        assert!(!is_newer("2.0.0", "2.0.0-alpha.3"), "метка предварительного выпуска не учитывается");
        assert!(!is_newer("мусор", "1.0.0"));
        assert!(is_newer("2.0.0.1", "2.0.0"));
    }

    #[test]
    fn release_answer() {
        assert_eq!(parse_release(r#"{"tag_name":"v2.1.0","html_url":"https://github.com/DmitryGrigorov/windows_time_widget/releases/tag/v2.1.0"}"#).unwrap(), ("2.1.0".into(), "https://github.com/DmitryGrigorov/windows_time_widget/releases/tag/v2.1.0".into()));
        // чужая ссылка заменяется на страницу выпусков
        assert_eq!(parse_release(r#"{"tag_name":"2.1.0","html_url":"https://evil.example/x"}"#).unwrap().1, RELEASES);
        assert!(parse_release(r#"{"message":"Not Found"}"#).is_err());
        assert!(parse_release("не json").is_err());
    }
}
