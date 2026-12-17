//! Окно карточек-напоминаний: небольшое окно без рамки в правом верхнем углу экрана, поверх всех окон.
//! Кнопки: «Подключиться» (если в событии есть ссылка на видеовстречу), «Отложить», «Закрыть».
use crate::agenda;
use crate::app::App;
use crate::fonts;
use crate::i18n::{t, tv};
use egui::{vec2, Button, CornerRadius, Frame, Margin, RichText, Stroke, ViewportBuilder, ViewportId};

const WIDTH: f32 = 470.0;
const CARD_H: f32 = 104.0;
/// Карточек на экране; остальные ждут своей очереди — о них говорит строка «Ещё N»
const SHOWN: usize = 4;
const MORE_H: f32 = 34.0;

fn height_id() -> egui::Id {
    egui::Id::NULL.with("notify-height")
}

/// Высота, которую окно напоминаний последний раз запросило для себя.
fn asked_height(ctx: &egui::Context) -> f32 {
    ctx.data(|d| d.get_temp(height_id())).unwrap_or(0.0)
}

pub fn show(ctx: &egui::Context, app: &mut App) {
    let n = app.reminders.cards.len();
    if n == 0 {
        return;
    }
    let monitor = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1920.0, 1080.0));
    let more = n.saturating_sub(SHOWN);
    let size = vec2(WIDTH, CARD_H * n.min(SHOWN) as f32 + 12.0 + if more > 0 { MORE_H } else { 0.0 });
    let builder = ViewportBuilder::default()
        .with_title("Windows Time Widget")
        .with_decorations(false)
        .with_taskbar(false)
        .with_resizable(false)
        .with_always_on_top()
        .with_inner_size(size)
        .with_position([monitor.x - size.x - 20.0, 20.0]);
    let m = app.m3().clone();
    let en = app.cfg.language == "en";
    let hour12 = app.cfg.format.hour12;
    let now = chrono::Local::now().naive_local();
    let cards = app.reminders.cards.clone();
    let mut dismiss = vec![];
    let mut snooze = vec![];
    let mut dismiss_all = false;
    crate::app::show_child(ctx, ViewportId::from_hash_of("notify"), builder, |ui, _class| {
        Frame::new().fill(m.surface_container_high).inner_margin(Margin::same(6)).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let content = ui.vertical(|ui| {
            for c in cards.iter().take(SHOWN) {
                Frame::new().fill(m.surface_container).stroke(Stroke::new(1.0, m.outline_variant)).corner_radius(CornerRadius::same(12)).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 3.0;
                    let when = match c.lead {
                        0 => t("Началось"),
                        l if l > 0 && c.start > now => tv("Через {n} мин", &[("n", &((c.start - now).num_seconds() as f64 / 60.0).ceil().max(1.0).to_string())]),
                        _ => t("Напоминание"),
                    };
                    ui.label(RichText::new(when.to_uppercase()).size(11.0).family(fonts::ui_bold()).color(m.primary));
                    ui.label(RichText::new(&c.title).size(15.0).family(fonts::ui_bold()));
                    let range = match c.end {
                        Some(e) if e > c.start => format!("{}–{}", agenda::format_hm(c.start, hour12), agenda::format_hm(e, hour12)),
                        _ => agenda::format_hm(c.start, hour12),
                    };
                    ui.label(RichText::new(format!("{} · {range}", crate::calendar::short_date(c.start.date(), en))).size(12.0).color(m.on_surface_variant));
                    ui.horizontal(|ui| {
                        // кнопка — только для ссылки, которую можно открыть (раньше небезопасная показывалась и не работала)
                        if let Some((url, service)) = c.join.as_ref().filter(|(u, _)| agenda::is_safe_url(u)) {
                            if ui.add(Button::new(RichText::new(tv("Подключиться · {s}", &[("s", service)])).color(m.on_primary)).fill(m.primary)).clicked() {
                                app.os.open_url(url);
                                dismiss.push(c.key.clone());
                            }
                        }
                        if ui.button(t("Отложить на 5 мин")).clicked() {
                            snooze.push(c.key.clone());
                        }
                        if ui.button(t("Закрыть")).clicked() {
                            dismiss.push(c.key.clone());
                        }
                    });
                });
                ui.add_space(4.0);
            }
            // больше четырёх — не прячем молча: сколько ещё ждёт и «Закрыть все»
            if more > 0 {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tv("Ещё напоминаний: {n}", &[("n", &more.to_string())])).size(12.0).color(m.on_surface_variant));
                    if ui.button(t("Закрыть все")).clicked() {
                        dismiss_all = true;
                    }
                });
            }
            });
            // окно — по настоящей высоте содержимого: оценка заранее обрезала четвёртую карточку и строку «Ещё…»
            // (запрашиваем, только когда нужная высота изменилась: иначе из-за округления масштаба экрана команда
            // уходила бы каждый кадр)
            let want = content.response.rect.height() + 12.0;
            if (want - asked_height(ui.ctx())).abs() > 1.0 {
                ui.ctx().data_mut(|d| d.insert_temp(height_id(), want));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(WIDTH, want)));
            }
            ui.set_min_height(ui.available_height());
        });
    });
    if dismiss_all {
        app.reminders.dismiss_all();
    }
    for key in dismiss {
        app.reminders.dismiss(&key);
    }
    for key in snooze {
        app.reminders.snooze(&key, now, 5);
    }
}


#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use crate::app::testkit;
    use crate::reminders::Card;
    use egui_kittest::kittest::Queryable;

    fn card(key: &str, lead: i64, start_in_min: i64, join: Option<(&str, &'static str)>) -> Card {
        let start = chrono::Local::now().naive_local() + chrono::Duration::minutes(start_in_min);
        Card { event_id: key.into(), key: key.into(), title: format!("Событие {key}"), start, end: Some(start + chrono::Duration::minutes(30)), lead, join: join.map(|(u, s)| (u.to_string(), s)) }
    }

    fn window(app: crate::app::App) -> egui_kittest::Harness<'static, crate::app::App> {
        testkit::harness(app, [1400.0, 900.0], |ui, app| super::show(ui.ctx(), app))
    }

    #[test]
    fn no_cards_no_window() {
        let (app, _k) = testkit::app("notify-empty");
        let h = window(app);
        assert!(h.query_by_label("Закрыть").is_none());
    }

    #[test]
    fn buttons_join_snooze_and_close() {
        let (mut app, k) = testkit::app("notify-buttons");
        app.reminders.cards = vec![card("a", 10, 10, Some(("https://zoom.us/j/1", "Zoom"))), card("b", 0, 0, None), card("c", -1, -5, None)];
        let mut h = window(app);
        // подписи: «через N мин», «началось», просто «напоминание»
        assert!(h.query_by_label_contains("ЧЕРЕЗ").is_some());
        assert!(h.query_by_label("НАЧАЛОСЬ").is_some());
        assert!(h.query_by_label("НАПОМИНАНИЕ").is_some());
        // «Подключиться» открывает встречу и убирает карточку
        h.get_by_label("Подключиться · Zoom").click();
        h.run();
        assert!(k.os.called("url https://zoom.us/j/1"));
        assert!(h.state().reminders.cards.iter().all(|c| c.key != "a"));
        // «Отложить» убирает карточку до срока, «Закрыть» — совсем
        h.get_all_by_label("Отложить на 5 мин").next().unwrap().click();
        h.run();
        assert_eq!(h.state().reminders.cards.len(), 1);
        h.get_by_label("Закрыть").click();
        h.run();
        assert!(h.state().reminders.cards.is_empty());
    }

    #[test]
    fn unsafe_link_is_not_opened() {
        let (mut app, k) = testkit::app("notify-unsafe");
        let mut c = card("x", 5, 5, Some(("javascript:alert(1)", "Zoom")));
        c.end = None;
        app.reminders.cards = vec![c];
        let h = window(app);
        assert!(h.query_by_label("Подключиться · Zoom").is_none(), "небезопасная ссылка — кнопки нет");
        assert!(!k.os.called("url"));
    }

    #[test]
    fn more_than_four_says_how_many_wait_and_closes_all() {
        let (mut app, _k) = testkit::app("notify-more");
        app.reminders.cards = (0..6).map(|i| card(&i.to_string(), 10, 10 + i, None)).collect();
        let mut h = window(app);
        assert_eq!(h.get_all_by_label("Закрыть").count(), 4, "на экране четыре карточки");
        assert!(h.query_by_label("Ещё напоминаний: 2").is_some());
        // закрыли одну — пятая заняла её место
        h.get_all_by_label("Закрыть").next().unwrap().click();
        h.run();
        assert!(h.query_by_label("Ещё напоминаний: 1").is_some());
        h.get_by_label("Закрыть все").click();
        h.run();
        assert!(h.state().reminders.cards.is_empty());
    }

    fn requested_height(h: &egui_kittest::Harness<'static, crate::app::App>) -> f32 {
        super::asked_height(&h.ctx)
    }

    #[test]
    fn window_grows_to_fit_all_shown_cards_and_the_more_line() {
        let (mut app, _k) = testkit::app("notify-size-1");
        app.reminders.cards = vec![card("0", 10, 10, None)];
        let one = requested_height(&window(app));
        let (mut app, _k) = testkit::app("notify-size-6");
        app.reminders.cards = (0..6).map(|i| card(&i.to_string(), 10, 10 + i, None)).collect();
        let six = requested_height(&window(app));
        assert!(one > 0.0);
        // четыре карточки целиком (у каждой та же высота, что у одиночной) и ещё строка «Ещё напоминаний»
        assert!(six >= (one - 12.0) * 4.0 + 12.0 + 15.0, "одна {one}, шесть {six}");
    }
}
