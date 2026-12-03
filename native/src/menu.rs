//! Меню правого клика (виджет, мини-бейдж, окна отдельных карточек): что в нём есть и что делает каждый пункт.
//! Отдельно от окна программы — чтобы тесты проверяли тот же код, что работает при клике: построение меню,
//! путь события (`route`) и изменение настроек (`apply`). Окна, вопросы и время программа делает сама по `Effect`.
use crate::config::{AppConfig, Look};
use crate::contexts::{self, State};
use crate::i18n::{t, tv};
use crate::platform::MenuEntry;
use crate::view_cards::Card;

/// Префиксы идентификаторов пунктов: `m:` — общие, `v:` — вид карточки, `s:` — масштаб, `r:` — сброс.
/// Обработчик событий меню пропускает в программу только их (пункты меню трея — отдельные, без префикса).
pub const PREFIXES: [&str; 4] = ["m:", "v:", "s:", "r:"];

/// Пункт этого меню? (иначе событие не дойдёт до `apply` — так было с «Видом» и «Масштабом» до 0.0.1)
pub fn is_menu_id(id: &str) -> bool {
    PREFIXES.iter().any(|p| id.starts_with(p))
}

/// Что программа показывает рядом с меню и от чего зависят пункты.
pub struct MenuState {
    /// Режим, который сейчас на экране (с учётом авто-переключения)
    pub mode: String,
    /// Текущее состояние виджета: на рабочем столе или поверх приложений
    pub state: State,
    /// «Не беспокоить» включено — до этого времени («15:20»)
    pub dnd_until: Option<String>,
    /// Доступна новая версия
    pub update: Option<String>,
}

/// Меню. `card` — правый клик по окну отдельной карточки: «Вид» и «Масштаб» — для неё.
pub fn build(cfg: &AppConfig, card: Option<Card>, st: &MenuState) -> Vec<MenuEntry> {
    use crate::card_menu::{card_title, reset_items, scale_items, view_items, CARDS};
    let w = &cfg.window;
    let vm = st.mode.as_str();
    let mode = |id: &str, label: &str| MenuEntry::Check(format!("m:mode:{id}"), t(label), vm == id);
    let mut list = match &st.update {
        Some(v) => vec![MenuEntry::Item("m:update".into(), tv("Доступна версия {v}", &[("v", v)])), MenuEntry::Sep],
        None => vec![],
    };
    // Группы — как в настройках: раскладка → вид и масштаб → поведение окна → таймер и уведомления → окна → сброс
    list.extend([
        MenuEntry::Label(t("Раскладка")),
        mode("month", "Часы + сетка месяца"),
        mode("split", "Split View"),
        mode("agenda", "Часы + повестка"),
        mode("cards", "Карточки в ряд"),
        mode("free", "Отдельные карточки"),
        mode("pill", "Мини-бейдж"),
        MenuEntry::Sep,
    ]);
    if vm == "pill" {
        list.extend([MenuEntry::Check("m:pill:vertical".into(), t("Мини-бейдж столбиком"), cfg.compact.vertical), MenuEntry::Sep]);
    }
    if vm != "pill" {
        list.extend(match card {
            Some(k) => vec![MenuEntry::Sub(t("Вид карточки"), view_items(cfg, k, vm)), MenuEntry::Sub(t("Масштаб карточки"), scale_items(cfg, k))],
            None => vec![
                MenuEntry::Sub(t("Вид карточек"), CARDS.into_iter().map(|k| MenuEntry::Sub(card_title(k), view_items(cfg, k, vm))).collect()),
                MenuEntry::Sub(t("Масштаб карточек"), CARDS.into_iter().map(|k| MenuEntry::Sub(card_title(k), scale_items(cfg, k))).collect()),
            ],
        });
        list.push(MenuEntry::Sep);
    }
    list.extend([
        MenuEntry::Check("m:top".into(), t("Поверх всех окон"), w.level == "top"),
        MenuEntry::Sub(
            t("Карточки поверх всех окон"),
            vec![
                MenuEntry::Check("m:ontop:all".into(), t("Поверх всех окон"), cfg.all_cards_on_top()),
                MenuEntry::Sep,
                MenuEntry::Check("m:ontop:clocks".into(), t("Часы"), cfg.card_on_top("clocks")),
                MenuEntry::Check("m:ontop:calendar".into(), t("Календарь"), cfg.card_on_top("calendar")),
                MenuEntry::Check("m:ontop:pomodoro".into(), "Pomodoro".into(), cfg.card_on_top("pomodoro")),
                MenuEntry::Check("m:ontop:checklist".into(), t("Чек-лист"), cfg.card_on_top("checklist")),
            ],
        ),
        MenuEntry::Check("m:lock".into(), t("Закрепить позицию"), w.locked),
        // включено — пункт сам говорит, как вернуть клики (флажок «Клики сквозь виджет» тут путал бы)
        if w.click_through { MenuEntry::Item("m:through".into(), t("Вернуть клики")) } else { MenuEntry::Check("m:through".into(), t("Клики сквозь виджет"), false) },
        MenuEntry::Check("m:handle".into(), t("Перетаскивать только за ручку"), w.drag_handle),
        MenuEntry::Sub(t("Призрак"), ghost_items(cfg)),
        MenuEntry::Sep,
        MenuEntry::Check("m:pomodoro".into(), "Pomodoro".into(), cfg.pomodoro.enabled),
        MenuEntry::Sub(
            match &st.dnd_until {
                Some(until) => tv("Не беспокоить — до {t}", &[("t", until)]),
                None => t("Не беспокоить"),
            },
            {
                let mut v = vec![MenuEntry::Item("m:dnd:hour".into(), t("На 1 час")), MenuEntry::Item("m:dnd:day".into(), t("До конца дня"))];
                if st.dnd_until.is_some() {
                    v.push(MenuEntry::Item("m:dnd:off".into(), t("Выключить")));
                }
                v
            },
        ),
        MenuEntry::Sep,
        MenuEntry::Item("m:calendar".into(), t("Календарь и заметки…")),
        MenuEntry::Item("m:settings".into(), t("Настройки…")),
        MenuEntry::Sep,
        MenuEntry::Sub(t("Сбросить"), reset_items(vm == "free", st.state == State::App)),
    ]);
    list
}

/// «Призрак»: когда виджет тусклый и насколько (те же варианты, что на вкладке «Тема»).
fn ghost_items(cfg: &AppConfig) -> Vec<MenuEntry> {
    let w = &cfg.window;
    let now = if w.ghost { w.ghost_when.as_str() } else { "off" };
    let mut v: Vec<MenuEntry> = [("off", "Выключен"), ("away", "Пока курсор в стороне"), ("hover", "Под курсором")]
        .into_iter()
        .map(|(id, label)| MenuEntry::Check(format!("m:ghost:when:{id}"), t(label), now == id))
        .collect();
    // оба режима одним пунктом: «клики сквозь» сами включают «Призрак» (config::WindowCfg::ghost_mode)
    v.push(MenuEntry::Sep);
    v.push(MenuEntry::Check("m:ghostthrough".into(), t("Призрак + клики сквозь"), w.click_through));
    if w.ghost || w.click_through {
        v.push(MenuEntry::Sep);
        v.push(MenuEntry::Label(t("Непрозрачность в тусклом состоянии")));
        for p in GHOST_OPACITY {
            v.push(MenuEntry::Check(format!("m:ghost:op:{p}"), format!("{p} %"), (w.ghost_opacity - p as f32).abs() < 0.5));
        }
    }
    v
}

const GHOST_OPACITY: [u32; 5] = [10, 20, 30, 50, 80];

/// Что программа делает сама после пункта меню.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Свернуть раскрытые бейджи (вид карточки поменялся)
    CollapseBadges,
    OpenCalendar,
    OpenSettings,
    OpenUpdate,
    /// «Не беспокоить»: hour | day | off — время берёт программа
    Dnd(&'static str),
    /// «Сбросить все настройки…» — сначала спросить
    ConfirmResetAll,
}

/// Выполнить пункт `id`: меняет настройки и возвращает, что ещё сделать программе. `None` — пункт неизвестен.
pub fn apply(cfg: &mut AppConfig, id: &str, state: State) -> Option<Vec<Effect>> {
    use Effect::*;
    let none = Some(vec![]);
    match id {
        "m:top" => cfg.window.level = if cfg.window.level == "top" { "desktop".into() } else { "top".into() },
        "m:lock" => cfg.window.locked = !cfg.window.locked,
        "m:through" | "m:ghostthrough" => cfg.window.click_through = !cfg.window.click_through,
        "m:handle" => cfg.window.drag_handle = !cfg.window.drag_handle,
        "m:pomodoro" => cfg.pomodoro.enabled = !cfg.pomodoro.enabled,
        "m:pill:vertical" => cfg.compact.vertical = !cfg.compact.vertical,
        "m:dnd:hour" => return Some(vec![Dnd("hour")]),
        "m:dnd:day" => return Some(vec![Dnd("day")]),
        "m:dnd:off" => return Some(vec![Dnd("off")]),
        "m:calendar" => return Some(vec![OpenCalendar]),
        "m:settings" => return Some(vec![OpenSettings]),
        "m:update" => return Some(vec![OpenUpdate]),
        "m:ontop:all" => {
            let all = cfg.all_cards_on_top();
            cfg.set_all_cards_on_top(!all);
        }
        "r:arrange" => cfg.card_windows.clear(),
        "r:cards" => {
            crate::card_menu::reset_cards_look(cfg);
            return Some(vec![CollapseBadges]);
        }
        "r:look" => {
            let l = contexts::look_mut(cfg, state);
            *l = Look { enabled: l.enabled, ..Default::default() };
        }
        "r:all" => return Some(vec![ConfirmResetAll]),
        _ => {
            if let Some(mode) = id.strip_prefix("m:mode:") {
                if !matches!(mode, "pill" | "agenda" | "month" | "split" | "cards" | "free") {
                    return None;
                }
                contexts::set_mode(cfg, state, mode);
            } else if let Some(when) = id.strip_prefix("m:ghost:when:") {
                match when {
                    "off" => cfg.window.ghost = false,
                    "away" | "hover" => {
                        cfg.window.ghost = true;
                        cfg.window.ghost_when = when.into();
                    }
                    _ => return None,
                }
            } else if let Some(p) = id.strip_prefix("m:ghost:op:") {
                match p.parse::<u32>() {
                    Ok(p) if GHOST_OPACITY.contains(&p) => cfg.window.ghost_opacity = p as f32,
                    _ => return None,
                }
            } else if let Some(key) = id.strip_prefix("m:ontop:") {
                if !crate::card_menu::CARDS.iter().any(|c| c.key() == key) {
                    return None;
                }
                cfg.toggle_card_on_top(key);
            } else if crate::card_menu::apply_view(cfg, id) {
                return Some(vec![CollapseBadges]);
            } else if !crate::card_menu::apply_scale(cfg, id) {
                return None;
            }
        }
    }
    none
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;
    use crate::card_menu::CARDS;

    const MODES: [&str; 6] = ["pill", "agenda", "month", "split", "cards", "free"];

    fn st(mode: &str) -> MenuState {
        MenuState { mode: mode.into(), state: State::Desktop, dnd_until: None, update: None }
    }

    /// Все пункты с действием: (id, флажок или нет, отмечен).
    fn items(list: &[MenuEntry]) -> Vec<(String, bool, bool)> {
        let mut out = vec![];
        for e in list {
            match e {
                MenuEntry::Item(id, _) => out.push((id.clone(), false, false)),
                MenuEntry::Check(id, _, on) => out.push((id.clone(), true, *on)),
                MenuEntry::Sub(_, sub) => out.extend(items(sub)),
                MenuEntry::Sep | MenuEntry::Label(_) => {}
            }
        }
        out
    }

    fn checked(cfg: &AppConfig, card: Option<Card>, mode: &str, id: &str) -> Option<bool> {
        items(&build(cfg, card, &st(mode))).into_iter().find(|(i, _, _)| i == id).map(|x| x.2)
    }

    /// Каждый пункт в каждой раскладке и у каждой карточки: событие проходит в программу и пункт обработан.
    /// Именно этого не хватало: «Вид», «Масштаб» и «Сбросить» терялись по дороге.
    #[test]
    fn every_item_reaches_the_program_and_is_handled() {
        let mut seen = std::collections::BTreeSet::new();
        for mode in MODES {
            for card in std::iter::once(None).chain(CARDS.map(Some)) {
                for (dnd, update) in [(None, None), (Some("15:20".to_string()), Some("9.9.9".to_string()))] {
                    let mut cfg = AppConfig::default();
                    cfg.view.mode = mode.into();
                    // флажки бейджа видны только у включённого бейджа — включаем, чтобы проверить и их
                    cfg.badges.clocks.on = true;
                    cfg.badges.calendar.on = true;
                    let state = MenuState { mode: mode.into(), state: State::Desktop, dnd_until: dnd, update };
                    for (id, _, _) in items(&build(&cfg, card, &state)) {
                        assert!(is_menu_id(&id), "{id}: событие не дойдёт до программы");
                        let mut c = cfg.clone();
                        assert!(apply(&mut c, &id, State::Desktop).is_some(), "{id}: пункт не обработан ({mode}, {card:?})");
                        seen.insert(id);
                    }
                }
            }
        }
        // меню действительно содержит все группы
        for must in ["m:mode:split", "v:clocks:full:list", "v:calendar:daylist", "v:clocks:opt:date", "s:pomodoro:150", "r:arrange", "r:cards", "r:look", "r:all", "m:update", "m:dnd:off", "m:ontop:all", "m:ghost:when:away", "m:pill:vertical", "m:ghostthrough"] {
            assert!(seen.contains(must), "в меню нет {must}");
        }
        assert!(!is_menu_id("quit") && !is_menu_id("settings"), "пункты меню трея идут своим путём");
        assert!(apply(&mut AppConfig::default(), "x:unknown", State::Desktop).is_none());
        assert!(apply(&mut AppConfig::default(), "m:mode:spiral", State::Desktop).is_none());
        assert!(apply(&mut AppConfig::default(), "m:ontop:radar", State::Desktop).is_none());
    }

    /// Флажки после клика переключаются; переключатели (раскладка, вид, масштаб) отмечают ровно выбранное.
    #[test]
    fn checks_flip_and_radios_select_exactly_one() {
        for mode in MODES {
            for card in std::iter::once(None).chain(CARDS.map(Some)) {
                let mut base = AppConfig::default();
                base.view.mode = mode.into();
                base.badges.clocks.on = true;
                base.badges.calendar.on = true;
                for (id, is_check, before) in items(&build(&base, card, &st(mode))) {
                    if !is_check {
                        continue;
                    }
                    let mut cfg = base.clone();
                    apply(&mut cfg, &id, State::Desktop);
                    // режим меняет раскладку — меню строим уже для неё
                    let mode_after = id.strip_prefix("m:mode:").unwrap_or(mode).to_string();
                    let after = checked(&cfg, card, &mode_after, &id);
                    let radio = id.starts_with("m:mode:") || id.starts_with("m:ghost:") || id.starts_with("s:") || (id.starts_with("v:") && !id.contains(":opt:") && !id.ends_with(":daylist"));
                    if radio {
                        assert_eq!(after, Some(true), "{id}: после выбора отмечен ({mode}, {card:?})");
                        // в своей группе отмечен только он
                        let group = id.rsplitn(2, ':').nth(1).unwrap().to_string();
                        let group = if id.starts_with("v:") { format!("v:{}:", id.split(':').nth(1).unwrap()) } else { group };
                        let others: Vec<_> = items(&build(&cfg, card, &st(&mode_after)))
                            .into_iter()
                            .filter(|(i, c, on)| *c && *on && i != &id && i.starts_with(&group) && !i.contains(":opt:") && !i.ends_with(":daylist") && !i.ends_with(":horizontal") && !i.ends_with(":vertical"))
                            .collect();
                        assert!(others.is_empty() || id.ends_with(":horizontal") || id.ends_with(":vertical"), "{id}: в группе отмечены ещё {others:?}");
                    } else if id == "m:through" {
                        // включённые «клики сквозь» — уже не флажок, а пункт «Вернуть клики»
                        assert!(cfg.window.click_through && items(&build(&cfg, card, &st(&mode_after))).iter().any(|(i, c, _)| i == "m:through" && !*c));
                    } else {
                        assert_eq!(after, Some(!before), "{id}: флажок не переключился ({mode}, {card:?})");
                    }
                }
            }
        }
    }

    #[test]
    fn each_item_does_what_it_says() {
        let d = State::Desktop;
        let mut c = AppConfig::default();
        c.window.level = "desktop".into();
        // раскладка
        apply(&mut c, "m:mode:split", d);
        assert_eq!(c.view.mode, "split");
        // авто-переключение поверх приложений — меняется режим поверх приложений, а не рабочего стола
        c.view.auto_switch = true;
        c.view.app_mode = "pill".into();
        apply(&mut c, "m:mode:cards", State::App);
        assert_eq!((c.view.mode.as_str(), c.view.app_mode.as_str()), ("split", "cards"));
        c.view.auto_switch = false;
        // окно
        apply(&mut c, "m:top", d);
        assert_eq!(c.window.level, "top");
        apply(&mut c, "m:top", d);
        assert_eq!(c.window.level, "desktop");
        apply(&mut c, "m:lock", d);
        apply(&mut c, "m:through", d);
        apply(&mut c, "m:handle", d);
        assert!(c.window.locked && c.window.click_through && !c.window.drag_handle);
        apply(&mut c, "m:pomodoro", d);
        assert!(c.pomodoro.enabled);
        apply(&mut c, "m:pill:vertical", d);
        assert!(c.compact.vertical);
        // «Призрак»
        apply(&mut c, "m:ghost:when:hover", d);
        assert!(c.window.ghost && c.window.ghost_when == "hover");
        apply(&mut c, "m:ghost:op:50", d);
        assert_eq!(c.window.ghost_opacity, 50.0);
        apply(&mut c, "m:ghost:when:off", d);
        assert!(!c.window.ghost);
        c.window.click_through = false;
        apply(&mut c, "m:ghostthrough", d);
        assert_eq!(c.window.ghost_mode(), Some("always"), "клики сквозь — всегда прозрачный");
        apply(&mut c, "m:ghostthrough", d);
        assert_eq!(c.window.ghost_mode(), None);
        assert!(apply(&mut c, "m:ghost:op:3", d).is_none() && apply(&mut c, "m:ghost:when:never", d).is_none());
        // карточки поверх всех окон
        apply(&mut c, "m:ontop:all", d);
        assert!(c.all_cards_on_top());
        apply(&mut c, "m:ontop:calendar", d);
        assert!(!c.card_on_top("calendar") && c.card_on_top("clocks"));
        // вид и масштаб
        assert_eq!(apply(&mut c, "v:clocks:full:list", d), Some(vec![Effect::CollapseBadges]));
        assert_eq!(c.view.free_clocks, "list");
        apply(&mut c, "v:pomodoro:vertical", d);
        assert!(c.badges.pomodoro.on && c.badges.pomodoro.vertical);
        apply(&mut c, "s:clocks:130", d);
        assert_eq!(c.card_scale.clocks, 130.0);
        // окна и «Не беспокоить» — делает программа
        assert_eq!(apply(&mut c, "m:calendar", d), Some(vec![Effect::OpenCalendar]));
        assert_eq!(apply(&mut c, "m:settings", d), Some(vec![Effect::OpenSettings]));
        assert_eq!(apply(&mut c, "m:update", d), Some(vec![Effect::OpenUpdate]));
        assert_eq!(apply(&mut c, "m:dnd:day", d), Some(vec![Effect::Dnd("day")]));
        // сброс
        c.card_windows.insert("clocks".into(), crate::config::CardPos { x: Some(10.0), y: Some(10.0) });
        apply(&mut c, "r:arrange", d);
        assert!(c.card_windows.is_empty());
        apply(&mut c, "r:cards", d);
        assert_eq!((c.card_scale, c.badges.pomodoro.on, c.view.free_clocks.as_str()), (Default::default(), false, "cards"));
        c.contexts.app = Look { enabled: false, seed_color: "#E91E63".into(), bg_opacity: 10.0, opacity: 50.0, scale: 150.0 };
        apply(&mut c, "r:look", State::App);
        assert_eq!(c.contexts.app, Look { enabled: false, ..Default::default() }, "вид сброшен, показ виджета — как был");
        let before = c.clone();
        assert_eq!(apply(&mut c, "r:all", d), Some(vec![Effect::ConfirmResetAll]));
        assert_eq!(c, before, "без подтверждения ничего не сбрасывается");
    }

    #[test]
    fn menu_follows_the_layout_and_state() {
        let cfg = AppConfig::default();
        // у мини-бейджа нет вида и масштаба карточек
        let ids = |mode: &str, card| items(&build(&cfg, card, &st(mode))).into_iter().map(|x| x.0).collect::<Vec<_>>();
        assert!(!ids("pill", None).iter().any(|i| i.starts_with("v:") || i.starts_with("s:")));
        // у окна карточки — только её вид и масштаб
        let card = ids("free", Some(Card::Pomodoro));
        assert!(card.iter().any(|i| i.starts_with("v:pomodoro")) && !card.iter().any(|i| i.starts_with("v:clocks") || i.starts_with("s:clocks")));
        // «Расставить карточки заново» — только в режиме отдельных карточек
        assert!(ids("free", None).contains(&"r:arrange".to_string()) && !ids("month", None).contains(&"r:arrange".to_string()));
        // отмечена текущая раскладка
        assert_eq!(checked(&cfg, None, "split", "m:mode:split"), Some(true));
        assert_eq!(checked(&cfg, None, "split", "m:mode:month"), Some(false));
        // пункт новой версии и «Выключить» у «Не беспокоить» — только когда нужны
        assert!(!ids("month", None).contains(&"m:update".to_string()) && !ids("month", None).contains(&"m:dnd:off".to_string()));
    }
}
