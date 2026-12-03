//! Напоминания о событиях со временем: за N минут до начала и в момент начала. Логика отделена от окна и часов:
//! «сейчас» передаётся параметром, сработавшие напоминания запоминаются, чтобы не повторяться.
use crate::agenda::{self, AgendaItem, Snapshot};
use chrono::{Duration, NaiveDateTime};
use std::collections::HashSet;

/// Карточка напоминания (рисуется окном уведомлений).
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// Уникальный ключ срабатывания: событие + за сколько минут
    pub key: String,
    pub title: String,
    pub start: NaiveDateTime,
    pub end: Option<NaiveDateTime>,
    /// За сколько минут сработало (0 — в момент начала, -1 — после «Отложить»)
    pub lead: i64,
    pub join: Option<(String, &'static str)>,
}

#[derive(Default)]
pub struct Reminders {
    fired: HashSet<String>,
    /// Отложенные карточки: когда показать снова
    snoozed: Vec<(NaiveDateTime, Card)>,
    /// Карточки на экране
    pub cards: Vec<Card>,
}

/// Сколько после начала события ещё уместно напомнить «началось».
const START_WINDOW_MIN: i64 = 2;

fn card(it: &AgendaItem, start: NaiveDateTime, lead: i64) -> Card {
    Card { key: format!("{}|{lead}", it.id), title: it.title.clone(), start, end: it.end, lead, join: it.join.clone() }
}

impl Reminders {
    /// Проверка раз в несколько секунд. Возвращает число новых карточек (для звука).
    /// `quiet` — «Не беспокоить»: сработавшие напоминания считаются показанными и потом не всплывают.
    pub fn check(&mut self, snap: &Snapshot, local_enabled: bool, now: NaiveDateTime, lead_minutes: i64, at_start: bool, quiet: bool) -> usize {
        let mut new = vec![];
        // сегодня и завтра: напоминание «за N минут» о событии сразу после полуночи приходит накануне
        for day in [now.date(), now.date() + Duration::days(1)] {
            for it in agenda::items_for_day(snap, local_enabled, true, day) {
                let Some(start) = it.start else { continue };
                if it.done || it.all_day {
                    continue;
                }
                if lead_minutes > 0 && now >= start - Duration::minutes(lead_minutes) && now < start {
                    new.push(card(&it, start, lead_minutes));
                }
                if at_start && now >= start && now < start + Duration::minutes(START_WINDOW_MIN) {
                    new.push(card(&it, start, 0));
                }
            }
        }
        // отложенные, чьё время пришло
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.snoozed).into_iter().partition(|(when, _)| *when <= now);
        self.snoozed = later;
        let mut added = 0;
        for c in new.into_iter().chain(due.into_iter().map(|(_, c)| Card { lead: -1, key: format!("{}|snooze|{}", c.key, now.and_utc().timestamp()), ..c })) {
            if self.fired.insert(c.key.clone()) && !quiet {
                // карточка «началось» заменяет карточку «через N минут» того же события
                let event = c.key.split('|').next().unwrap_or("").to_string();
                self.cards.retain(|x| x.key.split('|').next() != Some(event.as_str()));
                self.cards.push(c);
                added += 1;
            }
        }
        added
    }

    pub fn dismiss(&mut self, key: &str) {
        self.cards.retain(|c| c.key != key);
    }

    /// «Отложить»: убрать карточку и показать её снова через `minutes`.
    pub fn snooze(&mut self, key: &str, now: NaiveDateTime, minutes: i64) {
        if let Some(i) = self.cards.iter().position(|c| c.key == key) {
            let c = self.cards.remove(i);
            self.snoozed.push((now + Duration::minutes(minutes), c));
        }
    }

    pub fn dismiss_all(&mut self) {
        self.cards.clear();
    }
}

/// До какого момента «Не беспокоить»: `hour` — на час, `day` — до конца дня (местное время); иначе — выключить.
pub fn dnd_end(kind: &str, now: NaiveDateTime) -> Option<NaiveDateTime> {
    match kind {
        "hour" => Some(now + Duration::hours(1)),
        "day" => now.date().succ_opt().and_then(|d| d.and_hms_opt(0, 0, 0)),
        _ => None,
    }
}

/// Действует ли «Не беспокоить» (`until` и `now` — мс Unix).
pub fn is_dnd(until: i64, now: i64) -> bool {
    until > now
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;
    use crate::tasks::{self, Note};
    use chrono::NaiveDate;

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()
    }
    fn at(h: u32, m: u32, s: u32) -> NaiveDateTime {
        day().and_hms_opt(h, m, s).unwrap()
    }
    fn snap() -> Snapshot {
        let mut s = Snapshot::default();
        tasks::add(&mut s.notes, day(), Note { id: "a".into(), text: "Созвон".into(), time: Some("15:00".into()), end_time: Some("15:30".into()), description: Some("https://meet.google.com/abc-defg-hij".into()), ..Default::default() });
        tasks::add(&mut s.notes, day(), Note { id: "b".into(), text: "Без времени".into(), ..Default::default() });
        tasks::add(&mut s.notes, day(), Note { id: "c".into(), text: "Сделано".into(), time: Some("15:00".into()), done: true, ..Default::default() });
        tasks::add(&mut s.notes, day() + Duration::days(1), Note { id: "n".into(), text: "Ночное".into(), time: Some("00:05".into()), ..Default::default() });
        s
    }

    #[test]
    fn fires_before_and_at_start_once() {
        let s = snap();
        let mut r = Reminders::default();
        assert_eq!(r.check(&s, true, at(14, 49, 59), 10, true, false), 0, "ещё рано");
        assert_eq!(r.check(&s, true, at(14, 50, 0), 10, true, false), 1);
        assert_eq!((r.cards[0].title.as_str(), r.cards[0].lead), ("Созвон", 10));
        assert_eq!(r.cards[0].join.as_ref().unwrap().1, "Google Meet");
        assert_eq!(r.check(&s, true, at(14, 55, 0), 10, true, false), 0, "то же напоминание не повторяется");
        // в момент начала — новая карточка вместо прежней
        assert_eq!(r.check(&s, true, at(15, 0, 5), 10, true, false), 1);
        assert_eq!(r.cards.len(), 1);
        assert_eq!(r.cards[0].lead, 0);
        assert_eq!(r.check(&s, true, at(15, 1, 0), 10, true, false), 0);
    }

    #[test]
    fn skips_done_all_day_and_stale() {
        let s = snap();
        let mut r = Reminders::default();
        // программа запущена, когда событие давно идёт, — о начале не напоминаем
        assert_eq!(r.check(&s, true, at(15, 10, 0), 10, true, false), 0);
        // запуск за 3 минуты до начала: напоминание «скоро» всё равно приходит
        let mut r = Reminders::default();
        assert_eq!(r.check(&s, true, at(14, 57, 0), 10, false, false), 1);
        assert!(r.cards.iter().all(|c| c.title == "Созвон"), "выполненное и задачи без времени не напоминают");
        // выключено «за N минут» — только в момент начала
        let mut r = Reminders::default();
        assert_eq!(r.check(&s, true, at(14, 55, 0), 0, true, false), 0);
        assert_eq!(r.check(&s, true, at(15, 0, 0), 0, true, false), 1);
        // локальный планировщик выключен — напоминаний нет
        assert_eq!(Reminders::default().check(&s, false, at(14, 55, 0), 10, true, false), 0);
    }

    #[test]
    fn event_after_midnight_is_announced_the_evening_before() {
        let s = snap();
        let mut r = Reminders::default();
        assert_eq!(r.check(&s, true, at(23, 56, 0), 10, true, false), 1);
        assert_eq!(r.cards[0].title, "Ночное");
    }

    #[test]
    fn snooze_and_dismiss() {
        let s = snap();
        let mut r = Reminders::default();
        r.check(&s, true, at(14, 50, 0), 10, true, false);
        let key = r.cards[0].key.clone();
        r.snooze(&key, at(14, 50, 30), 5);
        assert!(r.cards.is_empty());
        assert_eq!(r.check(&s, true, at(14, 54, 0), 10, true, false), 0, "отложенное ещё ждёт");
        assert_eq!(r.check(&s, true, at(14, 55, 30), 10, true, false), 1);
        assert_eq!(r.cards[0].lead, -1);
        let key = r.cards[0].key.clone();
        r.dismiss(&key);
        assert!(r.cards.is_empty());
        assert_eq!(r.check(&s, true, at(14, 56, 0), 10, true, false), 0, "закрытое не возвращается");
    }

    #[test]
    fn do_not_disturb_swallows_reminders_for_good() {
        let s = snap();
        let mut r = Reminders::default();
        let at = |h: u32, m: u32| day().and_hms_opt(h, m, 0).unwrap();
        // за 10 минут до 15:00 — во время «Не беспокоить»: карточки нет
        assert_eq!(r.check(&s, true, at(14, 52), 10, true, true), 0);
        assert!(r.cards.is_empty());
        // режим выключили — пропущенное «за 10 минут» не всплывает, а «началось» приходит как обычно
        assert_eq!(r.check(&s, true, at(14, 55), 10, true, false), 0);
        assert_eq!(r.check(&s, true, at(15, 0), 10, true, false), 1);
        assert_eq!(r.cards[0].lead, 0);
    }

    #[test]
    fn do_not_disturb_periods() {
        let now = day().and_hms_opt(14, 20, 0).unwrap();
        assert_eq!(dnd_end("hour", now), Some(day().and_hms_opt(15, 20, 0).unwrap()));
        assert_eq!(dnd_end("day", now), Some(day().succ_opt().unwrap().and_hms_opt(0, 0, 0).unwrap()));
        assert_eq!(dnd_end("off", now), None);
        assert!(is_dnd(2_000, 1_000));
        assert!(!is_dnd(1_000, 1_000), "время вышло — напоминания снова приходят");
        assert!(!is_dnd(0, 1_000));
    }

    #[test]
    fn dismiss_all_clears_shown_cards_but_keeps_snoozed() {
        let mut r = Reminders::default();
        r.check(&snap(), true, at(14, 50, 0), 10, true, false);
        assert!(!r.cards.is_empty());
        let key = r.cards[0].key.clone();
        r.snooze(&key, at(14, 50, 0), 5);
        r.dismiss_all();
        assert!(r.cards.is_empty());
        assert_eq!(r.snoozed.len(), 1, "отложенное вернётся");
        r.snooze("нет такой", at(14, 50, 0), 5);
        assert_eq!(r.snoozed.len(), 1);
    }
}
