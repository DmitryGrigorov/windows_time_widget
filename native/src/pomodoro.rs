//! Pomodoro: фазы, профили, состояние таймера и переходы между фазами. Перенос `shared/pomodoro.ts` и
//! `main/pomodoro-engine.ts`. Таймер хранит не «тики», а отметки времени: остаток = длительность − (накоплено +
//! сейчас − момент старта), поэтому отсчёт не дрейфует. «Сейчас» всегда передаётся параметром — логика проверяется
//! тестами без настоящих часов.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    #[default]
    Idle,
    Work,
    Short,
    Long,
    /// Flowtime: секундомер вверх
    Flow,
    FlowBreak,
}

impl Phase {
    pub fn is_focus(self) -> bool {
        matches!(self, Phase::Work | Phase::Flow)
    }
    pub fn is_break(self) -> bool {
        matches!(self, Phase::Short | Phase::Long | Phase::FlowBreak)
    }
    /// Подпись фазы — русская строка, она же ключ перевода.
    pub fn label(self) -> &'static str {
        match self {
            Phase::Idle => "Готов к фокусу",
            Phase::Work => "Фокус",
            Phase::Short => "Короткий перерыв",
            Phase::Long => "Длинный перерыв",
            Phase::Flow => "Поток",
            Phase::FlowBreak => "Отдых после потока",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub id: &'static str,
    /// Название — ключ перевода
    pub name: &'static str,
    /// Минуты
    pub work: u32,
    pub short: u32,
    pub long: u32,
    /// Рабочих сессий до длинного перерыва
    pub cycles: u32,
    /// Flowtime: отдых = `flow_ratio` % от отработанного
    pub flow: bool,
    pub flow_ratio: u32,
}

/// Встроенные пресеты.
pub const PROFILES: &[Profile] = &[
    Profile { id: "classic", name: "Классика 25/5", work: 25, short: 5, long: 15, cycles: 4, flow: false, flow_ratio: 20 },
    Profile { id: "deep50", name: "Глубокая работа 50/10", work: 50, short: 10, long: 30, cycles: 4, flow: false, flow_ratio: 20 },
    Profile { id: "deep90", name: "Ультрадиан 90/20", work: 90, short: 20, long: 30, cycles: 2, flow: false, flow_ratio: 20 },
    Profile { id: "flowtime", name: "Flowtime (свободный поток)", work: 0, short: 0, long: 0, cycles: 4, flow: true, flow_ratio: 20 },
];

pub fn profile(id: &str) -> &'static Profile {
    PROFILES.iter().find(|p| p.id == id).unwrap_or(&PROFILES[0])
}

/// Состояние таймера; времена — миллисекунды Unix.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    pub phase: Phase,
    pub running: bool,
    /// Момент последнего запуска или возобновления
    pub started_at: i64,
    /// Сколько фазы уже прошло до последней паузы
    pub accumulated: i64,
    /// Длительность фазы; 0 — отсчёт вверх (Flowtime)
    pub duration: i64,
    pub phase_started_at: i64,
    /// Завершённых рабочих сессий в текущем цикле (до длинного перерыва)
    pub completed_in_set: u32,
    /// Название задачи, на которой фокус
    pub task: String,
}

/// Завершённая сессия фокуса (история и статистика).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub start: i64,
    pub end: i64,
    /// Чистое время фокуса, мс
    pub ms: i64,
    pub title: String,
}

/// Автопереходы и профиль — то, что движку нужно из настроек.
#[derive(Clone, Copy, Debug)]
pub struct Rules {
    pub profile: &'static Profile,
    pub auto_start_breaks: bool,
    pub auto_start_work: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// Старт / пауза / продолжить
    Toggle,
    /// Завершить фазу досрочно и перейти к следующей
    Skip,
    Reset,
    /// Простое кольцо: «Фокус» / «Перерыв» готовят фазу на паузе, «▶» её запускает
    Focus,
    Break,
    /// ± к длительности текущей фазы
    Plus,
    Minus,
}

/// Что произошло — для звука и уведомления.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhaseEnded {
    pub from: Phase,
    pub to: Phase,
}

const MIN: i64 = 60_000;

impl State {
    pub fn paused(&self) -> bool {
        self.phase != Phase::Idle && !self.running && self.accumulated > 0
    }

    pub fn status_label(&self) -> &'static str {
        if self.paused() { "Пауза" } else { self.phase.label() }
    }

    pub fn elapsed(&self, now: i64) -> i64 {
        self.accumulated + if self.running { (now - self.started_at).max(0) } else { 0 }
    }

    pub fn remaining(&self, now: i64) -> i64 {
        if self.duration > 0 {
            (self.duration - self.elapsed(now)).max(0)
        } else {
            0
        }
    }

    /// 0..1; для Flowtime — доля от «условного» часа.
    pub fn progress(&self, now: i64) -> f32 {
        match (self.phase, self.duration) {
            (Phase::Idle, _) => 0.0,
            (_, d) if d > 0 => (self.elapsed(now) as f32 / d as f32).min(1.0),
            _ => (self.elapsed(now) % 3_600_000) as f32 / 3_600_000.0,
        }
    }

    /// То, что показывать на циферблате: обратный отсчёт или секундомер (Flowtime).
    pub fn display(&self, now: i64) -> i64 {
        if self.duration > 0 {
            self.remaining(now)
        } else {
            self.elapsed(now)
        }
    }

    fn begin(&mut self, phase: Phase, duration: i64, run: bool, now: i64) {
        self.phase = phase;
        self.duration = duration;
        self.accumulated = 0;
        self.started_at = now;
        self.phase_started_at = now;
        self.running = run;
    }

    fn begin_focus(&mut self, r: Rules, run: bool, now: i64) {
        if r.profile.flow {
            self.begin(Phase::Flow, 0, run, now);
        } else {
            self.begin(Phase::Work, r.profile.work as i64 * MIN, run, now);
        }
    }

    /// Фаза закончилась (время вышло или «Пропустить»): запись в историю и переход к следующей.
    fn finish(&mut self, r: Rules, now: i64, history: &mut Vec<Session>) -> PhaseEnded {
        let from = self.phase;
        let worked = self.elapsed(now);
        if from.is_focus() {
            // совсем короткие обрывки (меньше минуты) в статистику не идут
            if worked >= MIN {
                history.push(Session { start: self.phase_started_at, end: now, ms: worked, title: self.task.clone() });
            }
            self.completed_in_set += 1;
            let run = r.auto_start_breaks;
            if from == Phase::Flow {
                let rest = (worked * r.profile.flow_ratio as i64 / 100).max(MIN);
                self.begin(Phase::FlowBreak, rest, run, now);
            } else if self.completed_in_set >= r.profile.cycles.max(1) {
                self.completed_in_set = 0;
                self.begin(Phase::Long, r.profile.long as i64 * MIN, run, now);
            } else {
                self.begin(Phase::Short, r.profile.short as i64 * MIN, run, now);
            }
        } else {
            // перерыв закончился — следующий фокус (сам или по кнопке)
            self.begin_focus(r, r.auto_start_work, now);
        }
        PhaseEnded { from, to: self.phase }
    }

    pub fn command(&mut self, cmd: Cmd, r: Rules, now: i64, history: &mut Vec<Session>) -> Option<PhaseEnded> {
        match cmd {
            Cmd::Toggle => {
                if self.phase == Phase::Idle {
                    self.begin_focus(r, true, now);
                } else if self.running {
                    self.accumulated = self.elapsed(now);
                    self.running = false;
                } else {
                    self.started_at = now;
                    self.running = true;
                }
                None
            }
            Cmd::Skip => (self.phase != Phase::Idle).then(|| self.finish(r, now, history)),
            Cmd::Reset => {
                let task = std::mem::take(&mut self.task);
                *self = State { task, ..State::default() };
                None
            }
            Cmd::Focus => {
                if !self.phase.is_focus() {
                    self.begin_focus(r, false, now);
                }
                None
            }
            Cmd::Break => {
                if !self.phase.is_break() {
                    self.begin(Phase::Short, r.profile.short.max(1) as i64 * MIN, false, now);
                }
                None
            }
            Cmd::Plus => {
                self.adjust(1, r, now);
                None
            }
            Cmd::Minus => {
                self.adjust(-1, r, now);
                None
            }
        }
    }

    /// ± к длительности фазы: шаг 5 минут (1 минута для коротких фаз), от 1 до 240 минут и не меньше уже прошедшего.
    fn adjust(&mut self, dir: i64, r: Rules, now: i64) {
        if self.phase == Phase::Idle {
            self.begin_focus(r, false, now);
        }
        if self.duration <= 0 {
            return;
        }
        let min = (self.duration as f64 / MIN as f64).round() as i64;
        let step = if min > 10 || (dir > 0 && min >= 10) { 5 } else { 1 };
        let target = if dir > 0 {
            if min % step != 0 { (min + step - 1) / step * step } else { min + step }
        } else if min % step != 0 {
            min / step * step
        } else {
            min - step
        };
        let next = target.clamp(1, 240) * MIN;
        if dir < 0 && next <= self.elapsed(now) + 30_000 {
            return;
        }
        self.duration = next;
    }

    /// «Фокус на задаче» из повестки: та же задача уже идёт — пауза / продолжить; иначе новый фокус на ней.
    pub fn start_task(&mut self, title: &str, r: Rules, now: i64) {
        if self.phase != Phase::Idle && self.task == title {
            self.command(Cmd::Toggle, r, now, &mut vec![]);
            return;
        }
        self.task = title.to_string();
        self.begin_focus(r, true, now);
    }

    /// Задача из повестки сейчас в фокусе (для кнопки у строки).
    pub fn is_task(&self, title: &str) -> bool {
        self.phase != Phase::Idle && self.task == title
    }

    /// Вызывается раз в секунду: время фазы вышло — переходим к следующей.
    pub fn tick(&mut self, r: Rules, now: i64, history: &mut Vec<Session>) -> Option<PhaseEnded> {
        (self.running && self.duration > 0 && self.elapsed(now) >= self.duration).then(|| self.finish(r, now, history))
    }
}

/// «24:15» (или «1:02:05» для длинных фаз).
pub fn format_clock(ms: i64) -> String {
    let total = (ms as f64 / 1000.0).round() as i64;
    let (h, m, s) = (total / 3600, total % 3600 / 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// «Созвон с командой #работа» → («Созвон с командой», «работа»): название задачи без тегов и первый тег.
pub fn split_tag(title: &str) -> (String, String) {
    let mut tag = String::new();
    let mut words = vec![];
    for w in title.split_whitespace() {
        match w.strip_prefix('#').filter(|t| !t.is_empty()) {
            Some(t) => {
                if tag.is_empty() {
                    tag = t.to_string();
                }
            }
            None => words.push(w),
        }
    }
    (words.join(" "), tag)
}

#[derive(Clone, Debug, PartialEq)]
pub struct DayStat {
    pub date: chrono::NaiveDate,
    pub ms: i64,
    pub count: usize,
}

/// Статистика фокуса за неделю (семь дней по сегодня включительно).
#[derive(Clone, Debug, PartialEq)]
pub struct Stats {
    /// Семь дней, последний — сегодня
    pub days: Vec<DayStat>,
    pub week_ms: i64,
    pub week_count: usize,
    /// Время по тегам и по задачам, больше — выше, не больше шести строк; пустое имя — «без тега» / «Без задачи»
    pub tags: Vec<(String, i64)>,
    pub tasks: Vec<(String, i64)>,
}

/// `day_of` — местная дата момента (мс Unix): так статистика проверяется тестами без настоящего часового пояса.
pub fn stats(history: &[Session], today: chrono::NaiveDate, day_of: impl Fn(i64) -> chrono::NaiveDate) -> Stats {
    let first = today - chrono::Duration::days(6);
    let mut days: Vec<DayStat> = first.iter_days().take(7).map(|date| DayStat { date, ms: 0, count: 0 }).collect();
    let mut tags: Vec<(String, i64)> = vec![];
    let mut tasks: Vec<(String, i64)> = vec![];
    let add = |list: &mut Vec<(String, i64)>, key: String, ms: i64| match list.iter_mut().find(|(k, _)| *k == key) {
        Some(e) => e.1 += ms,
        None => list.push((key, ms)),
    };
    for s in history {
        let d = day_of(s.end);
        let Some(day) = days.iter_mut().find(|x| x.date == d) else { continue };
        day.ms += s.ms;
        day.count += 1;
        let (task, tag) = split_tag(&s.title);
        add(&mut tags, tag, s.ms);
        add(&mut tasks, task, s.ms);
    }
    for list in [&mut tags, &mut tasks] {
        list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        list.truncate(6);
    }
    Stats { week_ms: days.iter().map(|d| d.ms).sum(), week_count: days.iter().map(|d| d.count).sum(), days, tags, tasks }
}

/// Время фокуса за сутки, начинающиеся в `day_start` (мс).
pub fn focus_ms_on(history: &[Session], day_start: i64) -> i64 {
    history.iter().filter(|s| s.end >= day_start && s.end < day_start + 86_400_000).map(|s| s.ms).sum()
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    const T0: i64 = 1_800_000_000_000;

    fn rules(id: &str, breaks: bool, work: bool) -> Rules {
        Rules { profile: profile(id), auto_start_breaks: breaks, auto_start_work: work }
    }

    #[test]
    fn start_pause_resume_do_not_drift() {
        let r = rules("classic", false, false);
        let mut s = State::default();
        let mut h = vec![];
        assert_eq!(s.display(T0), 0);
        s.command(Cmd::Toggle, r, T0, &mut h);
        assert_eq!((s.phase, s.running, s.duration), (Phase::Work, true, 25 * MIN));
        assert_eq!(s.remaining(T0 + 10 * MIN), 15 * MIN);
        // пауза: время стоит, сколько бы ни прошло
        s.command(Cmd::Toggle, r, T0 + 10 * MIN, &mut h);
        assert!(!s.running);
        assert_eq!(s.remaining(T0 + 60 * MIN), 15 * MIN);
        // продолжение: отсчёт идёт с того же места
        s.command(Cmd::Toggle, r, T0 + 60 * MIN, &mut h);
        assert_eq!(s.remaining(T0 + 65 * MIN), 10 * MIN);
        assert!((s.progress(T0 + 65 * MIN) - 0.6).abs() < 0.001);
        assert!(s.tick(r, T0 + 65 * MIN, &mut h).is_none());
    }

    #[test]
    fn work_then_short_breaks_then_long() {
        let r = rules("classic", true, true);
        let mut s = State::default();
        let mut h = vec![];
        let mut now = T0;
        s.command(Cmd::Toggle, r, now, &mut h);
        let mut seen = vec![];
        for _ in 0..8 {
            now += s.duration;
            let ev = s.tick(r, now, &mut h).expect("фаза должна закончиться");
            seen.push(ev.to);
        }
        // четыре рабочих сессии: три коротких перерыва, затем длинный, потом снова работа
        assert_eq!(seen, vec![Phase::Short, Phase::Work, Phase::Short, Phase::Work, Phase::Short, Phase::Work, Phase::Long, Phase::Work]);
        assert_eq!(h.len(), 4);
        assert!(h.iter().all(|x| x.ms == 25 * MIN));
        assert_eq!(s.completed_in_set, 0, "после длинного перерыва счёт цикла начинается заново");
        assert!(s.running, "автостарт включён");
    }

    #[test]
    fn without_autostart_next_phase_waits_for_the_user() {
        let r = rules("classic", false, false);
        let mut s = State::default();
        let mut h = vec![];
        s.command(Cmd::Toggle, r, T0, &mut h);
        let ev = s.tick(r, T0 + 25 * MIN, &mut h).unwrap();
        assert_eq!(ev, PhaseEnded { from: Phase::Work, to: Phase::Short });
        assert!(!s.running);
        assert_eq!(s.remaining(T0 + 90 * MIN), 5 * MIN, "перерыв не идёт, пока его не запустили");
        s.command(Cmd::Toggle, r, T0 + 30 * MIN, &mut h);
        assert!(s.tick(r, T0 + 34 * MIN, &mut h).is_none());
        assert_eq!(s.tick(r, T0 + 35 * MIN, &mut h).unwrap().to, Phase::Work);
    }

    #[test]
    fn skip_reset_and_short_scraps() {
        let r = rules("deep50", false, false);
        let mut s = State { task: "Отчёт".into(), ..Default::default() };
        let mut h = vec![];
        assert!(s.command(Cmd::Skip, r, T0, &mut h).is_none(), "пропускать нечего");
        s.command(Cmd::Toggle, r, T0, &mut h);
        // обрывок меньше минуты в историю не попадает
        assert_eq!(s.command(Cmd::Skip, r, T0 + 30_000, &mut h).unwrap().to, Phase::Short);
        assert!(h.is_empty());
        s.command(Cmd::Skip, r, T0 + 40_000, &mut h);
        assert_eq!(s.phase, Phase::Work);
        s.command(Cmd::Toggle, r, T0 + MIN, &mut h);
        s.command(Cmd::Skip, r, T0 + 21 * MIN, &mut h);
        assert_eq!(h.len(), 1);
        assert_eq!((h[0].ms, h[0].title.as_str()), (20 * MIN, "Отчёт"));
        s.command(Cmd::Reset, r, T0 + 22 * MIN, &mut h);
        assert_eq!((s.phase, s.running, s.completed_in_set, s.task.as_str()), (Phase::Idle, false, 0, "Отчёт"));
    }

    #[test]
    fn flowtime_counts_up_and_rest_is_a_share_of_work() {
        let r = rules("flowtime", true, false);
        let mut s = State::default();
        let mut h = vec![];
        s.command(Cmd::Toggle, r, T0, &mut h);
        assert_eq!((s.phase, s.duration), (Phase::Flow, 0));
        assert_eq!(s.display(T0 + 40 * MIN), 40 * MIN, "секундомер идёт вверх");
        assert!(s.tick(r, T0 + 500 * MIN, &mut h).is_none(), "поток сам не заканчивается");
        let ev = s.command(Cmd::Skip, r, T0 + 50 * MIN, &mut h).unwrap();
        assert_eq!(ev.to, Phase::FlowBreak);
        assert_eq!(s.duration, 10 * MIN, "отдых — 20 % от отработанных 50 минут");
        assert_eq!(h[0].ms, 50 * MIN);
    }

    #[test]
    fn labels_clock_and_stats() {
        assert_eq!(format_clock(24 * MIN + 15_000), "24:15");
        assert_eq!(format_clock(0), "00:00");
        assert_eq!(format_clock(62 * MIN + 5_000), "1:02:05");
        assert_eq!(format_clock(59_600), "01:00", "округление до секунды");
        assert!(Phase::Work.is_focus() && Phase::Flow.is_focus() && !Phase::Short.is_focus());
        assert!(Phase::Long.is_break() && !Phase::Idle.is_break());
        assert_eq!(profile("нет-такого").id, "classic");
        let h = vec![Session { start: T0, end: T0 + 25 * MIN, ms: 25 * MIN, title: String::new() }, Session { start: T0, end: T0 + 86_400_000 + MIN, ms: 50 * MIN, title: String::new() }];
        assert_eq!(focus_ms_on(&h, T0), 25 * MIN);
        assert_eq!(focus_ms_on(&h, T0 + 86_400_000), 50 * MIN);
    }

    #[test]
    fn state_survives_json_roundtrip() {
        let mut s = State::default();
        let mut h = vec![];
        s.command(Cmd::Toggle, rules("classic", false, false), T0, &mut h);
        let text = serde_json::to_string(&s).unwrap();
        assert!(text.contains("\"phase\":\"work\"") && text.contains("startedAt"));
        assert_eq!(serde_json::from_str::<State>(&text).unwrap(), s);
        assert_eq!(serde_json::from_str::<State>("{}").unwrap(), State::default());
    }

    #[test]
    fn simple_ring_commands() {
        let r = Rules { profile: profile("classic"), auto_start_breaks: true, auto_start_work: false };
        let mut h = vec![];
        let mut s = State::default();
        // «Перерыв» готовит короткий перерыв на паузе, «Фокус» — работу
        s.command(Cmd::Break, r, T0, &mut h);
        assert_eq!((s.phase, s.running, s.duration), (Phase::Short, false, 5 * MIN));
        s.command(Cmd::Focus, r, T0, &mut h);
        assert_eq!((s.phase, s.running, s.duration), (Phase::Work, false, 25 * MIN));
        // ± по 5 минут для длинных фаз, по 1 — для коротких
        s.command(Cmd::Plus, r, T0, &mut h);
        assert_eq!(s.duration, 30 * MIN);
        s.command(Cmd::Minus, r, T0, &mut h);
        s.command(Cmd::Minus, r, T0, &mut h);
        assert_eq!(s.duration, 20 * MIN);
        s.command(Cmd::Break, r, T0, &mut h);
        s.command(Cmd::Plus, r, T0, &mut h);
        assert_eq!(s.duration, 6 * MIN);
        for _ in 0..10 {
            s.command(Cmd::Minus, r, T0, &mut h);
        }
        assert_eq!(s.duration, MIN, "не меньше минуты");
        // уже прошедшее время не урезается
        let mut s = State::default();
        s.command(Cmd::Toggle, r, T0, &mut h);
        s.command(Cmd::Minus, r, T0 + 22 * MIN, &mut h);
        assert_eq!(s.duration, 25 * MIN);
        // ± из покоя — готовит фокус
        let mut s = State::default();
        s.command(Cmd::Plus, r, T0, &mut h);
        assert_eq!((s.phase, s.duration, s.running), (Phase::Work, 30 * MIN, false));
    }

    #[test]
    fn focus_on_a_task_from_the_agenda() {
        let r = Rules { profile: profile("classic"), auto_start_breaks: true, auto_start_work: false };
        let mut s = State::default();
        s.start_task("Отчёт #работа", r, T0);
        assert_eq!((s.phase, s.running, s.task.as_str()), (Phase::Work, true, "Отчёт #работа"));
        assert!(s.is_task("Отчёт #работа") && !s.is_task("Другое"));
        // та же задача — пауза и продолжение
        s.start_task("Отчёт #работа", r, T0 + MIN);
        assert!(!s.running);
        s.start_task("Отчёт #работа", r, T0 + 2 * MIN);
        assert!(s.running);
        // другая задача — новый фокус на ней
        s.start_task("Почта", r, T0 + 3 * MIN);
        assert_eq!((s.task.as_str(), s.elapsed(T0 + 3 * MIN)), ("Почта", 0));
    }

    #[test]
    fn week_statistics() {
        use chrono::NaiveDate;
        let day = |d: u32| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        // «местная дата» для теста: сутки по UTC
        let day_of = |ms: i64| chrono::DateTime::from_timestamp_millis(ms).unwrap().date_naive();
        let at = |d: u32, h: u32| day(d).and_hms_opt(h, 0, 0).unwrap().and_utc().timestamp_millis();
        let s = |d: u32, h: u32, min: i64, title: &str| Session { start: at(d, h) - min * MIN, end: at(d, h), ms: min * MIN, title: title.into() };
        let history = vec![
            s(1, 10, 25, "Отчёт #работа"),
            s(1, 11, 25, "Отчёт #работа"),
            s(3, 9, 50, "Код #работа"),
            s(7, 9, 25, ""),
            s(7, 12, 30, "Английский #учёба"),
            s(8, 9, 25, "из будущего"),
        ];
        let st = stats(&history, day(7), day_of);
        assert_eq!(st.days.len(), 7);
        assert_eq!((st.days[0].date, st.days[6].date), (day(1), day(7)));
        assert_eq!((st.days[0].ms, st.days[0].count), (50 * MIN, 2));
        assert_eq!((st.days[6].ms, st.days[6].count), (55 * MIN, 2), "последний — сегодня");
        assert_eq!((st.week_ms, st.week_count), (155 * MIN, 5), "8 декабря в неделю не входит");
        assert_eq!(st.tags[0], ("работа".to_string(), 100 * MIN));
        assert!(st.tags.contains(&(String::new(), 25 * MIN)), "без тега");
        // равное время — по алфавиту
        assert_eq!(st.tasks[..2], [("Код".to_string(), 50 * MIN), ("Отчёт".to_string(), 50 * MIN)]);
        assert_eq!(split_tag("  #a Созвон  #b "), ("Созвон".to_string(), "a".to_string()));
        assert_eq!(split_tag("Просто # решётка"), ("Просто #  решётка".replace("  ", " "), String::new()));
    }

    #[test]
    fn every_phase_has_a_translated_label() {
        for p in [Phase::Idle, Phase::Work, Phase::Short, Phase::Long, Phase::Flow, Phase::FlowBreak] {
            assert!(crate::i18n::has_translation(p.label()), "{:?}", p);
        }
    }

    #[test]
    fn flowtime_counts_up_and_plus_minus_do_not_apply() {
        let r = rules("flowtime", false, false);
        let mut h = vec![];
        let mut s = State::default();
        assert_eq!((s.progress(T0), s.remaining(T0)), (0.0, 0), "до старта");
        s.command(Cmd::Toggle, r, T0, &mut h);
        assert_eq!(s.phase, Phase::Flow);
        let now = T0 + 90 * MIN;
        assert_eq!(s.display(now), 90 * MIN, "секундомер, а не обратный отсчёт");
        assert_eq!(s.remaining(now), 0);
        assert!((s.progress(now) - 0.5).abs() < 1e-6, "доля от условного часа");
        s.command(Cmd::Plus, r, now, &mut h);
        assert_eq!(s.duration, 0, "у потока нет длительности — «+» ничего не делает");
    }

    #[test]
    fn plus_minus_steps_round_to_five_or_one_minute() {
        let r = rules("classic", false, false);
        let mut h = vec![];
        let mut s = State::default();
        s.command(Cmd::Minus, r, T0, &mut h);
        assert_eq!((s.phase, s.duration), (Phase::Work, 20 * MIN), "из покоя ± готовит фокус: 25 → 20");
        s.duration = 23 * MIN;
        s.command(Cmd::Plus, r, T0, &mut h);
        assert_eq!(s.duration, 25 * MIN, "некруглое — до ближайшего кратного 5 вверх");
        s.duration = 23 * MIN;
        s.command(Cmd::Minus, r, T0, &mut h);
        assert_eq!(s.duration, 20 * MIN, "и вниз");
        s.duration = 10 * MIN;
        s.command(Cmd::Plus, r, T0, &mut h);
        assert_eq!(s.duration, 15 * MIN, "от 10 вверх — шагом 5");
        s.duration = 10 * MIN;
        s.command(Cmd::Minus, r, T0, &mut h);
        assert_eq!(s.duration, 9 * MIN, "от 10 вниз — по минуте");
        s.duration = MIN;
        s.command(Cmd::Minus, r, T0, &mut h);
        assert_eq!(s.duration, MIN, "меньше минуты не бывает");
        s.command(Cmd::Toggle, r, T0, &mut h);
        assert_eq!(s.display(T0 + 30_000), 30_000, "обратный отсчёт");
    }

    #[test]
    fn focus_and_break_buttons_do_not_restart_the_running_phase() {
        let r = rules("classic", false, false);
        let mut h = vec![];
        let mut s = State::default();
        s.command(Cmd::Focus, r, T0, &mut h);
        s.command(Cmd::Toggle, r, T0, &mut h);
        s.command(Cmd::Focus, r, T0 + 5 * MIN, &mut h);
        assert_eq!((s.phase, s.elapsed(T0 + 5 * MIN)), (Phase::Work, 5 * MIN), "повторный «Фокус» не сбрасывает идущий фокус");
        s.command(Cmd::Break, r, T0 + 6 * MIN, &mut h);
        s.command(Cmd::Toggle, r, T0 + 6 * MIN, &mut h);
        s.command(Cmd::Break, r, T0 + 7 * MIN, &mut h);
        assert_eq!((s.phase, s.elapsed(T0 + 7 * MIN)), (Phase::Short, MIN), "и «Перерыв» — идущий перерыв");
    }
}
