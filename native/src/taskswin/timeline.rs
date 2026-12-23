//! Прокручиваемые сутки в рабочем поясе. Перетаскивание хранит исходный
//! интервал, запись в notes выполняется только при отпускании кнопки.
use super::*;
use chrono::{NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use egui::{CursorIcon, Rect, StrokeKind};
use planner::hm;

const HOUR: f32 = 72.0;
const STEP: i32 = 15;
#[derive(Default)]
pub(super) struct State {
    page: Option<(NaiveDate, Tz)>,
    drag: Option<Drag>,
    pub show_form: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Grab {
    New,
    Move,
    Top,
    Bottom,
}

struct Drag {
    grab: Grab,
    anchor: f32,
    start: i32,
    end: i32,
    key: Option<String>,
}

fn snap(m: f32) -> i32 {
    ((m / STEP as f32).round() as i32 * STEP).clamp(0, 1440)
}
fn between(a: i32, b: i32) -> (i32, i32) {
    let start = a.min(b).min(1440 - STEP);
    (start, a.max(b).max(start + STEP))
}

impl Drag {
    fn span(&self, m: f32) -> (i32, i32) {
        match self.grab {
            Grab::New => between(self.start, snap(m)),
            Grab::Move => {
                let len = self.end - self.start;
                let start = snap(self.start as f32 + m - self.anchor).min(1440 - len);
                (start, start + len)
            }
            Grab::Top => (snap(m).min(self.end - STEP), self.end),
            Grab::Bottom => (self.start, snap(m).max(self.start + STEP)),
        }
    }
}

fn edge(rect: Rect, y: f32) -> Grab {
    let h = (rect.height() * 0.26).min(7.0);
    if y <= rect.top() + h {
        Grab::Top
    } else if y >= rect.bottom() - h {
        Grab::Bottom
    } else {
        Grab::Move
    }
}

fn handles(p: &egui::Painter, r: Rect, c: Color32) {
    for y in [r.top(), r.bottom()] {
        p.rect_filled(
            Rect::from_center_size(pos2(r.center().x, y), vec2(24.0_f32.min(r.width()), 4.0)),
            2,
            c,
        );
    }
}

fn cursor(grab: Grab) -> CursorIcon {
    match grab {
        Grab::Move => CursorIcon::Grab,
        Grab::Top | Grab::Bottom => CursorIcon::ResizeVertical,
        Grab::New => CursorIcon::Crosshair,
    }
}

/// Реальная длительность между показаниями часов с учётом перехода на летнее время.
pub(super) fn length(day: NaiveDate, zone: Tz, start: &str, end: &str) -> Result<u16, String> {
    if end.trim().is_empty() {
        return Ok(30);
    }
    let time = |s: &str| {
        let local = if s.trim() == "24:00" {
            day.succ_opt()?.and_time(NaiveTime::MIN)
        } else {
            day.and_time(NaiveTime::parse_from_str(&clean_time(s)?, "%H:%M").ok()?)
        };
        zone.from_local_datetime(&local).single()
    };
    let diff = time(end).ok_or_else(planner_ui::bad_time)? - time(start).ok_or_else(planner_ui::bad_time)?;
    u16::try_from(diff.num_minutes())
        .ok()
        .filter(|v| *v > 0)
        .ok_or_else(planner_ui::bad_time)
}

fn move_note(app: &mut App, st: &mut TasksUi, it: &AgendaItem, a: i32, b: i32) -> Result<(), String> {
    let Some((id, old)) = it.note_id.as_deref().zip(it.base_date) else {
        return Ok(());
    };
    let zone = app.cfg.calendar.work.zone();
    let len = length(app.selected, zone, &hm(a), &hm(b))?;
    let Some(n) = tasks::find_mut(&mut app.notes, old, id) else {
        return Ok(());
    };
    if n.repeat.is_some() {
        return Ok(());
    }
    let before = Box::new(n.clone());
    let new = planner::schedule(n, app.selected, &hm(a), zone, len).ok_or_else(planner_ui::bad_time)?;
    st.undo = Some(Undo::Moved {
        old,
        before,
        new,
        after: Box::new(n.clone()),
    });
    tasks::move_to(&mut app.notes, old, id, new);
    app.notes_changed();
    st.plan.message.clear();
    Ok(())
}

fn choose(app: &mut App, st: &mut TasksUi, range: (i32, i32), click: bool) {
    let (a, b) = range;
    if let Some(d) = st.editing.as_mut().filter(|d| d.page == app.selected) {
        if d.series() {
            return;
        }
        if let Some(start) = d.anchor.filter(|_| click) {
            let (x, y) = between(start, a);
            d.set_range(x, y);
            d.focus = d.text.is_empty();
        } else {
            d.set_range(a, b);
            d.anchor = click.then_some(a);
        }
    } else {
        editor::begin(app, st, Some(range));
        if let Some(d) = &mut st.editing {
            d.anchor = click.then_some(a);
        }
    }
    st.timeline.show_form = st.editing.as_ref().is_some_and(|d| d.anchor.is_none());
}

pub(super) fn show(ui: &mut Ui, app: &mut App, st: &mut TasksUi, m: &M3, items: &[AgendaItem]) {
    use egui::scroll_area::{DragScroll, ScrollSource};
    let day = app.selected;
    let w = app.cfg.calendar.work.clone();
    let zone = w.zone();
    let now = Utc::now().with_timezone(&zone).naive_local();
    let editing = st.editing.as_ref().is_some_and(|d| d.page == day);
    let series = editing && st.editing.as_ref().is_some_and(|d| d.series() || d.zone != zone);
    let mut events: Vec<_> = items
        .iter()
        .filter_map(|it| planner::interval(it, day).map(|(a, b)| (a, b, it)))
        .collect();
    events.sort_by_key(|e| e.0);
    let width = ui.available_width();
    let mut scroll = ScrollArea::vertical()
        .id_salt(("schedule", day))
        .scroll_source(ScrollSource {
            drag: DragScroll::Never,
            ..ScrollSource::ALL
        })
        .auto_shrink([false, false]);
    if st.timeline.page != Some((day, zone)) {
        st.timeline.page = Some((day, zone));
        st.timeline.drag = None;
        let first = events.first().map_or(w.start, |x| x.0.min(w.start));
        scroll = scroll.vertical_scroll_offset((first / 60 - 1).max(0) as f32 * HOUR);
    }
    scroll.show(ui, |ui| {
        let (area, _) = ui.allocate_exact_size(vec2((width - 12.0).max(100.0), 24.0 * HOUR + 32.0), Sense::hover());
        let y = |v: i32| area.top() + 14.0 + v as f32 * HOUR / 60.0;
        let at = |py: f32| ((py - y(0)) * 60.0 / HOUR).clamp(0.0, 1440.0);
        let press = ui.input(|i| i.pointer.press_origin());
        let x = area.left() + 49.0;
        let r = area.right() - 3.0;
        let p = ui.painter().clone();
        p.rect_filled(area, 12, m.surface_container_low);
        let range = |a, b| Rect::from_min_max(pos2(x, y(a)), pos2(r, y(b)));
        p.rect_filled(range(w.start, w.end), 4, alpha(m.primary, 0.045));
        for v in (0..=1440).step_by(30) {
            let full = v % 60 == 0;
            p.hline(
                x..=r,
                y(v),
                Stroke::new(1.0, alpha(m.outline_variant, if full { 0.65 } else { 0.23 })),
            );
            if full {
                p.text(
                    pos2(x - 8.0, y(v)),
                    Align2::RIGHT_CENTER,
                    hm(v),
                    FontId::proportional(11.5),
                    m.on_surface_variant,
                );
            }
        }
        if w.lunch {
            let rect = range(w.lunch_start, w.lunch_end);
            p.rect_filled(rect, 4, alpha(m.on_surface, 0.05));
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                t("Обед"),
                FontId::proportional(12.0),
                m.on_surface_variant,
            );
        }
        let body = range(0, 1440);
        let bg = ui.interact(body, ui.scope_id().with(("day-line", day)), Sense::click_and_drag());
        bg.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, t("Шкала дня")));
        let mut over = false;
        // Группы пересекающихся встреч делят ширину только на время конфликта.
        let mut i = 0;
        while i < events.len() {
            let mut j = i;
            let mut end = events[i].1;
            let mut lanes = Vec::<i32>::new();
            let mut layout = Vec::new();
            while j < events.len() && events[j].0 < end {
                let (a, b, _) = events[j];
                let idx = lanes.iter().position(|v| *v <= a).unwrap_or(lanes.len());
                if idx == lanes.len() {
                    lanes.push(b)
                } else {
                    lanes[idx] = b;
                }
                layout.push(idx);
                end = end.max(b);
                j += 1;
            }
            let col = (r - x) / lanes.len() as f32;
            for (k, &idx) in layout.iter().enumerate() {
                let (a, b, it) = events[i + k];
                if editing && !series && st.editing.as_ref().is_some_and(|d| d.span().is_some() && d.matches(it)) {
                    continue;
                }
                let rect = Rect::from_min_size(
                    pos2(x + idx as f32 * col, y(a) + 1.0),
                    vec2((col - 2.0).max(1.0), (y(b) - y(a) - 2.0).max(4.0)),
                );
                let color = if it.done {
                    m.outline
                } else if !it.local || it.meeting {
                    m.tertiary
                } else if it.priority == 3 {
                    m.error
                } else {
                    m.primary
                };
                p.rect_filled(rect, 6, m.surface_container_high);
                p.rect_filled(rect, 6, alpha(color, 0.10));
                p.rect_stroke(rect, 6, Stroke::new(1.0, alpha(color, 0.3)), StrokeKind::Inside);
                p.vline(rect.left() + 2.0, rect.y_range(), Stroke::new(3.0, color));
                let times = format!("{} – {}", hm(a), hm(b));
                let clip = p.with_clip_rect(rect.intersect(p.clip_rect()));
                clip.text(
                    rect.left_top() + vec2(9.0, 2.0),
                    Align2::LEFT_TOP,
                    &it.title,
                    FontId::new(13.0, fonts::ui_bold()),
                    m.on_surface,
                );
                if rect.height() >= 34.0 {
                    clip.text(
                        rect.left_top() + vec2(9.0, 18.0),
                        Align2::LEFT_TOP,
                        &times,
                        FontId::proportional(12.0),
                        m.on_surface_variant,
                    );
                }

                let movable = !editing
                    && it.local
                    && it.repeat.is_none()
                    && b - a >= STEP
                    && it.start.is_some_and(|s| s.date() == day)
                    && it
                        .end
                        .is_some_and(|e| e <= day.and_time(NaiveTime::MIN) + Duration::days(1));
                let hit = ui.interact(
                    rect,
                    ui.scope_id().with(("event", &it.id)),
                    if movable {
                        Sense::click_and_drag()
                    } else {
                        Sense::click()
                    },
                );
                hit.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, it.local, format!("{}  {times}", it.title))
                });
                over |= hit.contains_pointer();
                if let Some(pt) = hit.hover_pos() {
                    if movable {
                        handles(&p, rect, color);
                        ui.ctx().set_cursor_icon(cursor(edge(rect, pt.y)));
                    } else if it.local {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    hit.clone().on_hover_text(format!("{}  ·  {times}", it.title));
                }
                if hit.clicked() && it.local && !editing {
                    editor::open(app, st, it);
                }
                if movable && hit.drag_started() {
                    if let Some(pt) = press {
                        st.timeline.drag = Some(Drag {
                            grab: edge(rect, pt.y),
                            anchor: at(pt.y),
                            start: a,
                            end: b,
                            key: Some(it.id.clone()),
                        });
                    }
                }
            }
            i = j;
        }
        if now.date() == day {
            let pos = y(planner::minute(now));
            p.hline(x..=r, pos, Stroke::new(1.5, m.error));
            p.circle_filled(pos2(x, pos), 3.0, m.error);
        }
        let draft = st
            .editing
            .as_ref()
            .filter(|d| d.page == day && !series)
            .and_then(|d| d.span());
        if let Some((a, b)) = draft {
            let rect = range(a, b);
            let hit = ui.interact(rect, ui.scope_id().with("draft"), Sense::click_and_drag());
            hit.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} – {}", hm(a), hm(b))));
            over |= hit.contains_pointer();
            if let Some(pt) = hit.hover_pos() {
                ui.ctx().set_cursor_icon(cursor(edge(rect, pt.y)));
            }
            if hit.drag_started() {
                if let Some(pt) = press {
                    st.timeline.drag = Some(Drag {
                        grab: edge(rect, pt.y),
                        anchor: at(pt.y),
                        start: a,
                        end: b,
                        key: None,
                    });
                }
            } else if hit.clicked() {
                if let Some(pt) = hit.interact_pointer_pos() {
                    let v = snap(at(pt.y));
                    choose(app, st, (v.min(1425), (v + 30).min(1440)), true);
                }
            }
        }
        if !series {
            if bg.drag_started() {
                if let Some(pt) = press {
                    let anchor = at(pt.y);
                    let a = snap(anchor);
                    st.timeline.drag = Some(Drag {
                        grab: Grab::New,
                        anchor,
                        start: a,
                        end: (a + 30).min(1440),
                        key: None,
                    });
                }
            }
            if bg.clicked() && !over {
                if let Some(pt) = bg.interact_pointer_pos() {
                    let a = snap(at(pt.y));
                    if a == 1440 && st.editing.as_ref().is_some_and(|d| d.anchor.is_some()) {
                        choose(app, st, (1440, 1440), true);
                    } else {
                        choose(app, st, (a.min(1425), (a + 30).min(1440)), true);
                    }
                }
            }
        }
        let (pointer, down, released, cancel) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if cancel || (!down && !released) {
            st.timeline.drag = None;
        }
        let mut preview = draft;
        if let (Some(d), Some(pt)) = (&st.timeline.drag, pointer) {
            let (a, b) = d.span(at(pt.y));
            preview = Some((a, b));
            ui.ctx().set_cursor_icon(if d.grab == Grab::Move {
                CursorIcon::Grabbing
            } else {
                cursor(d.grab)
            });
            let clip = ui.clip_rect();
            if down && (pt.y < clip.top() + 18.0 || pt.y > clip.bottom() - 18.0) {
                ui.scroll_with_delta(vec2(0.0, if pt.y < clip.top() + 18.0 { 6.0 } else { -6.0 }));
                ui.ctx().request_repaint();
            }
            if released {
                if let Some(id) = &d.key {
                    if (a, b) != (d.start, d.end) {
                        if let Some(it) = items.iter().find(|it| it.id == *id) {
                            if let Err(e) = move_note(app, st, it, a, b) {
                                st.plan.message = e;
                            }
                        }
                    }
                } else {
                    choose(app, st, (a, b), false);
                }
                st.timeline.drag = None;
            }
        } else if !over && !series {
            if let Some(pt) = bg.hover_pos() {
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                let a = snap(at(pt.y));
                if let Some(anchor) = st.editing.as_ref().filter(|d| d.page == day).and_then(|d| d.anchor) {
                    preview = Some(between(anchor, a));
                } else if draft.is_none() {
                    let rect = range(a.min(1425), (a + 30).min(1440));
                    p.rect_filled(rect, 4, alpha(m.primary, 0.10));
                    p.text(
                        rect.left_center() + vec2(9.0, 0.0),
                        Align2::LEFT_CENTER,
                        format!("+  {}", hm(a.min(1425))),
                        FontId::proportional(13.0),
                        m.primary,
                    );
                }
            }
        }
        if let Some((a, b)) = preview {
            let rect = range(a, b);
            p.rect_filled(rect, 6, alpha(m.primary, 0.23));
            p.rect_stroke(rect, 6, Stroke::new(1.8, m.primary), StrokeKind::Inside);
            handles(&p, rect, m.primary);
            let text = format!("{} – {}   ·   {}", hm(a), hm(b), planner_ui::duration(b - a));
            let line = (rect.top() + 15.0)
                .min(rect.center().y)
                .max(ui.clip_rect().top() + 12.0)
                .min(rect.bottom() - 4.0);
            p.with_clip_rect(rect.intersect(p.clip_rect())).text(
                pos2(x + 10.0, line),
                Align2::LEFT_CENTER,
                text,
                FontId::new(13.0, fonts::ui_bold()),
                m.on_surface,
            );
        }
    });
}
