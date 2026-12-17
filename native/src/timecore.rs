//! Расчёт времени по зонам IANA (база chrono-tz встроена в программу; переходы на летнее время — из неё).
//! Перенос `renderer/src/lib/time.ts`: те же функции и те же правила, проверены тестами внизу файла.
use crate::i18n::{fill, translate};
use chrono::{DateTime, Datelike, Offset, TimeZone, Timelike, Utc};
use chrono_tz::Tz;

/// Пояс системы (Windows) в виде идентификатора IANA.
pub fn system_zone() -> String {
    static Z: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    Z.get_or_init(|| zone_or_utc(iana_time_zone::get_timezone().ok())).clone()
}

/// Пояс, который сообщила система, или UTC, если его нет или он неизвестен.
fn zone_or_utc(found: Option<String>) -> String {
    found.filter(|z| is_valid_zone(z)).unwrap_or_else(|| "UTC".into())
}

pub fn is_valid_zone(tz: &str) -> bool {
    tz.parse::<Tz>().is_ok()
}

fn zone(tz: &str) -> Tz {
    tz.parse::<Tz>().unwrap_or(chrono_tz::UTC)
}

/// Календарные компоненты момента в зоне.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parts {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    /// 0 — понедельник … 6 — воскресенье
    pub weekday: u32,
    /// Номер дня от начала эры — чтобы сравнивать даты в разных зонах
    pub day_index: i32,
}

pub fn zone_parts(now: DateTime<Utc>, tz: &str) -> Parts {
    let d = now.with_timezone(&zone(tz));
    Parts {
        year: d.year(),
        month: d.month(),
        day: d.day(),
        hour: d.hour(),
        minute: d.minute(),
        second: d.second(),
        weekday: d.weekday().num_days_from_monday(),
        day_index: d.num_days_from_ce(),
    }
}

/// Смещение зоны от UTC в минутах на момент `now` (учитывает летнее время).
pub fn offset_minutes(now: DateTime<Utc>, tz: &str) -> i32 {
    zone(tz).offset_from_utc_datetime(&now.naive_utc()).fix().local_minus_utc() / 60
}

/// −1 = вчера, 0 = сегодня, 1 = завтра (относительно дня в основной зоне).
pub fn day_relation(now: DateTime<Utc>, tz: &str, base: &str) -> i32 {
    zone_parts(now, tz).day_index - zone_parts(now, base).day_index
}

pub fn day_relation_label(rel: i32, en: bool) -> String {
    match rel {
        0 => translate("Сегодня", en),
        1 => translate("Завтра", en),
        -1 => translate("Вчера", en),
        // минус — типографский «−», как в разнице часов (`format_diff`)
        n => fill(translate("{n} дн.", en), &[("n", &format!("{}{}", if n > 0 { "+" } else { "−" }, n.abs()))]),
    }
}

/// «+3 ч», «−7 ч», «+5:30 ч», «0 ч».
pub fn format_diff(minutes: i32, en: bool) -> String {
    let n = if minutes == 0 {
        "0".to_string()
    } else {
        let sign = if minutes > 0 { "+" } else { "−" };
        let abs = minutes.abs();
        let (h, m) = (abs / 60, abs % 60);
        if m != 0 {
            format!("{sign}{h}:{m:02}")
        } else {
            format!("{sign}{h}")
        }
    };
    fill(translate("{n} ч", en), &[("n", &n)])
}

/// «UTC+03:00».
pub fn format_utc_offset(minutes: i32) -> String {
    let sign = if minutes >= 0 { "+" } else { "−" };
    let abs = minutes.abs();
    format!("UTC{sign}{:02}:{:02}", abs / 60, abs % 60)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeText {
    /// «09:41» или «9:41»
    pub hm: String,
    /// «07» или None, если секунды скрыты
    pub seconds: Option<String>,
    /// «AM»/«PM» в 12-часовом формате
    pub period: Option<&'static str>,
}

pub fn format_time(now: DateTime<Utc>, tz: &str, hour12: bool, show_seconds: bool) -> TimeText {
    let p = zone_parts(now, tz);
    let seconds = show_seconds.then(|| format!("{:02}", p.second));
    if hour12 {
        let h = if p.hour.is_multiple_of(12) { 12 } else { p.hour % 12 };
        TimeText { hm: format!("{h}:{:02}", p.minute), seconds, period: Some(if p.hour < 12 { "AM" } else { "PM" }) }
    } else {
        TimeText { hm: format!("{:02}:{:02}", p.hour, p.minute), seconds, period: None }
    }
}

const WEEKDAYS_RU: [&str; 7] = ["пн", "вт", "ср", "чт", "пт", "сб", "вс"];
const WEEKDAYS_EN: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS_RU: [&str; 12] = ["янв.", "февр.", "мар.", "апр.", "мая", "июн.", "июл.", "авг.", "сент.", "окт.", "нояб.", "дек."];
const MONTHS_EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// «пт, 27 нояб.» / «Fri, Nov 27».
pub fn format_date(now: DateTime<Utc>, tz: &str, en: bool) -> String {
    let p = zone_parts(now, tz);
    let (w, m) = (p.weekday as usize, (p.month - 1) as usize);
    if en {
        format!("{}, {} {}", WEEKDAYS_EN[w], MONTHS_EN[m], p.day)
    } else {
        format!("{}, {} {}", WEEKDAYS_RU[w], p.day, MONTHS_RU[m])
    }
}

/// Упрощённый индикатор дня/ночи: 6:00–18:00 — день.
pub fn is_daytime(now: DateTime<Utc>, tz: &str) -> bool {
    (6..18).contains(&zone_parts(now, tz).hour)
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    fn at(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, mo, d, h, mi, s).unwrap()
    }

    #[test]
    fn offsets_follow_daylight_saving() {
        assert_eq!(offset_minutes(at(2026, 1, 15, 12, 0, 0), "Europe/Moscow"), 180);
        assert_eq!(offset_minutes(at(2026, 1, 15, 12, 0, 0), "America/New_York"), -300);
        assert_eq!(offset_minutes(at(2026, 7, 1, 12, 0, 0), "America/New_York"), -240);
        assert_eq!(offset_minutes(at(2026, 7, 1, 12, 0, 0), "Asia/Kolkata"), 330);
        assert_eq!(offset_minutes(at(2026, 7, 1, 12, 0, 0), "Asia/Kathmandu"), 345);
        // POSIX: Etc/GMT-2 — это UTC+2
        assert_eq!(offset_minutes(at(2026, 7, 1, 12, 0, 0), "Etc/GMT-2"), 120);
        // неизвестная зона считается как UTC, а не роняет программу
        assert_eq!(offset_minutes(at(2026, 7, 1, 12, 0, 0), "Mars/Olympus"), 0);
        assert!(!is_valid_zone("Mars/Olympus"));
        assert!(is_valid_zone("Europe/Helsinki"));
    }

    #[test]
    fn parts_and_time_text() {
        let now = at(2026, 11, 30, 21, 5, 7);
        let p = zone_parts(now, "Asia/Tokyo");
        assert_eq!((p.year, p.month, p.day, p.hour, p.minute, p.second), (2026, 12, 1, 6, 5, 7));
        assert_eq!(p.weekday, 1); // вторник
        assert_eq!(format_time(now, "Asia/Tokyo", false, true), TimeText { hm: "06:05".into(), seconds: Some("07".into()), period: None });
        assert_eq!(format_time(now, "Asia/Tokyo", true, false), TimeText { hm: "6:05".into(), seconds: None, period: Some("AM") });
        // полночь и полдень в 12-часовом формате — 12, а не 0
        assert_eq!(format_time(at(2026, 5, 1, 0, 0, 0), "UTC", true, false).hm, "12:00");
        assert_eq!(format_time(at(2026, 5, 1, 0, 0, 0), "UTC", true, false).period, Some("AM"));
        assert_eq!(format_time(at(2026, 5, 1, 12, 30, 0), "UTC", true, false).hm, "12:30");
        assert_eq!(format_time(at(2026, 5, 1, 12, 30, 0), "UTC", true, false).period, Some("PM"));
        assert_eq!(format_time(at(2026, 5, 1, 13, 0, 0), "UTC", true, false).hm, "1:00");
    }

    #[test]
    fn day_relation_between_zones() {
        let now = at(2026, 11, 30, 21, 0, 0); // в Токио уже 1 декабря, в Нью-Йорке ещё 30 ноября
        assert_eq!(day_relation(now, "Asia/Tokyo", "America/New_York"), 1);
        assert_eq!(day_relation(now, "America/New_York", "Asia/Tokyo"), -1);
        // 21:00 UTC: в Москве уже полночь 1 декабря, в Хельсинки ещё 23:00 — тоже «завтра»
        assert_eq!(day_relation(now, "Europe/Moscow", "Europe/Helsinki"), 1);
        assert_eq!(day_relation(at(2026, 11, 30, 12, 0, 0), "Europe/Moscow", "Europe/Helsinki"), 0);
        // через границу года
        assert_eq!(day_relation(at(2026, 12, 31, 22, 0, 0), "Asia/Tokyo", "Europe/London"), 1);
        assert_eq!(day_relation_label(0, false), "Сегодня");
        assert_eq!(day_relation_label(1, true), "Tomorrow");
        assert_eq!(day_relation_label(-1, false), "Вчера");
        assert_eq!(day_relation_label(2, false), "+2 дн.");
        // между Киритимати (UTC+14) и островом Бейкер (UTC−12) — двое суток
        let rel = day_relation(at(2026, 11, 30, 10, 30, 0), "Etc/GMT+12", "Pacific/Kiritimati");
        assert_eq!(rel, -2);
        assert_eq!(day_relation_label(rel, false), "−2 дн.");
    }

    #[test]
    fn diff_and_offset_labels() {
        assert_eq!(format_diff(0, false), "0 ч");
        assert_eq!(format_diff(180, false), "+3 ч");
        assert_eq!(format_diff(-420, false), "−7 ч");
        assert_eq!(format_diff(330, false), "+5:30 ч");
        assert_eq!(format_diff(-570, false), "−9:30 ч");
        assert_eq!(format_diff(180, true), "+3 h");
        assert_eq!(format_utc_offset(180), "UTC+03:00");
        assert_eq!(format_utc_offset(-210), "UTC−03:30");
        assert_eq!(format_utc_offset(0), "UTC+00:00");
    }

    #[test]
    fn date_and_daytime() {
        let now = at(2026, 11, 27, 10, 0, 0); // пятница
        assert_eq!(format_date(now, "Europe/Moscow", false), "пт, 27 нояб.");
        assert_eq!(format_date(now, "Europe/Moscow", true), "Fri, Nov 27");
        assert_eq!(format_date(at(2026, 5, 3, 10, 0, 0), "UTC", false), "вс, 3 мая");
        assert!(is_daytime(at(2026, 6, 1, 6, 0, 0), "UTC"));
        assert!(is_daytime(at(2026, 6, 1, 17, 59, 59), "UTC"));
        assert!(!is_daytime(at(2026, 6, 1, 18, 0, 0), "UTC"));
        assert!(!is_daytime(at(2026, 6, 1, 5, 59, 59), "UTC"));
    }

    #[test]
    fn unknown_system_zone_falls_back_to_utc() {
        assert_eq!(zone_or_utc(None), "UTC");
        assert_eq!(zone_or_utc(Some("Mars/Base".into())), "UTC");
        assert_eq!(zone_or_utc(Some("Europe/Helsinki".into())), "Europe/Helsinki");
    }
}
