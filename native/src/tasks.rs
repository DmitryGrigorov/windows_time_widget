//! Задачи и заметки пользователя (`notes.json`): модель и хранилище. Формат файла — тот же, что у версии на
//! Electron (дата «ГГГГ-ММ-ДД» → список задач), поэтому её файл читается как есть и переносится при первом запуске.
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    Daily,
    Weekdays,
    Weekly,
    Monthly,
    Yearly,
}

/// Отсутствие этапа означает обычную задачу календаря. Завершение по-прежнему
/// хранится в done / doneOn, чтобы все представления видели одну отметку.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Backlog,
    Active,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Note {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stage: Option<Stage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration_minutes: Option<u16>,
    /// Для серии с заданным поясом правила повторения и даты doneOn считаются в этом поясе.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeat_zone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meeting: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub participants: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meeting_url: Option<String>,
    pub id: String,
    pub text: String,
    pub done: bool,
    pub created_at: i64,
    /// Время начала «ЧЧ:ММ»; без него — задача на весь день
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Приоритет: 1 — низкий, 2 — средний, 3 — высокий
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    /// Повтор от даты, под которой задача хранится
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeat: Option<Repeat>,
    /// Для повторяющихся задач — даты, в которые экземпляр выполнен
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done_on: Option<Vec<String>>,
    /// Отдельные удалённые экземпляры, включая возможное начало серии.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub excluded_dates: Vec<String>,
}

/// Дата «ГГГГ-ММ-ДД» → задачи этого дня (у повторов — день начала серии).
pub type NotesData = BTreeMap<String, Vec<Note>>;

pub fn date_key(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

pub fn parse_key(key: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(key, "%Y-%m-%d").ok()
}

/// Новый идентификатор задачи.
pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static SEQ: AtomicU32 = AtomicU32::new(0);
    format!("n-{:x}-{:x}", chrono::Utc::now().timestamp_millis(), SEQ.fetch_add(1, Ordering::Relaxed))
}

/// Разбор файла: битые даты и пустые задачи отбрасываются, вместо паники — пустой список.
pub fn from_json(text: &str) -> NotesData {
    parse(text).unwrap_or_default()
}

/// Разбор файла; `Err` — файл целиком не JSON задач (тогда его нельзя молча затирать).
pub(crate) fn parse(text: &str) -> Result<NotesData, String> {
    let raw: BTreeMap<String, Vec<Note>> = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
    let mut out = NotesData::new();
    for (key, list) in raw {
        if parse_key(&key).is_none() {
            continue;
        }
        let list: Vec<Note> = list
            .into_iter()
            .filter(|n| !n.text.trim().is_empty())
            .map(|mut n| {
                if n.id.is_empty() {
                    n.id = new_id();
                }
                n.priority = n.priority.filter(|p| (1..=3).contains(p));
                n
            })
            .collect();
        if !list.is_empty() {
            out.insert(key, list);
        }
    }
    Ok(out)
}

pub fn to_json(notes: &NotesData) -> String {
    // словарь со строковыми ключами и простыми полями сериализуется всегда
    serde_json::to_string_pretty(notes).expect("задачи сериализуются")
}

pub fn path() -> PathBuf {
    crate::config::data_dir().join("notes.json")
}

fn electron_path() -> PathBuf {
    crate::config::appdata().join("World Clock Widget").join("notes.json")
}

/// Загрузка: свой файл → задачи версии на Electron (переносятся один раз) → пусто.
pub fn load() -> (NotesData, bool) {
    let (notes, error) = load_from(&path(), &electron_path());
    let blocked = error.is_some();
    if let Some(e) = error {
        crate::crash_log(&format!("notes.json не прочитан: {e}"));
    }
    (notes, blocked)
}

/// Пустой список после ошибки нельзя записывать поверх оригинала.
pub(crate) fn load_from(path: &Path, electron: &Path) -> (NotesData, Option<String>) {
    match crate::config::read_own(path).and_then(|text| text.map(|t| parse(&t)).transpose()) {
        Ok(Some(notes)) => (notes, None),
        Err(e) => {
            (NotesData::new(), Some(crate::config::backup_error(path, e)))
        }
        Ok(None) => {
            let notes = std::fs::read_to_string(electron).map(|t| from_json(&t)).unwrap_or_default();
            save_to(path, &notes);
            (notes, None)
        }
    }
}

/// Атомарная запись: во временный файл, затем переименование. `false` — записать не удалось:
/// программа об этом говорит, а не теряет задачи молча.
pub fn save(notes: &NotesData) -> bool {
    save_to(&path(), notes)
}

pub(crate) fn save_to(path: &Path, notes: &NotesData) -> bool {
    crate::config::write_atomic(path, &to_json(notes))
}

/* ───────────────────────────── операции над списком ───────────────────────────── */

pub fn add(notes: &mut NotesData, date: NaiveDate, note: Note) {
    notes.entry(date_key(date)).or_default().push(note);
}

pub fn find_mut<'a>(notes: &'a mut NotesData, base: NaiveDate, id: &str) -> Option<&'a mut Note> {
    notes.get_mut(&date_key(base))?.iter_mut().find(|n| n.id == id)
}

/// Отметить выполненной / вернуть: у повторяющейся задачи — только экземпляр дня `day`.
pub fn toggle_done(notes: &mut NotesData, base: NaiveDate, id: &str, day: NaiveDate) {
    let Some(n) = find_mut(notes, base, id) else { return };
    if n.repeat.is_some() {
        let key = date_key(day);
        let list = n.done_on.get_or_insert_with(Vec::new);
        if let Some(i) = list.iter().position(|k| *k == key) {
            list.remove(i);
        } else {
            list.push(key);
        }
        if list.is_empty() {
            n.done_on = None;
        }
    } else {
        n.done = !n.done;
    }
}

/// Удалить задачу (повторяющуюся — всю серию).
pub fn remove(notes: &mut NotesData, base: NaiveDate, id: &str) {
    let key = date_key(base);
    if let Some(list) = notes.get_mut(&key) {
        list.retain(|n| n.id != id);
        if list.is_empty() {
            notes.remove(&key);
        }
    }
}

/// Перенести разовую задачу на другой день.
pub fn move_to(notes: &mut NotesData, base: NaiveDate, id: &str, to: NaiveDate) {
    if base == to {
        return;
    }
    let key = date_key(base);
    let Some(list) = notes.get_mut(&key) else { return };
    let Some(i) = list.iter().position(|n| n.id == id) else { return };
    let note = list.remove(i);
    if list.is_empty() {
        notes.remove(&key);
    }
    add(notes, to, note);
}

/// Копия задачи в тот же день: новый id, не выполнена (у серии — без отметок и удалённых дней).
pub fn duplicate(notes: &mut NotesData, base: NaiveDate, id: &str) {
    let Some(n) = find_mut(notes, base, id) else { return };
    let copy = Note { id: new_id(), stage: None, done: false, done_on: None, excluded_dates: vec![], created_at: chrono::Utc::now().timestamp_millis(), ..n.clone() };
    add(notes, base, copy);
}


#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn reads_electron_notes_file() {
        let text = r##"{
          "2026-11-30": [
            { "id": "a", "text": "Созвон", "done": false, "createdAt": 1, "time": "10:30", "endTime": "11:00", "priority": 3, "tags": ["работа"] },
            { "id": "b", "text": "Зарядка", "done": false, "createdAt": 2, "time": "08:00", "repeat": "daily", "doneOn": ["2026-11-30"] },
            { "id": "c", "text": "   ", "done": false, "createdAt": 3 }
          ],
          "не-дата": [{ "id": "x", "text": "мусор", "done": false, "createdAt": 4 }],
          "2026-12-01": [{ "text": "Без id", "done": true, "createdAt": 5, "priority": 9, "unknownField": 1 }]
        }"##;
        let notes = from_json(text);
        assert_eq!(notes.keys().collect::<Vec<_>>(), vec!["2026-11-30", "2026-12-01"]);
        let day = &notes["2026-11-30"];
        assert_eq!(day.len(), 2, "пустая задача отброшена");
        assert_eq!((day[0].time.as_deref(), day[0].end_time.as_deref(), day[0].priority), (Some("10:30"), Some("11:00"), Some(3)));
        assert_eq!(day[0].tags.as_deref(), Some(&["работа".to_string()][..]));
        assert_eq!((day[1].repeat, day[1].done_on.as_ref().map(|v| v.len())), (Some(Repeat::Daily), Some(1)));
        let other = &notes["2026-12-01"][0];
        assert!(!other.id.is_empty() && other.done && other.priority.is_none(), "id выдан, недопустимый приоритет сброшен");
        assert!(from_json("{ broken").is_empty(), "испорченный файл — пустой список, а не паника");
        assert_eq!(from_json(&to_json(&notes)), notes, "запись и чтение дают то же самое");
    }

    #[test]
    fn done_move_and_remove() {
        let mut notes = NotesData::new();
        let base = d(2026, 11, 30);
        add(&mut notes, base, Note { id: "one".into(), text: "Разовая".into(), ..Default::default() });
        add(&mut notes, base, Note { id: "rep".into(), text: "Каждый день".into(), repeat: Some(Repeat::Daily), ..Default::default() });

        toggle_done(&mut notes, base, "one", base);
        assert!(notes["2026-11-30"][0].done);
        toggle_done(&mut notes, base, "one", base);
        assert!(!notes["2026-11-30"][0].done);

        // у повтора выполнение отмечается по дням и не трогает саму серию
        toggle_done(&mut notes, base, "rep", d(2026, 12, 2));
        let rep = &notes["2026-11-30"][1];
        assert!(!rep.done);
        assert_eq!(rep.done_on.as_deref(), Some(&["2026-12-02".to_string()][..]));
        toggle_done(&mut notes, base, "rep", d(2026, 12, 2));
        assert!(notes["2026-11-30"][1].done_on.is_none());

        move_to(&mut notes, base, "one", d(2026, 12, 5));
        assert_eq!(notes["2026-11-30"].len(), 1);
        assert_eq!(notes["2026-12-05"][0].id, "one");
        remove(&mut notes, d(2026, 12, 5), "one");
        assert!(!notes.contains_key("2026-12-05"), "пустой день удаляется из файла");
        remove(&mut notes, base, "rep");
        assert!(notes.is_empty());
    }

    #[test]
    fn actions_on_missing_day_or_task_change_nothing() {
        let mut notes = NotesData::new();
        let base = d(2026, 11, 30);
        add(&mut notes, base, Note { id: "one".into(), text: "Разовая".into(), ..Default::default() });
        let before = notes.clone();
        // день без задач и чужой id — ни паники, ни новых записей
        assert!(find_mut(&mut notes, d(2026, 12, 1), "one").is_none());
        toggle_done(&mut notes, d(2026, 12, 1), "one", base);
        toggle_done(&mut notes, base, "нет-такой", base);
        move_to(&mut notes, d(2026, 12, 1), "one", d(2026, 12, 5));
        move_to(&mut notes, base, "нет-такой", d(2026, 12, 5));
        move_to(&mut notes, base, "one", base);
        remove(&mut notes, d(2026, 12, 1), "one");
        assert_eq!(notes, before);
    }

    fn note(id: &str, text: &str) -> Note {
        Note { id: id.into(), text: text.into(), created_at: 1, ..Default::default() }
    }

    #[test]
    fn duplicate_makes_a_fresh_copy() {
        let mut notes = NotesData::new();
        let base = d(2026, 12, 18);
        add(&mut notes, base, Note { id: "a".into(), text: "Отчёт".into(), done: true, priority: Some(2), repeat: Some(Repeat::Daily), done_on: Some(vec!["2026-12-18".into()]), excluded_dates: vec!["2026-12-19".into()], ..Default::default() });
        duplicate(&mut notes, base, "a");
        duplicate(&mut notes, base, "нет");
        let list = &notes["2026-12-18"];
        assert_eq!(list.len(), 2);
        let copy = &list[1];
        assert_ne!(copy.id, "a");
        assert_eq!((copy.text.as_str(), copy.priority, copy.repeat), ("Отчёт", Some(2), Some(Repeat::Daily)));
        assert!(!copy.done && copy.done_on.is_none() && copy.excluded_dates.is_empty());
    }

    #[test]
    fn first_run_moves_electron_notes_once() {
        let dir = crate::config::test_dir("notes-first");
        let own = dir.join("notes.json");
        let electron = dir.join("electron-notes.json");
        std::fs::write(&electron, r#"{"2026-12-03":[{"id":"a","text":"Созвон","done":false,"createdAt":1}]}"#).unwrap();
        let (notes, _) = load_from(&own, &electron);
        assert_eq!(notes["2026-12-03"][0].text, "Созвон");
        assert!(own.exists());
        // удалённая у нас задача не возвращается из старой папки
        save_to(&own, &NotesData::new());
        assert!(load_from(&own, &electron).0.is_empty());
    }

    #[test]
    fn notes_survive_save_and_load() {
        let dir = crate::config::test_dir("notes-save");
        let own = dir.join("notes.json");
        let mut notes = NotesData::new();
        let mut n = note("a", "Отчёт");
        n.time = Some("09:15".into());
        n.priority = Some(2);
        n.tags = Some(vec!["работа".into()]);
        add(&mut notes, d(2026, 12, 3), n);
        let mut r = note("b", "Зарядка");
        r.repeat = Some(Repeat::Daily);
        r.done_on = Some(vec!["2026-12-03".into()]);
        add(&mut notes, d(2026, 12, 1), r);
        save_to(&own, &notes);
        assert!(!own.with_extension("json.tmp").exists());
        assert_eq!(load_from(&own, &dir.join("missing.json")).0, notes);
    }

    #[test]
    fn broken_or_non_utf8_file_is_kept_as_bad() {
        let dir = crate::config::test_dir("notes-broken");
        let own = dir.join("notes.json");
        let electron = dir.join("electron-notes.json");
        std::fs::write(&electron, r#"{"2026-12-03":[{"id":"a","text":"Старое","done":false,"createdAt":1}]}"#).unwrap();
        for bytes in [b"{\"2026-12-03\":[{\"id\":\"a\",\"text\":\"x\"".to_vec(), b"{\"2026-12-03\":[{\"id\":\"a\",\"text\":\"\xce\xf2\xf7\xb8\xf2\"}]}".to_vec()] {
            std::fs::write(&own, &bytes).unwrap();
            let (notes, err) = load_from(&own, &electron);
            assert!(err.is_some(), "причина — для crash.log");
            assert!(notes.is_empty(), "задачи версии на Electron не подставляются");
            assert_eq!(std::fs::read(&own).unwrap(), bytes, "сам файл не затёрт при чтении");
            assert_eq!(std::fs::read(own.with_extension("json.bad")).unwrap(), bytes, "задачи остались в копии");
        }
    }

    #[test]
    fn save_reports_failure() {
        let dir = crate::config::test_dir("notes-fail");
        assert!(!save_to(&dir.join("нет такой папки").join("notes.json"), &NotesData::new()));
        assert!(save_to(&dir.join("notes.json"), &NotesData::new()));
    }

    #[test]
    fn without_files_the_list_is_empty() {
        let dir = crate::config::test_dir("notes-none");
        assert!(load_from(&dir.join("notes.json"), &dir.join("missing.json")).0.is_empty());
    }

    #[test]
    fn move_to_another_day_and_back() {
        let mut notes = NotesData::new();
        add(&mut notes, d(2026, 12, 3), note("a", "Отчёт"));
        add(&mut notes, d(2026, 12, 3), note("b", "Письмо"));
        move_to(&mut notes, d(2026, 12, 3), "a", d(2026, 12, 5));
        assert_eq!(notes["2026-12-03"].len(), 1);
        assert_eq!(notes["2026-12-05"][0].id, "a");
        move_to(&mut notes, d(2026, 12, 3), "b", d(2026, 12, 5));
        assert!(!notes.contains_key("2026-12-03"), "опустевший день убран");
        assert_eq!(notes["2026-12-05"].len(), 2);
    }

    #[test]
    fn move_to_ignores_same_day_and_unknown_task() {
        let mut notes = NotesData::new();
        add(&mut notes, d(2026, 12, 3), note("a", "Отчёт"));
        let before = notes.clone();
        move_to(&mut notes, d(2026, 12, 3), "a", d(2026, 12, 3));
        move_to(&mut notes, d(2026, 12, 3), "нет", d(2026, 12, 4));
        move_to(&mut notes, d(2026, 12, 9), "a", d(2026, 12, 4));
        assert_eq!(notes, before);
    }

    #[test]
    fn remove_and_toggle_unknown_task_change_nothing() {
        let mut notes = NotesData::new();
        add(&mut notes, d(2026, 12, 3), note("a", "Отчёт"));
        let before = notes.clone();
        remove(&mut notes, d(2026, 12, 3), "нет");
        remove(&mut notes, d(2026, 12, 4), "a");
        toggle_done(&mut notes, d(2026, 12, 3), "нет", d(2026, 12, 3));
        assert_eq!(notes, before);
        remove(&mut notes, d(2026, 12, 3), "a");
        assert!(notes.is_empty(), "последняя задача дня удалена вместе с днём");
    }

    #[test]
    fn notes_file_sits_next_to_settings() {
        assert_eq!(path(), crate::config::data_dir().join("notes.json"));
        assert!(electron_path().ends_with(Path::new("World Clock Widget").join("notes.json")));
        let (mut notes, blocked) = load();
        assert!(!blocked);
        add(&mut notes, d(2026, 12, 3), Note { id: "t".into(), text: "Проверка".into(), ..Default::default() });
        save(&notes);
        assert!(load().0.contains_key("2026-12-03"));
        // нечитаемый файл: пустой список, копия .bad и запись в crash.log
        std::fs::write(path(), "{ broken").unwrap();
        assert_eq!(load(), (NotesData::new(), true));
        assert!(path().with_extension("json.bad").exists());
        let log = std::fs::read_to_string(crate::config::data_dir().join("crash.log")).unwrap();
        assert!(log.contains("notes.json не прочитан"));
    }

    #[test]
    fn day_with_only_blank_tasks_is_dropped() {
        let notes = from_json(r#"{"2026-12-03":[{"id":"a","text":"  ","done":false,"createdAt":1}],"2026-12-04":[{"id":"b","text":"Дело","done":false,"createdAt":2}]}"#);
        assert_eq!(notes.keys().collect::<Vec<_>>(), vec!["2026-12-04"]);
    }
}
