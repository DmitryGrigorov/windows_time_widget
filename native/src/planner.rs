//! Планировщик хранит время в системе координат существующего виджета.
//! Рабочий часовой пояс влияет на ввод и отображение, не меняя момент встречи.
use crate::agenda::{self, AgendaItem, Snapshot};
use crate::taskparse::{parse_task, ParsedTask};
use crate::tasks::{self, Note, NotesData, Stage};
use chrono::{Duration, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Workday {
    pub zone: String,
    pub start: i32,
    pub end: i32,
    pub lunch: bool,
    pub lunch_start: i32,
    pub lunch_end: i32,
}
impl Default for Workday {
    fn default() -> Self {
        Self {
            zone: String::new(),
            start: 600,
            end: 1200,
            lunch: true,
            lunch_start: 780,
            lunch_end: 840,
        }
    }
}

pub fn system() -> Tz {
    crate::timecore::system_zone().parse().unwrap_or(chrono_tz::UTC)
}

pub fn minute(t: NaiveDateTime) -> i32 {
    (t.hour() * 60 + t.minute()) as i32
}
pub fn hm(t: i32) -> String {
    format!("{:02}:{:02}", t / 60, t % 60)
}
fn at(day: NaiveDate, m: i32) -> NaiveDateTime {
    day.and_time(NaiveTime::MIN) + Duration::minutes(i64::from(m))
}
pub fn convert(t: NaiveDateTime, src: Tz, dest: Tz) -> Option<NaiveDateTime> {
    Some(
        src.from_local_datetime(&t)
            .earliest()?
            .with_timezone(&dest)
            .naive_local(),
    )
}

impl Workday {
    pub fn zone(&self) -> Tz {
        self.zone.parse().unwrap_or_else(|_| system())
    }
    pub fn normalize(&mut self) {
        if self.zone.parse::<Tz>().is_err() {
            self.zone.clear();
        }
        self.start = self.start.clamp(0, 1380);
        self.end = self.end.clamp(self.start + 60, 1440);
        self.lunch_start = self.lunch_start.clamp(self.start, self.end - 15);
        self.lunch_end = self.lunch_end.clamp(self.lunch_start + 15, self.end);
    }
    /// Вычитаем объединение занятых интервалов, включая обед. Пересечения считаются один раз.
    pub fn slots(&self, day: NaiveDate, items: &[AgendaItem]) -> Vec<(i32, i32)> {
        let mut busy: Vec<_> = items.iter().filter_map(|it| interval(it, day)).collect();
        if self.lunch {
            busy.push((self.lunch_start, self.lunch_end));
        }
        busy.sort_unstable();
        let mut free = Vec::new();
        let mut cursor = self.start;
        for (a, b) in busy {
            if a >= self.end {
                break;
            }
            if a > cursor {
                free.push((cursor, a));
            }
            cursor = cursor.max(b);
        }
        if cursor < self.end {
            free.push((cursor, self.end));
        }
        free
    }
}

pub fn interval(it: &AgendaItem, day: NaiveDate) -> Option<(i32, i32)> {
    let midnight = at(day, 0);
    let start = it.start?;
    let end = it.end.filter(|e| *e > start).unwrap_or(start + Duration::minutes(30));
    let a = (start - midnight).num_minutes().clamp(0, 1440) as i32;
    let b = (end - midnight).num_minutes().clamp(0, 1440) as i32;
    (b > a).then_some((a, b))
}

pub fn project(it: &mut AgendaItem, zone: Tz) {
    if zone == system() {
        return;
    }
    for t in [&mut it.start, &mut it.end].into_iter().flatten() {
        *t = convert(*t, system(), zone).unwrap_or(*t);
    }
}

/// Даты в it.date / base_date остаются ключами исходного экземпляра для doneOn.
pub fn day_items(snap: &Snapshot, day: NaiveDate, zone: Tz) -> Vec<AgendaItem> {
    let mut result = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let local = system();
    let first = convert(at(day, 0), zone, local).unwrap_or(at(day, 0)).date() - Duration::days(1);
    let last = convert(at(day, 1439), zone, local)
        .unwrap_or(at(day, 1439))
        .date()
        .max(day);
    for d in first.min(day).iter_days().take_while(|d| *d <= last) {
        for mut it in agenda::items_for_day(snap, true, true, d) {
            if it.all_day {
                if day == d {
                    result.push(it);
                }
                continue;
            }
            if !it.local
                && !seen.insert((
                    it.source_id.clone(),
                    it.start,
                    it.id.rsplit_once('@').map_or(it.id.as_str(), |(id, _)| id).to_owned(),
                ))
            {
                continue;
            }
            project(&mut it, zone);
            if interval(&it, day).is_some() {
                result.push(it);
            }
        }
    }
    result.sort_by_key(|i| (i.done, i.start));
    result
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Backlog,
    Scheduled,
    Active,
    Done,
}
impl Lane {
    pub const ALL: [Self; 4] = [Self::Backlog, Self::Scheduled, Self::Active, Self::Done];
    pub fn of(n: &Note, day: NaiveDate) -> Self {
        if agenda::note_done_on(n, day) {
            return Self::Done;
        }
        match n.stage {
            Some(Stage::Backlog) => Self::Backlog,
            Some(Stage::Active) => Self::Active,
            None => Self::Scheduled,
        }
    }
}

pub fn change_lane(notes: &mut NotesData, base: NaiveDate, id: &str, day: NaiveDate, lane: Lane) {
    let Some(n) = tasks::find_mut(notes, base, id) else {
        return;
    };
    if n.repeat.is_some() {
        if matches!(lane, Lane::Scheduled | Lane::Done) && (lane == Lane::Done) != agenda::note_done_on(n, day) {
            tasks::toggle_done(notes, base, id, day);
        }
        return;
    }
    n.done = lane == Lane::Done;
    n.stage = match lane {
        Lane::Backlog => Some(Stage::Backlog),
        Lane::Active => Some(Stage::Active),
        _ => None,
    };
}

pub fn is_meeting(title: &str) -> bool {
    title.split_whitespace().any(|word| {
        matches!(
            word.trim_matches(|c: char| !c.is_alphabetic()).to_lowercase().as_str(),
            "созвон" | "встреча" | "совещание" | "meeting" | "call"
        )
    })
}

pub fn upcoming(snap: &Snapshot, today: NaiveDate, selected: NaiveDate, zone: Tz) -> Vec<(NaiveDate, Vec<AgendaItem>)> {
    if zone == system() {
        return agenda::upcoming(snap, today, selected, 4);
    }
    (1..=30)
        .map(|d| today + Duration::days(d))
        .filter(|d| *d != selected)
        .filter_map(|d| {
            let list: Vec<_> = day_items(snap, d, zone)
                .into_iter()
                .filter(|it| !it.done && it.repeat.is_none() && it.start.is_none_or(|v| v.date() == d))
                .collect();
            (!list.is_empty()).then_some((d, list))
        })
        .take(4)
        .collect()
}

pub fn overdue(snap: &Snapshot, today: NaiveDate, zone: Tz) -> Vec<AgendaItem> {
    let mut list = agenda::overdue_items(snap, true, today + Duration::days(2), 34);
    list.retain_mut(|it| {
        project(it, zone);
        let date = it.start.map_or(it.date, |v| v.date());
        date < today && date >= today - Duration::days(30) && it.end.is_none_or(|v| v <= at(today, 0))
    });
    list.sort_by_key(|i| (i.start.map_or(i.date, |s| s.date()), std::cmp::Reverse(i.priority)));
    list
}

/// При переносе сохраняем время выбранного пояса даже на границе суток.
pub fn reschedule(notes: &mut NotesData, item: &AgendaItem, day: NaiveDate, zone: Tz) -> bool {
    let Some((id, base)) = item.note_id.as_deref().zip(item.base_date) else {
        return false;
    };
    let Some(n) = tasks::find_mut(notes, base, id) else {
        return false;
    };
    if n.repeat.is_some() {
        return false;
    }
    let mut dest = day;
    if let Some(start) = item.start.filter(|_| zone != system()) {
        let length = n
            .duration_minutes
            .or_else(|| (item.end? - start).num_minutes().try_into().ok())
            .unwrap_or(30);
        let Some(local) = schedule(n, day, &hm(minute(start)), zone, length) else {
            return false;
        };
        dest = local;
    }
    tasks::move_to(notes, base, id, dest);
    true
}

pub struct Entry {
    pub task: ParsedTask,
    pub duration: Option<u16>,
    pub description: Option<String>,
    pub zone: Tz,
    pub backlog: bool,
}

fn city_zone(name: &str) -> Option<Tz> {
    let clean = name.trim_matches([',', '.']).to_lowercase();
    let exact = match clean.as_str() {
        "берлину" => "Europe/Berlin",
        "москве" => "Europe/Moscow",
        "киеву" => "Europe/Kyiv",
        "лондону" => "Europe/London",
        "нью-йорку" => "America/New_York",
        "парижу" => "Europe/Paris",
        "дубаю" => "Asia/Dubai",
        _ => name,
    };
    exact.parse().ok().or_else(|| {
        chrono_tz::TZ_VARIANTS.iter().copied().find(|z| {
            [false, true]
                .iter()
                .any(|en| crate::cities::city_name(z.name(), *en).to_lowercase() == clean)
        })
    })
}

pub fn parse(input: &str, selected: NaiveDate, work: Tz, now: chrono::DateTime<Utc>, board: bool) -> Entry {
    let (main, desc) = input.split_once(" — ").unwrap_or((input, ""));
    let mut zone = work;
    let mut duration = None;
    let mut backlog = false;
    let mut tokens = main.split_whitespace().peekable();
    let mut keep = Vec::new();
    while let Some(word) = tokens.next() {
        let lower = word.to_lowercase();
        match lower.as_str() {
            "!high" | "!высокий" => {
                keep.push("!!!");
                continue;
            }
            "!medium" | "!средний" => {
                keep.push("!!");
                continue;
            }
            "!low" | "!низкий" => {
                keep.push("!");
                continue;
            }
            "!backlog" | "!бэклог" => {
                backlog = true;
                continue;
            }
            "по" | "in" => {
                if let Some(z) = tokens.peek().and_then(|v| city_zone(v)) {
                    zone = z;
                    tokens.next();
                    continue;
                }
            }
            _ => {}
        }
        let digits = lower.trim_end_matches(char::is_alphabetic);
        if let Ok(n) = digits.parse::<u16>() {
            let suffix = &lower[digits.len()..];
            let unit = if suffix.is_empty() {
                tokens.peek().map(|u| u.to_lowercase()).unwrap_or_default()
            } else {
                suffix.to_string()
            };
            let count = match unit.as_str() {
                "ч" | "час" | "часа" | "часов" | "h" | "hr" | "hours" | "hour" => n.saturating_mul(60),
                "м" | "мин" | "минут" | "минуты" | "min" | "mins" | "minutes" | "m" => n,
                _ => 0,
            };
            if (1..=1440).contains(&count) {
                duration = Some(duration.unwrap_or(0u16).saturating_add(count).min(1440));
                if suffix.is_empty() {
                    tokens.next();
                }
                continue;
            }
        }
        keep.push(word);
    }
    let mut task = parse_task(&keep.join(" "), now.with_timezone(&zone).date_naive());
    if !task.found_date {
        task.date = selected;
    }
    if task.end_time.is_some() {
        duration = None;
    }
    backlog = (backlog || (board && !task.found_date && task.time.is_none())) && task.repeat.is_none();
    Entry {
        task,
        duration,
        zone,
        backlog,
        description: (!desc.trim().is_empty()).then(|| desc.trim().to_owned()),
    }
}

pub fn schedule(n: &mut Note, date: NaiveDate, time: &str, zone: Tz, length: u16) -> Option<NaiveDate> {
    let start = date.and_time(NaiveTime::parse_from_str(time, "%H:%M").ok()?);
    let instant = zone.from_local_datetime(&start).single()?;
    let local = instant.with_timezone(&system()).naive_local();
    let end = (instant + Duration::minutes(i64::from(length)))
        .with_timezone(&system())
        .naive_local();
    // Локальный формат виджета не хранит смещение второго вхождения осеннего часа.
    if system().from_local_datetime(&local).earliest()? != instant {
        return None;
    }
    n.repeat_zone = (n.repeat.is_some() && zone != system()).then(|| zone.to_string());
    n.time = Some(hm(minute(local)));
    n.end_time = (end.date() == local.date() && end > local).then(|| hm(minute(end)));
    n.duration_minutes = Some(length);
    Some(local.date())
}

/// Экспортируем именно выбранное в доске вхождение серии.
pub fn ical(it: &AgendaItem, now: chrono::DateTime<Utc>) -> Option<String> {
    fn escape(s: &str) -> String {
        s.replace('\\', "\\\\")
            .replace("\r\n", "\n")
            .replace(['\r', '\n'], "\\n")
            .replace(',', "\\,")
            .replace(';', "\\;")
    }
    let mut lines = vec![
        "BEGIN:VCALENDAR".into(),
        "VERSION:2.0".into(),
        "PRODID:-//Windows Time Widget//Planner//EN".into(),
        "BEGIN:VEVENT".into(),
        format!("UID:{}@windows-time-widget", escape(&it.id)),
        format!("DTSTAMP:{}", now.format("%Y%m%dT%H%M%SZ")),
        format!("SUMMARY:{}", escape(&it.title)),
    ];
    if !it.location.is_empty() {
        lines.push(format!("LOCATION:{}", escape(&it.location)));
    }
    if !it.description.is_empty() {
        lines.push(format!("DESCRIPTION:{}", escape(&it.description)));
    }
    if let Some(start) = it.start {
        let utc = |dt| {
            system()
                .from_local_datetime(&dt)
                .earliest()
                .map(|d| d.with_timezone(&Utc).format("%Y%m%dT%H%M%SZ").to_string())
        };
        lines.push(format!("DTSTART:{}", utc(start)?));
        lines.push(format!("DTEND:{}", utc(it.end?)?));
    } else {
        lines.push(format!("DTSTART;VALUE=DATE:{}", it.date.format("%Y%m%d")));
        lines.push(format!("DTEND;VALUE=DATE:{}", it.date.succ_opt()?.format("%Y%m%d")));
    }
    lines.extend(["END:VEVENT".into(), "END:VCALENDAR".into()]);
    let mut out = String::new();
    for line in lines {
        let mut bytes = 0;
        for c in line.chars() {
            if bytes + c.len_utf8() > 75 {
                out.push_str("\r\n ");
                bytes = 1;
            }
            out.push(c);
            bytes += c.len_utf8();
        }
        out.push_str("\r\n");
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono_tz::{Asia::Tokyo, Europe::Berlin};

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 22).unwrap()
    }
    fn now() -> chrono::DateTime<Utc> {
        at(day(), 600).and_utc()
    }

    #[test]
    fn quick_entry_meeting_in_another_zone() {
        let e = parse(
            "Созвон с @Петей завтра 15:00 45 мин по Берлину !high — повестка",
            day(),
            Tokyo,
            now(),
            true,
        );
        assert_eq!(e.task.title, "Созвон с @Петей");
        assert_eq!(e.description.as_deref(), Some("повестка"));
        assert_eq!(e.task.priority, Some(3));
        assert_eq!(e.task.date, day() + Duration::days(1));
        assert_eq!(e.task.time.as_deref(), Some("15:00"));
        assert_eq!((e.duration, e.zone, e.backlog), (Some(45), Berlin, false));
        let e = parse("Design 1h 15min", day(), Tokyo, now(), true);
        assert!(e.backlog);
        assert_eq!(e.duration, Some(75));
    }

    #[test]
    fn merged_busy_intervals_include_lunch_and_clip_to_workday() {
        let item = |a, b| {
            let mut i = agenda::note_item(day(), &Note::default(), day(), false);
            i.start = Some(at(day(), a));
            i.end = Some(at(day(), b));
            i.all_day = false;
            i
        };
        let w = Workday::default();
        assert_eq!(w.slots(day(), &[]), [(600, 780), (840, 1200)]);
        assert_eq!(
            w.slots(
                day(),
                &[
                    item(570, 625),
                    item(615, 700),
                    item(750, 790),
                    item(825, 900),
                    item(1140, 1320)
                ]
            ),
            [(700, 750), (900, 1140)]
        );
    }

    #[test]
    fn midnight_keeps_storage_keys_and_splits_busy_time() {
        let mut s = Snapshot::default();
        let mut n = Note::default();
        let base = schedule(&mut n, day(), "23:45", Tokyo, 60).unwrap();
        tasks::add(&mut s.notes, base, n);
        let tomorrow = day() + Duration::days(1);
        for (d, bounds) in [(day(), (1425, 1440)), (tomorrow, (0, 45))] {
            let items = day_items(&s, d, Tokyo);
            assert_eq!(items.len(), 1);
            assert_eq!(items[0].base_date, Some(base));
            assert_eq!(interval(&items[0], d), Some(bounds));
        }
    }

    #[test]
    fn work_zone_controls_overdue_upcoming_and_move() {
        let mut s = Snapshot::default();
        let zone = if system() == Tokyo { Berlin } else { Tokyo };
        let mut n = Note {
            id: "morning".into(),
            ..Default::default()
        };
        let base = schedule(&mut n, day(), "00:15", zone, 45).unwrap();
        tasks::add(&mut s.notes, base, n);
        let yesterday = day() - Duration::days(1);
        let tomorrow = day() + Duration::days(1);
        assert!(overdue(&s, day(), zone).is_empty());
        assert_eq!(upcoming(&s, yesterday, yesterday, zone)[0].0, day());
        let past = overdue(&s, tomorrow, zone);
        assert_eq!(past.len(), 1);
        assert!(reschedule(&mut s.notes, &past[0], tomorrow, zone));
        assert!(day_items(&s, day(), zone).is_empty());
        let moved = day_items(&s, tomorrow, zone);
        assert_eq!(interval(&moved[0], tomorrow), Some((15, 60)));
    }

    #[test]
    fn weekday_series_uses_original_city_across_midnight_and_dst() {
        let first = NaiveDate::from_ymd_opt(2026, 3, 23).unwrap();
        let mut n = Note {
            id: "tokyo".into(),
            text: "Sync".into(),
            repeat: Some(tasks::Repeat::Weekdays),
            ..Default::default()
        };
        let base = schedule(&mut n, first, "01:00", Tokyo, 45).unwrap();
        let mut s = Snapshot::default();
        tasks::add(&mut s.notes, base, n);
        s.notes = tasks::from_json(&tasks::to_json(&s.notes));
        for offset in [0, 7] {
            let monday = first + Duration::days(offset);
            let sunday = monday - Duration::days(1);
            let in_tokyo = day_items(&s, monday, Tokyo);
            assert_eq!(in_tokyo.len(), 1);
            assert_eq!(interval(&in_tokyo[0], monday), Some((60, 105)));
            let in_berlin = day_items(&s, sunday, Berlin);
            let start = if offset == 0 { 17 * 60 } else { 18 * 60 };
            assert_eq!(in_berlin.len(), 1);
            assert_eq!(interval(&in_berlin[0], sunday), Some((start, start + 45)));
            assert_eq!(in_berlin[0].date, monday);
            assert!(day_items(&s, sunday, Tokyo).is_empty());
        }
        let second = first + Duration::days(7);
        tasks::toggle_done(&mut s.notes, base, "tokyo", second);
        assert!(day_items(&s, second - Duration::days(1), Berlin)[0].done);
        assert!(!day_items(&s, first, Tokyo)[0].done);
        tasks::find_mut(&mut s.notes, base, "tokyo")
            .unwrap()
            .excluded_dates
            .push(tasks::date_key(second));
        assert!(day_items(&s, second, Tokyo).is_empty());
    }

    #[test]
    fn recurring_card_only_changes_selected_occurrence() {
        let mut s = Snapshot::default();
        tasks::add(
            &mut s.notes,
            day(),
            Note {
                id: "repeat".into(),
                repeat: Some(tasks::Repeat::Daily),
                ..Default::default()
            },
        );
        let tomorrow = day() + Duration::days(1);
        for lane in [Lane::Done, Lane::Done, Lane::Active, Lane::Scheduled] {
            change_lane(&mut s.notes, day(), "repeat", tomorrow, lane);
            assert!(!day_items(&s, day(), system())[0].done);
            assert_eq!(day_items(&s, tomorrow, system())[0].done, lane != Lane::Scheduled);
        }
    }

    #[test]
    fn reject_skipped_and_ambiguous_wall_times() {
        for d in ["2026-03-29", "2026-10-25"] {
            assert_eq!(
                schedule(&mut Note::default(), d.parse().unwrap(), "02:30", Berlin, 45),
                None
            );
        }
    }

    #[test]
    fn legacy_note_and_backlog_round_trip() {
        let mut s = Snapshot::default();
        let n: Note = serde_json::from_str(r#"{"id":"a","text":"old","time":"11:00"}"#).unwrap();
        assert_eq!(Lane::of(&n, day()), Lane::Scheduled);
        tasks::add(&mut s.notes, day(), n);
        change_lane(&mut s.notes, day(), "a", day(), Lane::Backlog);
        s.notes = serde_json::from_str(&serde_json::to_string(&s.notes).unwrap()).unwrap();
        assert!(agenda::items_for_day(&s, true, true, day()).is_empty());
        assert!(agenda::overdue_items(&s, true, day() + Duration::days(1), 30).is_empty());
        change_lane(&mut s.notes, day(), "a", day(), Lane::Done);
        assert!(agenda::items_for_day(&s, true, true, day())[0].done);
    }

    #[test]
    fn calendar_export_can_be_imported_without_losing_time_or_text() {
        let mut n = Note {
            id: "a".into(),
            text: "Созвон, с командой; ".repeat(6).trim_end().to_owned(),
            description: Some("a\nb".into()),
            ..Default::default()
        };
        let base = schedule(&mut n, day(), "15:00", Berlin, 45).unwrap();
        let item = agenda::note_item(base, &n, base, false);
        let s = ical(&item, now()).unwrap();
        assert!(s.split("\r\n").all(|line| line.len() <= 75));
        assert!(s.contains("DTSTART:20261222T140000Z\r\n"));
        let events = crate::ics::parse_ics(&s, "calendar", at(day(), 0), at(day(), 1440), Berlin);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].title, n.text);
        assert_eq!(events[0].description, "a\nb");
        assert_eq!((events[0].start, events[0].end), (at(day(), 900), at(day(), 945)));
    }
}
