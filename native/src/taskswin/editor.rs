//! Черновик хранит выбранное время отдельно от названия и не меняет notes до сохранения.
use super::*;
use crate::planner::{hm, minute, Lane};
use chrono::NaiveTime;
use chrono_tz::Tz;

pub(super) struct Draft {
    pub page: NaiveDate,
    pub zone: Tz,
    pub text: String,
    pub original: Option<(NaiveDate, Note)>,
    pub anchor: Option<i32>,
    pub focus: bool,
    initial: (String, String, String),
    date: String,
    start: String,
    end: String,
    meeting: bool,
    participants: String,
    location: String,
    url: String,
    description: String,
    tags: String,
    priority: u8,
    repeat: Option<Repeat>,
    lane: Lane,
}

fn opt(s: &str) -> Option<String> {
    (!s.trim().is_empty()).then(|| s.trim().to_owned())
}

impl Draft {
    fn new(app: &App, note: &Note) -> Self {
        Self {
            page: app.selected,
            zone: app.cfg.calendar.work.zone(),
            text: note.text.clone(),
            original: None,
            anchor: None,
            focus: true,
            initial: Default::default(),
            date: tasks::date_key(app.selected),
            start: String::new(),
            end: String::new(),
            meeting: note.meeting.unwrap_or_else(|| planner::is_meeting(&note.text)),
            participants: note.participants.clone().unwrap_or_default(),
            location: note.location.clone().unwrap_or_default(),
            url: note.meeting_url.clone().unwrap_or_default(),
            description: note.description.clone().unwrap_or_default(),
            tags: note.tags.clone().unwrap_or_default().join(" "),
            priority: note.priority.unwrap_or(0),
            repeat: note.repeat,
            lane: Lane::of(note, app.selected),
        }
    }

    pub fn matches(&self, it: &AgendaItem) -> bool {
        self.original
            .as_ref()
            .is_some_and(|(base, n)| it.base_date == Some(*base) && it.note_id.as_ref() == Some(&n.id))
    }

    pub fn series(&self) -> bool {
        self.original.as_ref().is_some_and(|(_, n)| n.repeat.is_some())
    }

    pub fn span(&self) -> Option<(i32, i32)> {
        if self.series() || tasks::parse_key(&self.date) != Some(self.page) {
            return None;
        }
        let mins = |s: &str| {
            let time = clean_time(s)?;
            let (h, m) = time.split_once(':')?;
            Some(h.parse::<i32>().ok()? * 60 + m.parse::<i32>().ok()?)
        };
        let a = mins(&self.start)?;
        let b = if self.end.trim() == "24:00" {
            1440
        } else if self.end.trim().is_empty() {
            (a + 30).min(1440)
        } else {
            mins(&self.end)?
        };
        (b > a).then_some((a, b))
    }

    pub fn set_range(&mut self, a: i32, b: i32) {
        self.start = hm(a);
        self.end = hm(b);
        self.date = tasks::date_key(self.page);
        self.anchor = None;
        if self.lane == Lane::Backlog {
            self.lane = Lane::Scheduled;
        }
    }

    fn validate(&self) -> Result<NaiveDate, String> {
        let day = tasks::parse_key(self.date.trim())
            .filter(|v| (1..=9999).contains(&v.year()))
            .ok_or_else(|| t("Укажите дату в формате ГГГГ-ММ-ДД"))?;
        let (start, end) = (clean_time(&self.start), clean_time(&self.end));
        let midnight = self.end.trim() == "24:00";
        if (!self.start.trim().is_empty() && start.is_none())
            || (!midnight && !self.end.trim().is_empty() && end.is_none())
        {
            return Err(t("Введите время от 00:00 до 23:59"));
        }
        if start.is_some() && end.is_some() && end_after(start.as_deref(), end).is_none() {
            return Err(t("Окончание должно быть позже начала"));
        }
        if self.meeting && !self.url.trim().is_empty() && !agenda::is_safe_url(self.url.trim()) {
            return Err(t("Укажите ссылку с https:// или http://"));
        }
        Ok(day)
    }

    fn save(&self, app: &mut App, day: NaiveDate) -> Result<Option<(NaiveDate, Note)>, String> {
        let mut n = self.original.as_ref().map(|(_, n)| n.clone()).unwrap_or_else(|| Note {
            id: tasks::new_id(),
            created_at: chrono::Utc::now().timestamp_millis(),
            ..Default::default()
        });
        n.text = self.text.trim().to_owned();
        n.meeting = Some(self.meeting);
        n.participants = opt(&self.participants);
        n.location = opt(&self.location);
        n.meeting_url = opt(&self.url);
        n.description = opt(&self.description);
        n.priority = (self.priority > 0).then_some(self.priority);
        let tags: Vec<_> = self
            .tags
            .split_whitespace()
            .map(|s| s.trim_start_matches('#'))
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();
        n.tags = (!tags.is_empty()).then_some(tags);
        let was_repeat = n.repeat;
        n.repeat = self.repeat;
        if n.repeat.is_none() {
            n.done = self.lane == Lane::Done;
            n.stage = match self.lane {
                Lane::Active => Some(tasks::Stage::Active),
                Lane::Backlog => Some(tasks::Stage::Backlog),
                _ => None,
            };
            n.done_on = None;
            n.excluded_dates.clear();
            n.repeat_zone = None;
        } else {
            n.stage = None;
        }
        let mut base = self.original.as_ref().map_or(day, |(d, _)| *d);
        if self.original.is_none()
            || self.date != self.initial.0
            || self.start != self.initial.1
            || self.end != self.initial.2
            || (was_repeat.is_none() && n.repeat.is_some())
        {
            base = day;
            if let Some(start) = clean_time(&self.start) {
                let zone = if self.series() { planner::system() } else { self.zone };
                let length = timeline::length(day, zone, &start, &self.end)?;
                base = planner::schedule(&mut n, day, &start, zone, length).ok_or_else(planner_ui::bad_time)?;
                if self.series() && n.repeat.is_some() {
                    n.repeat_zone = self.original.as_ref().and_then(|(_, old)| old.repeat_zone.clone());
                }
                if self.end.trim().is_empty() {
                    n.end_time = None;
                    n.duration_minutes = None;
                }
            } else {
                n.time = None;
                n.end_time = None;
                n.duration_minutes = None;
                n.repeat_zone = None;
            }
        }
        if let Some((old, before)) = &self.original {
            let current = tasks::find_mut(&mut app.notes, *old, &before.id)
                .filter(|x| *x == before)
                .ok_or_else(|| t("Задача изменилась. Откройте её заново."))?;
            *current = n;
            tasks::move_to(&mut app.notes, *old, &before.id, base);
            app.notes_changed();
            Ok(None)
        } else {
            tasks::add(&mut app.notes, base, n.clone());
            app.notes_changed();
            Ok(Some((base, n)))
        }
    }
}

fn resume(app: &mut App, st: &mut TasksUi) -> bool {
    if let Some(d) = &st.editing {
        select_day(app, d.page);
        app.workspace.visit(Page::Day);
        st.plan.message = t("Сначала сохраните или отмените открытый черновик.");
        st.plan.export = None;
        st.timeline.show_form = true;
        return true;
    }
    false
}

pub(super) fn open(app: &mut App, st: &mut TasksUi, it: &AgendaItem) {
    if resume(app, st) {
        return;
    }
    let Some((id, base)) = it.note_id.as_ref().zip(it.base_date) else {
        return;
    };
    let Some(n) = app
        .notes
        .get(&tasks::date_key(base))
        .and_then(|list| list.iter().find(|n| &n.id == id))
    else {
        return;
    };
    let mut d = Draft::new(app, n);
    if n.repeat.is_some() {
        d.date = tasks::date_key(base);
        d.start = n.time.clone().unwrap_or_default();
        d.end = n.end_time.clone().unwrap_or_default();
    } else {
        d.date = tasks::date_key(it.start.map_or(base, |v| v.date()));
        if let Some(s) = it.start {
            d.start = hm(minute(s));
            if let Some(e) = it.end.filter(|_| n.end_time.is_some() || n.duration_minutes.is_some()) {
                if e.date() == s.date() {
                    d.end = hm(minute(e));
                } else if minute(e) == 0 {
                    d.end = "24:00".into();
                }
            }
        }
    }
    d.initial = (d.date.clone(), d.start.clone(), d.end.clone());
    d.original = Some((base, n.clone()));
    st.editing = Some(d);
    st.plan.export = None;
    st.plan.message.clear();
    st.timeline.show_form = true;
}

pub(super) fn begin(app: &mut App, st: &mut TasksUi, span: Option<(i32, i32)>) {
    if resume(app, st) {
        return;
    }
    let entry = planner::parse(
        &st.input,
        app.selected,
        app.cfg.calendar.work.zone(),
        chrono::Utc::now(),
        false,
    );
    let p = entry.task;
    let n = Note {
        text: p.title,
        priority: p.priority,
        repeat: p.repeat,
        tags: Some(p.tags),
        description: entry.description,
        ..Default::default()
    };
    let mut d = Draft::new(app, &n);
    if let Some((a, b)) = span {
        d.set_range(a, b);
    } else {
        let mut day = p.date;
        d.start = p.time.unwrap_or_default();
        d.end = p.end_time.unwrap_or_default();
        if !d.start.is_empty() {
            let at = |s: &str| NaiveTime::parse_from_str(s, "%H:%M").ok().map(|t| p.date.and_time(t));
            if let Some(source) = at(&d.start) {
                if let Some(start) = planner::convert(source, entry.zone, d.zone) {
                    day = start.date();
                    d.start = hm(minute(start));
                    let end = at(&d.end).or_else(|| entry.duration.map(|v| source + Duration::minutes(i64::from(v))));
                    if let Some(end) = end.and_then(|v| planner::convert(v, entry.zone, d.zone)) {
                        d.end = if end.date() > day && minute(end) == 0 {
                            "24:00".into()
                        } else {
                            hm(minute(end))
                        };
                    }
                }
            }
        }
        d.date = tasks::date_key(day);
    }
    st.editing = Some(d);
    st.plan.export = None;
    st.plan.message.clear();
    st.timeline.show_form = true;
}

/// Панель сохранения остаётся доступной при прокрутке длинной формы.
pub(super) fn header(ui: &mut Ui, app: &mut App, st: &mut TasksUi, m: &M3) {
    let Some(d) = st.editing.as_mut() else { return };
    let mut save = false;
    let mut close = false;
    let day = d.validate();
    let enabled = day.is_ok() && !d.text.trim().is_empty();
    ui.horizontal(|ui| {
        let width = (ui.available_width() - 244.0).max(100.0);
        let title = ui.add_sized(
            [width, 38.0],
            TextEdit::singleline(&mut d.text)
                .hint_text(t("Название"))
                .font(FontId::proportional(17.0))
                .margin(vec2(10.0, 7.0)),
        );
        if std::mem::take(&mut d.focus) {
            title.request_focus();
        }
        save = ui
            .add_enabled(
                enabled,
                Button::new(RichText::new(t("Сохранить")).color(m.on_primary))
                    .fill(m.primary)
                    .min_size(vec2(94.0, 36.0)),
            )
            .on_hover_text("Ctrl+Enter")
            .clicked()
            || (enabled && ui.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Enter)));
        close = ui.button(t("Отмена")).clicked();
        let x = ui.button("×").on_hover_text(t("Закрыть редактор"));
        x.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t("Закрыть редактор")));
        close |= x.clicked();
    });
    if let Err(e) = &day {
        ui.colored_label(m.error, e);
    }
    if let Ok(date) = day {
        if save {
            match d.save(app, date) {
                Ok(result) => {
                    if let Some((_, old)) = &d.original {
                        if st.focus_id.as_ref() == Some(&old.id) {
                            app.rename_focus(&old.text, d.text.trim());
                        }
                    }
                    if let Some((base, n)) = result {
                        st.undo = Some(Undo::Added(base, n));
                        st.input.clear();
                    }
                    if d.lane == Lane::Backlog && d.repeat.is_none() {
                        app.workspace.visit(Page::Board);
                    } else if !d.series() {
                        select_day(app, date);
                    }
                    close = true;
                }
                Err(e) => st.plan.message = e,
            }
        }
    }
    if close {
        st.editing = None;
        st.plan.message.clear();
        st.timeline.show_form = false;
    }
    ui.add_space(8.0);
}

pub(super) fn form(ui: &mut Ui, d: &mut Draft, m: &M3) {
    ScrollArea::vertical()
        .id_salt(("editor", d.page, d.original.as_ref().map(|(_, n)| &n.id)))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 9.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(if d.original.is_some() {
                        t("Редактирование")
                    } else {
                        t("Создание")
                    })
                    .size(16.0)
                    .family(fonts::ui_bold()),
                );
                ui.selectable_value(&mut d.meeting, false, t("Задача"));
                ui.selectable_value(&mut d.meeting, true, t("Встреча"));
            });
            ui.separator();
            if d.series() {
                ui.label(
                    RichText::new(t(
                        "Изменения затронут всю серию. Дата и время начала указаны по Windows.",
                    ))
                    .color(m.primary),
                );
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(t("Дата"));
                ui.add_enabled(
                    !d.series(),
                    TextEdit::singleline(&mut d.date)
                        .desired_width(102.0)
                        .hint_text("YYYY-MM-DD"),
                );
                ui.label(
                    RichText::new(if d.series() {
                        t("Время Windows")
                    } else {
                        crate::cities::city_name(d.zone.name(), crate::i18n::is_en())
                    })
                    .color(m.on_surface_variant),
                );
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(t("Время"));
                let edit = ui.add(
                    TextEdit::singleline(&mut d.start)
                        .hint_text("15:00")
                        .desired_width(60.0),
                );
                ui.label("–");
                let end = ui.add(TextEdit::singleline(&mut d.end).hint_text("16:00").desired_width(60.0));
                if edit.changed() || end.changed() {
                    d.anchor = None;
                    if d.lane == Lane::Backlog && !d.start.is_empty() {
                        d.lane = Lane::Scheduled;
                    }
                }
                if let Some((a, b)) = d.span() {
                    ui.label(RichText::new(planner_ui::duration(b - a)).color(m.primary));
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(t("Повтор"));
                egui::ComboBox::from_id_salt("repeat")
                    .width(185.0)
                    .selected_text(repeat_label(d.repeat))
                    .show_ui(ui, |ui| {
                        for (r, _) in REPEATS {
                            ui.selectable_value(&mut d.repeat, r, repeat_label(r));
                        }
                    });
            });
            if d.repeat.is_none() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(t("Статус"));
                    for l in Lane::ALL {
                        ui.selectable_value(&mut d.lane, l, planner_ui::lane_name(l));
                    }
                });
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(t("Приоритет"));
                for (v, label) in [(0u8, "—"), (1, "!"), (2, "!!"), (3, "!!!")] {
                    let tip = match v {
                        1 => t("Низкий"),
                        2 => t("Средний"),
                        3 => t("Высокий"),
                        _ => t("Без приоритета"),
                    };
                    if ui
                        .add(Button::new(label).selected(d.priority == v))
                        .on_hover_text(tip)
                        .clicked()
                    {
                        d.priority = v;
                    }
                }
            });
            ui.add(
                TextEdit::singleline(&mut d.tags)
                    .hint_text(t("Теги через пробел"))
                    .desired_width(f32::INFINITY),
            );
            if d.meeting {
                ui.label(RichText::new(t("Участники и место")).family(fonts::ui_bold()));
                ui.add(
                    TextEdit::singleline(&mut d.participants)
                        .hint_text(t("Имена или адреса участников"))
                        .desired_width(f32::INFINITY),
                );
                ui.add(
                    TextEdit::singleline(&mut d.location)
                        .hint_text(t("Место или переговорная"))
                        .desired_width(f32::INFINITY),
                );
                ui.add(
                    TextEdit::singleline(&mut d.url)
                        .hint_text(t("Ссылка на встречу"))
                        .desired_width(f32::INFINITY),
                );
            }
            ui.label(
                RichText::new(if d.meeting {
                    t("Повестка")
                } else {
                    t("Описание")
                })
                .family(fonts::ui_bold()),
            );
            ui.add(
                TextEdit::multiline(&mut d.description)
                    .hint_text(t("Описание, ссылка на встречу"))
                    .desired_width(f32::INFINITY)
                    .desired_rows(5)
                    .margin(vec2(10.0, 8.0)),
            );
            if d.meeting {
                ui.label(
                    RichText::new(t("Участники сохранены только в карточке. Приглашения не отправляются."))
                        .size(12.0)
                        .color(m.on_surface_variant),
                );
            }
        });
}
