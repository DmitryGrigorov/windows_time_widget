//! Два состояния виджета: «на рабочем столе» и «поверх приложений». У каждого свой вид (цвет, подложка,
//! прозрачность, масштаб, показывать ли вообще). Какое состояние сейчас — по уровню окна или, при
//! авто-переключении, по активному окну: открыт рабочий стол или приложение.
use crate::config::{AppConfig, Look};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Desktop,
    App,
}

/// Текущее состояние: при авто-переключении — по активному окну, без него «поверх приложений» = уровень «поверх всех».
pub fn current(cfg: &AppConfig, auto: State) -> State {
    if cfg.view.auto_switch {
        auto
    } else if cfg.window.level == "top" {
        State::App
    } else {
        State::Desktop
    }
}

pub fn look(cfg: &AppConfig, state: State) -> &Look {
    match state {
        State::Desktop => &cfg.contexts.desktop,
        State::App => &cfg.contexts.app,
    }
}

pub fn look_mut(cfg: &mut AppConfig, state: State) -> &mut Look {
    match state {
        State::Desktop => &mut cfg.contexts.desktop,
        State::App => &mut cfg.contexts.app,
    }
}

/// Настройки, по которым виджет рисуется сейчас: режим и уровень окна состояния, его цвет и подложка.
pub fn effective(cfg: &AppConfig, state: State) -> AppConfig {
    let mut out = cfg.clone();
    if cfg.view.auto_switch {
        match state {
            State::App => {
                if cfg.view.app_mode != "same" {
                    out.view.mode = cfg.view.app_mode.clone();
                }
                out.window.level = "top".into();
            }
            // на рабочем столе виджет не должен перекрывать окна, которые откроют потом
            State::Desktop => {
                if cfg.window.level == "top" {
                    out.window.level = "desktop".into();
                }
            }
        }
    }
    let l = look(cfg, state);
    if !l.seed_color.is_empty() {
        out.theme.seed_color = l.seed_color.clone();
    }
    if l.bg_opacity >= 0.0 {
        out.theme.bg_opacity = l.bg_opacity;
    }
    out
}

/// Сменить режим, который сейчас на экране (меню, горячая клавиша): при авто-переключении поверх приложений
/// это отдельный режим `appMode`.
pub fn set_mode(cfg: &mut AppConfig, state: State, mode: &str) {
    if cfg.view.auto_switch && state == State::App && cfg.view.app_mode != "same" {
        cfg.view.app_mode = mode.to_string();
    } else {
        cfg.view.mode = mode.to_string();
    }
}

/// Что означает активное окно: рабочий стол, приложение или «ничего не менять» (свои окна, панель задач,
/// переключатель Alt+Tab, меню «Пуск» — иначе виджет мигал бы при каждом клике по ним).
pub fn classify(class: &str, own_process: bool) -> Option<State> {
    if own_process || class.is_empty() {
        return None;
    }
    match class {
        "Progman" | "WorkerW" => Some(State::Desktop),
        "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "NotifyIconOverflowWindow" | "TopLevelWindowForOverflowXamlIsland" | "MultitaskingViewFrame" | "XamlExplorerHostIslandWindow" | "TaskSwitcherWnd" | "ForegroundStaging" | "Windows.UI.Core.CoreWindow" | "#32768" => None,
        _ => Some(State::App),
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn state_follows_level_or_active_window() {
        let mut cfg = AppConfig::default();
        cfg.window.level = "desktop".into();
        assert_eq!(current(&cfg, State::App), State::Desktop, "без авто-переключения активное окно не важно");
        cfg.window.level = "top".into();
        assert_eq!(current(&cfg, State::Desktop), State::App);
        cfg.view.auto_switch = true;
        assert_eq!(current(&cfg, State::Desktop), State::Desktop);
        assert_eq!(current(&cfg, State::App), State::App);
    }

    #[test]
    fn auto_switch_changes_mode_and_level() {
        let mut cfg = AppConfig::default();
        cfg.view.auto_switch = true;
        cfg.view.mode = "split".into();
        cfg.view.app_mode = "pill".into();
        cfg.window.level = "desktop".into();
        let app = effective(&cfg, State::App);
        assert_eq!((app.view.mode.as_str(), app.window.level.as_str()), ("pill", "top"));
        let desk = effective(&cfg, State::Desktop);
        assert_eq!((desk.view.mode.as_str(), desk.window.level.as_str()), ("split", "desktop"));
        cfg.view.app_mode = "same".into();
        assert_eq!(effective(&cfg, State::App).view.mode, "split");
        cfg.window.level = "top".into();
        assert_eq!(effective(&cfg, State::Desktop).window.level, "desktop", "на рабочем столе — не поверх окон");
        // без авто-переключения режим и уровень — как в настройках
        cfg.view.auto_switch = false;
        cfg.view.app_mode = "pill".into();
        let plain = effective(&cfg, State::App);
        assert_eq!((plain.view.mode.as_str(), plain.window.level.as_str()), ("split", "top"));
    }

    #[test]
    fn each_state_has_its_own_look() {
        let mut cfg = AppConfig::default();
        cfg.theme.seed_color = "#3F51B5".into();
        cfg.theme.bg_opacity = 55.0;
        cfg.contexts.app.seed_color = "#E91E63".into();
        cfg.contexts.app.bg_opacity = 90.0;
        let app = effective(&cfg, State::App);
        assert_eq!((app.theme.seed_color.as_str(), app.theme.bg_opacity), ("#E91E63", 90.0));
        // пустой цвет и -1 — «как в теме»
        let desk = effective(&cfg, State::Desktop);
        assert_eq!((desk.theme.seed_color.as_str(), desk.theme.bg_opacity), ("#3F51B5", 55.0));
        cfg.contexts.app.bg_opacity = 0.0;
        assert_eq!(effective(&cfg, State::App).theme.bg_opacity, 0.0, "0 % — своё значение, а не «как в теме»");
    }

    #[test]
    fn mode_change_goes_to_the_mode_on_screen() {
        let mut cfg = AppConfig::default();
        cfg.view.mode = "month".into();
        cfg.view.app_mode = "pill".into();
        set_mode(&mut cfg, State::App, "cards");
        assert_eq!((cfg.view.mode.as_str(), cfg.view.app_mode.as_str()), ("cards", "pill"), "без авто-переключения режим один");
        cfg.view.auto_switch = true;
        set_mode(&mut cfg, State::App, "agenda");
        assert_eq!((cfg.view.mode.as_str(), cfg.view.app_mode.as_str()), ("cards", "agenda"));
        set_mode(&mut cfg, State::Desktop, "split");
        assert_eq!((cfg.view.mode.as_str(), cfg.view.app_mode.as_str()), ("split", "agenda"));
        cfg.view.app_mode = "same".into();
        set_mode(&mut cfg, State::App, "free");
        assert_eq!((cfg.view.mode.as_str(), cfg.view.app_mode.as_str()), ("free", "same"));
    }

    #[test]
    fn active_window_meaning() {
        assert_eq!(classify("Progman", false), Some(State::Desktop));
        assert_eq!(classify("WorkerW", false), Some(State::Desktop));
        assert_eq!(classify("Chrome_WidgetWin_1", false), Some(State::App));
        assert_eq!(classify("Notepad", false), Some(State::App));
        assert_eq!(classify("Shell_TrayWnd", false), None, "панель задач состояние не меняет");
        assert_eq!(classify("XamlExplorerHostIslandWindow", false), None, "Alt+Tab состояние не меняет");
        assert_eq!(classify("Window Class", true), None, "свои окна (настройки, задачи) состояние не меняют");
        assert_eq!(classify("", false), None);
    }
}
