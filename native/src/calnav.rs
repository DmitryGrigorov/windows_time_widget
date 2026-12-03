//! Навигация календаря виджета: режим (Год / Месяц / Неделя), выбор месяца и года внутри карточки,
//! стрелки и «Сегодня». Только состояние и правила переходов — рисует `view_cal.rs`.
use crate::calendar::add_months;
use chrono::{Datelike, Duration, NaiveDate};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum Mode {
    Year,
    #[default]
    Month,
    Week,
}

/// Что открыто вместо сетки: ничего, выбор месяца или выбор года.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub enum Picker {
    #[default]
    None,
    Months,
    Years,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Prev,
    Next,
    Today,
    Mode(Mode),
    /// Открыть выбор (тот же ещё раз — закрыть)
    Picker(Picker),
    PickMonth(u32),
    PickYear(i32),
    /// Клик по месяцу в режиме «Год» — этот месяц в режиме «Месяц»
    OpenMonth(i32, u32),
    Select(NaiveDate),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nav {
    pub mode: Mode,
    pub picker: Picker,
    /// Понедельник недели, которую показывает режим «Неделя»
    pub week: NaiveDate,
    /// Десятилетие, которое показывает выбор года (2020 → 2019…2030)
    pub decade: i32,
}

/// Понедельник недели дня `d`.
pub fn monday(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

/// Начало десятилетия года: 2026 → 2020, −5 → −10.
pub fn decade_of(year: i32) -> i32 {
    year - year.rem_euclid(10)
}

/// Годы на странице выбора: десятилетие и по году соседних по краям (они бледнее) — 12 клеток, 3×4.
pub fn decade_years(decade: i32) -> Vec<(i32, bool)> {
    (decade - 1..=decade + 10).map(|y| (y, (decade..decade + 10).contains(&y))).collect()
}

/// Месяц недели — по её четвергу (как номер недели ISO): неделя 28.12–3.01 относится к январю.
pub fn week_month(week: NaiveDate) -> (i32, u32) {
    let th = week + Duration::days(3);
    (th.year(), th.month())
}

impl Nav {
    pub fn new(today: NaiveDate) -> Nav {
        Nav { mode: Mode::Month, picker: Picker::None, week: monday(today), decade: decade_of(today.year()) }
    }

    /// Неделя для показанного месяца: с выбранным днём, если он в этом месяце, иначе первая неделя месяца.
    fn sync_week(&mut self, selected: NaiveDate, month: (i32, u32)) {
        self.week = if (selected.year(), selected.month()) == month {
            monday(selected)
        } else {
            // первая неделя, четверг которой в этом месяце (как у недель ISO)
            monday(NaiveDate::from_ymd_opt(month.0, month.1, 1).unwrap_or(selected) + Duration::days(3))
        };
    }

    /// Выполняет команду. Возвращает направление перехода для анимации: −1 назад, 1 вперёд, 0 — смена вида.
    pub fn apply(&mut self, cmd: Cmd, today: NaiveDate, selected: &mut NaiveDate, month: &mut (i32, u32)) -> f32 {
        match cmd {
            Cmd::Prev | Cmd::Next => {
                let step = if cmd == Cmd::Next { 1 } else { -1 };
                match (self.picker, self.mode) {
                    (Picker::Years, _) => self.decade += 10 * step,
                    (Picker::Months, _) | (Picker::None, Mode::Year) => month.0 += step,
                    (Picker::None, Mode::Month) => *month = add_months(month.0, month.1, step),
                    (Picker::None, Mode::Week) => {
                        self.week += Duration::days(7 * step as i64);
                        *month = week_month(self.week);
                    }
                }
                return step as f32;
            }
            Cmd::Today => {
                *selected = today;
                *month = (today.year(), today.month());
                self.week = monday(today);
                self.decade = decade_of(today.year());
                self.picker = Picker::None;
            }
            Cmd::Mode(m) => {
                self.mode = m;
                self.picker = Picker::None;
                if m == Mode::Week {
                    self.sync_week(*selected, *month);
                }
            }
            Cmd::Picker(p) => {
                self.picker = if self.picker == p { Picker::None } else { p };
                if self.picker == Picker::Years {
                    self.decade = decade_of(month.0);
                }
            }
            Cmd::PickMonth(m) => {
                *month = (month.0, m.clamp(1, 12));
                self.picker = Picker::None;
                // в режиме «Год» выбор месяца открывает этот месяц
                if self.mode == Mode::Year {
                    self.mode = Mode::Month;
                }
                self.sync_week(*selected, *month);
            }
            Cmd::PickYear(y) => {
                month.0 = y;
                self.picker = Picker::None;
                self.sync_week(*selected, *month);
            }
            Cmd::OpenMonth(y, m) => {
                *month = (y, m.clamp(1, 12));
                self.mode = Mode::Month;
                self.picker = Picker::None;
            }
            Cmd::Select(d) => {
                *selected = d;
                *month = (d.year(), d.month());
                self.week = monday(d);
            }
        }
        0.0
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    /// Среда, 2 декабря 2026.
    fn start() -> (Nav, NaiveDate, NaiveDate, (i32, u32)) {
        let today = d(2026, 12, 2);
        (Nav::new(today), today, today, (2026, 12))
    }

    #[test]
    fn arrows_step_by_what_is_shown() {
        let (mut nav, today, mut sel, mut month) = start();
        assert_eq!((nav.mode, nav.picker, nav.week, nav.decade), (Mode::Month, Picker::None, d(2026, 11, 30), 2020));
        // месяц
        assert_eq!(nav.apply(Cmd::Next, today, &mut sel, &mut month), 1.0);
        assert_eq!(month, (2027, 1));
        assert_eq!(nav.apply(Cmd::Prev, today, &mut sel, &mut month), -1.0);
        nav.apply(Cmd::Prev, today, &mut sel, &mut month);
        assert_eq!(month, (2026, 11));
        // год
        nav.apply(Cmd::Mode(Mode::Year), today, &mut sel, &mut month);
        nav.apply(Cmd::Next, today, &mut sel, &mut month);
        assert_eq!(month, (2027, 11));
        // неделя: по семь дней, месяц следует за неделей
        nav.apply(Cmd::Today, today, &mut sel, &mut month);
        nav.apply(Cmd::Mode(Mode::Week), today, &mut sel, &mut month);
        assert_eq!(nav.week, d(2026, 11, 30));
        for _ in 0..5 {
            nav.apply(Cmd::Next, today, &mut sel, &mut month);
        }
        assert_eq!((nav.week, month), (d(2027, 1, 4), (2027, 1)));
        nav.apply(Cmd::Prev, today, &mut sel, &mut month);
        assert_eq!((nav.week, month), (d(2026, 12, 28), (2026, 12)), "неделя 28.12–3.01 — декабрьская: её четверг 31.12");
        assert_eq!(sel, today, "стрелки выбранный день не трогают");
    }

    #[test]
    fn month_picker_jumps_and_its_arrows_change_the_year() {
        let (mut nav, today, mut sel, mut month) = start();
        nav.apply(Cmd::Picker(Picker::Months), today, &mut sel, &mut month);
        assert_eq!(nav.picker, Picker::Months);
        nav.apply(Cmd::Next, today, &mut sel, &mut month);
        assert_eq!(month, (2027, 12));
        nav.apply(Cmd::PickMonth(3), today, &mut sel, &mut month);
        assert_eq!((month, nav.picker, nav.mode), ((2027, 3), Picker::None, Mode::Month));
        // тот же выбор ещё раз — закрыть
        nav.apply(Cmd::Picker(Picker::Months), today, &mut sel, &mut month);
        nav.apply(Cmd::Picker(Picker::Months), today, &mut sel, &mut month);
        assert_eq!(nav.picker, Picker::None);
        // из режима «Год» выбор месяца открывает месяц
        nav.apply(Cmd::Mode(Mode::Year), today, &mut sel, &mut month);
        nav.apply(Cmd::Picker(Picker::Months), today, &mut sel, &mut month);
        nav.apply(Cmd::PickMonth(7), today, &mut sel, &mut month);
        assert_eq!((month, nav.mode), ((2027, 7), Mode::Month));
        // в режиме «Неделя» — первая неделя выбранного месяца
        nav.apply(Cmd::Mode(Mode::Week), today, &mut sel, &mut month);
        assert_eq!(nav.week, d(2027, 6, 28));
        nav.apply(Cmd::PickMonth(12), today, &mut sel, &mut month);
        assert_eq!((nav.mode, month, nav.week), (Mode::Week, (2027, 12), d(2027, 11, 29)));
    }

    #[test]
    fn year_picker_pages_by_decade() {
        let (mut nav, today, mut sel, mut month) = start();
        nav.apply(Cmd::Picker(Picker::Years), today, &mut sel, &mut month);
        assert_eq!((nav.picker, nav.decade), (Picker::Years, 2020));
        let years = decade_years(nav.decade);
        assert_eq!(years.len(), 12);
        assert_eq!((years[0], years[1], years[11]), ((2019, false), (2020, true), (2030, false)));
        nav.apply(Cmd::Next, today, &mut sel, &mut month);
        nav.apply(Cmd::Next, today, &mut sel, &mut month);
        nav.apply(Cmd::Prev, today, &mut sel, &mut month);
        assert_eq!(nav.decade, 2030);
        nav.apply(Cmd::PickYear(2034), today, &mut sel, &mut month);
        assert_eq!((month, nav.picker), ((2034, 12), Picker::None));
        // открывается на десятилетии показанного года, а не прошлой страницы
        nav.decade = 1990;
        nav.apply(Cmd::Picker(Picker::Years), today, &mut sel, &mut month);
        assert_eq!(nav.decade, 2030);
        // с выбора года на выбор месяца — переключение
        nav.apply(Cmd::Picker(Picker::Months), today, &mut sel, &mut month);
        assert_eq!(nav.picker, Picker::Months);
        assert_eq!(decade_of(-5), -10);
    }

    #[test]
    fn today_resets_everything_but_the_mode() {
        let (mut nav, today, mut sel, mut month) = start();
        nav.apply(Cmd::Mode(Mode::Week), today, &mut sel, &mut month);
        nav.apply(Cmd::Select(d(2026, 12, 10)), today, &mut sel, &mut month);
        assert_eq!((sel, nav.week), (d(2026, 12, 10), d(2026, 12, 7)));
        nav.apply(Cmd::Next, today, &mut sel, &mut month);
        nav.apply(Cmd::Picker(Picker::Years), today, &mut sel, &mut month);
        nav.apply(Cmd::Next, today, &mut sel, &mut month);
        nav.apply(Cmd::Today, today, &mut sel, &mut month);
        assert_eq!((sel, month, nav.week, nav.decade, nav.picker, nav.mode), (today, (2026, 12), d(2026, 11, 30), 2020, Picker::None, Mode::Week));
    }

    #[test]
    fn week_opens_on_the_selected_day_or_the_months_first_week() {
        let (mut nav, today, mut sel, mut month) = start();
        nav.apply(Cmd::Next, today, &mut sel, &mut month);
        nav.apply(Cmd::Mode(Mode::Week), today, &mut sel, &mut month);
        assert_eq!(nav.week, d(2027, 1, 4), "выбранный день в другом месяце — первая неделя января (1.01 — пятница)");
        // выбор дня в сетке — его месяц и неделя
        nav.apply(Cmd::Mode(Mode::Month), today, &mut sel, &mut month);
        nav.apply(Cmd::Select(d(2027, 2, 3)), today, &mut sel, &mut month);
        assert_eq!((month, nav.week), ((2027, 2), d(2027, 2, 1)));
        // месяц из режима «Год»
        nav.apply(Cmd::Mode(Mode::Year), today, &mut sel, &mut month);
        nav.apply(Cmd::Picker(Picker::Months), today, &mut sel, &mut month);
        nav.apply(Cmd::OpenMonth(2027, 9), today, &mut sel, &mut month);
        assert_eq!((month, nav.mode, nav.picker), ((2027, 9), Mode::Month, Picker::None));
        // выбор года в режиме «Неделя»: неделя с выбранным днём, если он в том же месяце
        nav.apply(Cmd::Select(d(2027, 9, 15)), today, &mut sel, &mut month);
        nav.apply(Cmd::Mode(Mode::Week), today, &mut sel, &mut month);
        nav.apply(Cmd::PickYear(2027), today, &mut sel, &mut month);
        assert_eq!(nav.week, d(2027, 9, 13));
    }
}
