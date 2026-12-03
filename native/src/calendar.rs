//! Календарная арифметика и подписи дат: сетка месяца, номер недели, «Сегодня / Завтра», названия месяцев.
//! В версии на Electron подписи давал `Intl`; здесь — свои таблицы RU/EN.
use crate::i18n::{fill, translate};
use chrono::{Datelike, Duration, NaiveDate};

const WEEKDAYS_RU: [&str; 7] = ["пн", "вт", "ср", "чт", "пт", "сб", "вс"];
const WEEKDAYS_EN: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const WEEKDAYS_LONG_RU: [&str; 7] = ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"];
const WEEKDAYS_LONG_EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS_SHORT_RU: [&str; 12] = ["янв.", "февр.", "мар.", "апр.", "мая", "июн.", "июл.", "авг.", "сент.", "окт.", "нояб.", "дек."];
const MONTHS_SHORT_EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const MONTHS_RU: [&str; 12] = ["Январь", "Февраль", "Март", "Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь", "Октябрь", "Ноябрь", "Декабрь"];
const MONTHS_GEN_RU: [&str; 12] = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];
const MONTHS_EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

fn wd(d: NaiveDate) -> usize {
    d.weekday().num_days_from_monday() as usize
}

/// Сокращения дней недели для шапки сетки, с понедельника.
pub fn weekday_names(en: bool) -> [&'static str; 7] {
    if en {
        WEEKDAYS_EN
    } else {
        WEEKDAYS_RU
    }
}

pub fn weekday_short(d: NaiveDate, en: bool) -> &'static str {
    weekday_names(en)[wd(d)]
}

pub fn month_short(d: NaiveDate, en: bool) -> &'static str {
    if en {
        MONTHS_SHORT_EN[d.month0() as usize]
    } else {
        MONTHS_SHORT_RU[d.month0() as usize]
    }
}

/// «пн, 30 нояб.» / «Mon, Nov 30».
pub fn short_date(d: NaiveDate, en: bool) -> String {
    if en {
        format!("{}, {} {}", weekday_short(d, en), month_short(d, en), d.day())
    } else {
        format!("{}, {} {}", weekday_short(d, en), d.day(), month_short(d, en))
    }
}

/// «понедельник, 30 ноября 2026 г.» / «Monday, November 30, 2026».
pub fn long_date(d: NaiveDate, en: bool) -> String {
    if en {
        format!("{}, {} {}, {}", WEEKDAYS_LONG_EN[wd(d)], MONTHS_EN[d.month0() as usize], d.day(), d.year())
    } else {
        format!("{}, {} {} {} г.", WEEKDAYS_LONG_RU[wd(d)], d.day(), MONTHS_GEN_RU[d.month0() as usize], d.year())
    }
}

/// «Ноябрь 2026» / «November 2026».
pub fn month_title(year: i32, month: u32, en: bool) -> String {
    let i = (month.clamp(1, 12) - 1) as usize;
    format!("{} {year}", if en { MONTHS_EN[i] } else { MONTHS_RU[i] })
}

/// Название месяца: «Декабрь» / «December».
pub fn month_name(month: u32, en: bool) -> &'static str {
    let i = (month.clamp(1, 12) - 1) as usize;
    if en {
        MONTHS_EN[i]
    } else {
        MONTHS_RU[i]
    }
}

/// Короткое название месяца для выбора месяца: «Янв» / «Jan».
pub fn month_abbr(month: u32, en: bool) -> &'static str {
    const RU: [&str; 12] = ["Янв", "Фев", "Мар", "Апр", "Май", "Июн", "Июл", "Авг", "Сен", "Окт", "Ноя", "Дек"];
    let i = (month.clamp(1, 12) - 1) as usize;
    if en {
        MONTHS_SHORT_EN[i]
    } else {
        RU[i]
    }
}

/// «Сегодня», «Завтра», «Вчера», «через 3 дня», «5 дней назад».
pub fn relative_days(d: NaiveDate, today: NaiveDate, en: bool) -> String {
    let n = (d - today).num_days();
    match n {
        0 => translate("Сегодня", en),
        1 => translate("Завтра", en),
        -1 => translate("Вчера", en),
        n if n > 0 => fill(translate("через {n} дн.", en), &[("n", &n.to_string())]),
        n => fill(translate("{n} дн. назад", en), &[("n", &(-n).to_string())]),
    }
}

/// Номер недели по ISO 8601.
pub fn iso_week(d: NaiveDate) -> u32 {
    d.iso_week().week()
}

/// Сетка месяца: шесть недель с понедельника; у каждого дня — входит ли он в этот месяц.
pub fn month_matrix(year: i32, month: u32) -> Vec<[(NaiveDate, bool); 7]> {
    let first = NaiveDate::from_ymd_opt(year, month.clamp(1, 12), 1).unwrap_or_default();
    let start = first - Duration::days(wd(first) as i64);
    (0..6)
        .map(|w| {
            let mut row = [(start, false); 7];
            for (i, cell) in row.iter_mut().enumerate() {
                let d = start + Duration::days((w * 7 + i) as i64);
                *cell = (d, d.month() == first.month() && d.year() == first.year());
            }
            row
        })
        .collect()
}

/// Сдвиг месяца: (2026, 12) + 1 → (2027, 1).
pub fn add_months(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let total = year * 12 + (month as i32 - 1) + delta;
    (total.div_euclid(12), total.rem_euclid(12) as u32 + 1)
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn month_grid_starts_on_monday_and_has_six_weeks() {
        let m = month_matrix(2026, 11); // 1 ноября 2026 — воскресенье
        assert_eq!(m.len(), 6);
        assert_eq!(m[0][0], (d(2026, 10, 26), false));
        assert_eq!(m[0][6], (d(2026, 11, 1), true));
        assert_eq!(m[5][0], (d(2026, 11, 30), true));
        assert_eq!(m[5][6], (d(2026, 12, 6), false));
        assert_eq!(m.iter().flatten().filter(|c| c.1).count(), 30);
        // месяц, начинающийся с понедельника, не получает пустой первой недели
        assert_eq!(month_matrix(2026, 6)[0][0], (d(2026, 6, 1), true));
        assert_eq!(month_matrix(2028, 2).iter().flatten().filter(|c| c.1).count(), 29, "високосный февраль");
    }

    #[test]
    fn month_shift_crosses_years() {
        assert_eq!(add_months(2026, 12, 1), (2027, 1));
        assert_eq!(add_months(2026, 1, -1), (2025, 12));
        assert_eq!(add_months(2026, 5, 20), (2028, 1));
        assert_eq!(add_months(2026, 5, 0), (2026, 5));
    }

    #[test]
    fn labels() {
        let day = d(2026, 11, 30);
        assert_eq!(short_date(day, false), "пн, 30 нояб.");
        assert_eq!(short_date(day, true), "Mon, Nov 30");
        assert_eq!(long_date(day, false), "понедельник, 30 ноября 2026 г.");
        assert_eq!(long_date(day, true), "Monday, November 30, 2026");
        assert_eq!(month_title(2026, 11, false), "Ноябрь 2026");
        assert_eq!(month_title(2026, 11, true), "November 2026");
        assert_eq!(relative_days(day, day, false), "Сегодня");
        assert_eq!(relative_days(d(2026, 12, 1), day, true), "Tomorrow");
        assert_eq!(relative_days(d(2026, 11, 29), day, false), "Вчера");
        assert_eq!(relative_days(d(2026, 12, 3), day, false), "через 3 дн.");
        assert_eq!(relative_days(d(2026, 11, 25), day, false), "5 дн. назад");
        assert_eq!(weekday_names(false)[0], "пн");
        assert_eq!((month_name(12, false), month_name(1, true)), ("Декабрь", "January"));
        assert_eq!((month_abbr(5, false), month_abbr(9, true)), ("Май", "Sep"));
    }

    #[test]
    fn iso_weeks() {
        assert_eq!(iso_week(d(2026, 11, 30)), 49);
        assert_eq!(iso_week(d(2026, 1, 1)), 1);
        assert_eq!(iso_week(d(2027, 1, 3)), 53, "первые дни января могут относиться к последней неделе прошлого года");
        assert_eq!(iso_week(d(2024, 12, 30)), 1);
    }
}
