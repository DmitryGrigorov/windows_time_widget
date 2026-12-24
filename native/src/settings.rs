//! Окно настроек: второе окно в том же процессе (immediate viewport). Слева — меню вкладок по группам
//! «Главное / Функции / Внешность», справа — секции выбранной вкладки. Изменения применяются сразу.
use crate::app::App;
use crate::cities::city_name;
use crate::config::{AppConfig, ClockEntry};
use crate::fonts::{self, weight_family, WEIGHTS};
use crate::i18n::{t, tv};
use crate::platform;
use crate::presets::GLASS_PRESETS;
use crate::theme::{alpha, parse_hex, to_hex, M3, SEED_PRESETS};
use crate::timecore as tc;
use egui::{
    pos2, vec2, Align, Align2, Button, Color32, ComboBox, CornerRadius, FontId, Frame, Layout, Margin, RichText, ScrollArea, Sense, Slider, Stroke,
    TextEdit, Ui, ViewportBuilder, ViewportId,
};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct SettingsUi {
    pub(crate) raise: bool,
    tab: usize,
    /// Поиск города для добавления
    zone_query: String,
    /// Поиск основного пояса
    main_query: String,
    font_query: Option<String>,
    msg: Option<(String, Instant)>,
    confirm_reset: bool,
    /// Ссылка и название нового календаря
    cal_url: String,
    cal_name: String,
    /// Включён ли автозапуск и когда это читали из реестра: не каждый кадр, а раз в 2 секунды (и сразу после
    /// переключения) — так видно и переключение из трея
    autostart: Option<(bool, Instant)>,
    /// Поле горячей клавиши (номер), которое ждёт нажатия; `true` — последнее нажатие назначить нельзя
    recording: Option<usize>,
    recording_refused: bool,
    /// Выбор стран производственного календаря: список раскрыт, строка поиска
    countries_open: bool,
    country_query: String,
    /// Справка «Как получить ссылку .ics?»: выбранный сервис
    ics_help: String,
}

impl SettingsUi {
    pub fn with_tab(tab: usize) -> Self {
        Self { tab: tab_alias(tab.min(TABS.len() - 1)), ..Default::default() }
    }

    /// Настройки сброшены не из окна настроек (меню правой кнопки): поле шрифта показывает новое значение.
    /// Тестам: поставить (Some) или прочитать (None) черновик поля шрифта.
    #[cfg(test)]
    pub fn font_query_for_test(&mut self, set: Option<String>) -> Option<String> {
        if set.is_some() {
            self.font_query = set;
        }
        self.font_query.clone()
    }

    pub fn forget_edits(&mut self) {
        self.font_query = None;
        self.confirm_reset = false;
    }

    pub(crate) fn notify(&mut self, m: impl Into<String>) {
        self.msg = Some((m.into(), Instant::now()));
    }
}

/* ───────────────────────────── общие элементы ───────────────────────────── */

/// Значки Segoe Fluent Icons / MDL2 Assets.
mod ic {
    pub const CLOCK: char = '\u{E823}';
    pub const GLOBE: char = '\u{E774}';
    pub const PALETTE: char = '\u{E790}';
    pub const FONT: char = '\u{E8D2}';
    pub const SETTINGS: char = '\u{E713}';
    pub const ADD: char = '\u{E710}';
    pub const TUNE: char = '\u{E9E9}';
    pub const CONTRAST: char = '\u{E793}';
    pub const OPACITY: char = '\u{E81E}';
    pub const LAYOUT: char = '\u{E80A}';
    pub const POWER: char = '\u{E7E8}';
    pub const WINDOW: char = '\u{E737}';
    pub const SAVE: char = '\u{E74E}';
    pub const UP: char = '\u{E74A}';
    pub const DOWN: char = '\u{E74B}';
    pub const DELETE: char = '\u{E74D}';
    pub const HOME: char = '\u{E80F}';
    pub const GHOST: char = '\u{E7B3}';
    pub const CALENDAR: char = '\u{E787}';
    pub const SYNC: char = '\u{E895}';
    pub const INFO: char = '\u{E946}';
}

fn icon(ui: &mut Ui, c: char, size: f32, color: Color32) -> egui::Response {
    ui.label(RichText::new(c.to_string()).font(FontId::new(size, fonts::icons())).color(color))
}

fn bold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text.into()).size(size).family(fonts::ui_bold())
}

/// Карточка-секция M3: surface-container-low, скругление 16, заголовок со значком.
fn section(ui: &mut Ui, m: &M3, glyph: char, title: &str, subtitle: Option<&str>, add: impl FnOnce(&mut Ui)) {
    let mut add = Some(add);
    section_dyn(ui, m, glyph, title, subtitle, &mut |ui| add.take().into_iter().for_each(|f| f(ui)));
}

/// `section` без обобщений: ветки считаются один раз, а не у каждого места вызова.
fn section_dyn(ui: &mut Ui, m: &M3, glyph: char, title: &str, subtitle: Option<&str>, add: &mut dyn FnMut(&mut Ui)) {
    Frame::new().fill(m.surface_container_low).stroke(Stroke::new(1.0, m.outline_variant)).corner_radius(CornerRadius::same(16)).inner_margin(Margin::same(18)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            icon(ui, glyph, 20.0, m.primary);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(bold(t(title), 16.0));
                if let Some(s) = subtitle {
                    ui.label(RichText::new(t(s)).color(m.on_surface_variant));
                }
            });
        });
        ui.add_space(10.0);
        ui.spacing_mut().item_spacing.y = 12.0;
        add(ui);
    });
    ui.add_space(14.0);
}

/// Строка настройки: подпись и пояснение слева, элемент управления справа.
fn row(ui: &mut Ui, m: &M3, label: &str, hint: Option<&str>, control: impl FnOnce(&mut Ui)) {
    let mut control = Some(control);
    row_dyn(ui, m, label, hint, &mut |ui| control.take().into_iter().for_each(|f| f(ui)));
}

fn row_dyn(ui: &mut Ui, m: &M3, label: &str, hint: Option<&str>, control: &mut dyn FnMut(&mut Ui)) {
    ui.horizontal(|ui| {
        let w = ui.available_width();
        ui.allocate_ui_with_layout(vec2(w * 0.5, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(RichText::new(t(label)).size(14.5));
            if let Some(h) = hint {
                ui.label(RichText::new(t(h)).size(12.0).color(m.on_surface_variant));
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), control);
    });
}

/// Переключатель M3. `label` — имя для экранного диктора (подпись строки рядом с ним).
fn switch(ui: &mut Ui, m: &M3, on: &mut bool, label: &str) -> egui::Response {
    let size = vec2(48.0, 28.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, *on, label));
    let k = ui.ctx().animate_bool(resp.id, *on);
    let p = ui.painter();
    let track = if *on { m.primary } else { m.surface_container_highest };
    p.rect(rect, CornerRadius::same(14), track, Stroke::new(2.0, if *on { m.primary } else { m.outline }), egui::StrokeKind::Inside);
    let r = 6.0 + 6.0 * k + if resp.hovered() { 1.0 } else { 0.0 };
    let cx = rect.left() + 14.0 + (rect.width() - 28.0) * k;
    p.circle_filled(pos2(cx, rect.center().y), r, if *on { m.on_primary } else { m.outline });
    resp
}

fn switch_row(ui: &mut Ui, m: &M3, label: &str, hint: Option<&str>, on: &mut bool) {
    row(ui, m, label, hint, |ui| {
        switch(ui, m, on, &t(label));
    });
}

/// Сегментированные кнопки M3.
fn seg<T: PartialEq + Clone>(ui: &mut Ui, m: &M3, value: &mut T, items: &[(T, String)]) -> bool {
    let mut changed = false;
    // внутри выравнивания вправо элементы идут справа налево — добавляем их с конца
    let rtl = ui.layout().main_dir() == egui::Direction::RightToLeft;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let n = items.len();
        let order: Vec<usize> = if rtl { (0..n).rev().collect() } else { (0..n).collect() };
        for i in order {
            let (v, label) = &items[i];
            let sel = *value == *v;
            let cr = CornerRadius { nw: if i == 0 { 18 } else { 0 }, sw: if i == 0 { 18 } else { 0 }, ne: if i == n - 1 { 18 } else { 0 }, se: if i == n - 1 { 18 } else { 0 } };
            let text = if sel { RichText::new(label).color(m.on_secondary_container) } else { RichText::new(label) };
            let b = Button::new(text).fill(if sel { m.secondary_container } else { Color32::TRANSPARENT }).stroke(Stroke::new(1.0, m.outline)).corner_radius(cr).min_size(vec2(0.0, 34.0));
            if ui.add(b).clicked() && !sel {
                *value = v.clone();
                changed = true;
            }
        }
    });
    changed
}

/// Горячая клавиша по номеру строки в настройках (тот же порядок, что `Hotkeys::list`).
fn hotkey_slot(h: &mut crate::config::Hotkeys, i: usize) -> &mut String {
    match i {
        0 => &mut h.cycle_mode,
        1 => &mut h.quick_add,
        _ => &mut h.pomodoro_toggle,
    }
}

fn str_items(items: &[(&str, &str)]) -> Vec<(String, String)> {
    items.iter().map(|(v, l)| (v.to_string(), t(l))).collect()
}

fn slider_row(ui: &mut Ui, m: &M3, label: &str, hint: Option<&str>, v: &mut f32, range: std::ops::RangeInclusive<f32>, (step, unit): (f64, &str)) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.horizontal(|ui| {
            ui.label(RichText::new(t(label)).size(14.5));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(bold(format!("{}{}", *v as i64, unit), 13.5).color(m.primary));
            });
        });
        if let Some(h) = hint {
            ui.label(RichText::new(t(h)).size(12.0).color(m.on_surface_variant));
        }
        ui.spacing_mut().slider_width = ui.available_width();
        let name = t(label);
        // имя ползунка для экранного диктора — подпись над ним
        ui.add(Slider::new(v, range).step_by(step).show_value(false)).widget_info(|| egui::WidgetInfo::slider(true, *v as f64, &name));
    });
}

fn caption(ui: &mut Ui, m: &M3, text: impl Into<String>) {
    ui.label(RichText::new(text.into()).size(12.0).color(m.on_surface_variant));
}

fn icon_button(ui: &mut Ui, glyph: char, tip: &str, enabled: bool) -> bool {
    let b = Button::new(RichText::new(glyph.to_string()).family(fonts::icons())).frame(false);
    let tip = t(tip);
    let resp = ui.add_enabled(enabled, b);
    // имя для экранного диктора — подсказка («Удалить»), а не символ шрифта значков
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, &tip));
    resp.on_hover_text(tip).clicked()
}

/* ───────────────────────────── окно ───────────────────────────── */

/// Вкладки: значок, название в меню, заголовок страницы. Номера используются в `--settings N`.
const TABS: [(char, &str, &str); 8] = [
    (ic::HOME, "Главная", "Быстрая настройка"),
    (ic::SETTINGS, "Система", "Система"),
    (ic::GLOBE, "Часы", "Часовые пояса и города"),
    (ic::PALETTE, "Тема", "Тема и прозрачность"),
    (ic::FONT, "Шрифты", "Шрифты и компоновка"),
    (ic::CALENDAR, "Календарь", "Календарь и синхронизация"),
    (ic::WINDOW, "Вид", "Вид на рабочем столе и поверх приложений"),
    (ic::CLOCK, "Pomodoro", "Pomodoro"),
];
/// Вкладка «Вид» (6) была отдельной, но её содержимое — раздел «Где показывать виджет» на «Системе», а в меню слева
/// её нет: `--settings 6` открывал страницу без пункта в меню. Теперь номер 6 ведёт на «Систему».
fn tab_alias(tab: usize) -> usize {
    if tab == 6 {
        1
    } else {
        tab
    }
}

/// Меню слева — три группы; в группе — номера вкладок из `TABS`.
const GROUPS: [(&str, &[usize]); 3] = [("Главное", &[0, 1]), ("Функции", &[5, 2, 7]), ("Внешность", &[3, 4])];

pub fn show(ctx: &egui::Context, app: &mut App, open: &mut bool) {
    let (rgba, w, h) = platform::icon_rgba(include_bytes!("../assets/icon.png"));
    let builder = ViewportBuilder::default()
        .with_title(t("Windows Time Widget — Настройки"))
        // высоту можно задать для проверки снимком (WCW_SETTINGS_HEIGHT), чтобы видеть вкладку целиком
        .with_inner_size([1040.0, app.hooks.settings_height.unwrap_or(740.0)])
        .with_min_inner_size([860.0, 520.0])
        .with_icon(egui::IconData { rgba, width: w, height: h });
    let mut st = app.take_settings();
    crate::app::show_child(ctx, ViewportId::from_hash_of("settings"), builder, |ui, _class| {
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            *open = false;
        }
        crate::navigation::focus_window(ui, &mut st.raise);
        window(ui, app, &mut st);
    });
    app.put_settings(st);
}

fn window(ui: &mut Ui, app: &mut App, st: &mut SettingsUi) {
    let m = app.m3().clone();
    Frame::new().fill(m.surface).show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        egui::Panel::left("rail").exact_size(212.0).resizable(false).frame(Frame::new().fill(m.surface_container).inner_margin(Margin { left: 10, right: 10, top: 14, bottom: 12 })).show(ui, |ui| rail(ui, app, st, &m));
        egui::CentralPanel::default().frame(Frame::new().fill(m.surface)).show(ui, |ui| {
            let mut area = ScrollArea::vertical().id_salt(("settings", st.tab)).auto_shrink([false, false]);
            // WCW_SETTINGS_SCROLL=<px> — открыть вкладку прокрученной (снимки для README: низ длинной вкладки)
            if let Some(off) = app.hooks.settings_scroll {
                area = area.vertical_scroll_offset(off);
            }
            area.show(ui, |ui| {
                ui.add_space(22.0);
                // содержимое не шире окна: поля по 18, место под полосу прокрутки и промежуток после отступа
                let avail = ui.available_width();
                let w = (avail - 62.0).clamp(200.0, 820.0);
                let pad = ((avail - w) / 2.0 - 13.0).max(18.0);
                ui.horizontal(|ui| {
                    ui.add_space(pad);
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        ui.set_max_width(w);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(t(TABS[st.tab].2)).size(24.0));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                crate::navigation::theme_switch(ui, app, &m);
                                use crate::navigation::{button, Destination};
                                let links: &[(Destination, &str)] = match st.tab {
                                    2 => &[(Destination::Zones, "Сравнить время")],
                                    5 => &[(Destination::Board, "Открыть доску"), (Destination::Calendar, "Открыть календарь")],
                                    _ => &[],
                                };
                                let compact = ui.available_width() < 325.0;
                                for &(dest, label) in links {
                                    if button(ui, &m, dest.glyph(), t(label), compact, None) {
                                        app.navigate(dest);
                                    }
                                }
                            });
                        });
                        ui.add_space(12.0);
                        if app.notes_blocked {
                            crate::taskswin::notes_warning(ui, app, &m);
                        }
                        if app.config_blocked {
                            ui.colored_label(m.error, t("Не удалось прочитать config.json. Настройки и чек-лист защищены от перезаписи."));
                            if ui.button(t("Загрузить настройки повторно")).clicked() {
                                if let Err(e) = app.retry_config(ui.ctx()) {
                                    st.notify(e);
                                } else {
                                    st.forget_edits();
                                }
                            }
                            return;
                        }
                        if app.save_failed {
                            let p = app.config_path().display().to_string();
                            ui.add(egui::Label::new(RichText::new(crate::i18n::tv("Настройки не сохраняются: нет доступа к файлу {p}", &[("p", &p)])).size(13.0).color(m.error)).wrap());
                            ui.add_space(8.0);
                        }
                        match st.tab {
                            0 => home_tab(ui, app, st, &m),
                            1 => system_tab(ui, app, st, &m),
                            2 => clocks_tab(ui, app, st, &m),
                            3 => theme_tab(ui, app, &m),
                            4 => fonts_tab(ui, app, st, &m),
                            7 => pomodoro_tab(ui, app, &m),
                            _ => calendar_tab(ui, app, st, &m),
                        }
                    });
                });
            });
        });
    });
    snackbar(ui, st, &m);
}

/// Меню вкладок по группам, внизу — язык интерфейса и версия.
fn rail(ui: &mut Ui, app: &mut App, st: &mut SettingsUi, m: &M3) {
    ui.spacing_mut().item_spacing.y = 4.0;
    use crate::navigation::{button, Destination};
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let planner = Destination::Planner;
        if button(ui, m, planner.glyph(), planner.label(), false, None) {
            app.navigate(planner);
        }
        if button(ui, m, ic::WINDOW, t("Показать виджет"), true, None) {
            app.reveal_widget(ui.ctx());
        }
    });
    ui.add_space(6.0);
    ScrollArea::vertical().id_salt("settings-nav").max_height((ui.available_height() - 84.0).max(100.0)).auto_shrink([false, true]).show(ui, |ui| {
        for (gi, (group, tabs)) in GROUPS.iter().enumerate() {
            if gi > 0 {
                ui.add_space(10.0);
            }
            ui.horizontal(|ui| {
                ui.add_space(12.0);
                ui.label(RichText::new(t(group).to_uppercase()).size(11.0).family(fonts::ui_bold()).color(alpha(m.on_surface_variant, 0.8)));
            });
            for &i in tabs.iter() {
                let (glyph, label, _) = TABS[i];
                let sel = st.tab == i;
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, sel, t(label)));
                let col = if sel { m.on_secondary_container } else { m.on_surface_variant };
                if sel {
                    ui.painter().rect_filled(r, CornerRadius::same(21), m.secondary_container);
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, CornerRadius::same(21), m.surface_container_high);
                }
                ui.painter().text(pos2(r.left() + 26.0, r.center().y), Align2::CENTER_CENTER, glyph, FontId::new(17.0, fonts::icons()), col);
                let font = if sel { FontId::new(14.5, fonts::ui_bold()) } else { FontId::proportional(14.5) };
                ui.painter().text(pos2(r.left() + 50.0, r.center().y), Align2::LEFT_CENTER, t(label), font, col);
                if resp.clicked() {
                    st.tab = i;
                }
            }
        }
    });
    ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
        // отступ снизу: строка версии не прижимается к краю окна и не обрезается
        ui.add_space(6.0);
        ui.label(RichText::new(tv("Версия {v}", &[("v", env!("CARGO_PKG_VERSION"))])).size(12.0).color(m.on_surface_variant));
        ui.add_space(4.0);
        // Переключатель языка — только здесь, в настройках
        let mut lang = app.cfg.language.clone();
        ui.allocate_ui_with_layout(vec2(96.0, 34.0), Layout::left_to_right(Align::Center), |ui| {
            if seg(ui, m, &mut lang, &[("ru".into(), "RU".into()), ("en".into(), "EN".into())]) {
                app.cfg.language = lang.clone();
                app.os.set_lang(&lang);
            }
        });
    });
}

fn snackbar(ui: &mut Ui, st: &mut SettingsUi, m: &M3) {
    let Some((text, at)) = st.msg.clone() else { return };
    if at.elapsed().as_secs_f32() > 2.6 {
        st.msg = None;
        return;
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
    egui::Area::new(ui.scope_id().with("snackbar")).anchor(Align2::LEFT_BOTTOM, vec2(232.0, -20.0)).show(ui.ctx(), |ui| {
        Frame::new().fill(m.inverse_surface).corner_radius(CornerRadius::same(8)).inner_margin(Margin::symmetric(16, 12)).show(ui, |ui| {
            ui.label(RichText::new(text).color(m.inverse_on_surface));
        });
    });
}

/* ───────────────────────────── «Главная» ───────────────────────────── */

fn home_tab(ui: &mut Ui, app: &mut App, st: &mut SettingsUi, m: &M3) {
    section(ui, m, ic::LAYOUT, "Раскладка", None, |ui| {
        // шесть режимов в одну строку не помещаются — всегда два ряда по три
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(RichText::new(t("Что показывать")).size(14.5));
            let modes = str_items(&[("pill", "Мини-бейдж"), ("agenda", "Часы + повестка"), ("month", "Часы + сетка месяца"), ("split", "Две колонки"), ("cards", "Карточки в ряд"), ("free", "Отдельные карточки")]);
            for group in modes.chunks(3) {
                seg(ui, m, &mut app.cfg.view.mode, group);
            }
        });
        // Ниже — только то, что в выбранном режиме действительно что-то меняет
        let mode = app.cfg.view.mode.clone();
        if mode == "pill" {
            ui.label(RichText::new(t("Мини-бейдж — время, дата и номер недели. Блоки и расположение часов к нему не относятся")).size(12.5).color(m.on_surface_variant));
            row(ui, m, "Расположение", None, |ui| {
                let mut dir = if app.cfg.compact.vertical { "v".to_string() } else { "h".to_string() };
                if seg(ui, m, &mut dir, &str_items(&[("h", "В строку"), ("v", "Столбиком")])) {
                    app.cfg.compact.vertical = dir == "v";
                }
            });
            return;
        }
        // место календаря выбирается только там, где он стоит рядом с часами в одном окне
        if matches!(mode.as_str(), "agenda" | "month") && app.cfg.view.show_clocks && app.cfg.view.show_calendar {
            row(ui, m, "Календарь", None, |ui| {
                seg(ui, m, &mut app.cfg.view.blocks, &str_items(&[("below", "Под часами"), ("side", "Справа от часов")]));
            });
        }
        switch_row(ui, m, "Перетаскивать только за ручку", Some("Ручка находится снизу у виджета и сверху у отдельных карточек. Выключите опцию, чтобы тянуть за любое место, кроме кнопок"), &mut app.cfg.window.drag_handle);
        switch_row(ui, m, "Часы", None, &mut app.cfg.view.show_clocks);
        switch_row(ui, m, "Календарь и дела", None, &mut app.cfg.view.show_calendar);
        if matches!(app.cfg.view.mode.as_str(), "cards" | "free") {
            switch_row(ui, m, "Чек-лист", None, &mut app.cfg.view.show_checklist);
        }
        if app.cfg.view.mode == "free" {
            row(ui, m, "Отдельные карточки", Some("Каждая карточка — своё окно: перетащите её мышью куда нужно"), |ui| {
                if ui.button(t("Собрать в ряд")).clicked() {
                    app.cfg.card_windows.clear();
                }
            });
            // подпись сверху, под ней — кнопка и четыре флажка (в одну строку с подписью они не помещаются)
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(t("Карточки поверх всех окон")).size(14.5));
                ui.add(egui::Label::new(RichText::new(t("Отмеченные всегда сверху, остальные — на уровне окна виджета (например, на рабочем столе). «Призрак» действует на каждую")).size(12.0).color(m.on_surface_variant)).wrap());
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 14.0;
                    // «Поверх всех окон» — то же самое, что все четыре флажка
                    let all = app.cfg.all_cards_on_top();
                    let text = RichText::new(t("Поверх всех окон")).color(if all { m.on_secondary_container } else { m.on_surface });
                    if ui.add(Button::new(text).fill(if all { m.secondary_container } else { Color32::TRANSPARENT }).stroke(Stroke::new(1.0, m.outline)).corner_radius(CornerRadius::same(17)).min_size(vec2(0.0, 34.0))).clicked() {
                        app.cfg.set_all_cards_on_top(!all);
                    }
                    for (key, label) in [("clocks", t("Часы")), ("calendar", t("Календарь")), ("pomodoro", "Pomodoro".to_string()), ("checklist", t("Чек-лист"))] {
                        let mut on = app.cfg.card_on_top(key);
                        if ui.checkbox(&mut on, label).changed() {
                            app.cfg.toggle_card_on_top(key);
                        }
                    }
                });
            });
        }
        if mode == "agenda" && app.cfg.view.show_calendar {
            row(ui, m, "Повестка на", None, |ui| {
                seg(ui, m, &mut app.cfg.view.agenda_horizon, &str_items(&[("today", "Сегодня"), ("3days", "3 дня"), ("week", "Неделю")]));
            });
        }
        // список дел под сеткой — там, где он стоит под календарём
        if matches!(mode.as_str(), "month" | "free") && app.cfg.view.show_calendar && !(mode == "free" && app.cfg.view.cards_calendar == "agenda") {
            switch_row(ui, m, "Список дел под календарём", Some("Дела выбранного дня под сеткой месяца"), &mut app.cfg.calendar.show_day_list);
        }
        // сетка месяца есть везде, кроме повестки
        if mode != "agenda" && app.cfg.view.show_calendar {
            let hint = app.cfg.badges.calendar.on.then_some("Календарь сейчас бейджем — видно в раскрытой карточке");
            switch_row(ui, m, "Номера недель", hint, &mut app.cfg.calendar.show_week_numbers);
            switch_row(ui, m, "Дни соседних месяцев", hint, &mut app.cfg.calendar.show_adjacent);
        }
        // в «Карточках в ряд» часы идут списком — там расположение и выделение не действуют
        let several = app.cfg.clocks.len() + app.cfg.local.show as usize > 1;
        if mode != "cards" && app.cfg.view.show_clocks {
            if several {
                let hint = app.cfg.badges.clocks.on.then_some("Часы сейчас бейджем — видно в раскрытой карточке");
                row(ui, m, "Расположение часов", hint, |ui| {
                    seg(ui, m, &mut app.cfg.layout.mode, &str_items(&[("column", "Колонка"), ("row", "Ряд"), ("grid", "Сетка")]));
                });
            }
            switch_row(ui, m, "Выделять главные часы", Some("Первые часы крупнее и на цветной подложке"), &mut app.cfg.layout.emphasize_main);
        }
    });
    if app.cfg.view.mode == "pill" {
        return;
    }
    section(ui, m, ic::LAYOUT, "Бейджи", Some("Самый маленький вид карточки: по клику раскрывается, кружок в углу сворачивает обратно"), |ui| {
        let b = &mut app.cfg.badges;
        let chip = |ui: &mut Ui, label: &str, on: &mut bool| {
            let text = RichText::new(t(label)).color(if *on { m.on_primary } else { m.on_surface });
            if ui.add(Button::new(text).fill(if *on { m.primary } else { Color32::TRANSPARENT }).stroke(Stroke::new(1.0, m.outline)).corner_radius(CornerRadius::same(16))).clicked() {
                *on = !*on;
            }
        };
        row(ui, m, "Часы", None, |ui| {
            // внутри выравнивания вправо элементы идут справа налево
            if b.clocks.on {
                chip(ui, "Месяц", &mut b.clocks.month);
                chip(ui, "День недели", &mut b.clocks.weekday);
                chip(ui, "Дата", &mut b.clocks.date);
                chip(ui, "Город", &mut b.clocks.city);
                chip(ui, "Секунды", &mut b.clocks.seconds);
                chip(ui, "Вертикальный", &mut b.clocks.vertical);
            }
            switch(ui, m, &mut b.clocks.on, &format!("{}: {}", t("Бейджи"), t("Часы")));
        });
        row(ui, m, "Календарь", None, |ui| {
            if b.calendar.on {
                chip(ui, "Год", &mut b.calendar.year);
                chip(ui, "Месяц", &mut b.calendar.month);
                chip(ui, "День недели", &mut b.calendar.weekday);
                chip(ui, "Вертикальный", &mut b.calendar.vertical);
            }
            switch(ui, m, &mut b.calendar.on, &format!("{}: {}", t("Бейджи"), t("Календарь")));
        });
        row(ui, m, "Pomodoro", None, |ui| {
            if b.pomodoro.on {
                chip(ui, "Вертикальный", &mut b.pomodoro.vertical);
            }
            switch(ui, m, &mut b.pomodoro.on, &format!("{}: {}", t("Бейджи"), t("Pomodoro")));
        });
        row(ui, m, "Чек-лист", None, |ui| {
            if b.checklist.on {
                chip(ui, "Вертикальный", &mut b.checklist.vertical);
            }
            switch(ui, m, &mut b.checklist.on, &format!("{}: {}", t("Бейджи"), t("Чек-лист")));
        });
    });
    section(ui, m, ic::CLOCK, "Pomodoro", None, |ui| {
        switch_row(ui, m, "Таймер Pomodoro в виджете", Some("Профиль, звуки, отдельное окно и статистика — на вкладке «Pomodoro»"), &mut app.cfg.pomodoro.enabled);
    });
    section(ui, m, ic::CLOCK, "Напоминания", None, |ui| {
        let n = &mut app.cfg.notifications;
        switch_row(ui, m, "Напоминать о событиях", Some("Карточка в углу экрана поверх всех окон"), &mut n.enabled);
        if n.enabled {
            let mut lead = n.lead_minutes as f32;
            slider_row(ui, m, "Заранее, минут", Some("0 — не напоминать заранее"), &mut lead, 0.0..=60.0, (5.0, ""));
            n.lead_minutes = lead.round() as i64;
            switch_row(ui, m, "В момент начала", None, &mut n.at_start);
            switch_row(ui, m, "Звук", None, &mut n.sound);
        }
    });
    section(ui, m, ic::CLOCK, "Не беспокоить", Some("Пауза всплывающих напоминаний. Пропущенные во время паузы напоминания потом не всплывают"), |ui| {
        let on = app.dnd_on();
        let label = app.dnd_label();
        ui.horizontal(|ui| {
            ui.label(RichText::new(if on { tv("Включено до {t}", &[("t", &label)]) } else { t("Выключено — напоминания приходят") }).color(if on { m.primary } else { m.on_surface_variant }));
        });
        ui.horizontal(|ui| {
            if ui.button(t("На 1 час")).clicked() {
                app.set_dnd("hour");
            }
            if ui.button(t("До конца дня")).clicked() {
                app.set_dnd("day");
            }
            if on && ui.add(Button::new(RichText::new(t("Выключить")).color(m.on_primary)).fill(m.primary)).clicked() {
                app.set_dnd("off");
            }
        });
    });
    section(ui, m, ic::WINDOW, "Где сейчас виджет", None, |ui| {
        row(ui, m, "Уровень окна", None, |ui| {
            seg(ui, m, &mut app.cfg.window.level, &str_items(&[("desktop", "На рабочем столе"), ("normal", "Обычное окно"), ("top", "Поверх всех окон")]));
        });
        ui.horizontal(|ui| {
            if ui.add(Button::new(t("Вернуть виджет на экран")).fill(m.primary_container)).clicked() {
                app.request_rescue();
                st.notify(t("Виджет возвращён на экран"));
            }
        });
    });
}

/// Кнопки пресетов стекла: отличаются только плотностью подкраски, фон за виджетом размыт всегда.
fn glass_presets(ui: &mut Ui, cfg: &mut AppConfig, m: &M3) {
    ui.horizontal_wrapped(|ui| {
        for p in GLASS_PRESETS {
            let on = p.active(cfg);
            let b = Button::new(RichText::new(t(p.label)).color(if on { m.on_primary } else { m.primary })).fill(if on { m.primary } else { Color32::TRANSPARENT }).stroke(Stroke::new(1.0, m.outline)).corner_radius(CornerRadius::same(18)).min_size(vec2(0.0, 34.0));
            if ui.add(b).on_hover_text(t(p.hint)).clicked() {
                p.apply(cfg);
            }
        }
    });
}

/* ───────────────────────────── «Часы» ───────────────────────────── */

/// Зоны, подходящие под запрос: по названию города (RU и EN) и по идентификатору IANA.
pub fn search_zones(query: &str, limit: usize) -> Vec<&'static str> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return vec![];
    }
    let mut starts = vec![];
    let mut contains = vec![];
    for tz in chrono_tz::TZ_VARIANTS.iter() {
        let id = tz.name();
        let names = [city_name(id, false).to_lowercase(), city_name(id, true).to_lowercase(), id.to_lowercase()];
        if names.iter().any(|n| n.starts_with(&q)) {
            starts.push(id);
        } else if names.iter().any(|n| n.contains(&q)) {
            contains.push(id);
        }
    }
    starts.extend(contains);
    starts.truncate(limit);
    starts
}

fn zone_label(id: &str, en: bool) -> String {
    let off = tc::format_utc_offset(tc::offset_minutes(chrono::Utc::now(), id));
    format!("{} · {off} · {id}", city_name(id, en))
}

fn clocks_tab(ui: &mut Ui, app: &mut App, st: &mut SettingsUi, m: &M3) {
    let en = app.cfg.language == "en";
    section(ui, m, ic::CLOCK, "Основные часы", Some("Первая карточка виджета; от неё считается разница во времени"), |ui| {
        switch_row(ui, m, "Показывать основные часы", None, &mut app.cfg.local.show);
        row(ui, m, "Подпись", None, |ui| {
            ui.add(TextEdit::singleline(&mut app.cfg.local.label).hint_text(t("Своё имя")).desired_width(240.0).margin(vec2(10.0, 8.0)));
        });
        let current = if app.cfg.local.time_zone.is_empty() { tv("Как в системе ({zone})", &[("zone", &city_name(&tc::system_zone(), en))]) } else { zone_label(&app.cfg.local.time_zone, en) };
        row(ui, m, "Основной часовой пояс", Some("Свой пояс вместо системного"), |ui| {
            if !app.cfg.local.time_zone.is_empty() && ui.button(t("Как в системе")).clicked() {
                app.cfg.local.time_zone.clear();
            }
            ui.label(RichText::new(current).color(m.on_surface_variant));
        });
        ui.add(TextEdit::singleline(&mut st.main_query).hint_text(t("Найти город или пояс…")).desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)));
        for id in search_zones(&st.main_query, 6) {
            if ui.selectable_label(app.cfg.local.time_zone == id, zone_label(id, en)).clicked() {
                app.cfg.local.time_zone = id.to_string();
                st.main_query.clear();
            }
        }
    });

    section(ui, m, ic::GLOBE, "Города", Some("Дополнительные часы под основными"), |ui| {
        let mut action: Option<(usize, i32)> = None;
        let n = app.cfg.clocks.len();
        for (idx, c) in app.cfg.clocks.iter_mut().enumerate() {
            Frame::new().fill(m.surface_container).corner_radius(CornerRadius::same(12)).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.label(bold(city_name(&c.time_zone, en), 14.5));
                        caption(ui, m, format!("{} · {}", tc::format_utc_offset(tc::offset_minutes(chrono::Utc::now(), &c.time_zone)), c.time_zone));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, ic::DELETE, "Удалить", true) {
                            action = Some((idx, 0));
                        }
                        if icon_button(ui, ic::DOWN, "Вниз", idx + 1 < n) {
                            action = Some((idx, 1));
                        }
                        if icon_button(ui, ic::UP, "Вверх", idx > 0) {
                            action = Some((idx, -1));
                        }
                        ui.add(TextEdit::singleline(&mut c.label).hint_text(t("Своё имя")).desired_width(180.0).margin(vec2(8.0, 6.0)));
                    });
                });
            });
        }
        if let Some((i, dir)) = action {
            if dir == 0 {
                app.cfg.clocks.remove(i);
            } else {
                app.cfg.clocks.swap(i, (i as i32 + dir) as usize);
            }
        }
        if n == 0 {
            caption(ui, m, t("Нет часов — добавьте города в настройках"));
        }
        ui.horizontal(|ui| {
            icon(ui, ic::ADD, 16.0, m.primary);
            ui.add(TextEdit::singleline(&mut st.zone_query).hint_text(t("Добавить город: начните вводить название…")).desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)));
        });
        for id in search_zones(&st.zone_query, 8) {
            let have = app.cfg.clocks.iter().any(|c| c.time_zone == id);
            if ui.add_enabled(!have, egui::Button::selectable(false, zone_label(id, en))).clicked() {
                let new_id = crate::config::unique_id("c", &|x| app.cfg.clocks.iter().any(|c| c.id == x));
                app.cfg.clocks.push(ClockEntry { id: new_id, time_zone: id.to_string(), label: String::new() });
                st.zone_query.clear();
            }
        }
    });

    let f = &mut app.cfg.format;
    section(ui, m, ic::TUNE, "Формат времени", None, |ui| {
        switch_row(ui, m, "12-часовой формат", None, &mut f.hour12);
        switch_row(ui, m, "Секунды", None, &mut f.show_seconds);
        switch_row(ui, m, "Показывать дату", Some("День недели, число и месяц в каждом поясе"), &mut f.show_date);
        switch_row(ui, m, "Разница во времени", Some("Бейджи «+3 ч» и «Сегодня / Вчера / Завтра»"), &mut f.show_diff);
        switch_row(ui, m, "Индикатор дня и ночи", Some("Солнце 6:00–18:00, луна в остальное время"), &mut f.show_day_night);
        switch_row(ui, m, "Название города", Some("Подпись над временем; без неё остаются только цифры"), &mut f.show_city);
    });
}

/* ───────────────────────────── «Календарь» ───────────────────────────── */

/// Страна подходит под строку поиска: по названию на обоих языках или по коду.
fn country_matches(c: &(&str, &str, &str), query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty() || c.0 == q || c.1.to_lowercase().contains(&q) || c.2.to_lowercase().contains(&q)
}

/// Выбор стран: выбранные — чипсами (нажатие убирает), под ними раскрывающийся список с поиском, флажками,
/// «Выбрать все» и «Очистить всё».
fn countries_picker(ui: &mut Ui, m: &M3, st: &mut SettingsUi, selected: &mut Vec<String>, no_data: &std::collections::BTreeSet<String>, en: bool) {
    use crate::production::{country_name, COUNTRIES, ISDAYOFF};
    ui.label(RichText::new(t("Страны")).size(14.5));
    ui.horizontal_wrapped(|ui| {
        if selected.is_empty() {
            ui.label(RichText::new(t("Страны не выбраны — праздников в сетке не будет")).color(m.on_surface_variant));
        }
        let mut remove = None;
        for (i, code) in selected.iter().enumerate() {
            let missing = no_data.contains(code);
            let name = country_name(code, en);
            let text = RichText::new(format!("{name}  ×")).color(if missing { m.on_surface_variant } else { m.on_secondary_container });
            let chip = Button::new(text).fill(m.secondary_container).corner_radius(CornerRadius::same(8)).min_size(vec2(0.0, 30.0));
            let hover = if missing { tv("{c}: у сервиса нет данных об этой стране. Нажмите, чтобы убрать", &[("c", name)]) } else { tv("Убрать: {c}", &[("c", name)]) };
            if ui.add(chip).on_hover_text(hover).clicked() {
                remove = Some(i);
            }
        }
        if let Some(i) = remove {
            selected.remove(i);
        }
        let toggle = if st.countries_open { t("Свернуть список ▴") } else { t("Добавить страны ▾") };
        if ui.add(Button::new(toggle).min_size(vec2(0.0, 30.0))).clicked() {
            st.countries_open = !st.countries_open;
        }
    });
    if st.countries_open {
        Frame::new().fill(m.surface_container_high).corner_radius(CornerRadius::same(12)).inner_margin(Margin::same(10)).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(TextEdit::singleline(&mut st.country_query).hint_text(t("Поиск страны")).desired_width(240.0).margin(vec2(8.0, 6.0)));
                let filtered: Vec<&str> = COUNTRIES.iter().filter(|c| country_matches(c, &st.country_query)).map(|c| c.0).collect();
                let all_label = if st.country_query.trim().is_empty() { t("Выбрать все") } else { tv("Выбрать найденные ({n})", &[("n", &filtered.len().to_string())]) };
                if ui.add_enabled(!filtered.is_empty(), Button::new(all_label)).clicked() {
                    for code in filtered {
                        if !selected.iter().any(|c| c == code) {
                            selected.push(code.to_string());
                        }
                    }
                }
                if ui.add_enabled(!selected.is_empty(), Button::new(t("Очистить всё"))).clicked() {
                    selected.clear();
                }
            });
            ui.add_space(4.0);
            let mut list: Vec<&(&str, &str, &str)> = COUNTRIES.iter().filter(|c| country_matches(c, &st.country_query)).collect();
            list.sort_by_key(|c| if en { c.2 } else { c.1 }.replace('Ё', "Е"));
            if list.is_empty() {
                ui.label(RichText::new(t("Ничего не найдено")).color(m.on_surface_variant));
            }
            ScrollArea::vertical().id_salt("countries").max_height(280.0).min_scrolled_height(280.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 4.0;
                for c in list {
                    let mut on = selected.iter().any(|x| x == c.0);
                    let mut label = (if en { c.2 } else { c.1 }).to_string();
                    if ISDAYOFF.contains(&c.0) {
                        label += &t(" · с переносами");
                    } else if no_data.contains(c.0) {
                        label += &t(" · нет данных");
                    }
                    if ui.checkbox(&mut on, label).changed() {
                        if on {
                            selected.push(c.0.to_string());
                        } else {
                            selected.retain(|x| x != c.0);
                        }
                    }
                }
            });
        });
    }
    caption(ui, m, t("Россия, Беларусь, Казахстан и Узбекистан — с переносами и сокращёнными днями. Другие страны — только праздники, названия по-английски. Праздники всех выбранных стран показываются вместе"));
}

fn calendar_tab(ui: &mut Ui, app: &mut App, st: &mut SettingsUi, m: &M3) {
    section(ui, m, ic::CALENDAR, "Мой планировщик", None, |ui| {
        switch_row(ui, m, "Задачи и события в виджете", Some("Хранятся на этом компьютере"), &mut app.cfg.calendar.local_enabled);
        switch_row(ui, m, "Номера недель", None, &mut app.cfg.calendar.show_week_numbers);
        switch_row(ui, m, "Дни соседних месяцев", None, &mut app.cfg.calendar.show_adjacent);
    });
    section(ui, m, ic::CALENDAR, "Производственный календарь", Some("Праздники, перенесённые выходные и сокращённые дни в сетке месяца"), |ui| {
        let (error, no_data) = {
            let s = app.prod.lock().unwrap();
            (s.error.clone(), s.no_data.clone())
        };
        let en = app.cfg.language == "en";
        let p = &mut app.cfg.calendar.production;
        switch_row(ui, m, "Показывать праздники и переносы", None, &mut p.enabled);
        if p.enabled {
            countries_picker(ui, m, st, &mut p.countries, &no_data, en);
            switch_row(ui, m, "Сокращённые дни", None, &mut p.show_shortened);
            if !error.is_empty() {
                caption(ui, m, tv("Не удалось загрузить переносы: {e}. Показаны только постоянные праздники", &[("e", &error)]));
            }
        }
    });
    section(ui, m, ic::SYNC, "Внешние календари", Some("Google, Outlook, Яндекс, iCloud — по секретной ссылке .ics"), |ui| {
        read_only_note(ui, m);
        let status = app.cal.lock().unwrap().status.clone();
        let en = app.cfg.language == "en";
        let mut remove = None;
        for (i, src) in app.cfg.calendar.sources.iter_mut().enumerate() {
            Frame::new().fill(m.surface_container).corner_radius(CornerRadius::same(12)).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.add(TextEdit::singleline(&mut src.name).hint_text(t("Название")).desired_width(260.0).margin(vec2(8.0, 6.0)));
                        let s = status.get(&src.id).cloned().unwrap_or_default();
                        let line = if !src.enabled {
                            t("Выключен")
                        } else if s.loading {
                            t("Загрузка…")
                        } else if !s.error.is_empty() {
                            tv("Ошибка: {e}", &[("e", &t(&s.error))])
                        } else if let Some(when) = s.synced {
                            tv("Событий: {n} · обновлено {t}", &[("n", &s.count.to_string()), ("t", &format!("{}, {}", crate::calendar::short_date(when.date(), en), crate::agenda::format_hm(when, app.cfg.format.hour12)))])
                        } else {
                            t("Ещё не загружался")
                        };
                        ui.label(RichText::new(line).size(12.0).color(if !s.error.is_empty() && src.enabled { m.error } else { m.on_surface_variant }));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, ic::DELETE, "Удалить", true) {
                            remove = Some(i);
                        }
                        let name = src.name.clone();
                        switch(ui, m, &mut src.enabled, &name);
                    });
                });
            });
        }
        if let Some(i) = remove {
            app.cfg.calendar.sources.remove(i);
        }
        if app.cfg.calendar.sources.is_empty() {
            caption(ui, m, t("Календарей пока нет"));
        }
        ui.add(TextEdit::singleline(&mut st.cal_url).hint_text(t("Секретная ссылка на календарь (.ics, https://…)")).desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)));
        ui.horizontal(|ui| {
            ui.add(TextEdit::singleline(&mut st.cal_name).hint_text(t("Название")).desired_width(220.0).margin(vec2(10.0, 8.0)));
            let url = crate::ics::normalize_url(&st.cal_url);
            // тот же календарь второй раз не добавляется: его события показывались бы дважды
            let dup = app.cfg.calendar.sources.iter().any(|s| crate::ics::normalize_url(&s.url) == url);
            let ok = url.starts_with("https://") && url.len() > 12 && !dup;
            if ui.add_enabled(ok, Button::new(RichText::new(t("Добавить календарь")).color(m.on_primary)).fill(m.primary)).clicked() {
                let name = if st.cal_name.trim().is_empty() { t("Календарь") } else { st.cal_name.trim().to_string() };
                let id = crate::config::unique_id("cal", &|x| app.cfg.calendar.sources.iter().any(|s| s.id == x));
                app.cfg.calendar.sources.push(crate::config::CalendarSource { id, name, url, enabled: true });
                st.cal_url.clear();
                st.cal_name.clear();
            }
            if ui.button(t("Синхронизировать сейчас")).clicked() {
                app.sync_calendars();
            }
        });
        let url = crate::ics::normalize_url(&st.cal_url);
        if !st.cal_url.trim().is_empty() && !url.starts_with("https://") {
            caption(ui, m, t("Нужна ссылка, которая начинается с https:// или webcal://"));
        } else if app.cfg.calendar.sources.iter().any(|s| crate::ics::normalize_url(&s.url) == url) {
            caption(ui, m, t("Этот календарь уже добавлен"));
        }
        let mut mins = app.cfg.calendar.sync_minutes as f32;
        slider_row(ui, m, "Обновлять каждые, минут", None, &mut mins, 5.0..=240.0, (5.0, ""));
        app.cfg.calendar.sync_minutes = mins.round() as u64;
        ics_help(ui, app, st, m);
    });
}

/// Сервисы и шаги «Как получить ссылку .ics?»: (код, название, сайт, шаги). В шагах **так** выделяются
/// пункты меню; строка целиком — ключ перевода.
const ICS_GUIDES: [(&str, &str, &str, &[&str]); 4] = [
    (
        "google",
        "Google Календарь",
        "https://calendar.google.com/calendar/r/settings",
        &[
            "Откройте **Настройки** (шестерёнка вверху справа).",
            "Слева, в разделе **Настройки моих календарей**, выберите нужный календарь.",
            "Откройте раздел **Интеграция календаря**.",
            "Скопируйте **Секретный адрес в формате iCal**. Публичный адрес не берите: он открывает календарь всем.",
        ],
    ),
    (
        "yandex",
        "Яндекс Календарь",
        "https://calendar.yandex.ru",
        &["Наведите курсор на календарь в левом меню и нажмите **шестерёнку** (Настройки).", "Откройте вкладку **Экспорт**.", "Скопируйте ссылку в формате **iCal** (.ics)."],
    ),
    (
        "outlook",
        "Outlook (веб / Microsoft 365)",
        "https://outlook.office.com/calendar/",
        &[
            "Откройте **Настройки** (шестерёнка) → **Календарь** → **Общие календари**.",
            "В блоке **Опубликовать календарь** выберите календарь и права **Просмотр всех сведений**, нажмите **Опубликовать**.",
            "Скопируйте ссылку **ICS**.",
        ],
    ),
    (
        "icloud",
        "Apple iCloud",
        "https://www.icloud.com/calendar",
        &[
            "Откройте **iCloud.com/calendar**.",
            "Нажмите значок **трансляции** (радиоволны) справа от нужного календаря.",
            "Включите **Публичный календарь** и скопируйте ссылку.",
            "Ссылку **webcal://** можно вставить как есть — виджет сам заменит начало на **https://**.",
        ],
    ),
];

/// Текст с **выделенными** кусками → подписи подряд, выделенное — полужирным.
fn marked_text(ui: &mut Ui, m: &M3, text: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, part) in text.split("**").enumerate() {
            if part.is_empty() {
                continue;
            }
            let rt = if i % 2 == 1 { bold(part, 13.0).color(m.on_surface) } else { RichText::new(part).size(13.0).color(m.on_surface_variant) };
            ui.label(rt);
        }
    });
}

/// Плашка «только чтение» под заголовком «Внешних календарей».
fn read_only_note(ui: &mut Ui, m: &M3) {
    Frame::new().fill(m.secondary_container).corner_radius(CornerRadius::same(12)).inner_margin(Margin::symmetric(12, 10)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            icon(ui, ic::INFO, 18.0, m.on_secondary_container);
            ui.add_space(6.0);
            ui.add(egui::Label::new(RichText::new(t("Внешние календари только читаются: события в них из виджета не создать и не изменить. Свои задачи и события — в «Моём планировщике»")).size(13.0).color(m.on_secondary_container)).wrap());
        });
    });
    ui.add_space(6.0);
}

/// «Как получить ссылку .ics?» — свёрнуто; внутри вкладки сервисов, шаги, «Открыть сайт» и «Копировать шаги».
fn ics_help(ui: &mut Ui, app: &mut App, st: &mut SettingsUi, m: &M3) {
    egui::CollapsingHeader::new(bold(t("Как получить ссылку .ics?"), 14.0)).id_salt("ics-help").show(ui, |ui| {
        if !ICS_GUIDES.iter().any(|g| g.0 == st.ics_help) {
            st.ics_help = "google".into();
        }
        let items: Vec<(String, String)> = ICS_GUIDES.iter().map(|g| (g.0.to_string(), t(g.1))).collect();
        seg(ui, m, &mut st.ics_help, &items);
        ui.add_space(6.0);
        let &(_, name, site, steps) = ICS_GUIDES.iter().find(|g| g.0 == st.ics_help).unwrap_or(&ICS_GUIDES[0]);
        for (i, step) in steps.iter().enumerate() {
            marked_text(ui, m, &format!("{}. {}", i + 1, t(step)));
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button(tv("Открыть {s}", &[("s", &t(name))])).clicked() {
                app.os.open_url(site);
            }
            if ui.button(t("Копировать шаги")).clicked() {
                let text: Vec<String> = steps.iter().enumerate().map(|(i, s)| format!("{}. {}", i + 1, t(s).replace("**", ""))).collect();
                ui.ctx().copy_text(format!("{}\n{}", t(name), text.join("\n")));
                st.notify(t("Шаги скопированы"));
            }
        });
    });
}

/* ───────────────────────────── «Тема» ───────────────────────────── */

/// Вид в каждом из двух состояний — «На рабочем столе» и «Поверх приложений» (вкладка «Тема»).
fn state_looks(ui: &mut Ui, app: &mut App, m: &M3) {
    use crate::contexts::State;
    let now = app.state();
    for (state, title) in [(State::Desktop, "На рабочем столе"), (State::App, "Поверх приложений")] {
        let note = if state == now { "Сейчас на экране" } else { "Сейчас не на экране — изменения увидите, когда виджет перейдёт в это состояние" };
        section(ui, m, ic::PALETTE, title, Some(note), |ui| {
            let (theme_seed, theme_bg) = (app.cfg.theme.seed_color.clone(), app.cfg.theme.bg_opacity);
            let l = crate::contexts::look_mut(&mut app.cfg, state);
            // показывать ли виджет в этом состоянии — во вкладке «Система» («Где показывать виджет»)
            if !l.enabled {
                caption(ui, m, t("В этом состоянии виджет скрыт — включается во вкладке «Система»"));
                return;
            }
            let mut own = !l.seed_color.is_empty();
            row(ui, m, "Свой цвет", Some("Выключено — цвет из темы"), |ui| {
                if switch(ui, m, &mut own, &t("Свой цвет")).changed() {
                    l.seed_color = if own { theme_seed.clone() } else { String::new() };
                }
                if own {
                    let c = parse_hex(&l.seed_color).unwrap_or(Color32::GRAY);
                    let mut rgb = [c.r(), c.g(), c.b()];
                    if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).changed() {
                        l.seed_color = to_hex(Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
                    }
                }
            });
            let mut own_bg = l.bg_opacity >= 0.0;
            row(ui, m, "Своя непрозрачность фона карточек", Some("Выключено — как в теме"), |ui| {
                if switch(ui, m, &mut own_bg, &t("Своя непрозрачность фона карточек")).changed() {
                    l.bg_opacity = if own_bg { theme_bg } else { -1.0 };
                }
            });
            if own_bg {
                slider_row(ui, m, "Непрозрачность фона карточек", None, &mut l.bg_opacity, 0.0..=100.0, (1.0, " %"));
            }
            slider_row(ui, m, "Непрозрачность виджета", None, &mut l.opacity, 20.0..=100.0, (1.0, " %"));
            slider_row(ui, m, "Масштаб", None, &mut l.scale, 50.0..=200.0, (5.0, " %"));
        });
    }
}

/* ───────────────────────────── «Pomodoro» ───────────────────────────── */

/// Открытые задачи на сегодня с кнопкой «Фокус» — таймер сразу на задаче.
fn today_tasks(ui: &mut Ui, app: &mut App, m: &M3) {
    let en = app.cfg.language == "en";
    let items: Vec<_> = crate::agenda::items_for_day(&app.snapshot(), true, false, chrono::Local::now().date_naive()).into_iter().filter(|i| i.local && !i.done).collect();
    section(ui, m, ic::CALENDAR, "Задачи на сегодня", None, |ui| {
        if items.is_empty() {
            ui.label(RichText::new(t("На сегодня задач нет — добавьте их в календаре")).color(m.on_surface_variant));
        }
        for it in &items {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(&it.title).size(14.0));
                    ui.label(RichText::new(crate::agenda::time_range(it, app.cfg.format.hour12, en)).size(12.0).color(m.on_surface_variant));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| crate::taskswin::focus_button(ui, app, m, &it.title));
            });
        }
    });
}

fn pomodoro_tab(ui: &mut Ui, app: &mut App, m: &M3) {
    section(ui, m, ic::CLOCK, "Таймер", None, |ui| {
        let p = &mut app.cfg.pomodoro;
        switch_row(ui, m, "Таймер Pomodoro в виджете", None, &mut p.enabled);
        if !p.enabled {
            return;
        }
        row(ui, m, "Профиль", None, |ui| {
            egui::ComboBox::from_id_salt("pomo-profile").width(260.0).selected_text(t(crate::pomodoro::profile(&p.profile_id).name)).show_ui(ui, |ui| {
                for pr in crate::pomodoro::PROFILES {
                    ui.selectable_value(&mut p.profile_id, pr.id.to_string(), t(pr.name));
                }
            });
        });
        row(ui, m, "Где показывать таймер", Some("В режиме «Отдельные карточки» таймер всегда своей карточкой"), |ui| {
            seg(ui, m, &mut p.display, &str_items(&[("embedded", "В виджете"), ("detached", "Отдельное окно")]));
        });
        switch_row(ui, m, "Автостарт перерывов", None, &mut p.auto_start_breaks);
        switch_row(ui, m, "Автостарт работы", None, &mut p.auto_start_work);
        switch_row(ui, m, "Показывать таймер, когда он не запущен", None, &mut p.show_when_idle);
    });
    if !app.cfg.pomodoro.enabled {
        return;
    }
    section(ui, m, ic::TUNE, "Звуки", None, |ui| {
        let p = &mut app.cfg.pomodoro;
        ui.label(RichText::new(t("Сигнал в конце этапа")).size(14.5));
        ui.horizontal_wrapped(|ui| {
            seg(ui, m, &mut p.sound, &str_items(&[("gong", "Гонг"), ("bell", "Колокольчик"), ("system", "Системный"), ("none", "Без звука")]));
            ui.add_space(8.0);
            if ui.add_enabled(p.sound != "none", Button::new(t("Проверить"))).clicked() {
                app.os.play_chime(&p.sound, p.sound_volume / 100.0);
            }
        });
        if matches!(p.sound.as_str(), "gong" | "bell") {
            slider_row(ui, m, "Громкость сигнала", None, &mut p.sound_volume, 0.0..=100.0, (5.0, " %"));
        }
        ui.add_space(4.0);
        ui.label(RichText::new(t("Фоновый звук")).size(14.5));
        caption(ui, m, t("Играет, пока идёт таймер"));
        ui.horizontal_wrapped(|ui| {
            seg(ui, m, &mut p.ambient, &str_items(&[("off", "Выключен"), ("white", "Белый шум"), ("pink", "Розовый шум"), ("brown", "Коричневый шум"), ("rain", "Дождь"), ("tick", "Тиканье часов")]));
        });
        if p.ambient != "off" {
            slider_row(ui, m, "Громкость фона", None, &mut p.ambient_volume, 0.0..=100.0, (5.0, " %"));
            switch_row(ui, m, "Только во время фокуса", Some("На перерывах фон молчит"), &mut p.ambient_only_focus);
        }
    });
    today_tasks(ui, app, m);
    let stats = app.pomo_stats();
    let fmt_min = |ms: i64| {
        let min = (ms as f64 / 60_000.0).round() as i64;
        if min >= 60 { tv("{h} ч {m} мин", &[("h", &(min / 60).to_string()), ("m", &(min % 60).to_string())]) } else { tv("{m} мин", &[("m", &min.to_string())]) }
    };
    let mut clear = false;
    section(ui, m, ic::CALENDAR, "Статистика фокуса", Some("Минуты чистого фокуса по дням, без пауз"), |ui| {
        let today = stats.days.last().cloned();
        let tiles = [
            (t("Сессий сегодня"), today.as_ref().map_or(0, |d| d.count).to_string()),
            (t("Фокус сегодня"), fmt_min(today.as_ref().map_or(0, |d| d.ms))),
            (t("Сессий за неделю"), stats.week_count.to_string()),
            (t("Фокус за неделю"), fmt_min(stats.week_ms)),
        ];
        ui.columns(4, |cols| {
            for (col, (label, value)) in cols.iter_mut().zip(tiles) {
                Frame::new().fill(m.surface_container).corner_radius(CornerRadius::same(14)).inner_margin(Margin::same(12)).show(col, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(label).size(12.0).color(m.on_surface_variant));
                    ui.label(bold(value, 18.0));
                });
            }
        });
        // неделя: столбики по дням, сегодня — последним и цветом
        let h = 150.0;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h + 44.0), Sense::hover());
        let p = ui.painter();
        let max = stats.days.iter().map(|d| d.ms).max().unwrap_or(0).max(30 * 60_000) as f32;
        let gap = 14.0;
        let bw = ((rect.width() - gap * 6.0) / 7.0).min(64.0);
        let left = rect.left() + (rect.width() - (bw * 7.0 + gap * 6.0)) / 2.0;
        let names = crate::calendar::weekday_names(app.cfg.language == "en");
        for (i, d) in stats.days.iter().enumerate() {
            let today = i == 6;
            let x = left + i as f32 * (bw + gap);
            let bh = if d.ms > 0 { (d.ms as f32 / max * h).max(4.0) } else { 2.0 };
            let top = rect.top() + 16.0 + h - bh;
            let fill = if today { m.primary } else { alpha(m.secondary_container, if d.ms > 0 { 1.0 } else { 0.5 }) };
            p.rect_filled(egui::Rect::from_min_size(pos2(x, top), vec2(bw, bh)), CornerRadius::same(8), fill);
            if d.ms > 0 {
                p.text(pos2(x + bw / 2.0, top - 3.0), Align2::CENTER_BOTTOM, ((d.ms as f64 / 60_000.0).round() as i64).to_string(), FontId::proportional(12.0), m.on_surface_variant);
            }
            use chrono::Datelike;
            let wd = names[d.date.weekday().num_days_from_monday() as usize];
            let font = if today { FontId::new(12.0, fonts::ui_bold()) } else { FontId::proportional(12.0) };
            p.text(pos2(x + bw / 2.0, rect.top() + 16.0 + h + 4.0), Align2::CENTER_TOP, wd, font, if today { m.primary } else { m.on_surface_variant });
            if d.count > 0 {
                p.text(pos2(x + bw / 2.0, rect.top() + 16.0 + h + 22.0), Align2::CENTER_TOP, format!("×{}", d.count), FontId::proportional(11.0), m.outline);
            }
        }
        // по тегам и по задачам
        let bars = |ui: &mut Ui, title: &str, rows: &[(String, i64)], empty: &str, color: Color32, hash: bool| {
            ui.label(bold(t(title), 14.0));
            if rows.is_empty() {
                ui.label(RichText::new(t("Пока нет данных")).color(m.on_surface_variant));
                return;
            }
            let top = rows[0].1.max(1) as f32;
            for (name, ms) in rows {
                let name = if name.is_empty() { t(empty) } else if hash { format!("#{name}") } else { name.clone() };
                ui.horizontal(|ui| {
                    let w = ui.available_width() - 80.0;
                    let (r, _) = ui.allocate_exact_size(vec2(w, 26.0), Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::same(8), m.surface_container_high);
                    ui.painter().rect_filled(egui::Rect::from_min_size(r.min, vec2(r.width() * *ms as f32 / top, r.height())), CornerRadius::same(8), alpha(color, 0.85));
                    ui.painter().text(pos2(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, name, FontId::proportional(13.0), m.on_surface);
                    ui.label(RichText::new(fmt_min(*ms)).color(m.on_surface_variant));
                });
            }
        };
        ui.columns(2, |cols| {
            bars(&mut cols[0], "По тегам за неделю", &stats.tags, "без тега", m.tertiary_container, true);
            bars(&mut cols[1], "По задачам за неделю", &stats.tasks, "Без задачи", m.primary_container, false);
        });
        ui.horizontal(|ui| {
            if ui.button(t("Очистить историю")).clicked() {
                clear = true;
            }
        });
    });
    // вопрос — поверх окна настроек, а не где-то за ним
    if clear && app.os.confirm(app.os.find_window(&t("Windows Time Widget — Настройки")), &t("Очистить историю"), &t("Удалить всю историю сессий фокуса? Это нельзя отменить.")) {
        app.clear_pomo_history();
    }
}

/* ───────────────────────────── «Вид» ───────────────────────────── */

/// «Где показывать виджет»: на рабочем столе, поверх приложений или авто (вкладка «Система»; вид по
/// состояниям — во вкладке «Тема»).
fn where_section(ui: &mut Ui, app: &mut App, m: &M3) {
    section(ui, m, ic::WINDOW, "Где показывать виджет", None, |ui| {
        // уровень «обычное окно» — ни то ни другое: ничего не выделено, и выбор «На рабочем столе» срабатывает
        // (раньше он показывался как «На рабочем столе», и нажать его было нельзя — значение «не менялось»)
        let mut place = if app.cfg.view.auto_switch { "auto".to_string() } else { app.cfg.window.level.clone() };
        if seg(ui, m, &mut place, &str_items(&[("desktop", "На рабочем столе"), ("top", "Поверх приложений"), ("auto", "Авто")])) {
            app.cfg.view.auto_switch = place == "auto";
            match place.as_str() {
                "top" => app.cfg.window.level = "top".into(),
                // «На рабочем столе» — именно на нём, а не обычным окном (раньше уровень «обычное окно» оставался)
                "desktop" => app.cfg.window.level = "desktop".into(),
                _ => {}
            }
        }
        if app.cfg.view.auto_switch {
            caption(ui, m, t("Открыт рабочий стол — виджет лежит на нём. Активно окно программы — виджет поверх окон, в своём режиме и со своим видом"));
            row(ui, m, "Режим поверх приложений", None, |ui| {
                let modes = [("same", "Как на рабочем столе"), ("pill", "Мини-бейдж"), ("agenda", "Часы + повестка"), ("month", "Часы + сетка месяца"), ("split", "Две колонки"), ("cards", "Карточки в ряд"), ("free", "Отдельные карточки")];
                let cur = modes.iter().find(|(id, _)| *id == app.cfg.view.app_mode).map_or("", |x| x.1);
                egui::ComboBox::from_id_salt("app-mode").width(240.0).selected_text(t(cur)).show_ui(ui, |ui| {
                    for (id, label) in modes {
                        ui.selectable_value(&mut app.cfg.view.app_mode, id.to_string(), t(label));
                    }
                });
            });
        }
        // видимость в каждом из двух состояний (оформление их — во вкладке «Тема»)
        switch_row(ui, m, "Показывать на рабочем столе", None, &mut app.cfg.contexts.desktop.enabled);
        switch_row(ui, m, "Показывать поверх приложений", None, &mut app.cfg.contexts.app.enabled);
    });
}

fn theme_tab(ui: &mut Ui, app: &mut App, m: &M3) {
    section(ui, m, ic::CONTRAST, "Режим темы", None, |ui| {
        seg(ui, m, &mut app.cfg.theme.mode, &str_items(&[("light", "Светлая"), ("dark", "Тёмная"), ("system", "Системная")]));
    });
    section(ui, m, ic::PALETTE, "Цвет Material You", Some("Из одного цвета строится вся палитра виджета"), |ui| {
        ui.horizontal_wrapped(|ui| {
            for (name, hex) in SEED_PRESETS {
                let c = parse_hex(hex).unwrap_or(Color32::GRAY);
                let sel = app.cfg.theme.seed_color.eq_ignore_ascii_case(hex);
                let (r, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, sel, *name));
                ui.painter().rect_filled(r.shrink(2.0), CornerRadius::same(if sel { 8 } else { 15 }), c);
                if sel {
                    ui.painter().rect_stroke(r, CornerRadius::same(10), Stroke::new(2.5, m.on_surface), egui::StrokeKind::Inside);
                }
                if resp.on_hover_text(*name).clicked() {
                    app.cfg.theme.seed_color = hex.to_string();
                }
            }
            let mut c = parse_hex(&app.cfg.theme.seed_color).unwrap_or(Color32::GRAY);
            let mut rgb = [c.r(), c.g(), c.b()];
            if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).on_hover_text(t("Свой цвет")).changed() {
                c = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                app.cfg.theme.seed_color = to_hex(c);
            }
            ui.label(RichText::new(app.cfg.theme.seed_color.to_uppercase()).family(egui::FontFamily::Monospace).color(m.on_surface_variant));
        });
    });
    section(ui, m, ic::OPACITY, "Стекло и подложка", Some("Насколько плотно подкрашены карточки и панель под ними"), |ui| {
        glass_presets(ui, &mut app.cfg, m);
        slider_row(ui, m, "Непрозрачность фона карточек", Some("0 % — чистое матовое стекло без подкраски"), &mut app.cfg.theme.bg_opacity, 0.0..=100.0, (1.0, " %"));
        row(ui, m, "Общая подложка", Some("Панель под карточками основного виджета. «Прозрачная» убирает и размытие под карточками"), |ui| {
            seg(ui, m, &mut app.cfg.theme.panel_glass, &[(true, t("Стекло")), (false, t("Прозрачная"))]);
        });
        slider_row(ui, m, "Непрозрачность общей подложки", Some("Подкраска всей панели под карточками; 0 % — без подкраски"), &mut app.cfg.theme.panel_opacity, 0.0..=100.0, (1.0, " %"));
        row(ui, m, "Углы общей подложки", None, |ui| {
            seg(ui, m, &mut app.cfg.theme.panel_corners, &str_items(&[("square", "Прямые"), ("small", "Малые"), ("round", "Обычные")]));
        });
        slider_row(ui, m, "Непрозрачность текста", None, &mut app.cfg.theme.text_opacity, 10.0..=100.0, (1.0, " %"));
    });
    // окно и «Призрак» — тоже внешний вид (просьба пользователя 01.12: из «Системы» — в «Тему»)
    section(ui, m, ic::WINDOW, "Окно виджета", None, |ui| {
        let w = &mut app.cfg.window;
        row(ui, m, "Уровень окна", None, |ui| {
            seg(ui, m, &mut w.level, &str_items(&[("desktop", "На рабочем столе"), ("normal", "Обычное окно"), ("top", "Поверх всех окон")]));
        });
        switch_row(ui, m, "Закрепить позицию", Some("Виджет нельзя случайно сдвинуть; клики и правая кнопка работают"), &mut w.locked);
        switch_row(ui, m, "Клики сквозь виджет", Some("Пока включены, виджет всегда прозрачный, как тусклый «Призрак». Зажмите клавишу из «Горячих клавиш» (Ctrl по умолчанию) — виджет вернётся. Выключить — значком в правом нижнем углу виджета или из меню значка в трее"), &mut w.click_through);

    });
    section(ui, m, ic::GHOST, "Призрак", Some("Виджет бледнеет, чтобы не заслонять то, что под ним"), |ui| {
        let w = &mut app.cfg.window;
        let mut mode = if !w.ghost { "off".to_string() } else { w.ghost_when.clone() };
        row(ui, m, "Когда виджет тусклый", None, |ui| {
            if seg(ui, m, &mut mode, &str_items(&[("off", "Выключен"), ("away", "Пока курсор в стороне"), ("hover", "Под курсором")])) {
                w.ghost = mode != "off";
                if w.ghost {
                    w.ghost_when = mode.clone();
                }
            }
        });
        if w.ghost || w.click_through {
            slider_row(ui, m, "Непрозрачность в тусклом состоянии", None, &mut w.ghost_opacity, 5.0..=80.0, (1.0, " %"));
        }
    });
    // вид по состояниям — тоже здесь (просьба пользователя 01.12: из «Вида» — в «Тему»)
    state_looks(ui, app, m);
}

/* ───────────────────────────── «Шрифты» ───────────────────────────── */

fn weight_label(w: u32) -> &'static str {
    match w {
        300 => "300 · Light",
        400 => "400 · Regular",
        500 => "500 · Medium",
        600 => "600 · SemiBold",
        700 => "700 · Bold",
        _ => "800 · ExtraBold",
    }
}

#[allow(clippy::too_many_arguments)]
fn typo_block(ui: &mut Ui, m: &M3, title: &str, sample: &str, size: &mut f32, weight: &mut u32, range: std::ops::RangeInclusive<f32>, id: &str) {
    ui.horizontal(|ui| {
        ui.label(bold(t(title), 14.5));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(sample).font(FontId::new(size.min(44.0), weight_family(*weight))).color(m.on_surface));
        });
    });
    ui.horizontal(|ui| {
        // толщина из файла настроек может быть любой (100…900) — показываем ближайшую из доступных
        let nearest = WEIGHTS.iter().min_by_key(|x| (**x as i32 - *weight as i32).abs()).copied().unwrap_or(400);
        let mut w = nearest;
        ComboBox::from_id_salt(id).width(170.0).selected_text(weight_label(w)).show_ui(ui, |ui| {
            for x in WEIGHTS {
                ui.selectable_value(&mut w, x, RichText::new(weight_label(x)).family(weight_family(x)));
            }
        });
        if w != nearest {
            *weight = w;
        }
        ui.add_space(12.0);
        ui.vertical(|ui| slider_row(ui, m, "Размер", None, size, range, (1.0, " px")));
    });
}

fn fonts_tab(ui: &mut Ui, app: &mut App, st: &mut SettingsUi, m: &M3) {
    let ty = &mut app.cfg.fonts;
    section(ui, m, ic::FONT, "Шрифт", Some("Любой шрифт, установленный в Windows"), |ui| {
        let families = fonts::system_families();
        let q = st.font_query.get_or_insert_with(|| ty.family.clone());
        ui.horizontal(|ui| {
            let r = ui.add(TextEdit::singleline(q).hint_text(t("Семейство шрифта")).desired_width(260.0).margin(vec2(10.0, 8.0)));
            if r.changed() && fonts::has_family(q) {
                ty.family = q.clone();
            }
            ComboBox::from_id_salt("family").width(240.0).selected_text(&ty.family).height(360.0).show_ui(ui, |ui| {
                let filter = q.to_lowercase();
                let current = ty.family.clone();
                let list: Vec<&String> = families.iter().filter(|f| filter.is_empty() || f.to_lowercase().contains(&filter) || **f == current).collect();
                if list.is_empty() {
                    ui.label(t("Нет совпадений"));
                }
                for f in list {
                    if ui.selectable_label(*f == ty.family, f).clicked() {
                        ty.family = f.clone();
                        *q = f.clone();
                    }
                }
            });
        });
        if !fonts::has_family(&ty.family) {
            caption(ui, m, tv("Шрифт «{f}» не установлен — используется Segoe UI", &[("f", &ty.family)]));
        }
        typo_block(ui, m, "Главные часы", "09:41", &mut ty.main.size, &mut ty.main.weight, 16.0..=160.0, "wm");
        typo_block(ui, m, "Дополнительные часы", "18:41", &mut ty.secondary.size, &mut ty.secondary.weight, 12.0..=96.0, "ws");
        typo_block(ui, m, "Подписи", &t("Токио"), &mut ty.label.size, &mut ty.label.weight, 9.0..=24.0, "wl");
    });
    let total = app.cfg.clocks.len() + app.cfg.local.show as usize;
    let l = &mut app.cfg.layout;
    // в сетке главные часы занимают всю ширину, по колонкам идут остальные
    let in_grid = total.saturating_sub(l.emphasize_main as usize);
    section(ui, m, ic::LAYOUT, "Компоновка", None, |ui| {
        row(ui, m, "Расположение часов", (total < 2).then_some("Заметно, когда часов несколько"), |ui| {
            seg(ui, m, &mut l.mode, &str_items(&[("column", "Колонка"), ("row", "Ряд"), ("grid", "Сетка")]));
        });
        if l.mode == "grid" {
            if in_grid >= 2 {
                let max = in_grid.min(6) as f32;
                let shown = (l.grid_columns as f32).min(max);
                let mut cols = shown;
                slider_row(ui, m, "Колонок в сетке", None, &mut cols, 1.0..=max, (1.0, ""));
                // записываем, только если ползунок сдвинули: иначе один взгляд на вкладку молча урезал
                // сохранённое число колонок под текущее число часов
                if cols != shown {
                    l.grid_columns = cols.round() as u32;
                }
            } else {
                ui.label(RichText::new(t("Сетка заметна, когда кроме главных часов есть ещё хотя бы двое: главные занимают всю ширину, остальные идут по колонкам")).size(12.0).color(m.on_surface_variant));
            }
        }
        slider_row(ui, m, "Внутренние отступы (padding)", None, &mut l.padding, 4.0..=40.0, (1.0, " px"));
        slider_row(ui, m, "Расстояние между карточками (gap)", None, &mut l.gap, 0.0..=32.0, (1.0, " px"));
        slider_row(ui, m, "Скругление углов (border-radius)", None, &mut l.radius, 0.0..=40.0, (1.0, " px"));
    });
}

/* ───────────────────────────── «Система» ───────────────────────────── */

fn system_tab(ui: &mut Ui, app: &mut App, st: &mut SettingsUi, m: &M3) {
    // «Где показывать виджет» — сюда из бывшей вкладки «Вид» (просьба пользователя 01.12)
    where_section(ui, app, m);
    section(ui, m, ic::POWER, "Запуск", None, |ui| {
        let fresh = st.autostart.filter(|(_, at)| at.elapsed() < Duration::from_secs(2));
        let mut on = match fresh {
            Some((on, _)) => on,
            None => app.os.autostart_enabled(),
        };
        st.autostart = Some((on, fresh.map_or_else(Instant::now, |f| f.1)));
        row(ui, m, "Автозапуск с Windows", None, |ui| {
            if switch(ui, m, &mut on, &t("Автозапуск с Windows")).changed() {
                if let Err(e) = app.os.set_autostart(on) {
                    st.notify(e);
                }
                let now_on = app.os.autostart_enabled();
                st.autostart = Some((now_on, Instant::now()));
                app.tray_set_autostart(now_on);
            }
        });
    });
    section(ui, m, ic::TUNE, "Горячие клавиши", Some("Работают в любой программе. Нажмите на поле и затем нужное сочетание; × — сбросить"), |ui| {
        let ok = app.hotkeys_ok();
        // поле ждёт нажатия: клавиши забираем раньше всех (Tab, Enter и прочее не уходят окну), свои глобальные
        // сочетания на это время отпущены — иначе нажатие перехватила бы Windows
        if let Some(i) = st.recording {
            app.pause_hotkeys();
            let pressed = ui.ctx().input_mut(|inp| {
                let mut got = None;
                inp.events.retain(|e| match e {
                    egui::Event::Key { key, pressed: true, modifiers, .. } => {
                        got = got.or(Some((*key, *modifiers)));
                        false
                    }
                    egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_) => false,
                    _ => true,
                });
                got
            });
            match pressed {
                Some((egui::Key::Escape, _)) => st.recording = None,
                Some((key, mods)) => match crate::hotkeys::from_key(key, mods) {
                    Some(acc) => {
                        *hotkey_slot(&mut app.cfg.hotkeys, i) = acc;
                        st.recording = None;
                        st.recording_refused = false;
                    }
                    None => st.recording_refused = true,
                },
                None => {}
            }
        }
        for (i, label) in ["Следующий режим виджета", "Быстрая задача", "Pomodoro: старт / пауза"].into_iter().enumerate() {
            let value = hotkey_slot(&mut app.cfg.hotkeys, i);
            let rec = st.recording == Some(i);
            let bad = !rec && !value.trim().is_empty() && !ok.get(i).copied().unwrap_or(true);
            let hint = if rec && st.recording_refused {
                Some("Буквы, цифры и стрелки — только вместе с Ctrl, Alt или Shift. Esc — отмена")
            } else if rec {
                Some("Esc — отмена")
            } else {
                bad.then_some("Сочетание занято другой программой или записано неверно")
            };
            row(ui, m, label, hint, |ui| {
                // справа налево: сначала кнопка сброса, потом поле
                if !value.is_empty() && !rec && ui.add(Button::new(RichText::new("×").size(18.0).color(m.on_surface_variant)).frame(false)).on_hover_text(t("Сбросить")).clicked() {
                    value.clear();
                }
                let (text, color) = if rec {
                    (t("Нажмите клавишу или сочетание…"), m.primary)
                } else if value.trim().is_empty() {
                    (t("Не назначено"), m.on_surface_variant)
                } else {
                    (crate::hotkeys::display(value), if bad { m.error } else { m.on_surface })
                };
                let stroke = if rec { Stroke::new(2.0, m.primary) } else { Stroke::new(1.0, m.outline_variant) };
                let field = Button::new(RichText::new(text).color(color)).min_size(vec2(200.0, 34.0)).fill(m.surface_container_highest).stroke(stroke);
                if ui.add(field).on_hover_text(t("Нажмите, чтобы записать сочетание")).clicked() {
                    st.recording = if rec { None } else { Some(i) };
                    st.recording_refused = false;
                }
            });
        }
        // клавиша, а не сочетание: работает, пока зажата (просьба пользователя 03.12 — искал её здесь)
        let keys = [("ctrl", "Ctrl"), ("shift", "Shift"), ("alt", "Alt"), ("rctrl", "Правый Ctrl"), ("ralt", "Правый Alt"), ("capslock", "Caps Lock"), ("none", "Нет")];
        let w = &mut app.cfg.window;
        row(ui, m, "Вернуть виджет при «кликах сквозь»", Some("Пока клавиша зажата, виджет не прозрачный и ловит мышь"), |ui| {
            let cur = keys.iter().find(|(id, _)| *id == w.reveal_key).map_or("Ctrl", |x| x.1);
            ComboBox::from_id_salt("reveal-key").width(160.0).selected_text(t(cur)).show_ui(ui, |ui| {
                for (id, label) in keys {
                    ui.selectable_value(&mut w.reveal_key, id.to_string(), t(label));
                }
            });
        });
    });
    section(ui, m, ic::SYNC, "Обновления", None, |ui| {
        let state = app.update.lock().unwrap().clone();
        let line = if state.checking {
            t("Проверка…")
        } else if !state.error.is_empty() {
            tv("Не удалось проверить: {e}", &[("e", &state.error)])
        } else if state.newer {
            tv("Доступна версия {v}", &[("v", &state.latest)])
        } else if !state.latest.is_empty() {
            t("У вас последняя версия")
        } else {
            tv("Версия {v}", &[("v", env!("CARGO_PKG_VERSION"))])
        };
        row(ui, m, "Проверять новую версию", Some("Только уведомление: программа ничего не скачивает и не устанавливает сама"), |ui| {
            switch(ui, m, &mut app.cfg.check_updates, &t("Проверять новую версию"));
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new(line).color(if state.newer { m.primary } else { m.on_surface_variant }));
            if ui.button(t("Проверить сейчас")).clicked() {
                app.os.check_update(ui.ctx(), app.update.clone());
            }
            if ui.button(t("Открыть страницу выпусков")).clicked() {
                app.os.open_url(if state.url.is_empty() { crate::update::RELEASES } else { &state.url });
            }
        });
    });
    section(ui, m, ic::SAVE, "Настройки", None, |ui| {
        caption(ui, m, app.config_path().display().to_string());
        ui.horizontal(|ui| {
            if ui.button(t("Открыть папку с настройками")).clicked() {
                app.os.open_folder(app.data_dir());
            }
            if ui.button(t("Вернуть виджет на экран")).clicked() {
                app.request_rescue();
                st.notify(t("Виджет возвращён на экран"));
            }
            if st.confirm_reset {
                if ui.add(Button::new(RichText::new(t("Да, сбросить")).color(m.on_primary)).fill(m.error)).clicked() {
                    app.cfg = app.cfg.reset_keeping_data();
                    app.request_rescue();
                    st.font_query = None;
                    st.confirm_reset = false;
                    st.notify(t("Настройки сброшены"));
                }
                if ui.button(t("Отмена")).clicked() {
                    st.confirm_reset = false;
                }
            } else if ui.button(t("Сбросить все настройки…")).clicked() {
                st.confirm_reset = true;
            }
        });
        if st.confirm_reset {
            caption(ui, m, t("Вид и поведение виджета вернутся к исходным. Города, календари, задачи, чек-лист и язык останутся."));
        }
    });
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn zone_search_by_city_and_id() {
        assert_eq!(search_zones("", 10).len(), 0);
        assert_eq!(search_zones("моск", 5).first(), Some(&"Europe/Moscow"));
        assert_eq!(search_zones("tokyo", 5).first(), Some(&"Asia/Tokyo"));
        assert!(search_zones("new_y", 5).contains(&"America/New_York"));
        assert!(search_zones("york", 10).contains(&"America/New_York"));
        assert!(search_zones("Europe/", 500).len() > 30);
        assert_eq!(search_zones("Europe/", 7).len(), 7);
        assert!(search_zones("нетакогогорода", 5).is_empty());
    }
}


#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod ui_tests {
    use super::*;
    use crate::app::testkit::{self, Kit};
    use egui::accesskit::Role;
    use egui_kittest::kittest::{by, NodeT, Queryable};
    use egui_kittest::Harness;

    type H = Harness<'static, App>;

    /// Окно настроек на вкладке `tab`; окно высокое, чтобы вкладка помещалась без прокрутки.
    fn open(name: &str, cfg: AppConfig, tab: usize) -> (H, Kit) {
        let (mut app, kit) = testkit::app_with(name, cfg, Default::default());
        app.hooks.settings_height = Some(3600.0);
        app.put_settings(SettingsUi::with_tab(tab));
        let h = testkit::harness(app, [1300.0, 3800.0], |ui, app| {
            let mut open = true;
            show(ui.ctx(), app, &mut open);
            app.settings_open_flag_for_test(open);
        });
        (h, kit)
    }

    fn click(h: &mut H, label: &str) {
        h.get_by_label(label).click();
        h.run();
    }

    fn click_role(h: &mut H, role: Role, label: &str) {
        h.get(by().role(role).label(label)).click();
        h.run();
    }

    fn switch(h: &mut H, label: &str) {
        click_role(h, Role::Switch, label);
    }

    #[test]
    fn recovery_buttons_only_unlock_files_that_load_successfully() {
        let (mut h, k) = open("set-recovery", AppConfig::default(), 0);
        h.state_mut().config_blocked = true;
        h.state_mut().notes_blocked = true;
        h.run();
        click(&mut h, "Загрузить задачи повторно");
        assert!(h.state().notes_retry_error.is_some());
        std::fs::write(k.dir.join("notes.json"), r#"{"2026-12-17":[{"text":"Recovered"}]}"#).unwrap();
        click(&mut h, "Загрузить задачи повторно");
        assert_eq!(h.state().notes["2026-12-17"][0].text, "Recovered");
        assert!(h.state().notes_retry_error.is_none());
        assert!(h.state().config_blocked);
        std::fs::write(k.dir.join("config.json"), r#"{"checkUpdates":false}"#).unwrap();
        click(&mut h, "Загрузить настройки повторно");
        assert!(!h.state().config_blocked && !h.state().cfg.check_updates);
        assert!(has(&h, "Мини-бейдж"));
    }

    #[test]
    fn marked_text_shows_every_piece_and_skips_empty_ones() {
        let (app, _kit) = testkit::app_with("marked-text", AppConfig::default(), Default::default());
        let h = testkit::harness(app, [600.0, 200.0], |ui, app| {
            let m = app.m3().clone();
            marked_text(ui, &m, "**Жирное** обычное **ещё**");
        });
        assert!(has(&h, "Жирное") && has(&h, " обычное ") && has(&h, "ещё"));
    }

    fn has(h: &H, label: &str) -> bool {
        h.query_all_by_label_contains(label).next().is_some()
    }

    fn type_into(h: &mut H, hint: &str, text: &str) {
        let hint_s = hint.to_string();
        h.get_all(by().role(Role::TextInput).predicate(move |n| n.placeholder() == Some(hint_s.as_str()))).next().unwrap().focus();
        h.run();
        focused(h).type_text(text);
        h.run();
    }

    fn focused(h: &H) -> egui_kittest::Node<'_> {
        h.get_all(by().role(Role::TextInput).predicate(|n| n.is_focused())).next().unwrap()
    }

    /// Поле по его тексту: выделить всё и напечатать новое.
    fn retype(h: &mut H, value: &str, text: &str) {
        h.get_all(by().role(Role::TextInput).value(value)).next().unwrap().focus();
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run();
        focused(h).type_text(text);
        h.run();
    }

    fn set_slider(h: &mut H, label: &str, v: f64) {
        h.get(by().role(Role::Slider).label(label)).set_value_accesskit(v);
        h.run();
    }

    fn cfg(h: &H) -> &AppConfig {
        &h.state().cfg
    }

    #[test]
    fn country_list_follows_the_interface_language() {
        let mut c = AppConfig { language: "en".into(), ..Default::default() };
        c.calendar.production.enabled = true;
        let (mut h, _k) = open("set-countries-en", c, 5);
        click(&mut h, "Добавить страны ▾");
        type_into(&mut h, "Поиск страны", "germ");
        click(&mut h, "Germany");
        assert!(cfg(&h).calendar.production.countries.contains(&"de".to_string()));
    }

    #[test]
    fn shortcuts_open_planner_and_switch_theme_without_changing_accent() {
        let (mut h, _k) = open("set-links", AppConfig::default(), 0);
        let dark = h.state().m3().dark;
        let seed = cfg(&h).theme.seed_color.clone();
        click(&mut h, if dark { "Включить светлую тему" } else { "Включить тёмную тему" });
        assert_eq!(cfg(&h).theme.mode, if dark { "light" } else { "dark" });
        let saved = AppConfig::from_json(&cfg(&h).to_json()).unwrap();
        assert_eq!(saved.theme.mode, cfg(&h).theme.mode);
        assert_eq!(saved.theme.seed_color, seed);
        click(&mut h, "Планировщик");
        assert!(h.state().tasks_open_for_test());
        for (tab, label) in [("Часы", "Сравнить время"), ("Календарь", "Открыть доску"), ("Календарь", "Открыть календарь")] {
            h.state_mut().tasks_open_flag_for_test(false);
            click_role(&mut h, Role::Tab, tab);
            click(&mut h, label);
            assert!(h.state().tasks_open_for_test());
        }
    }

    #[test]
    fn rail_switches_tabs_and_language() {
        let (mut h, k) = open("set-rail", AppConfig::default(), 0);
        for i in GROUPS.iter().flat_map(|g| g.1.iter().copied()) {
            let (_, label, title) = TABS[i];
            click_role(&mut h, Role::Tab, label);
            assert!(has(&h, title), "вкладка {i}: {title}");
        }
        click(&mut h, "EN");
        assert_eq!(cfg(&h).language, "en");
        assert!(k.os.called("lang en"));
        // выбранный язык повторно не применяется
        click(&mut h, "EN");
        assert_eq!(k.os.count("lang"), 1);
        assert_eq!(SettingsUi::with_tab(99).tab, TABS.len() - 1);
        // бывшая вкладка «Вид» — на «Системе», где этот раздел и есть (и подсвечен её пункт меню)
        assert_eq!(SettingsUi::with_tab(6).tab, 1);
        // каждая вкладка, которую можно открыть, есть в меню слева
        for n in 0..TABS.len() {
            let tab = SettingsUi::with_tab(n).tab;
            assert!(GROUPS.iter().any(|g| g.1.contains(&tab)), "вкладка {n} → {tab} без пункта в меню");
        }
    }

    #[test]
    fn home_tab_layout_and_mode_specific_rows() {
        let mut c = AppConfig::default();
        c.view.mode = "month".into();
        c.clocks.push(ClockEntry { id: "x".into(), time_zone: "Asia/Tokyo".into(), label: String::new() });
        let (mut h, _k) = open("set-home", c, 0);
        click(&mut h, "Мини-бейдж");
        assert_eq!(cfg(&h).view.mode, "pill");
        assert!(!has(&h, "Бейджи: Часы"), "у мини-бейджа нет секций бейджей");
        click(&mut h, "Столбиком");
        assert!(cfg(&h).compact.vertical);
        click(&mut h, "Часы + повестка");
        click(&mut h, "Справа от часов");
        assert_eq!(cfg(&h).view.blocks, "side");
        click(&mut h, "Неделю");
        assert_eq!(cfg(&h).view.agenda_horizon, "week");
        switch(&mut h, "Перетаскивать только за ручку");
        assert_eq!(cfg(&h).window.drag_handle, !AppConfig::default().window.drag_handle);
        click(&mut h, "Часы + сетка месяца");
        click(&mut h, "Сетка");
        assert_eq!(cfg(&h).layout.mode, "grid");
        switch(&mut h, "Выделять главные часы");
        switch(&mut h, "Список дел под календарём");
        switch(&mut h, "Номера недель");
        switch(&mut h, "Дни соседних месяцев");
        let d = AppConfig::default();
        assert_ne!(cfg(&h).calendar.show_day_list, d.calendar.show_day_list);
        assert_ne!(cfg(&h).calendar.show_week_numbers, d.calendar.show_week_numbers);
        assert_ne!(cfg(&h).calendar.show_adjacent, d.calendar.show_adjacent);
        assert_ne!(cfg(&h).layout.emphasize_main, d.layout.emphasize_main);
        // «Отдельные карточки»: собрать в ряд, карточки поверх окон, чек-лист
        h.state_mut().cfg.card_windows.insert("clocks".into(), crate::config::CardPos { x: Some(5.0), y: Some(5.0) });
        click(&mut h, "Отдельные карточки");
        click(&mut h, "Собрать в ряд");
        assert!(cfg(&h).card_windows.is_empty());
        switch(&mut h, "Чек-лист");
        assert_ne!(cfg(&h).view.show_checklist, d.view.show_checklist);
        let all = cfg(&h).all_cards_on_top();
        h.get_all(by().role(Role::Button).label("Поверх всех окон")).next().unwrap().click();
        h.run();
        assert_eq!(cfg(&h).all_cards_on_top(), !all);
        let on = cfg(&h).card_on_top("pomodoro");
        click_role(&mut h, Role::CheckBox, "Pomodoro");
        assert_eq!(cfg(&h).card_on_top("pomodoro"), !on);
        // выключенные часы и календарь убирают свои строки
        switch(&mut h, "Часы");
        switch(&mut h, "Календарь и дела");
        assert!(!has(&h, "Номера недель"));
        assert!(!has(&h, "Выделять главные часы"));
    }

    #[test]
    fn home_tab_badges_pomodoro_reminders_dnd_and_rescue() {
        let (mut h, _k) = open("set-home2", AppConfig::default(), 0);
        let b0 = cfg(&h).badges.clone();
        for key in ["Часы", "Календарь", "Pomodoro", "Чек-лист"] {
            let name = format!("Бейджи: {key}");
            let on = h.get(by().role(Role::Switch).label(&name)).accesskit_node().is_selected() == Some(true);
            if !on {
                switch(&mut h, &name);
            }
        }
        let b = cfg(&h).badges.clone();
        assert!(b.clocks.on && b.calendar.on && b.pomodoro.on && b.checklist.on);
        // чипы внутри включённых бейджей
        for chip in ["Месяц", "День недели", "Дата", "Город", "Секунды", "Год"] {
            h.get_all_by_label(chip).next().unwrap().click();
            h.run();
        }
        assert_eq!(h.get_all_by_label("Вертикальный").count(), 4);
        for i in 0..4 {
            h.get_all_by_label("Вертикальный").nth(i).unwrap().click();
            h.run();
        }
        let b = cfg(&h).badges.clone();
        assert_ne!(b.clocks.month, b0.clocks.month);
        assert_ne!(b.clocks.seconds, b0.clocks.seconds);
        assert_ne!(b.calendar.year, b0.calendar.year);
        assert_ne!(b.pomodoro.vertical, b0.pomodoro.vertical);
        assert_ne!(b.checklist.vertical, b0.checklist.vertical);
        switch(&mut h, "Таймер Pomodoro в виджете");
        assert_ne!(cfg(&h).pomodoro.enabled, AppConfig::default().pomodoro.enabled);
        // напоминания: при включении появляются «заранее», «в момент начала», «звук»
        h.state_mut().cfg.notifications.enabled = false;
        h.run();
        switch(&mut h, "Напоминать о событиях");
        set_slider(&mut h, "Заранее, минут", 30.0);
        assert_eq!(cfg(&h).notifications.lead_minutes, 30);
        let n0 = cfg(&h).notifications.clone();
        switch(&mut h, "В момент начала");
        switch(&mut h, "Звук");
        assert_ne!(cfg(&h).notifications.at_start, n0.at_start);
        assert_ne!(cfg(&h).notifications.sound, n0.sound);
        // «Не беспокоить»
        click(&mut h, "На 1 час");
        assert!(h.state().dnd_on());
        assert!(has(&h, "Включено до"));
        click(&mut h, "Выключить");
        assert!(!h.state().dnd_on());
        click(&mut h, "До конца дня");
        assert!(h.state().dnd_on());
        h.get_all_by_label("Обычное окно").next().unwrap().click();
        h.run();
        assert_eq!(cfg(&h).window.level, "normal");
        click(&mut h, "Вернуть виджет на экран");
        assert!(has(&h, "Виджет возвращён на экран"), "сообщение внизу окна");
    }

    #[test]
    fn clocks_tab_main_zone_cities_and_format() {
        let (mut h, _k) = open("set-clocks", AppConfig::default(), 2);
        switch(&mut h, "Показывать основные часы");
        assert_ne!(cfg(&h).local.show, AppConfig::default().local.show);
        type_into(&mut h, "Своё имя", "Дом");
        assert_eq!(cfg(&h).local.label, "Дом");
        type_into(&mut h, "Найти город или пояс…", "tokyo");
        h.get_all_by_label_contains("Asia/Tokyo").next().unwrap().click();
        h.run();
        assert_eq!(cfg(&h).local.time_zone, "Asia/Tokyo");
        click(&mut h, "Как в системе");
        assert!(cfg(&h).local.time_zone.is_empty());
        // города: добавить, уже добавленный недоступен, переставить, удалить
        let before = cfg(&h).clocks.len();
        for q in ["berlin", "london"] {
            type_into(&mut h, "Добавить город: начните вводить название…", q);
            h.get(by().role(Role::Button).label_contains(if q == "berlin" { "Europe/Berlin" } else { "Europe/London" })).click();
            h.run();
        }
        assert_eq!(cfg(&h).clocks.len(), before + 2);
        type_into(&mut h, "Добавить город: начните вводить название…", "berlin");
        let n = h.get(by().role(Role::Button).label_contains("Europe/Berlin"));
        assert!(n.accesskit_node().is_disabled(), "уже есть в списке");
        let last = cfg(&h).clocks.len() - 1;
        h.get_all_by_label("Вверх").nth(last).unwrap().click();
        h.run();
        assert_eq!(cfg(&h).clocks[last - 1].time_zone, "Europe/London");
        h.get_all_by_label("Вниз").nth(last - 1).unwrap().click();
        h.run();
        assert_eq!(cfg(&h).clocks[last].time_zone, "Europe/London");
        while !cfg(&h).clocks.is_empty() {
            h.get_all_by_label("Удалить").next().unwrap().click();
            h.run();
        }
        assert!(has(&h, "Нет часов"));
        let f0 = cfg(&h).format.clone();
        for s in ["12-часовой формат", "Секунды", "Показывать дату", "Разница во времени", "Индикатор дня и ночи", "Название города"] {
            switch(&mut h, s);
        }
        let f = &cfg(&h).format;
        assert!(f.hour12 != f0.hour12 && f.show_seconds != f0.show_seconds && f.show_date != f0.show_date);
        assert!(f.show_diff != f0.show_diff && f.show_day_night != f0.show_day_night && f.show_city != f0.show_city);
    }

    #[test]
    fn calendar_tab_sources_production_and_sync() {
        let mut c = AppConfig::default();
        c.calendar.production.enabled = false;
        for (id, on) in [("a", true), ("b", true), ("c", true), ("d", true), ("e", false)] {
            c.calendar.sources.push(crate::config::CalendarSource { id: id.into(), name: format!("Кал {id}"), url: "https://x.test/a.ics".into(), enabled: on });
        }
        let (mut app, k) = testkit::app_with("set-cal", c, Default::default());
        {
            let mut s = app.cal.lock().unwrap();
            s.status.insert("a".into(), crate::calsync::SourceStatus { loading: true, ..Default::default() });
            s.status.insert("b".into(), crate::calsync::SourceStatus { error: "404".into(), ..Default::default() });
            s.status.insert("c".into(), crate::calsync::SourceStatus { count: 3, synced: Some(chrono::Local::now().naive_local()), ..Default::default() });
        }
        app.prod.lock().unwrap().error = "нет сети".into();
        app.prod.lock().unwrap().no_data.insert("va".into());
        app.hooks.settings_height = Some(3600.0);
        app.put_settings(SettingsUi::with_tab(5));
        let mut h = testkit::harness(app, [1300.0, 3800.0], |ui, app| {
            let mut open = true;
            show(ui.ctx(), app, &mut open);
        });
        assert!(has(&h, "Загрузка…") && has(&h, "Ошибка: 404") && has(&h, "Событий: 3") && has(&h, "Ещё не загружался") && has(&h, "Выключен"));
        let c0 = cfg(&h).calendar.clone();
        switch(&mut h, "Задачи и события в виджете");
        switch(&mut h, "Номера недель");
        switch(&mut h, "Дни соседних месяцев");
        assert_ne!(cfg(&h).calendar.local_enabled, c0.local_enabled);
        switch(&mut h, "Показывать праздники и переносы");
        assert!(cfg(&h).calendar.production.enabled);
        assert!(has(&h, "нет сети"));
        // страны: чипс убирает, список с поиском добавляет
        click(&mut h, "Россия  ×");
        assert!(cfg(&h).calendar.production.countries.is_empty());
        assert!(has(&h, "Страны не выбраны"));
        click(&mut h, "Добавить страны ▾");
        type_into(&mut h, "Поиск страны", "казах");
        click(&mut h, "Казахстан · с переносами");
        assert_eq!(cfg(&h).calendar.production.countries, vec!["kz"]);
        retype(&mut h, "казах", "germ");
        click(&mut h, "Германия");
        assert_eq!(cfg(&h).calendar.production.countries, vec!["kz", "de"]);
        click(&mut h, "Германия");
        assert_eq!(cfg(&h).calendar.production.countries, vec!["kz"], "повторный щелчок убирает страну");
        click(&mut h, "Германия");
        retype(&mut h, "germ", "ватик");
        assert!(has(&h, "Ватикан · нет данных"));
        retype(&mut h, "ватик", "germ");
        retype(&mut h, "germ", "xyzzy");
        assert!(has(&h, "Ничего не найдено"));
        retype(&mut h, "xyzzy", "x");
        h.key_press(egui::Key::Backspace);
        h.run();
        click(&mut h, "Выбрать все");
        assert_eq!(cfg(&h).calendar.production.countries.len(), crate::production::COUNTRIES.len());
        click(&mut h, "Очистить всё");
        assert!(cfg(&h).calendar.production.countries.is_empty());
        type_into(&mut h, "Поиск страны", "ru");
        h.query_all_by_label_contains("Выбрать найденные").next().unwrap().click();
        h.run();
        assert!(cfg(&h).calendar.production.countries.contains(&"ru".to_string()));
        click(&mut h, "Свернуть список ▴");
        assert!(!has(&h, "Поиск страны"));
        switch(&mut h, "Сокращённые дни");
        assert_ne!(cfg(&h).calendar.production.show_shortened, c0.production.show_shortened);
        // источник: выключить, удалить
        switch(&mut h, "Кал a");
        assert!(!cfg(&h).calendar.sources[0].enabled);
        while !cfg(&h).calendar.sources.is_empty() {
            h.get_all_by_label("Удалить").next().unwrap().click();
            h.run();
        }
        assert!(has(&h, "Календарей пока нет"));
        // справка: «только чтение» видно сразу, инструкции свёрнуты
        assert!(has(&h, "Внешние календари только читаются"));
        assert!(!has(&h, "Интеграция календаря"));
        click(&mut h, "Как получить ссылку .ics?");
        assert!(has(&h, "Интеграция календаря"));
        click(&mut h, "Яндекс Календарь");
        assert!(has(&h, "Экспорт") && !has(&h, "Интеграция календаря"));
        click(&mut h, "Открыть Яндекс Календарь");
        assert!(k.os.called("url https://calendar.yandex.ru"));
        click(&mut h, "Копировать шаги");
        assert!(has(&h, "Шаги скопированы"));
        click(&mut h, "Apple iCloud");
        assert!(has(&h, "webcal://"));
        // ссылка не https — подсказка и кнопка недоступна
        type_into(&mut h, "Секретная ссылка на календарь (.ics, https://…)", "ftp://x");
        assert!(has(&h, "Нужна ссылка"));
        assert!(h.get_by_label("Добавить календарь").accesskit_node().is_disabled());
        h.get(by().role(Role::TextInput).value("ftp://x")).focus();
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.key_press(egui::Key::Backspace);
        h.run();
        type_into(&mut h, "Секретная ссылка на календарь (.ics, https://…)", "webcal://cal.test/team.ics");
        click(&mut h, "Добавить календарь");
        let s = &cfg(&h).calendar.sources;
        assert_eq!((s.len(), s[0].url.as_str(), s[0].name.as_str()), (1, "https://cal.test/team.ics", "Календарь"));
        type_into(&mut h, "Секретная ссылка на календарь (.ics, https://…)", "https://cal.test/2.ics");
        h.get_all(by().role(Role::TextInput).predicate(|n| n.placeholder() == Some("Название"))).last().unwrap().focus();
        h.run();
        focused(&h).type_text("Работа");
        h.run();
        click(&mut h, "Добавить календарь");
        assert_eq!(cfg(&h).calendar.sources[1].name, "Работа");
        assert_ne!(cfg(&h).calendar.sources[0].id, cfg(&h).calendar.sources[1].id);
        // тот же календарь (webcal:// или https://) второй раз не добавить
        type_into(&mut h, "Секретная ссылка на календарь (.ics, https://…)", "webcal://cal.test/team.ics");
        assert!(has(&h, "Этот календарь уже добавлен"));
        assert!(h.get_by_label("Добавить календарь").accesskit_node().is_disabled());
        h.get(by().role(Role::TextInput).value("webcal://cal.test/team.ics")).focus();
        h.run();
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.key_press(egui::Key::Backspace);
        h.run();
        click(&mut h, "Синхронизировать сейчас");
        assert!(k.cal_rx.try_iter().any(|c| matches!(c, crate::calsync::Cmd::Refresh)));
        set_slider(&mut h, "Обновлять каждые, минут", 60.0);
        assert_eq!(cfg(&h).calendar.sync_minutes, 60);
    }

    #[test]
    fn theme_tab_colors_glass_window_and_ghost() {
        let (mut h, _k) = open("set-theme", AppConfig::default(), 3);
        click(&mut h, "Светлая");
        assert_eq!(cfg(&h).theme.mode, "light");
        // свой цвет — в палитре: красный канал 255
        h.get_all(by().role(Role::ColorWell)).next().unwrap().click();
        h.run();
        h.get_all(by().role(Role::SpinButton)).next().unwrap().set_value_accesskit(255.0);
        h.run();
        assert!(cfg(&h).theme.seed_color.to_uppercase().starts_with("#FF"), "{}", cfg(&h).theme.seed_color);
        h.key_press(egui::Key::Escape);
        h.run();
        click_role(&mut h, Role::Button, "Teal");
        assert_eq!(cfg(&h).theme.seed_color, "#009688");
        click(&mut h, "Плотное стекло");
        assert_eq!(cfg(&h).theme.bg_opacity, 65.0);
        click(&mut h, "Прозрачная");
        assert!(!cfg(&h).theme.panel_glass);
        click(&mut h, "Прямые");
        assert_eq!(cfg(&h).theme.panel_corners, "square");
        set_slider(&mut h, "Непрозрачность текста", 50.0);
        assert_eq!(cfg(&h).theme.text_opacity, 50.0);
        h.get_all_by_label("Поверх всех окон").next().unwrap().click();
        h.run();
        assert_eq!(cfg(&h).window.level, "top");
        switch(&mut h, "Закрепить позицию");
        assert_ne!(cfg(&h).window.locked, AppConfig::default().window.locked);
        click(&mut h, "Под курсором");
        assert!(cfg(&h).window.ghost && cfg(&h).window.ghost_when == "hover");
        set_slider(&mut h, "Непрозрачность в тусклом состоянии", 40.0);
        assert_eq!(cfg(&h).window.ghost_opacity, 40.0);
        click(&mut h, "Выключен");
        assert!(!cfg(&h).window.ghost);
        switch(&mut h, "Клики сквозь виджет");
        assert!(cfg(&h).window.click_through);
        assert!(h.query(by().role(Role::Slider).label("Непрозрачность в тусклом состоянии")).is_some(), "при «кликах сквозь» тусклость настраивается");
        // вид по состояниям: свой цвет и своя подложка для текущего состояния
        let st = h.state().state();
        let i = if st == crate::contexts::State::Desktop { 0 } else { 1 };
        h.get_all(by().role(Role::Switch).label("Свой цвет")).nth(i).unwrap().click();
        h.run();
        assert_eq!(crate::contexts::look(cfg(&h), st).seed_color, "#009688");
        // свой цвет состояния выбирается в палитре рядом с переключателем
        h.get_all(by().role(Role::ColorWell)).last().unwrap().click();
        h.run();
        h.get_all(by().role(Role::SpinButton)).next().unwrap().set_value_accesskit(255.0);
        h.run();
        assert!(crate::contexts::look(cfg(&h), st).seed_color.to_uppercase().starts_with("#FF"));
        h.key_press(egui::Key::Escape);
        h.run();
        h.get_all(by().role(Role::Switch).label("Свой цвет")).nth(i).unwrap().click();
        h.run();
        assert!(crate::contexts::look(cfg(&h), st).seed_color.is_empty());
        h.get_all(by().role(Role::Switch).label("Своя непрозрачность фона карточек")).nth(i).unwrap().click();
        h.run();
        assert_eq!(crate::contexts::look(cfg(&h), st).bg_opacity, 65.0);
        h.get_all(by().role(Role::Switch).label("Своя непрозрачность фона карточек")).nth(i).unwrap().click();
        h.run();
        assert!(crate::contexts::look(cfg(&h), st).bg_opacity < 0.0);
        h.get_all(by().role(Role::Slider).label("Масштаб")).nth(i).unwrap().set_value_accesskit(150.0);
        h.run();
        assert_eq!(crate::contexts::look(cfg(&h), st).scale, 150.0);
        // состояние, в котором виджет скрыт, настраивать нечего
        h.state_mut().cfg.contexts.app.enabled = false;
        h.state_mut().cfg.contexts.desktop.enabled = false;
        h.run();
        assert!(has(&h, "В этом состоянии виджет скрыт"));
    }

    #[test]
    fn fonts_tab_family_weights_and_grid() {
        let mut c = AppConfig::default();
        for z in ["Asia/Tokyo", "Europe/Paris", "America/New_York"] {
            c.clocks.push(ClockEntry { id: z.into(), time_zone: z.into(), label: String::new() });
        }
        c.layout.mode = "grid".into();
        let (mut h, _k) = open("set-fonts", c, 4);
        // семейство вводом: принимается, только если такой шрифт есть
        let family = cfg(&h).fonts.family.clone();
        retype(&mut h, &family, "Arial");
        assert_eq!(cfg(&h).fonts.family == "Arial", fonts::has_family("Arial"));
        focused(&h).type_text("Нетакого");
        h.run();
        assert_ne!(cfg(&h).fonts.family, "ArialНетакого");
        // список семейств по фильтру; ничего не нашлось — так и написано
        h.get_all(by().role(Role::ComboBox)).next().unwrap().click();
        h.run();
        // в списке остаётся только текущее семейство (если оно установлено) или «Нет совпадений»
        assert!(has(&h, "Нет совпадений") || fonts::has_family(&cfg(&h).fonts.family));
        h.key_press(egui::Key::Escape);
        h.run();
        let typed = h.get_all(by().role(Role::TextInput).predicate(|n| n.value().is_some_and(|v| v.contains("Нетакого")))).next().unwrap().value().unwrap();
        retype(&mut h, &typed, "Segoe UI");
        h.get_all(by().role(Role::ComboBox)).next().unwrap().click();
        h.run();
        h.get(by().role(Role::Button).label("Segoe UI")).click();
        h.run();
        assert_eq!(cfg(&h).fonts.family, "Segoe UI");
        // толщина главных часов
        h.get_all(by().role(Role::ComboBox)).nth(1).unwrap().click();
        h.run();
        let w = if cfg(&h).fonts.main.weight == 800 { ("300 · Light", 300) } else { ("800 · ExtraBold", 800) };
        click(&mut h, w.0);
        assert_eq!(cfg(&h).fonts.main.weight, w.1);
        h.get_all(by().role(Role::Slider).label("Размер")).next().unwrap().set_value_accesskit(100.0);
        h.run();
        assert_eq!(cfg(&h).fonts.main.size, 100.0);
        let cols = if cfg(&h).layout.grid_columns == 1 { 2.0 } else { 1.0 };
        set_slider(&mut h, "Колонок в сетке", cols);
        assert_eq!(cfg(&h).layout.grid_columns, cols as u32);
        set_slider(&mut h, "Внутренние отступы (padding)", 20.0);
        set_slider(&mut h, "Расстояние между карточками (gap)", 8.0);
        set_slider(&mut h, "Скругление углов (border-radius)", 12.0);
        let l = &cfg(&h).layout;
        assert_eq!((l.padding, l.gap, l.radius), (20.0, 8.0, 12.0));
        click(&mut h, "Колонка");
        assert_eq!(cfg(&h).layout.mode, "column");
    }

    #[test]
    fn font_list_says_when_nothing_matches() {
        let mut c = AppConfig::default();
        c.fonts.family = "Шрифт, которого нет".into();
        let (mut h, _k) = open("set-nofont", c, 4);
        assert!(has(&h, "не установлен"), "предупреждение о шрифте");
        retype(&mut h, "Шрифт, которого нет", "zzzz-нет");
        h.get_all(by().role(Role::ComboBox)).next().unwrap().click();
        h.run();
        assert!(has(&h, "Нет совпадений"));
    }

    #[test]
    fn single_clock_has_no_arrangement_row_and_hidden_tab_opens_by_number() {
        let mut c = AppConfig::default();
        c.view.mode = "month".into();
        c.clocks.clear();
        c.local.show = true;
        let (h, _k) = open("set-single", c, 0);
        assert!(!has(&h, "Расположение часов"));
        assert!(has(&h, "Выделять главные часы"));
        // вкладка 6 (`--settings 6`) — «Где показывать виджет»
        let (h, _k) = open("set-tab6", AppConfig::default(), 6);
        assert!(has(&h, "Где показывать виджет"));
    }

    #[test]
    fn looking_at_fonts_tab_keeps_saved_grid_columns() {
        // раньше вкладка сама урезала число колонок под текущее число часов и сохраняла это
        let mut c = AppConfig::default();
        c.layout.mode = "grid".into();
        c.layout.grid_columns = 4;
        c.layout.emphasize_main = false;
        for z in ["Asia/Tokyo", "Europe/Paris"] {
            c.clocks.push(ClockEntry { id: z.into(), time_zone: z.into(), label: String::new() });
        }
        let (h, _k) = open("set-grid", c, 4);
        assert_eq!(cfg(&h).layout.grid_columns, 4);
        // часов мало для сетки — объяснение вместо ползунка
        let mut c = AppConfig::default();
        c.layout.mode = "grid".into();
        c.clocks.clear();
        let (h, _k) = open("set-grid2", c, 4);
        assert!(has(&h, "Сетка заметна"));
    }

    #[test]
    fn system_tab_where_autostart_hotkeys_updates_and_reset() {
        let mut c = AppConfig::default();
        c.view.auto_switch = false;
        c.window.level = "desktop".into();
        c.hotkeys.cycle_mode = "Ctrl+Alt+W".into();
        let (mut app, k) = testkit::app_with("set-system", c, Default::default());
        *k.os.ok.borrow_mut() = vec![false, true, true];
        app.update.lock().unwrap().error = "нет сети".into();
        app.hooks.settings_height = Some(3600.0);
        app.save_failed = true;
        app.put_settings(SettingsUi::with_tab(1));
        let mut h = testkit::harness(app, [1300.0, 3800.0], |ui, app| {
            let mut open = true;
            show(ui.ctx(), app, &mut open);
        });
        assert!(has(&h, "Настройки не сохраняются"));
        assert!(has(&h, "Сочетание занято другой программой"));
        assert!(has(&h, "Не удалось проверить: нет сети"));
        // где показывать: из «обычного окна» тоже можно выбрать «На рабочем столе»
        h.state_mut().cfg.window.level = "normal".into();
        h.run();
        h.get_all_by_label("На рабочем столе").next().unwrap().click();
        h.run();
        assert_eq!(cfg(&h).window.level, "desktop");
        click(&mut h, "Поверх приложений");
        assert_eq!(cfg(&h).window.level, "top");
        h.get_all_by_label("На рабочем столе").next().unwrap().click();
        h.run();
        assert_eq!(cfg(&h).window.level, "desktop");
        click(&mut h, "Авто");
        assert!(cfg(&h).view.auto_switch);
        h.get_all(by().role(Role::ComboBox)).next().unwrap().click();
        h.run();
        click(&mut h, "Две колонки");
        assert_eq!(cfg(&h).view.app_mode, "split");
        // клавиша, возвращающая виджет при «кликах сквозь» — в «Горячих клавишах»
        assert!(has(&h, "Вернуть виджет при «кликах сквозь»"));
        h.get_all(by().role(Role::ComboBox)).last().unwrap().click();
        h.run();
        click(&mut h, "Правый Alt");
        assert_eq!(cfg(&h).window.reveal_key, "ralt");
        switch(&mut h, "Показывать на рабочем столе");
        switch(&mut h, "Показывать поверх приложений");
        assert!(!cfg(&h).contexts.desktop.enabled && !cfg(&h).contexts.app.enabled);
        // автозапуск: реестр читается не каждый кадр
        let reads = k.os.count("autostart?");
        h.run_steps(10);
        assert!(k.os.count("autostart?") <= reads + 1, "реестр — не каждый кадр");
        // включается, при ошибке — сообщение
        switch(&mut h, "Автозапуск с Windows");
        assert!(k.os.autostart.get());
        assert!(k.os.trays.borrow().contains(&crate::app::TrayCmd::Autostart(true)));
        *k.os.autostart_err.borrow_mut() = Some("нет доступа к реестру".into());
        switch(&mut h, "Автозапуск с Windows");
        assert!(has(&h, "нет доступа к реестру"));
        // горячая клавиша
        // запись: нажать на поле, потом сочетание; буква без модификатора не принимается, Esc — отмена
        click(&mut h, "Ctrl + Alt + N");
        assert!(has(&h, "Нажмите клавишу или сочетание"));
        h.key_press(egui::Key::W);
        h.run();
        assert!(has(&h, "Буквы, цифры и стрелки — только вместе"));
        assert_eq!(cfg(&h).hotkeys.quick_add, "Ctrl+Alt+N");
        h.key_press_modifiers(egui::Modifiers::ALT, egui::Key::Q);
        h.run();
        assert_eq!(cfg(&h).hotkeys.quick_add, "Alt+Q");
        assert!(has(&h, "Alt + Q"));
        click(&mut h, "Alt + Q");
        h.key_press(egui::Key::Escape);
        h.run();
        assert_eq!(cfg(&h).hotkeys.quick_add, "Alt+Q", "Esc — без изменений");
        assert!(!has(&h, "Нажмите клавишу или сочетание"));
        click(&mut h, "Alt + Q");
        click(&mut h, "Нажмите клавишу или сочетание…");
        assert!(!has(&h, "Нажмите клавишу или сочетание"), "повторное нажатие на поле — отмена");
        // × сбрасывает сочетание
        h.get_all_by_label("×").nth(1).unwrap().click();
        h.run();
        assert_eq!(cfg(&h).hotkeys.quick_add, "");
        assert!(has(&h, "Не назначено"));
        // обновления
        switch(&mut h, "Проверять новую версию");
        assert_ne!(cfg(&h).check_updates, AppConfig::default().check_updates);
        click(&mut h, "Проверить сейчас");
        assert!(k.os.called("update"));
        click(&mut h, "Открыть страницу выпусков");
        assert!(k.os.called(&format!("url {}", crate::update::RELEASES)));
        for (st, text) in [
            (crate::update::State { checking: true, ..Default::default() }, "Проверка…"),
            (crate::update::State { newer: true, latest: "9.9.9".into(), url: "https://x.test/r".into(), ..Default::default() }, "Доступна версия 9.9.9"),
            (crate::update::State { latest: "0.0.1".into(), ..Default::default() }, "У вас последняя версия"),
            (crate::update::State::default(), "Версия "),
        ] {
            let url = st.url.clone();
            *h.state().update.lock().unwrap() = st;
            h.run();
            assert!(has(&h, text), "{text}");
            if !url.is_empty() {
                click(&mut h, "Открыть страницу выпусков");
                assert!(k.os.called(&format!("url {url}")));
            }
        }
        // папка и сброс
        click(&mut h, "Открыть папку с настройками");
        assert!(k.os.called(&format!("folder {}", k.dir.display())));
        h.get_all_by_label("Вернуть виджет на экран").next().unwrap().click();
        h.run();
        click(&mut h, "Сбросить все настройки…");
        assert!(has(&h, "Города, календари"));
        click(&mut h, "Отмена");
        assert!(h.query_by_label("Да, сбросить").is_none());
        h.state_mut().cfg.clocks.push(ClockEntry { id: "k".into(), time_zone: "Asia/Tokyo".into(), label: String::new() });
        click(&mut h, "Сбросить все настройки…");
        click(&mut h, "Да, сбросить");
        assert!(has(&h, "Настройки сброшены"));
        assert!(!cfg(&h).view.auto_switch, "вид вернулся к исходному");
        assert_eq!(cfg(&h).clocks.last().unwrap().time_zone, "Asia/Tokyo", "города остались");
    }

    #[test]
    fn pomodoro_tab_lists_today_tasks_with_focus() {
        let mut c = AppConfig::default();
        c.pomodoro.enabled = true;
        let today = chrono::Local::now().date_naive();
        let mut notes = crate::tasks::NotesData::default();
        crate::tasks::add(&mut notes, today, crate::tasks::Note { id: "a".into(), text: "Отчёт".into(), time: Some("10:00".into()), ..Default::default() });
        crate::tasks::add(&mut notes, today, crate::tasks::Note { id: "b".into(), text: "Готово".into(), done: true, ..Default::default() });
        let (mut app, _k) = testkit::app_with("set-pomo-tasks", c, notes);
        app.hooks.settings_height = Some(3600.0);
        app.put_settings(SettingsUi::with_tab(7));
        let mut h = testkit::harness(app, [1300.0, 3800.0], |ui, app| {
            let mut open = true;
            show(ui.ctx(), app, &mut open);
        });
        assert!(has(&h, "Задачи на сегодня"));
        assert!(!has(&h, "Готово"), "выполненные не показываются");
        assert!(!has(&h, "На сегодня задач нет — добавьте их в календаре"));
        click(&mut h, "Фокус");
        assert!(h.state().pomo().is_task("Отчёт"));
        // таймер выключен — списка нет
        switch(&mut h, "Таймер Pomodoro в виджете");
        assert!(!has(&h, "Задачи на сегодня"));
    }

    #[test]
    fn pomodoro_tab_settings_sounds_and_stats() {
        let mut c = AppConfig::default();
        c.pomodoro.enabled = false;
        let (mut app, k) = testkit::app_with("set-pomo", c, Default::default());
        let now = chrono::Utc::now().timestamp_millis();
        let hist = app.pomo_history_for_test();
        hist.push(crate::pomodoro::Session { start: now - 3_000_000, end: now - 1_000_000, ms: 25 * 60_000, title: "Отчёт #работа".into() });
        hist.push(crate::pomodoro::Session { start: now - 9_000_000, end: now - 4_000_000, ms: 70 * 60_000, title: String::new() });
        // и вчерашний фокус — столбик прошлого дня
        hist.push(crate::pomodoro::Session { start: now - 86_400_000, end: now - 86_400_000 + 1_500_000, ms: 25 * 60_000, title: String::new() });
        app.hooks.settings_height = Some(3600.0);
        app.put_settings(SettingsUi::with_tab(7));
        let mut h = testkit::harness(app, [1300.0, 3800.0], |ui, app| {
            let mut open = true;
            show(ui.ctx(), app, &mut open);
        });
        assert!(!has(&h, "Звуки"), "выключенный таймер — только переключатель");
        switch(&mut h, "Таймер Pomodoro в виджете");
        assert!(cfg(&h).pomodoro.enabled);
        assert!(has(&h, "На сегодня задач нет — добавьте их в календаре"));
        assert!(has(&h, "1 ч 35 мин"), "фокус за сегодня");
        h.get(by().role(Role::ComboBox)).click();
        h.run();
        click(&mut h, "Глубокая работа 50/10");
        assert_eq!(cfg(&h).pomodoro.profile_id, "deep50");
        click(&mut h, "Отдельное окно");
        assert_eq!(cfg(&h).pomodoro.display, "detached");
        let p0 = cfg(&h).pomodoro.clone();
        for s in ["Автостарт перерывов", "Автостарт работы", "Показывать таймер, когда он не запущен"] {
            switch(&mut h, s);
        }
        let p = &cfg(&h).pomodoro;
        assert!(p.auto_start_breaks != p0.auto_start_breaks && p.auto_start_work != p0.auto_start_work && p.show_when_idle != p0.show_when_idle);
        click(&mut h, "Колокольчик");
        set_slider(&mut h, "Громкость сигнала", 40.0);
        assert_eq!(cfg(&h).pomodoro.sound_volume, 40.0);
        click(&mut h, "Проверить");
        assert!(k.os.called("chime bell"));
        click(&mut h, "Без звука");
        assert!(h.get_by_label("Проверить").accesskit_node().is_disabled());
        click(&mut h, "Дождь");
        set_slider(&mut h, "Громкость фона", 30.0);
        switch(&mut h, "Только во время фокуса");
        assert_eq!((cfg(&h).pomodoro.ambient.as_str(), cfg(&h).pomodoro.ambient_volume), ("rain", 30.0));
        // очистка истории — только после подтверждения
        click(&mut h, "Очистить историю");
        assert!(k.os.called("confirm"));
        assert_eq!(h.state_mut().pomo_history_for_test().len(), 3, "не подтвердили — история на месте");
        k.os.confirm.set(true);
        click(&mut h, "Очистить историю");
        assert!(h.state_mut().pomo_history_for_test().is_empty());
        assert!(has(&h, "Пока нет данных"));
    }

    #[test]
    fn snackbar_goes_away_and_window_closes() {
        let (mut h, _k) = open("set-snack", AppConfig::default(), 0);
        click(&mut h, "Вернуть виджет на экран");
        assert!(has(&h, "Виджет возвращён на экран"));
        std::thread::sleep(std::time::Duration::from_millis(2700));
        h.step();
        h.step();
        assert!(!has(&h, "Виджет возвращён на экран"));
        h.state_mut().hooks.settings_scroll = Some(100.0);
        h.input_mut().viewports.get_mut(&egui::ViewportId::ROOT).unwrap().events.push(egui::ViewportEvent::Close);
        h.step();
        assert!(!h.state().settings_open_for_test());
    }

    #[test]
    fn weight_names() {
        assert_eq!(weight_label(800), "800 · ExtraBold");
        assert_eq!(weight_label(900), "800 · ExtraBold");
        assert_eq!(weight_label(500), "500 · Medium");
        assert_eq!(weight_label(600), "600 · SemiBold");
        assert_eq!(weight_label(700), "700 · Bold");
        assert_eq!(weight_label(400), "400 · Regular");
    }
}
