//! Окно карточек-напоминаний: небольшое окно без рамки в правом верхнем углу экрана, поверх всех окон.
//! Кнопки: «Подключиться» (если в событии есть ссылка на видеовстречу), «Отложить», «Закрыть».
use crate::agenda;
use crate::app::App;
use crate::fonts;
use crate::i18n::{t, tv};
use crate::platform;
use egui::{vec2, Button, CornerRadius, Frame, Margin, RichText, Stroke, ViewportBuilder, ViewportId};

const WIDTH: f32 = 470.0;
const CARD_H: f32 = 104.0;

pub fn show(ctx: &egui::Context, app: &mut App) {
    let n = app.reminders.cards.len();
    if n == 0 {
        return;
    }
    let monitor = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1920.0, 1080.0));
    let size = vec2(WIDTH, CARD_H * n.min(4) as f32 + 12.0);
    let builder = ViewportBuilder::default()
        .with_title(t("Мировое время"))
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
    ctx.show_viewport_immediate(ViewportId::from_hash_of("notify"), builder, |ui, _class| {
        Frame::new().fill(m.surface_container_high).inner_margin(Margin::same(6)).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            for c in cards.iter().take(4) {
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
                        if let Some((url, service)) = &c.join {
                            if ui.add(Button::new(RichText::new(tv("Подключиться · {s}", &[("s", service)])).color(m.on_primary)).fill(m.primary)).clicked() && agenda::is_safe_url(url) {
                                platform::open_url(url);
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
        });
    });
    for key in dismiss {
        app.reminders.dismiss(&key);
    }
    for key in snooze {
        app.reminders.snooze(&key, now, 5);
    }
}
