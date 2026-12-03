//! Меню правого клика у карточек: «Вид карточки» (полный вид или бейдж, вариант полного вида, что показывать в
//! бейдже) и «Сбросить». Перенос `viewItems` / `resetItems` из `main/card-menu.ts`. Пункты — данные, действия —
//! по id: так меню проверяется тестами без настоящего окна.
use crate::config::{AppConfig, CardsOnTop};
use crate::i18n::t;
use crate::platform::MenuEntry;
use crate::view_cards::Card;

pub const CARDS: [Card; 4] = [Card::Clocks, Card::Calendar, Card::Pomodoro, Card::Checklist];

/// Название карточки для меню.
pub fn card_title(card: Card) -> String {
    match card {
        Card::Clocks => t("Часы"),
        Card::Calendar => t("Календарь"),
        Card::Pomodoro => "Pomodoro".into(),
        Card::Checklist => t("Чек-лист"),
    }
}

fn card_of(key: &str) -> Option<Card> {
    CARDS.into_iter().find(|c| c.key() == key)
}

/// Варианты полного вида: (значение, подпись). Пусто — вариант один («Полная»).
fn variants(cfg: &AppConfig, card: Card, mode: &str) -> Vec<(&'static str, &'static str, bool)> {
    let v = &cfg.view;
    match card {
        // в «Карточках в ряд» часы всегда списком, в мини-бейдже карточек нет
        Card::Clocks if !matches!(mode, "cards" | "pill") => vec![("cards", "Крупные карточки", v.free_clocks != "list"), ("list", "Компактный список", v.free_clocks == "list")],
        Card::Pomodoro if mode != "pill" => vec![("full", "Полная карточка", v.free_pomodoro != "simple"), ("simple", "Простое кольцо", v.free_pomodoro == "simple")],
        Card::Calendar if mode == "free" || mode == "cards" => vec![("month", "Сетка месяца", v.cards_calendar != "agenda"), ("agenda", "Повестка", v.cards_calendar == "agenda")],
        _ => vec![],
    }
}

/// Флажки бейджа: (поле, подпись, значение).
fn badge_options(cfg: &AppConfig, card: Card) -> Vec<(&'static str, &'static str, bool)> {
    let b = &cfg.badges;
    match card {
        Card::Clocks => vec![("seconds", "Секунды", b.clocks.seconds), ("city", "Название города", b.clocks.city), ("date", "Дата", b.clocks.date), ("weekday", "День недели", b.clocks.weekday), ("month", "Месяц", b.clocks.month)],
        Card::Calendar => vec![("weekday", "День недели", b.calendar.weekday), ("month", "Месяц", b.calendar.month), ("year", "Год", b.calendar.year), ("dot", "Точка «есть дела сегодня»", b.calendar.dot)],
        _ => vec![],
    }
}

fn badge(cfg: &AppConfig, card: Card) -> (bool, bool) {
    crate::view_cards::badge_state(cfg, card)
}

/// «Вид карточки»: полный вид (и его вариант) или бейдж; ориентация бейджа; что показывать в бейдже.
pub fn view_items(cfg: &AppConfig, card: Card, mode: &str) -> Vec<MenuEntry> {
    let k = card.key();
    let (on, vertical) = badge(cfg, card);
    let mut items = vec![];
    let vars = variants(cfg, card, mode);
    if vars.is_empty() {
        items.push(MenuEntry::Check(format!("v:{k}:full:"), t("Полная"), !on));
    }
    for (value, label, checked) in vars {
        items.push(MenuEntry::Check(format!("v:{k}:full:{value}"), t(label), !on && checked));
    }
    // список дел под сеткой месяца
    if card == Card::Calendar && cfg.view.cards_calendar != "agenda" && mode != "cards" {
        items.push(MenuEntry::Check(format!("v:{k}:daylist"), t("Список дел под календарём"), cfg.calendar.show_day_list));
    }
    items.push(MenuEntry::Check(format!("v:{k}:badge"), t("Бейдж"), on));
    items.push(MenuEntry::Sep);
    items.push(MenuEntry::Check(format!("v:{k}:horizontal"), t("Бейдж горизонтальный"), on && !vertical));
    items.push(MenuEntry::Check(format!("v:{k}:vertical"), t("Бейдж вертикальный"), on && vertical));
    let opts = badge_options(cfg, card);
    if on && !opts.is_empty() {
        items.push(MenuEntry::Sep);
        items.push(MenuEntry::Label(t("В бейдже показывать")));
        for (key, label, value) in opts {
            items.push(MenuEntry::Check(format!("v:{k}:opt:{key}"), t(label), value));
        }
    }
    items
}

/// Пункт «Вид карточки» выбран. Возвращает true, если id из этого меню.
pub fn apply_view(cfg: &mut AppConfig, id: &str) -> bool {
    let Some(rest) = id.strip_prefix("v:") else { return false };
    let mut parts = rest.splitn(3, ':');
    let (Some(card), Some(what)) = (parts.next().and_then(card_of), parts.next()) else { return false };
    let arg = parts.next().unwrap_or("");
    if what == "daylist" {
        cfg.calendar.show_day_list = !cfg.calendar.show_day_list;
        return true;
    }
    let b = &mut cfg.badges;
    let (on, vertical): (&mut bool, &mut bool) = match card {
        Card::Clocks => (&mut b.clocks.on, &mut b.clocks.vertical),
        Card::Calendar => (&mut b.calendar.on, &mut b.calendar.vertical),
        Card::Pomodoro => (&mut b.pomodoro.on, &mut b.pomodoro.vertical),
        Card::Checklist => (&mut b.checklist.on, &mut b.checklist.vertical),
    };
    match what {
        "full" => {
            *on = false;
            let v = &mut cfg.view;
            match (card, arg) {
                (Card::Clocks, "cards" | "list") => v.free_clocks = arg.into(),
                (Card::Pomodoro, "full" | "simple") => v.free_pomodoro = arg.into(),
                (Card::Calendar, "month" | "agenda") => v.cards_calendar = arg.into(),
                _ => {}
            }
        }
        "badge" => *on = true,
        // ориентацию выбирают у бейджа: выбор включает бейдж
        "horizontal" => (*on, *vertical) = (true, false),
        "vertical" => (*on, *vertical) = (true, true),
        "opt" => match (card, arg) {
            (Card::Clocks, "seconds") => b.clocks.seconds = !b.clocks.seconds,
            (Card::Clocks, "city") => b.clocks.city = !b.clocks.city,
            (Card::Clocks, "date") => b.clocks.date = !b.clocks.date,
            (Card::Clocks, "weekday") => b.clocks.weekday = !b.clocks.weekday,
            (Card::Clocks, "month") => b.clocks.month = !b.clocks.month,
            (Card::Calendar, "weekday") => b.calendar.weekday = !b.calendar.weekday,
            (Card::Calendar, "month") => b.calendar.month = !b.calendar.month,
            (Card::Calendar, "year") => b.calendar.year = !b.calendar.year,
            (Card::Calendar, "dot") => b.calendar.dot = !b.calendar.dot,
            _ => {}
        },
        _ => return false,
    }
    true
}

pub const SCALES: [u32; 7] = [75, 90, 100, 115, 130, 150, 175];

/// «Масштаб карточки»: проценты, текущий отмечен.
pub fn scale_items(cfg: &AppConfig, card: Card) -> Vec<MenuEntry> {
    let cur = cfg.card_scale.get(card.key()).round() as u32;
    SCALES.iter().map(|&p| MenuEntry::Check(format!("s:{}:{p}", card.key()), format!("{p} %"), cur == p)).collect()
}

/// Пункт «Масштаб карточки» выбран. Возвращает true, если id из этого меню.
pub fn apply_scale(cfg: &mut AppConfig, id: &str) -> bool {
    let Some(rest) = id.strip_prefix("s:") else { return false };
    let Some((key, pct)) = rest.split_once(':') else { return false };
    let (Some(card), Ok(pct)) = (card_of(key), pct.parse::<f32>()) else { return false };
    cfg.card_scale.set(card.key(), pct);
    true
}

/// «Сбросить»: расстановка карточек, вид карточек, вид текущего состояния и все настройки.
pub fn reset_items(free: bool, app_state: bool) -> Vec<MenuEntry> {
    let mut items = vec![];
    if free {
        items.push(MenuEntry::Item("r:arrange".into(), t("Расставить карточки заново")));
    }
    items.push(MenuEntry::Item("r:cards".into(), t("Вид карточек — как в начале")));
    items.push(MenuEntry::Item("r:look".into(), if app_state { t("Размер, цвет и фон поверх приложений") } else { t("Размер, цвет и фон на рабочем столе") }));
    items.push(MenuEntry::Sep);
    items.push(MenuEntry::Item("r:all".into(), t("Сбросить все настройки…")));
    items
}

/// Вид карточек по умолчанию: без бейджей, полные карточки, ни одна не закреплена поверх окон.
pub fn reset_cards_look(cfg: &mut AppConfig) {
    let d = AppConfig::default();
    cfg.badges = d.badges;
    cfg.cards_on_top = CardsOnTop::default();
    cfg.card_scale = Default::default();
    cfg.view.free_clocks = d.view.free_clocks;
    cfg.view.free_pomodoro = d.view.free_pomodoro;
    cfg.view.cards_calendar = d.view.cards_calendar;
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    fn ids(items: &[MenuEntry]) -> Vec<String> {
        items
            .iter()
            .filter_map(|e| match e {
                MenuEntry::Item(id, _) | MenuEntry::Check(id, _, _) => Some(id.clone()),
                _ => None,
            })
            .collect()
    }

    fn checked(items: &[MenuEntry]) -> Vec<String> {
        items.iter().filter_map(|e| if let MenuEntry::Check(id, _, true) = e { Some(id.clone()) } else { None }).collect()
    }

    #[test]
    fn view_variants_depend_on_the_layout() {
        let cfg = AppConfig::default();
        assert!(ids(&view_items(&cfg, Card::Clocks, "free")).contains(&"v:clocks:full:list".to_string()));
        assert!(ids(&view_items(&cfg, Card::Clocks, "cards")).contains(&"v:clocks:full:".to_string()), "в «Карточках в ряд» вариант один — список");
        assert!(ids(&view_items(&cfg, Card::Calendar, "cards")).contains(&"v:calendar:full:agenda".to_string()));
        assert!(ids(&view_items(&cfg, Card::Pomodoro, "free")).contains(&"v:pomodoro:full:simple".to_string()));
        assert_eq!(checked(&view_items(&cfg, Card::Pomodoro, "free")), vec!["v:pomodoro:full:full"]);
    }

    #[test]
    fn choosing_a_view_switches_badge_and_variant() {
        let mut cfg = AppConfig::default();
        assert!(apply_view(&mut cfg, "v:clocks:vertical"));
        assert!(cfg.badges.clocks.on && cfg.badges.clocks.vertical, "ориентация включает бейдж");
        // флажки бейджа видны только у включённого бейджа
        assert!(ids(&view_items(&cfg, Card::Clocks, "free")).contains(&"v:clocks:opt:seconds".to_string()));
        assert!(apply_view(&mut cfg, "v:clocks:opt:seconds"));
        assert!(cfg.badges.clocks.seconds);
        assert!(apply_view(&mut cfg, "v:clocks:full:list"));
        assert!(!cfg.badges.clocks.on);
        assert_eq!(cfg.view.free_clocks, "list");
        assert!(!ids(&view_items(&cfg, Card::Clocks, "free")).contains(&"v:clocks:opt:seconds".to_string()));
        assert!(apply_view(&mut cfg, "v:calendar:full:agenda"));
        assert_eq!(cfg.view.cards_calendar, "agenda");
        assert!(apply_view(&mut cfg, "v:pomodoro:full:simple"));
        assert_eq!(cfg.view.free_pomodoro, "simple");
        // чужие и испорченные id не трогают настройки
        let before = cfg.clone();
        assert!(!apply_view(&mut cfg, "m:lock"));
        assert!(!apply_view(&mut cfg, "v:radar:badge"));
        assert!(apply_view(&mut cfg, "v:clocks:full:spiral"), "неизвестный вариант — просто полный вид");
        assert_eq!(cfg.view.free_clocks, before.view.free_clocks);
    }

    #[test]
    fn reset_cards_look_restores_defaults_but_keeps_the_rest() {
        let mut cfg = AppConfig::default();
        cfg.badges.calendar.on = true;
        cfg.cards_on_top.clocks = true;
        cfg.view.free_clocks = "list".into();
        cfg.view.mode = "free".into();
        cfg.theme.seed_color = "#E91E63".into();
        reset_cards_look(&mut cfg);
        let d = AppConfig::default();
        assert_eq!((cfg.badges.clone(), cfg.cards_on_top, cfg.view.free_clocks.clone()), (d.badges, CardsOnTop::default(), d.view.free_clocks));
        assert_eq!((cfg.view.mode.as_str(), cfg.theme.seed_color.as_str()), ("free", "#E91E63"));
        assert_eq!(ids(&reset_items(true, false))[0], "r:arrange");
        assert!(!ids(&reset_items(false, true)).contains(&"r:arrange".to_string()));
    }

    #[test]
    fn day_list_and_clock_date_options() {
        let mut cfg = AppConfig::default();
        assert!(ids(&view_items(&cfg, Card::Calendar, "free")).contains(&"v:calendar:daylist".to_string()));
        assert!(!ids(&view_items(&cfg, Card::Calendar, "cards")).contains(&"v:calendar:daylist".to_string()), "в «Карточках в ряд» под сеткой списка нет");
        assert!(apply_view(&mut cfg, "v:calendar:daylist"));
        assert!(!cfg.calendar.show_day_list);
        assert!(apply_view(&mut cfg, "v:clocks:badge"));
        for opt in ["date", "weekday", "month"] {
            assert!(apply_view(&mut cfg, &format!("v:clocks:opt:{opt}")));
        }
        let b = &cfg.badges.clocks;
        assert!(b.date && b.weekday && b.month);
    }

    #[test]
    fn card_scale_and_variants_in_every_layout() {
        let mut cfg = AppConfig::default();
        // вид часов и Pomodoro — и в Split View
        assert!(ids(&view_items(&cfg, Card::Clocks, "split")).contains(&"v:clocks:full:list".to_string()));
        assert!(ids(&view_items(&cfg, Card::Pomodoro, "month")).contains(&"v:pomodoro:full:simple".to_string()));
        assert!(!ids(&view_items(&cfg, Card::Clocks, "cards")).contains(&"v:clocks:full:list".to_string()), "в ряду часы всегда списком");
        // масштаб каждой карточки отдельно
        assert_eq!(checked(&scale_items(&cfg, Card::Clocks)), vec!["s:clocks:100"]);
        assert!(apply_scale(&mut cfg, "s:calendar:130"));
        assert_eq!((cfg.card_scale.calendar, cfg.card_scale.clocks), (130.0, 100.0));
        assert!(apply_scale(&mut cfg, "s:clocks:999"));
        assert_eq!(cfg.card_scale.clocks, 200.0, "не больше 200 %");
        assert!(!apply_scale(&mut cfg, "s:radar:100") && !apply_scale(&mut cfg, "m:lock") && !apply_scale(&mut cfg, "s:calendar"));
        reset_cards_look(&mut cfg);
        assert_eq!(cfg.card_scale, crate::config::CardScale::default());
    }

    #[test]
    fn unknown_view_commands_are_ignored() {
        let mut cfg = AppConfig::default();
        let before = cfg.to_json();
        assert!(!apply_view(&mut cfg, "v:clocks:нет"), "неизвестное действие");
        assert!(!apply_view(&mut cfg, "v:нет:badge"), "неизвестная карточка");
        assert!(!apply_view(&mut cfg, "v:clocks"), "без действия");
        assert!(!apply_view(&mut cfg, "x:clocks:badge"), "чужой префикс");
        assert_eq!(cfg.to_json(), before);
        // неизвестная опция бейджа ничего не меняет
        apply_view(&mut cfg, "v:pomodoro:opt:seconds");
        apply_view(&mut cfg, "v:checklist:full:cards");
        let mut expected = AppConfig::default();
        expected.badges.checklist.on = false;
        assert_eq!(cfg.badges.pomodoro, expected.badges.pomodoro);
        assert_eq!((cfg.view.free_clocks.as_str(), cfg.badges.checklist.on), (expected.view.free_clocks.as_str(), false));
    }

    #[test]
    fn calendar_badge_options_flip() {
        let mut cfg = AppConfig::default();
        let b = cfg.badges.calendar.clone();
        for opt in ["weekday", "month", "year", "dot"] {
            assert!(apply_view(&mut cfg, &format!("v:calendar:opt:{opt}")));
        }
        let c = &cfg.badges.calendar;
        assert_eq!((c.weekday, c.month, c.year, c.dot), (!b.weekday, !b.month, !b.year, !b.dot));
    }
}
