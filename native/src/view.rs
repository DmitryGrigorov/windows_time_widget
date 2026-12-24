//! Отрисовка виджета: из настроек и текущего времени строит «сцену» — набор фигур epaint с координатами от (0,0)
//! и размер. Сцену рисует окно виджета (а позже — и предпросмотр в настройках).
//! Блоки: часы (этот файл) и календарь (`view_cal.rs`); раскладка — по `view.mode` и `view.blocks`.
use crate::cities::{display_name, local_display_name};
use crate::config::{AppConfig, FontSpec};
use crate::fonts::{icons, weight_family};
use crate::theme::{alpha, M3};
use crate::timecore as tc;
use crate::agenda::Snapshot;
use crate::view_cal::{self, CalInput};
use crate::view_cards::{self, Card};
use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use egui::epaint::RectShape;
use egui::{pos2, vec2, Color32, FontId, Galley, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use std::sync::Arc;

pub struct Input<'a> {
    pub cfg: &'a AppConfig,
    pub m3: &'a M3,
    pub now: DateTime<Utc>,
    /// Местное время — для повестки и календаря
    pub local_now: NaiveDateTime,
    pub en: bool,
    pub snap: &'a Snapshot,
    /// Выбранный день и месяц, который показывает сетка
    pub selected: NaiveDate,
    pub month: (i32, u32),
    /// Режим календаря и открытый выбор месяца / года
    pub nav: crate::calnav::Nav,
    /// Переход календаря: доля пройденного (0…1) и направление (−1 назад, 1 вперёд, 0 смена вида)
    pub anim: (f32, f32),
    /// Таймер Pomodoro и время в мс для него
    pub pomo: &'a crate::pomodoro::State,
    pub now_ms: i64,
    /// Бейджи, раскрытые в карточку
    pub expanded: &'a std::collections::HashSet<Card>,
}

/// Что делает клик по области виджета.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    SelectDay(NaiveDate),
    /// Навигация календаря: стрелки, «Сегодня», режим, выбор месяца и года
    Cal(crate::calnav::Cmd),
    /// Отметить задачу выполненной / вернуть (у повтора — экземпляр дня `day`)
    ToggleDone { base: NaiveDate, id: String, day: NaiveDate },
    /// Открыть окно задач на этом дне
    OpenTasks(NaiveDate),
    Navigate(crate::navigation::Destination),
    Pomodoro(crate::pomodoro::Cmd),
    /// Отметить пункт чек-листа
    ToggleCheck(String),
    /// Pomodoro: фокус на задаче из повестки (та же задача — пауза / продолжить)
    FocusTask(String),
    ExpandBadge(Card),
    CollapseBadge(Card),
    /// Переключить «клики сквозь виджет» (кнопка в правом нижнем углу)
    ToggleClicks,
}

/// Часть сцены, построенная от (0,0).
pub struct Block {
    pub shapes: Vec<Shape>,
    pub size: Vec2,
    pub hits: Vec<(Rect, Action)>,
}

impl Block {
    /// Блок не уже `w` (содержимое остаётся слева).
    pub fn widen(mut self, w: f32) -> Self {
        self.size.x = self.size.x.max(w);
        self
    }

    /// Блок целиком в `k` раз крупнее (масштаб карточки).
    pub fn scaled(mut self, k: f32) -> Self {
        if (k - 1.0).abs() < 0.001 {
            return self;
        }
        let tr = egui::emath::TSTransform::new(Vec2::ZERO, k);
        for s in &mut self.shapes {
            s.transform(tr);
        }
        for (r, _) in &mut self.hits {
            *r = tr * *r;
        }
        self.size *= k;
        self
    }

    /// Переносит блок в точку `offset` и добавляет его в общий список.
    pub fn place(self, offset: Vec2, shapes: &mut Vec<Shape>, hits: &mut Vec<(Rect, Action)>) {
        for mut s in self.shapes {
            s.translate(offset);
            shapes.push(s);
        }
        hits.extend(self.hits.into_iter().map(|(r, a)| (r.translate(offset), a)));
    }
}

/// Фигуры с прозрачностью `k` (0…1) — для плавного появления части блока.
pub fn fade(shapes: &mut [Shape], k: f32) {
    for s in shapes {
        match s {
            Shape::Text(t) => t.opacity_factor *= k,
            Shape::Circle(ci) => {
                ci.fill = ci.fill.gamma_multiply(k);
                ci.stroke.color = ci.stroke.color.gamma_multiply(k);
            }
            Shape::Rect(r) => {
                r.fill = r.fill.gamma_multiply(k);
                r.stroke.color = r.stroke.color.gamma_multiply(k);
            }
            _ => {}
        }
    }
}

/// Значок «клики сквозь виджет» (как в Material HUD): радиус области нажатия и подсветки при наведении.
pub const BADGE_R: f32 = 11.0;

/// Где центр значка «клики сквозь» — в правом нижнем углу окна, в пустом скруглении угла: так он не ложится
/// на содержимое и не требует места. `inset` — поле окна вокруг карточек (у отдельной карточки и мини-бейджа 0),
/// `radius` — скругление угла карточки.
pub fn badge_center(size: Vec2, inset: f32, radius: f32) -> Pos2 {
    // значок (6.5 px) не задевает дугу угла карточки: центр на диагонали угла не дальше `k` от края окна
    let fit = inset + radius - (radius + 6.5) / std::f32::consts::SQRT_2;
    let k = fit.clamp(7.0, 9.0);
    pos2(size.x - k, size.y - k)
}

/// Области нажатия значка «клики сквозь». Само пятно значка (±7 px) — всегда его; зона подсветки вокруг (BADGE_R)
/// заходит на край содержимого, и там клик по содержимому важнее: иначе клик по низу бейджа включал «клики
/// сквозь» вместо раскрытия. При «кликах сквозь» мышь доходит только до значка — тогда вся зона его.
pub fn add_toggle_hits(hits: &mut Vec<(Rect, Action)>, center: Pos2, through: bool) {
    let full = Rect::from_center_size(center, vec2(BADGE_R * 2.0, BADGE_R * 2.0));
    if through {
        hits.insert(0, (full, Action::ToggleClicks));
    } else {
        hits.insert(0, (Rect::from_center_size(center, vec2(14.0, 14.0)), Action::ToggleClicks));
        hits.push((full, Action::ToggleClicks));
    }
}

/// Значок-переключатель кликов, как в Material HUD: точка клика; при кликах сквозь — вокруг неё ещё два
/// кольца-волны (внешнее бледнее). Без подложки, при наведении — подсветка. Рисуется без тусклости «Призрака».
pub fn touch_badge(center: Pos2, through: bool, m: &M3, hover: bool) -> Vec<Shape> {
    let fg = m.on_surface;
    let mut out = vec![];
    if hover {
        out.push(Shape::circle_filled(center, BADGE_R, alpha(fg, 0.10)));
    }
    let color = if through { m.primary } else { alpha(fg, 0.7) };
    out.push(Shape::circle_filled(center, 2.0, color));
    if through {
        out.push(Shape::circle_stroke(center, 4.0, Stroke::new(1.1, alpha(color, 0.8))));
        out.push(Shape::circle_stroke(center, 6.0, Stroke::new(1.1, alpha(color, 0.45))));
    }
    out
}

pub struct Scene {
    pub shapes: Vec<Shape>,
    pub size: Vec2,
    /// Области кликов (кнопки, дни сетки, флажки задач)
    pub hits: Vec<(Rect, Action)>,
}

/// Часы, которые показывает виджет: основные (если включены) и дополнительные города.
#[derive(Clone, Debug, PartialEq)]
pub struct ClockModel {
    pub time_zone: String,
    pub name: String,
    pub is_local: bool,
}

/// Основной пояс: свой из настроек или системный.
pub fn main_zone(cfg: &AppConfig) -> String {
    if cfg.local.time_zone.is_empty() {
        tc::system_zone()
    } else {
        cfg.local.time_zone.clone()
    }
}

pub fn clock_models(cfg: &AppConfig, en: bool) -> Vec<ClockModel> {
    let main = main_zone(cfg);
    let mut list = vec![];
    if cfg.local.show {
        let name = local_display_name(&main, !cfg.local.time_zone.is_empty(), &cfg.local.label, en);
        list.push(ClockModel { time_zone: main, name, is_local: true });
    }
    for c in &cfg.clocks {
        list.push(ClockModel { time_zone: c.time_zone.clone(), name: display_name(&c.time_zone, &c.label, en), is_local: false });
    }
    list
}

/// Центр нарисованных знаков строки (а не её «коробки» с запасом под выносные элементы букв): по нему цифры и
/// значки ставятся точно в середину кружков и кнопок.
pub fn ink_center(g: &Galley) -> Vec2 {
    let b = g.mesh_bounds;
    if b.is_finite() && b.width() > 0.0 && b.height() > 0.0 {
        b.center().to_vec2()
    } else {
        g.size() / 2.0
    }
}

/// Поля вокруг содержимого окна.
pub const MARGIN: f32 = 10.0;
/// Доля размера шрифта от базовой линии до низа строки — чтобы мелкие секунды стояли на одной линии с цифрами.
const DESCENT: f32 = 0.22;

struct Chip {
    text: Arc<Galley>,
    fg: Color32,
    bg: Color32,
    stroke: Color32,
}

/// Измеренная карточка часов: готовые строки текста и размеры.
struct ClockCard {
    main: bool,
    icon: Option<(char, Color32)>,
    name: Option<Arc<Galley>>,
    chips: Vec<Chip>,
    hm: Arc<Galley>,
    seconds: Option<Arc<Galley>>,
    period: Option<Arc<Galley>>,
    date: Option<Arc<Galley>>,
    font: FontSpec,
    head_h: f32,
    time_h: f32,
    /// Ширина и высота содержимого без полей карточки
    content: Vec2,
}

pub struct Ctx<'a> {
    pub egui: &'a egui::Context,
    pub cfg: &'a AppConfig,
    pub m: &'a M3,
    pub en: bool,
    text_alpha: f32,
    /// Рисуем в окне отдельной карточки: окно и есть карточка (см. `corner`)
    pub card_window: bool,
}

/// Скругление углов, которое рисует сама Windows вместе с размытием (`theme.panelCorners`).
pub fn window_corner(cfg: &AppConfig) -> f32 {
    match cfg.theme.panel_corners.as_str() {
        "square" => 0.0,
        "small" => 4.0,
        _ => 8.0,
    }
}

impl Ctx<'_> {
    /// Скругление подложки карточки. В окне отдельной карточки — не больше углов самого окна: размытие Windows
    /// занимает всё окно, и скруглённая сильнее карточка оставляла бы по углам полупрозрачные «уголки» стекла.
    pub fn corner(&self, r: f32) -> u8 {
        let r = if self.card_window { r.min(window_corner(self.cfg)) } else { r };
        r.round().clamp(0.0, 255.0) as u8
    }

    pub fn galley(&self, text: impl Into<String>, size: f32, weight: u32) -> Arc<Galley> {
        let font = FontId::new(size, weight_family(weight));
        let text = text.into();
        // Время («21:23», «:27», «25:00»): цифрам даём одинаковую ширину, иначе с узкой единицей строка
        // каждую секунду меняет длину и часы «скачут»
        if text.contains(':') && text.chars().any(|ch| ch.is_ascii_digit()) {
            return self.egui.fonts_mut(|f| {
                let widths: Vec<f32> = ('0'..='9').map(|d| f.glyph_width(&font, d)).collect();
                let cell = widths.iter().copied().fold(0.0, f32::max);
                let mut job = egui::text::LayoutJob::default();
                job.wrap.max_width = f32::INFINITY;
                for ch in text.chars() {
                    let extra = ch.to_digit(10).map_or(0.0, |d| cell - widths[d as usize]);
                    job.append(ch.encode_utf8(&mut [0; 4]), 0.0, egui::TextFormat { font_id: font.clone(), color: Color32::WHITE, extra_letter_spacing: extra, ..Default::default() });
                }
                f.layout_job(job)
            });
        }
        self.egui.fonts_mut(|f| f.layout_no_wrap(text, font, Color32::WHITE))
    }

    /// Значок из шрифта Segoe Fluent Icons / MDL2.
    pub fn icon(&self, glyph: char, size: f32, _color: Color32) -> Arc<Galley> {
        self.egui.fonts_mut(|f| f.layout_no_wrap(glyph.to_string(), FontId::new(size, icons()), Color32::WHITE))
    }

    pub fn col(&self, c: Color32) -> Color32 {
        alpha(c, c.a() as f32 / 255.0 * self.text_alpha)
    }

    pub fn text(&self, out: &mut Vec<Shape>, pos: Pos2, g: &Arc<Galley>, color: Color32) {
        out.push(Shape::galley_with_override_text_color(pos, g.clone(), self.col(color)));
    }
}

const HEAD_GAP: f32 = 8.0;
const LINE_GAP: f32 = 4.0;
const CHIP_PAD: f32 = 8.0;
const CHIP_GAP: f32 = 4.0;

fn chip_h(label: f32) -> f32 {
    (label * 1.7).round()
}

fn measure(c: &Ctx, model: &ClockModel, main: bool, now: DateTime<Utc>, base_zone: &str, en: bool) -> ClockCard {
    let f = &c.cfg.format;
    let m = c.m;
    let label = c.cfg.fonts.label;
    let font = if main { c.cfg.fonts.main } else { c.cfg.fonts.secondary };
    let t = tc::format_time(now, &model.time_zone, f.hour12, f.show_seconds);
    let bg = c.cfg.theme.bg_opacity / 100.0;

    let icon = f.show_day_night.then(|| {
        if tc::is_daytime(now, &model.time_zone) {
            ('\u{E706}', Color32::from_rgb(0xFF, 0xB3, 0x00))
        } else {
            ('\u{E708}', if m.dark { m.tertiary } else { m.primary })
        }
    });
    let name = f.show_city.then(|| c.galley(model.name.clone(), label.size, label.weight));
    let mut chips = vec![];
    if f.show_diff && !model.is_local {
        let chip_font = (label.size - 1.0).max(10.0);
        let diff = tc::offset_minutes(now, &model.time_zone) - tc::offset_minutes(now, base_zone);
        let (fg, bgc, stroke) = if main { (m.on_primary_container, m.primary_container, m.primary) } else { (m.on_secondary_container, m.secondary_container, m.outline) };
        chips.push(Chip { text: c.galley(tc::format_diff(diff, en), chip_font, 600), fg, bg: alpha(bgc, bg.max(0.35)), stroke: alpha(stroke, 0.35) });
        // День — только когда он другой («Завтра» / «Вчера»): одинаковое «Сегодня» у всех поясов было шумом
        let rel = tc::day_relation(now, &model.time_zone, base_zone);
        if rel != 0 {
            chips.push(Chip { text: c.galley(tc::day_relation_label(rel, en), chip_font, 600), fg: m.on_tertiary_container, bg: alpha(m.tertiary_container, bg.max(0.45)), stroke: alpha(m.tertiary, 0.4) });
        }
    }
    let has_head = f.show_city || f.show_day_night || f.show_diff;
    let head_h = if has_head { chip_h(label.size) } else { 0.0 };
    let icon_w = if icon.is_some() { label.size + 4.0 } else { 0.0 };
    let chips_w: f32 = chips.iter().map(|ch| ch.text.size().x + CHIP_PAD * 2.0).sum::<f32>() + CHIP_GAP * chips.len().saturating_sub(1) as f32;
    let mut head_w = icon_w;
    if let Some(n) = &name {
        head_w += if head_w > 0.0 { HEAD_GAP } else { 0.0 } + n.size().x;
    }
    if chips_w > 0.0 {
        head_w += if head_w > 0.0 { HEAD_GAP } else { 0.0 } + chips_w;
    }

    let hm = c.galley(t.hm.clone(), font.size, font.weight);
    let seconds = t.seconds.as_ref().map(|s| c.galley(format!(":{s}"), font.size * 0.5, font.weight));
    let period = t.period.map(|p| c.galley(p, font.size * 0.38, 500));
    let time_w = hm.size().x + seconds.as_ref().map_or(0.0, |g| g.size().x + font.size * 0.06) + period.as_ref().map_or(0.0, |g| g.size().x + font.size * 0.3);
    let time_h = (font.size * 1.05).round().max(hm.size().y * 0.9);
    let date = f.show_date.then(|| c.galley(tc::format_date(now, &model.time_zone, en), label.size, 400));

    let mut h = time_h;
    if has_head {
        h += head_h + LINE_GAP;
    }
    if let Some(d) = &date {
        h += LINE_GAP + d.size().y;
    }
    let w = head_w.max(time_w).max(date.as_ref().map_or(0.0, |d| d.size().x));
    ClockCard { main, icon, name, chips, hm, seconds, period, date, font, head_h, time_h, content: vec2(w.ceil(), h.ceil()) }
}

/// Рисует карточку в прямоугольнике `rect` (он уже включает поля).
fn draw(c: &Ctx, card: &ClockCard, rect: Rect, out: &mut Vec<Shape>) {
    let m = c.m;
    let l = &c.cfg.layout;
    let label = c.cfg.fonts.label;
    let bg = c.cfg.theme.bg_opacity / 100.0;
    let radius = c.corner(l.radius);
    let (fg, muted, fill) = if card.main { (m.on_primary_container, m.on_primary_container, m.primary_container) } else { (m.on_surface, m.on_surface_variant, m.surface_container) };
    // Подкраска стекла и светлая кромка — фон за окном размывает сама Windows
    out.push(Shape::Rect(RectShape::new(rect, radius, alpha(fill, bg), Stroke::new(1.0, alpha(Color32::WHITE, if m.dark { 0.24 } else { 0.6 })), StrokeKind::Inside)));

    let pad = vec2(l.padding, (l.padding * 0.75).round());
    let inner = Rect::from_min_max(rect.min + pad, rect.max - pad);
    let mut y = inner.min.y;
    if card.head_h > 0.0 {
        let mut x = inner.min.x;
        let mid = y + card.head_h / 2.0;
        if let Some((ch, col)) = card.icon {
            let g = c.egui.fonts_mut(|f| f.layout_no_wrap(ch.to_string(), FontId::new(label.size + 2.0, icons()), Color32::WHITE));
            c.text(out, pos2(x, mid - g.size().y / 2.0), &g, col);
            x += label.size + 4.0 + HEAD_GAP;
        }
        if let Some(n) = &card.name {
            c.text(out, pos2(x, mid - n.size().y / 2.0), n, muted);
        }
        // плашки разницы времени прижаты к правому краю
        let mut right = inner.max.x;
        for chip in card.chips.iter().rev() {
            let w = chip.text.size().x + CHIP_PAD * 2.0;
            let r = Rect::from_min_size(pos2(right - w, y), vec2(w, card.head_h));
            out.push(Shape::Rect(RectShape::new(r, 255, chip.bg, Stroke::new(1.0, chip.stroke), StrokeKind::Inside)));
            c.text(out, pos2(r.min.x + CHIP_PAD, r.center().y - chip.text.size().y / 2.0), &chip.text, chip.fg);
            right = r.min.x - CHIP_GAP;
        }
        y += card.head_h + LINE_GAP;
    }
    // время: мелкие секунды и AM/PM стоят на базовой линии цифр
    let hm_h = card.hm.size().y;
    let top = y + (card.time_h - hm_h) / 2.0;
    c.text(out, pos2(inner.min.x, top), &card.hm, fg);
    let mut x = inner.min.x + card.hm.size().x;
    let baseline = |g: &Arc<Galley>, size: f32| top + (hm_h - g.size().y) - DESCENT * (card.font.size - size);
    if let Some(s) = &card.seconds {
        x += card.font.size * 0.06;
        c.text(out, pos2(x, baseline(s, card.font.size * 0.5)), s, alpha(fg, 0.75));
        x += s.size().x;
    }
    if let Some(p) = &card.period {
        x += card.font.size * 0.3;
        c.text(out, pos2(x, baseline(p, card.font.size * 0.38)), p, alpha(fg, 0.85));
    }
    y += card.time_h;
    if let Some(d) = &card.date {
        c.text(out, pos2(inner.min.x, y + LINE_GAP), d, muted);
    }
}

/// Карточка-подложка вокруг блока (подкраска стекла и светлая кромка — как у карточек часов).
pub fn panel(c: &Ctx, inner: Block, min_w: f32) -> Block {
    let l = &c.cfg.layout;
    let pad = vec2(l.padding, (l.padding * 0.75).round());
    let size = vec2((inner.size.x + pad.x * 2.0).max(min_w), inner.size.y + pad.y * 2.0);
    let radius = c.corner(l.radius);
    let bg = c.cfg.theme.bg_opacity / 100.0;
    let mut shapes = vec![Shape::Rect(RectShape::new(Rect::from_min_size(Pos2::ZERO, size), radius, alpha(c.m.surface_container, bg), Stroke::new(1.0, alpha(Color32::WHITE, if c.m.dark { 0.24 } else { 0.6 })), StrokeKind::Inside))];
    let mut hits = vec![];
    inner.place(pad, &mut shapes, &mut hits);
    Block { shapes, size, hits }
}

/// Ссылки под развёрнутыми часами. Цифры остаются свободны для перетаскивания.
/// Оставляем по краям место для кнопок сворачивания и кликов сквозь окно.
fn clock_links(c: &Ctx, mut block: Block) -> Block {
    use crate::navigation::Destination;
    let width = 114.0;
    block.size.x = block.size.x.max(width + 56.0);
    let origin = pos2((block.size.x - width) / 2.0, block.size.y + 5.0);
    let bar = Rect::from_min_size(origin, vec2(width, 32.0));
    block.shapes.push(Shape::Rect(RectShape::new(bar, 16, alpha(c.m.surface_container_high, 0.94),
        Stroke::new(1.0, alpha(c.m.outline_variant, 0.6)), StrokeKind::Inside)));
    for (i, dest) in [Destination::Planner, Destination::Zones, Destination::Settings].into_iter().enumerate() {
        let area = Rect::from_min_size(origin + vec2(i as f32 * 38.0, 0.0), vec2(38.0, 32.0));
        let color = if i == 0 { c.m.primary } else { c.m.on_surface_variant };
        let icon = c.icon(dest.glyph(), 16.0, color);
        c.text(&mut block.shapes, area.center() - icon.size() / 2.0, &icon, color);
        block.hits.push((area, Action::Navigate(dest)));
    }
    block.size.y = bar.bottom();
    block
}

/// Блок часов: карточки колонкой, в ряд или сеткой. `min_w` — ширина колонки, в которую блок вписывается.
fn clocks_block(c: &Ctx, now: DateTime<Utc>, min_w: f32) -> Block {
    let cfg = c.cfg;
    let l = &cfg.layout;
    let models = clock_models(cfg, c.en);
    let base = main_zone(cfg);
    let mut shapes = vec![];
    if models.is_empty() {
        let g = c.galley(crate::i18n::translate("Нет часов — добавьте города в настройках", c.en), 14.0, 400);
        c.text(&mut shapes, pos2(8.0, 8.0), &g, c.m.on_surface);
        return Block { size: g.size() + vec2(16.0, 16.0), shapes, hits: vec![] };
    }
    let cards: Vec<ClockCard> = models.iter().enumerate().map(|(i, m)| measure(c, m, l.emphasize_main && i == 0, now, &base, c.en)).collect();
    let pad = vec2(l.padding, (l.padding * 0.75).round()) * 2.0;
    let outer = |card: &ClockCard| card.content + pad;
    let size = match l.mode.as_str() {
        "row" => {
            // в ряд: у каждой карточки своя ширина, высота общая
            let h = cards.iter().map(|k| outer(k).y).fold(0.0, f32::max);
            let mut x = 0.0;
            for card in &cards {
                let w = outer(card).x;
                draw(c, card, Rect::from_min_size(pos2(x, 0.0), vec2(w, h)), &mut shapes);
                x += w + l.gap;
            }
            vec2(x - l.gap, h)
        }
        "grid" => {
            // сетка: главные часы — на всю ширину, остальные по колонкам одинаковой ширины
            let (head, rest): (Vec<&ClockCard>, Vec<&ClockCard>) = cards.iter().partition(|k| k.main);
            let cols = (l.grid_columns as usize).clamp(1, rest.len().max(1));
            let natural = rest.iter().map(|k| outer(k).x).fold(0.0, f32::max);
            let grid_w = natural * cols as f32 + l.gap * (cols as f32 - 1.0);
            let w = head.iter().map(|k| outer(k).x).fold(grid_w, f32::max).max(min_w);
            let cell_w = (w - l.gap * (cols as f32 - 1.0)) / cols as f32;
            let mut y = 0.0;
            for card in head {
                let h = outer(card).y;
                draw(c, card, Rect::from_min_size(pos2(0.0, y), vec2(w, h)), &mut shapes);
                y += h + l.gap;
            }
            for row in rest.chunks(cols) {
                let h = row.iter().map(|k| outer(k).y).fold(0.0, f32::max);
                for (i, card) in row.iter().enumerate() {
                    draw(c, card, Rect::from_min_size(pos2(i as f32 * (cell_w + l.gap), y), vec2(cell_w, h)), &mut shapes);
                }
                y += h + l.gap;
            }
            vec2(w, y - l.gap)
        }
        _ => {
            // колонкой: ширина общая — по самой широкой карточке
            let w = cards.iter().map(|k| outer(k).x).fold(0.0, f32::max).max(min_w);
            let mut y = 0.0;
            for card in &cards {
                let h = outer(card).y;
                draw(c, card, Rect::from_min_size(pos2(0.0, y), vec2(w, h)), &mut shapes);
                y += h + l.gap;
            }
            vec2(w, y - l.gap)
        }
    };
    Block { shapes, size, hits: vec![] }
}

/// Карточка Pomodoro: кольцо прогресса с временем, фаза, кнопки «старт / пауза», «пропустить», «сброс».
/// Дуга прогресса от «12 часов» по часовой стрелке (нет прогресса — нет дуги).
pub fn progress_arc(center: Pos2, rad: f32, progress: f32, stroke: Stroke) -> Option<Shape> {
    (progress > 0.0).then(|| {
        let steps = (progress * 72.0).ceil().max(2.0) as usize;
        let points: Vec<Pos2> = (0..=steps).map(|i| {
            let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * progress * i as f32 / steps as f32;
            pos2(center.x + rad * a.cos(), center.y + rad * a.sin())
        }).collect();
        Shape::line(points, stroke)
    })
}

fn pomodoro_block(c: &Ctx, inp: &Input, min_w: f32) -> Block {
    use crate::pomodoro::{format_clock, profile, Cmd, Phase};
    let m = c.m;
    let s = inp.pomo;
    let f = c.cfg.fonts.label.size.max(10.0);
    let prof = profile(&c.cfg.pomodoro.profile_id);
    let idle = s.phase == Phase::Idle;
    let color = if s.phase.is_break() { m.tertiary } else { m.primary };
    let ring = (f * 5.6).round();
    let center = pos2(ring / 2.0, ring / 2.0);
    let rad = ring / 2.0 - 4.0;
    let mut shapes = vec![Shape::circle_stroke(center, rad, Stroke::new(5.0, alpha(color, 0.22)))];
    shapes.extend(progress_arc(center, rad, s.progress(inp.now_ms), Stroke::new(5.0, color)));
    let shown = if idle { if prof.flow { 0 } else { prof.work as i64 * 60_000 } } else { s.display(inp.now_ms) };
    let time = c.galley(format_clock(shown), (f * 1.5).round(), 600);
    c.text(&mut shapes, center - ink_center(&time), &time, m.on_surface);

    let x = ring + 14.0;
    let label = c.galley(crate::i18n::translate(s.status_label(), c.en).to_uppercase(), f - 2.0, 700);
    c.text(&mut shapes, pos2(x, 6.0), &label, color);
    let sub_text = if s.task.is_empty() { crate::i18n::translate(prof.name, c.en) } else { s.task.clone() };
    let sub = c.galley(sub_text, f, 500);
    c.text(&mut shapes, pos2(x, 8.0 + label.size().y), &sub, m.on_surface_variant);

    // кнопки: старт / пауза, пропустить, сброс
    let mut hits = vec![];
    let by = ring - 34.0;
    let buttons = [(if s.running { '\u{E769}' } else { '\u{E768}' }, Cmd::Toggle, true), ('\u{E893}', Cmd::Skip, !idle), ('\u{E72C}', Cmd::Reset, !idle)];
    for (i, (glyph, cmd, enabled)) in buttons.into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(x + i as f32 * 40.0, by), vec2(34.0, 34.0));
        let main = i == 0;
        if main {
            shapes.push(Shape::circle_filled(r.center(), 17.0, color));
        }
        let fg = if main { m.on_primary } else { alpha(m.on_surface_variant, if enabled { 1.0 } else { 0.35 }) };
        let g = c.icon(glyph, f + 2.0, fg);
        shapes.push(Shape::galley_with_override_text_color(r.center() - crate::view::ink_center(&g), g, fg));
        if enabled {
            hits.push((r, Action::Pomodoro(cmd)));
        }
    }
    let width = (x + label.size().x.max(sub.size().x).max(120.0)).max(min_w - c.cfg.layout.padding * 2.0);
    panel(c, Block { shapes, size: vec2(width, ring), hits }, min_w)
}

/// Простое кольцо Pomodoro (как в версии на Electron): кнопка старт/пауза в кольце, под ним время с «−» и «+»,
/// ниже переключатель «Фокус / Перерыв».
pub fn simple_pomodoro_block(c: &Ctx, inp: &Input, min_w: f32) -> Block {
    use crate::pomodoro::{format_clock, profile, Cmd, Phase};
    let m = c.m;
    let s = inp.pomo;
    let f = c.cfg.fonts.label.size.max(10.0);
    let prof = profile(&c.cfg.pomodoro.profile_id);
    let idle = s.phase == Phase::Idle;
    let on_break = s.phase.is_break();
    let color = if on_break { m.tertiary } else { m.primary };
    let ring = (f * 8.5).round();
    let time = c.galley(format_clock(if idle { prof.work as i64 * 60_000 } else { s.display(inp.now_ms) }), (f * 1.9).round(), 500);
    let btn = (f * 2.2).round();
    let time_w = time.size().x.max(f * 5.0);
    let row_w = if prof.flow { time_w } else { time_w + (btn + 12.0) * 2.0 };
    let segs = [(crate::i18n::translate("Фокус", c.en), Cmd::Focus, !on_break), (crate::i18n::translate("Перерыв", c.en), Cmd::Break, on_break)];
    let seg_g: Vec<_> = segs.iter().map(|(t, _, _)| c.galley(t.clone(), f, 600)).collect();
    let seg_h = (f * 2.0).round();
    let seg_w: f32 = seg_g.iter().map(|g| g.size().x + 28.0).sum::<f32>() + 8.0;
    let w = ring.max(row_w).max(seg_w).max(min_w - c.cfg.layout.padding * 2.0);
    let mut shapes = vec![];
    let mut hits = vec![];

    // кольцо прогресса
    let center = pos2(w / 2.0, ring / 2.0);
    let rad = ring / 2.0 - 4.0;
    let thick = (ring * 0.045).max(4.0);
    shapes.push(Shape::circle_stroke(center, rad, Stroke::new(thick, alpha(color, 0.22))));
    let progress = if idle { 0.0 } else { s.progress(inp.now_ms) };
    if progress > 0.0 {
        let steps = (progress * 96.0).ceil().max(2.0) as usize;
        let points: Vec<Pos2> = (0..=steps)
            .map(|i| {
                let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * progress * i as f32 / steps as f32;
                pos2(center.x + rad * a.cos(), center.y + rad * a.sin())
            })
            .collect();
        shapes.push(Shape::line(points, Stroke::new(thick, color)));
    }
    // кнопка старт / пауза внутри кольца
    let inner = ring * 0.28;
    shapes.push(Shape::circle_filled(center, inner, alpha(color, if s.running { 0.18 } else { 0.9 })));
    let fg = if s.running { color } else { m.on_primary };
    let g = c.icon(if s.running { '\u{E769}' } else { '\u{E768}' }, (ring * 0.3).round(), fg);
    shapes.push(Shape::galley_with_override_text_color(center - ink_center(&g), g, fg));
    hits.push((Rect::from_center_size(center, vec2(inner * 2.0, inner * 2.0)), Action::Pomodoro(Cmd::Toggle)));

    // время с «−» и «+»
    let mut y = ring + 10.0;
    let row_h = btn.max(time.size().y);
    let tx = (w - time_w) / 2.0;
    c.text(&mut shapes, pos2(tx + (time_w - time.size().x) / 2.0, y + (row_h - time.size().y) / 2.0), &time, m.on_surface);
    if !prof.flow {
        for (glyph, cmd, x) in [('\u{E738}', Cmd::Minus, tx - 12.0 - btn), ('\u{E710}', Cmd::Plus, tx + time_w + 12.0)] {
            let r = Rect::from_min_size(pos2(x, y + (row_h - btn) / 2.0), vec2(btn, btn));
            let g = c.icon(glyph, f + 4.0, m.on_surface);
            shapes.push(Shape::galley_with_override_text_color(r.center() - ink_center(&g), g, c.col(m.on_surface)));
            hits.push((r, Action::Pomodoro(cmd)));
        }
    }
    y += row_h + 10.0;

    // «Фокус / Перерыв»
    let sx = (w - seg_w) / 2.0;
    shapes.push(Shape::Rect(RectShape::new(Rect::from_min_size(pos2(sx, y), vec2(seg_w, seg_h + 8.0)), 255, Color32::TRANSPARENT, Stroke::new(1.0, alpha(m.outline, 0.6)), StrokeKind::Inside)));
    let mut x = sx + 4.0;
    for ((_, cmd, active), g) in segs.into_iter().zip(seg_g) {
        let r = Rect::from_min_size(pos2(x, y + 4.0), vec2(g.size().x + 28.0, seg_h));
        if active {
            shapes.push(Shape::Rect(RectShape::filled(r, 255, m.primary_container)));
        }
        let col = if active { m.on_primary_container } else { m.on_surface };
        c.text(&mut shapes, r.center() - g.size() / 2.0, &g, col);
        hits.push((r, Action::Pomodoro(cmd)));
        x += r.width();
    }
    y += seg_h + 8.0;
    panel(c, Block { shapes, size: vec2(w, y), hits }, min_w)
}

/// Колонка блоков одинаковой ширины: каждый строится под ширину самого широкого.
fn column(builders: &[&dyn Fn(f32) -> Block], gap: f32) -> Block {
    let w = builders.iter().map(|b| b(0.0).size.x).fold(0.0, f32::max);
    let mut shapes = vec![];
    let mut hits = vec![];
    let mut y = 0.0;
    for b in builders {
        let block = b(w);
        let h = block.size.y;
        block.place(vec2(0.0, y), &mut shapes, &mut hits);
        y += h + gap;
    }
    Block { shapes, size: vec2(w, (y - gap).max(0.0)), hits }
}

/// Пояса мини-бейджа: рабочая зона или все из списка; «local» — основной пояс.
/// Не длиннее `max` символов: обрезанное заканчивается «…».
fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max - 1).collect();
    out.push('…');
    out
}

pub fn compact_zones(cfg: &AppConfig, en: bool) -> Vec<ClockModel> {
    let cm = &cfg.compact;
    let main = main_zone(cfg);
    cm.zones
        .iter()
        .filter(|z| cm.display == "all" || z.id == cm.active_id)
        .map(|z| {
            let is_local = z.time_zone == "local";
            let tz = if is_local { main.clone() } else { z.time_zone.clone() };
            ClockModel { name: display_name(&tz, &z.label, en), time_zone: tz, is_local }
        })
        .collect()
}

/// Мини-бейдж: капсула в одну строку — время, дата, неделя, число дел и ближайшее событие.
fn pill_block(c: &Ctx, inp: &Input) -> Block {
    let cfg = c.cfg;
    let cm = &cfg.compact;
    let m = c.m;
    let f = cm.font_size;
    let small = (f * 0.72).max(10.0);
    let today = inp.local_now.date();
    let local = cfg.calendar.local_enabled;
    // части капсулы: (текст, размер, толщина, цвет)
    let mut parts: Vec<(String, f32, u32, Color32)> = vec![];
    let zones = compact_zones(cfg, c.en);
    let many = zones.len() > 1;
    for z in &zones {
        if many || !z.is_local {
            parts.push((z.name.clone(), small, 500, m.on_surface_variant));
        }
        let t = tc::format_time(inp.now, &z.time_zone, cfg.format.hour12, cm.show_seconds);
        let mut text = t.hm;
        if let Some(s) = t.seconds {
            text.push_str(&format!(":{s}"));
        }
        if let Some(p) = t.period {
            text.push_str(&format!(" {p}"));
        }
        parts.push((text, f, 600, m.on_surface));
    }
    if cm.show_date {
        parts.push((crate::calendar::short_date(today, c.en), small, 500, m.on_surface_variant));
    }
    if cm.show_week {
        parts.push((crate::i18n::fill(crate::i18n::translate("нед. {n}", c.en), &[("n", &crate::calendar::iso_week(today).to_string())]), small, 500, m.on_surface_variant));
    }
    if cm.show_tasks {
        // дела на сегодня вместе с невыполненными из прошлых дней — как в списке дня
        let open = crate::agenda::items_for_day(inp.snap, local, false, today).iter().filter(|i| !i.done).count() + crate::agenda::overdue_items(inp.snap, local, today, 30).len();
        if open > 0 {
            parts.push((crate::i18n::fill(crate::i18n::translate("дел: {n}", c.en), &[("n", &open.to_string())]), small, 500, m.on_surface_variant));
        }
    }
    if cfg.pomodoro.enabled && inp.pomo.phase != crate::pomodoro::Phase::Idle {
        let color = if inp.pomo.phase.is_break() { m.tertiary } else { m.primary };
        parts.push((format!("{} {}", crate::i18n::translate(inp.pomo.status_label(), c.en), crate::pomodoro::format_clock(inp.pomo.display(inp.now_ms))), small, 600, color));
    }
    if cm.show_next_event {
        if let Some(ev) = crate::agenda::next_event(inp.snap, local, inp.local_now) {
            let title = shorten(&ev.title, 28);
            parts.push((format!("{title} {}", crate::agenda::countdown(&ev, inp.local_now, cfg.format.hour12, c.en)), small, 600, m.primary));
        }
    }
    let galleys: Vec<_> = parts.iter().map(|(t, size, w, col)| (c.galley(t.clone(), *size, *w), *col)).collect();
    let gap = (f * 0.7).round();
    let mut shapes = vec![];
    let (content, pad, radius) = if cm.vertical {
        // столбиком: части по центру одна под другой, между ними — короткая черта
        let w = galleys.iter().map(|(g, _)| g.size().x).fold(0.0, f32::max);
        let vgap = (f * 0.45).round();
        let mut y = 0.0;
        for (i, (g, col)) in galleys.iter().enumerate() {
            if i > 0 {
                let cy = y + vgap / 2.0;
                shapes.push(Shape::line_segment([pos2(w / 2.0 - 6.0, cy), pos2(w / 2.0 + 6.0, cy)], Stroke::new(1.0, c.col(alpha(m.outline, 0.6)))));
                y += vgap;
            }
            c.text(&mut shapes, pos2((w - g.size().x) / 2.0, y), g, *col);
            y += g.size().y;
        }
        (vec2(w, y), vec2((f * 0.7).round(), (f * 0.6).round()), (f * 0.9).round().min(255.0) as u8)
    } else {
        let h = galleys.iter().map(|(g, _)| g.size().y).fold(0.0, f32::max);
        let mut x = 0.0;
        for (i, (g, col)) in galleys.iter().enumerate() {
            if i > 0 {
                // точка-разделитель между частями
                shapes.push(Shape::circle_filled(pos2(x + gap / 2.0, h / 2.0), 1.5, c.col(alpha(m.outline, 0.8))));
                x += gap;
            }
            c.text(&mut shapes, pos2(x, (h - g.size().y) / 2.0), g, *col);
            x += g.size().x;
        }
        (vec2(x, h), vec2((f * 0.9).round(), (f * 0.35).round()), 255)
    };
    // капсула в строку: справа ещё 8 px под значок «клики сквозь» (как в Material HUD) — он стоит там, по
    // центру высоты, и не касается текста
    let size = content + pad * 2.0 + if cm.vertical { Vec2::ZERO } else { vec2(8.0, 0.0) };
    let bg = (cfg.theme.bg_opacity / 100.0).max(0.35);
    let mut out = vec![Shape::Rect(RectShape::new(Rect::from_min_size(Pos2::ZERO, size), radius, alpha(m.surface_container_high, bg), Stroke::new(1.0, alpha(Color32::WHITE, if m.dark { 0.24 } else { 0.6 })), StrokeKind::Inside))];
    for mut s in shapes {
        s.translate(pad);
        out.push(s);
    }
    // кликов у капсулы нет: её целиком перетаскивают (ручки у мини-бейджа нет)
    Block { shapes: out, size, hits: vec![] }
}

/// Сетка месяца и под ней короткий список дел выбранного дня — одной карточкой.
fn grid_with_day_block(c: &Ctx, ci: &CalInput, w: f32) -> Block {
    let grid = view_cal::calendar(c, ci);
    if !c.cfg.calendar.show_day_list {
        return panel(c, grid, w);
    }
    let list = view_cal::selected_day_list(c, ci, grid.size.x);
    let mut shapes = vec![];
    let mut hits = vec![];
    let (gw, gh, lh) = (grid.size.x, grid.size.y, list.size.y);
    grid.place(Vec2::ZERO, &mut shapes, &mut hits);
    list.place(vec2(0.0, gh + 6.0), &mut shapes, &mut hits);
    panel(c, Block { shapes, size: vec2(gw, gh + 6.0 + lh), hits }, w)
}

/// Поля окна отдельной карточки: их нет — окно и есть карточка. Любое поле Windows залила бы размытием,
/// и вокруг карточки была бы видна полупрозрачная стеклянная рамка.
const CARD_MARGIN: f32 = 0.0;

/// Сцена одной карточки для режима «Отдельные карточки»: каждая карточка — своё окно со своим стеклом.
pub fn build_card(egui: &egui::Context, inp: &Input, kind: Card) -> Scene {
    let cfg = inp.cfg;
    let c = Ctx { egui, cfg, m: inp.m3, en: inp.en, text_alpha: cfg.theme.text_opacity / 100.0, card_window: true };
    let ci = CalInput { snap: inp.snap, now: inp.local_now, selected: inp.selected, month: inp.month, nav: inp.nav, anim: inp.anim, pomo: inp.pomo };
    let cal_w = (cfg.fonts.label.size.max(10.0) * 22.0).max(260.0);
    let full = || match kind {
        Card::Clocks if cfg.view.free_clocks == "list" => clock_links(&c, view_cards::clocks_list_block(&c, inp, 0.0)),
        Card::Clocks => clock_links(&c, clocks_block(&c, inp.now, 0.0)),
        Card::Pomodoro if cfg.view.free_pomodoro == "simple" => simple_pomodoro_block(&c, inp, 0.0),
        Card::Calendar if cfg.view.mode_calendar_agenda() => panel(&c, view_cal::agenda_list(&c, &ci, cal_w), 0.0),
        Card::Calendar => grid_with_day_block(&c, &ci, 0.0),
        Card::Pomodoro => pomodoro_block(&c, inp, 0.0),
        Card::Checklist => view_cards::checklist_block(&c, inp.local_now.date(), 0.0),
    };
    let block = if !view_cards::badge_state(cfg, kind).0 {
        full()
    } else if inp.expanded.contains(&kind) {
        view_cards::with_collapse(&c, full(), kind)
    } else {
        view_cards::badge(&c, inp, kind)
    };
    let block = block.scaled(cfg.card_scale.get(kind.key()) / 100.0);
    let size = block.size;
    let mut shapes = vec![];
    let mut hits = vec![];
    // Несколько часов в одном окне: промежутки между их карточками закрываем подложкой, иначе в них
    // просвечивало бы стекло окна полупрозрачными полосами
    let collapsed = view_cards::badge_state(cfg, kind).0 && !inp.expanded.contains(&kind);
    if kind == Card::Clocks && !collapsed && cfg.view.free_clocks != "list" && clock_models(cfg, inp.en).len() > 1 {
        let bg = cfg.theme.bg_opacity / 100.0;
        shapes.push(Shape::Rect(RectShape::new(Rect::from_min_size(Pos2::ZERO, size), c.corner(cfg.layout.radius), alpha(inp.m3.surface_container, bg), Stroke::NONE, StrokeKind::Inside)));
    }
    block.place(vec2(CARD_MARGIN, CARD_MARGIN), &mut shapes, &mut hits);
    Scene { shapes, size: (size + vec2(CARD_MARGIN, CARD_MARGIN) * 2.0).ceil(), hits }
}

/// Ручка для перетаскивания отдельной карточки: полоса по центру сверху, внутри карточки (решение пользователя
/// 01.12: снаружи под окном карточки была бы полоса системного стекла). Область — верхние 10 px карточки.
pub fn card_handle(size: Vec2) -> Rect {
    let w = 64.0f32.min(size.x);
    Rect::from_min_size(pos2((size.x - w) / 2.0, 0.0), vec2(w, 12.0f32.min(size.y)))
}

/// Ручка общей подложки: снаружи карточек — в нижнем поле виджета (MARGIN), под ними.
pub fn widget_handle(size: Vec2) -> Rect {
    let w = 64.0f32.min(size.x);
    Rect::from_min_size(pos2((size.x - w) / 2.0, size.y - MARGIN), vec2(w, MARGIN))
}

/// Полоска ручки отдельной карточки: 36×5, скругление 3, в 4 px от верхней границы (содержимое карточки не
/// сдвигается: полоска стоит в её верхнем поле).
pub fn handle_bar(area: Rect) -> Rect {
    let w = 36.0f32.min(area.width());
    Rect::from_min_size(pos2(area.center().x - w / 2.0, area.min.y + 4.0), vec2(w, 5.0))
}

/// Карточки, которые показывает режим «Отдельные карточки», по порядку.
/// Карточки «Отдельных карточек». `timer_idle` — таймер не запущен: тогда карточка таймера видна, только если включено
/// «Показывать таймер, когда он не запущен» (как во всех раскладках; раньше здесь настройка не действовала).
pub fn free_cards(cfg: &AppConfig, timer_idle: bool) -> Vec<Card> {
    let v = &cfg.view;
    let pomo = cfg.pomodoro.enabled && (cfg.pomodoro.show_when_idle || !timer_idle);
    [(Card::Clocks, v.show_clocks), (Card::Calendar, v.show_calendar), (Card::Pomodoro, pomo), (Card::Checklist, v.show_checklist)].into_iter().filter(|(_, on)| *on).map(|(k, _)| k).collect()
}

pub fn build(egui: &egui::Context, inp: &Input) -> Scene {
    let cfg = inp.cfg;
    let c = Ctx { egui, cfg, m: inp.m3, en: inp.en, text_alpha: cfg.theme.text_opacity / 100.0, card_window: false };
    let l = &cfg.layout;
    let v = &cfg.view;
    if v.mode == "pill" {
        let b = pill_block(&c, inp);
        let size = b.size;
        let mut shapes = vec![];
        let mut hits = vec![];
        b.place(Vec2::ZERO, &mut shapes, &mut hits);
        return Scene { shapes, size: size.ceil(), hits };
    }
    let ci = CalInput { snap: inp.snap, now: inp.local_now, selected: inp.selected, month: inp.month, nav: inp.nav, anim: inp.anim, pomo: inp.pomo };
    let cal_w = (cfg.fonts.label.size.max(10.0) * 22.0).max(260.0);

    // Блок или его бейдж: вид «Бейдж» включается у каждой карточки отдельно и работает во всех раскладках.
    // Раскрытый бейдж — обычная карточка с кружком «свернуть» в углу.
    // Масштаб карточки: блок строится под ширину w / k и увеличивается целиком
    let slot = |kind: Card, w: f32, full: &dyn Fn(f32) -> Block| -> Block {
        let k = cfg.card_scale.get(kind.key()) / 100.0;
        let block = if !view_cards::badge_state(cfg, kind).0 {
            full(w / k)
        } else if inp.expanded.contains(&kind) {
            view_cards::with_collapse(&c, full(w / k), kind)
        } else {
            view_cards::badge(&c, inp, kind)
        };
        block.scaled(k)
    };
    // вид карточки действует во всех раскладках: часы крупными карточками или списком, Pomodoro полный или кольцом
    let clocks_full = |w: f32| clock_links(&c, if cfg.view.free_clocks == "list" { view_cards::clocks_list_block(&c, inp, w) } else { clocks_block(&c, inp.now, w) });
    let clocks = |w: f32| slot(Card::Clocks, w, &clocks_full);
    let grid_only_full = |w: f32| panel(&c, view_cal::calendar(&c, &ci), w);
    let grid_with_day_full = |w: f32| grid_with_day_block(&c, &ci, w);
    let agenda_full = |w: f32| panel(&c, view_cal::agenda_list(&c, &ci, cal_w), w);
    let day_full = |w: f32| panel(&c, view_cal::day_panel(&c, &ci, cal_w), w);
    // Split View с календарём-бейджем: раскрытый бейдж — сетка и дела дня друг под другом
    let split_cal_full = |w: f32| column(&[&grid_only_full, &day_full], l.gap).widen(w);
    let grid_only = |w: f32| slot(Card::Calendar, w, &grid_only_full);
    let grid_with_day = |w: f32| slot(Card::Calendar, w, &grid_with_day_full);
    let agenda = |w: f32| slot(Card::Calendar, w, &agenda_full);
    let split_cal = |w: f32| slot(Card::Calendar, w, &split_cal_full);
    let pomo_full = |w: f32| if cfg.view.free_pomodoro == "simple" { simple_pomodoro_block(&c, inp, w) } else { pomodoro_block(&c, inp, w) };
    let pomo = |w: f32| slot(Card::Pomodoro, w, &pomo_full);
    let pm = &cfg.pomodoro;
    let show_pomo = pm.enabled && pm.display != "detached" && (pm.show_when_idle || inp.pomo.phase != crate::pomodoro::Phase::Idle);
    let clocks_list_full = |w: f32| clock_links(&c, view_cards::clocks_list_block(&c, inp, w));
    let clocks_list = |w: f32| slot(Card::Clocks, w, &clocks_list_full);
    let checklist_full = |w: f32| view_cards::checklist_block(&c, inp.local_now.date(), w);
    let checklist = |w: f32| slot(Card::Checklist, w, &checklist_full);

    let mut shapes = vec![];
    let mut hits = vec![];
    let origin = vec2(MARGIN, MARGIN);

    // «Карточки в ряд»: часы списком, календарь, Pomodoro, чек-лист — в одну строку
    if v.mode == "cards" {
        let mut cards: Vec<&dyn Fn(f32) -> Block> = vec![];
        if v.show_clocks {
            cards.push(&clocks_list);
        }
        if v.show_calendar {
            cards.push(if v.mode_calendar_agenda() { &agenda } else { &grid_only });
        }
        // «Показывать таймер, когда он не запущен» действует и здесь (раньше карточка была всегда)
        if show_pomo {
            cards.push(&pomo);
        }
        if v.show_checklist {
            cards.push(&checklist);
        }
        let mut x = 0.0;
        let mut h = 0.0f32;
        for b in &cards {
            let block = b(0.0);
            let size = block.size;
            block.place(origin + vec2(x, 0.0), &mut shapes, &mut hits);
            x += size.x + l.gap;
            h = h.max(size.y);
        }
        if cards.is_empty() {
            let g = c.galley(crate::i18n::translate("Все блоки скрыты — включите их в настройках", inp.en), 14.0, 400);
            c.text(&mut shapes, origin.to_pos2() + vec2(8.0, 8.0), &g, inp.m3.on_surface);
            return Scene { shapes, size: (g.size() + vec2(16.0, 16.0) + vec2(MARGIN, MARGIN) * 2.0).ceil(), hits };
        }
        return Scene { shapes, size: (vec2(x - l.gap, h) + vec2(MARGIN, MARGIN) * 2.0).ceil(), hits };
    }

    let mut left: Vec<&dyn Fn(f32) -> Block> = vec![];
    let mut right: Vec<&dyn Fn(f32) -> Block> = vec![];
    if v.show_clocks {
        left.push(&clocks);
    }
    // Pomodoro — в той же колонке, что и дела: в Split View и «справа от часов» это правая колонка
    let pomo_right = v.show_clocks && (v.mode == "split" || v.blocks == "side");
    if show_pomo {
        if pomo_right {
            right.push(&pomo);
        } else {
            left.push(&pomo);
        }
    }
    if v.show_calendar {
        match v.mode.as_str() {
            // Split View: слева часы и сетка, справа дела выбранного дня (с бейджем — один бейдж слева)
            "split" if cfg.badges.calendar.on => left.push(&split_cal),
            "split" => {
                left.push(&grid_only);
                right.push(&day_full);
            }
            mode => {
                let block: &dyn Fn(f32) -> Block = if mode == "agenda" { &agenda } else { &grid_with_day };
                if v.blocks == "side" && v.show_clocks {
                    right.push(block);
                } else {
                    left.push(block);
                }
            }
        }
    }

    let mut size = Vec2::ZERO;
    if left.is_empty() && right.is_empty() {
        let g = c.galley(crate::i18n::translate("Все блоки скрыты — включите их в настройках", inp.en), 14.0, 400);
        c.text(&mut shapes, origin.to_pos2() + vec2(8.0, 8.0), &g, inp.m3.on_surface);
        size = g.size() + vec2(16.0, 16.0);
    } else {
        // пустая колонка — пустой блок нулевого размера
        let a = column(&left, l.gap);
        let b = column(&right, l.gap);
        let (aw, ah, bh) = (a.size.x, a.size.y, b.size.y);
        let bw = b.size.x;
        a.place(origin, &mut shapes, &mut hits);
        let bx = if aw > 0.0 && bw > 0.0 { aw + l.gap } else { aw };
        b.place(origin + vec2(bx, 0.0), &mut shapes, &mut hits);
        size = size.max(vec2(bx + bw, ah.max(bh)));
    }
    Scene { shapes, size: (size + vec2(MARGIN, MARGIN) * 2.0).ceil(), hits }
}

/// Общее для тестов сцены (view, view_cal, view_cards): контекст egui со шрифтами без чтения системы,
/// входные данные с постоянной датой и разбор сцены — тексты и области кликов.
#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
pub(crate) mod testkit {
    use super::*;
    use crate::tasks::Note;
    use crate::view_cards::Card;
    use chrono::TimeZone;
    use std::collections::HashSet;

    /// Контекст egui: семейства «w300…w800» и значки указывают на встроенный шрифт egui (системные шрифты
    /// тестам не нужны — проверяется поведение, а не вид).
    pub fn egui_ctx() -> egui::Context {
        let ctx = egui::Context::default();
        let mut defs = egui::FontDefinitions::default();
        let base = defs.families[&egui::FontFamily::Proportional].clone();
        for w in crate::fonts::WEIGHTS {
            defs.families.insert(weight_family(w), base.clone());
        }
        defs.families.insert(icons(), base);
        ctx.set_fonts(defs);
        // текстуры шрифтов загружать некуда — их изменения просто отбрасываются
        ctx.run_pass(egui::RawInput::default(), |_| {}).textures_delta.clear();
        ctx
    }

    /// Среда, 2 декабря 2026: в UTC 09:00, в Москве (основной пояс) 12:00.
    pub fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 2).unwrap()
    }

    pub fn day(m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, m, d).unwrap()
    }

    pub struct Fx {
        pub egui: egui::Context,
        pub cfg: AppConfig,
        pub m3: M3,
        pub snap: Snapshot,
        pub pomo: crate::pomodoro::State,
        pub expanded: HashSet<Card>,
        pub now: DateTime<Utc>,
        pub local_now: NaiveDateTime,
        pub selected: NaiveDate,
        pub month: (i32, u32),
        pub nav: crate::calnav::Nav,
        pub now_ms: i64,
        pub en: bool,
    }

    impl Fx {
        pub fn new() -> Self {
            let mut cfg = AppConfig::default();
            cfg.local.time_zone = "Europe/Moscow".into();
            cfg.clocks = vec![crate::config::ClockEntry { id: "t".into(), time_zone: "Asia/Tokyo".into(), label: String::new() }];
            let now = Utc.with_ymd_and_hms(2026, 12, 2, 9, 0, 0).unwrap();
            Fx {
                egui: egui_ctx(),
                cfg,
                m3: M3::build("#3F51B5", false),
                snap: Snapshot::default(),
                pomo: Default::default(),
                expanded: HashSet::new(),
                now,
                local_now: today().and_hms_opt(12, 0, 0).unwrap(),
                selected: today(),
                month: (2026, 12),
                nav: crate::calnav::Nav::new(today()),
                now_ms: now.timestamp_millis(),
                en: false,
            }
        }

        pub fn input(&self) -> Input<'_> {
            Input { cfg: &self.cfg, m3: &self.m3, now: self.now, local_now: self.local_now, en: self.en, snap: &self.snap, selected: self.selected, month: self.month, nav: self.nav, anim: (1.0, 0.0), pomo: &self.pomo, now_ms: self.now_ms, expanded: &self.expanded }
        }

        pub fn scene(&self) -> Scene {
            build(&self.egui, &self.input())
        }

        pub fn card(&self, kind: Card) -> Scene {
            build_card(&self.egui, &self.input(), kind)
        }

        /// Контекст рисования блока: в окне виджета или в окне отдельной карточки.
        pub fn ctx(&self, card_window: bool) -> Ctx<'_> {
            Ctx { egui: &self.egui, cfg: &self.cfg, m: &self.m3, en: self.en, text_alpha: self.cfg.theme.text_opacity / 100.0, card_window }
        }

        pub fn cal(&self) -> CalInput<'_> {
            CalInput { snap: &self.snap, now: self.local_now, selected: self.selected, month: self.month, nav: self.nav, anim: (1.0, 0.0), pomo: &self.pomo }
        }

        /// Задача на день `d`.
        pub fn add_note(&mut self, d: NaiveDate, n: Note) {
            let notes = &mut self.snap.notes;
            notes.entry(crate::tasks::date_key(d)).or_default().push(n);
        }

        /// Только этот блок в основном виджете (раскладка «Часы + сетка месяца»).
        pub fn only(&mut self, clocks: bool, calendar: bool, pomodoro: bool) {
            self.cfg.view.show_clocks = clocks;
            self.cfg.view.show_calendar = calendar;
            self.cfg.pomodoro.enabled = pomodoro;
        }
    }

    pub fn note(id: &str, text: &str) -> Note {
        Note { id: id.into(), text: text.into(), ..Default::default() }
    }

    pub fn timed(id: &str, text: &str, from: &str, to: &str) -> Note {
        Note { time: Some(from.into()), end_time: Some(to.into()), ..note(id, text) }
    }

    /// Тексты сцены в порядке рисования.
    pub fn texts(shapes: &[Shape]) -> Vec<String> {
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text(t) => Some(t.galley.text().to_string()),
                _ => None,
            })
            .collect()
    }

    pub fn has_text(shapes: &[Shape], needle: &str) -> bool {
        texts(shapes).iter().any(|t| t.contains(needle))
    }

    /// Номер первой строки с `needle` (для проверки порядка).
    pub fn pos_of(shapes: &[Shape], needle: &str) -> usize {
        texts(shapes).iter().position(|t| t.contains(needle)).unwrap_or_else(|| panic!("нет «{needle}» в {:?}", texts(shapes)))
    }

    /// Цвет, которым нарисован текст с `needle`.
    pub fn text_color(shapes: &[Shape], needle: &str) -> Color32 {
        shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text(t) if t.galley.text().contains(needle) => t.override_text_color,
                _ => None,
            })
            .unwrap_or_else(|| panic!("нет «{needle}»"))
    }

    /// Что сработает от клика в точке `p` — первая область, как в app.rs
    pub fn click(hits: &[(Rect, Action)], p: Pos2) -> Option<Action> {
        hits.iter().find(|(r, _)| r.contains(p)).map(|(_, a)| a.clone())
    }

    /// Куда кликнуть, чтобы сработало `a`: середина его области, если её не перекрывает другая.
    pub fn spot(hits: &[(Rect, Action)], a: &Action) -> Option<Pos2> {
        hits.iter().filter(|(_, x)| x == a).map(|(r, _)| r.center()).find(|p| click(hits, *p).as_ref() == Some(a))
    }

    /// Действие доступно кликом.
    pub fn can(hits: &[(Rect, Action)], a: &Action) -> bool {
        spot(hits, a).is_some()
    }

    pub fn count(hits: &[(Rect, Action)], f: impl Fn(&Action) -> bool) -> usize {
        hits.iter().filter(|(_, a)| f(a)).count()
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::testkit::*;
    use super::*;
    use crate::config::ClockEntry;

    #[test]
    fn clicks_toggle_does_not_steal_badge_clicks() {
        // вертикальный бейдж 56×104, значок внизу по центру — как у отдельной карточки
        let badge = Rect::from_min_size(Pos2::ZERO, vec2(56.0, 104.0));
        let center = pos2(28.0, 94.0);
        let mut hits = vec![(badge, Action::ExpandBadge(Card::Clocks))];
        add_toggle_hits(&mut hits, center, false);
        assert_eq!(click(&hits, center), Some(Action::ToggleClicks), "по самому значку — переключатель");
        assert_eq!(click(&hits, pos2(28.0, 85.0)), Some(Action::ExpandBadge(Card::Clocks)), "край бейджа над значком — бейдж");
        assert_eq!(click(&hits, pos2(28.0, 40.0)), Some(Action::ExpandBadge(Card::Clocks)));
        // при «кликах сквозь» вся зона значка его: только до неё и доходит мышь
        let mut hits = vec![(badge, Action::ExpandBadge(Card::Clocks))];
        add_toggle_hits(&mut hits, center, true);
        assert_eq!(click(&hits, pos2(28.0, 85.0)), Some(Action::ToggleClicks));
    }

    #[test]
    fn fade_makes_text_and_fills_transparent() {
        let fx = Fx::new();
        let g = fx.ctx(false).galley("A", 12.0, 400);
        let mut shapes = vec![
            Shape::galley_with_override_text_color(Pos2::ZERO, g, Color32::WHITE),
            Shape::circle_filled(Pos2::ZERO, 2.0, Color32::WHITE),
            Shape::Rect(RectShape::new(Rect::from_min_size(Pos2::ZERO, vec2(4.0, 4.0)), 0, Color32::WHITE, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside)),
            Shape::line_segment([Pos2::ZERO, pos2(1.0, 1.0)], Stroke::new(1.0, Color32::WHITE)),
        ];
        fade(&mut shapes, 0.0);
        assert!(matches!(&shapes[0], Shape::Text(t) if t.opacity_factor == 0.0));
        assert!(matches!(&shapes[1], Shape::Circle(c) if c.fill.a() == 0));
        assert!(matches!(&shapes[2], Shape::Rect(r) if r.fill.a() == 0 && r.stroke.color.a() == 0));
        // прочие фигуры не меняются
        assert!(matches!(&shapes[3], Shape::LineSegment { stroke, .. } if stroke.color.a() == 255));
    }

    #[test]
    fn models_follow_settings() {
        let mut cfg = AppConfig::default();
        cfg.local.show = true;
        cfg.local.time_zone = "Europe/Helsinki".into();
        cfg.clocks = vec![ClockEntry { id: "a".into(), time_zone: "Asia/Tokyo".into(), label: String::new() }, ClockEntry { id: "b".into(), time_zone: "Europe/London".into(), label: "Офис".into() }];
        let m = clock_models(&cfg, false);
        assert_eq!(m.len(), 3);
        // свой основной пояс — просто город, без «Местное время»
        assert_eq!((m[0].name.as_str(), m[0].is_local, m[0].time_zone.as_str()), ("Хельсинки", true, "Europe/Helsinki"));
        assert_eq!((m[1].name.as_str(), m[1].is_local), ("Токио", false));
        assert_eq!(m[2].name, "Офис");
        assert_eq!(clock_models(&cfg, true)[1].name, "Tokyo");
        cfg.local.show = false;
        assert_eq!(clock_models(&cfg, false).len(), 2);
        assert_eq!(main_zone(&cfg), "Europe/Helsinki");
        cfg.local.time_zone.clear();
        assert_eq!(main_zone(&cfg), tc::system_zone());
    }

    #[test]
    fn free_mode_shows_enabled_cards_in_order() {
        let mut cfg = AppConfig::default();
        assert_eq!(free_cards(&cfg, true), vec![Card::Clocks, Card::Calendar, Card::Checklist]);
        cfg.pomodoro.enabled = true;
        cfg.view.show_calendar = false;
        assert_eq!(free_cards(&cfg, true), vec![Card::Clocks, Card::Pomodoro, Card::Checklist]);
        // «Показывать таймер, когда он не запущен» выключено: карточка таймера — только пока он идёт
        cfg.pomodoro.show_when_idle = false;
        assert_eq!(free_cards(&cfg, true), vec![Card::Clocks, Card::Checklist]);
        assert_eq!(free_cards(&cfg, false), vec![Card::Clocks, Card::Pomodoro, Card::Checklist]);
        cfg.view.show_clocks = false;
        cfg.view.show_checklist = false;
        cfg.pomodoro.enabled = false;
        assert!(free_cards(&cfg, false).is_empty());
    }

    #[test]
    fn compact_zones_single_or_all() {
        let mut cfg = AppConfig::default();
        cfg.local.time_zone = "Europe/Helsinki".into();
        cfg.compact.zones = vec![ClockEntry { id: "l".into(), time_zone: "local".into(), label: String::new() }, ClockEntry { id: "t".into(), time_zone: "Asia/Tokyo".into(), label: "Офис".into() }];
        cfg.compact.active_id = "t".into();
        let one = compact_zones(&cfg, false);
        assert_eq!(one.len(), 1);
        assert_eq!((one[0].name.as_str(), one[0].time_zone.as_str(), one[0].is_local), ("Офис", "Asia/Tokyo", false));
        cfg.compact.display = "all".into();
        let all = compact_zones(&cfg, false);
        assert_eq!(all.len(), 2);
        // «local» — основной пояс из настроек
        assert_eq!((all[0].time_zone.as_str(), all[0].is_local, all[0].name.as_str()), ("Europe/Helsinki", true, "Хельсинки"));
    }

    use crate::pomodoro::{Cmd, Phase};
    use crate::tasks::Note;
    use crate::view_cards::Card;
    use chrono::TimeZone;

    fn sel(d: NaiveDate) -> Action {
        Action::SelectDay(d)
    }

    #[test]
    fn scaled_block_scales_its_click_areas() {
        let b = Block { shapes: vec![], size: vec2(100.0, 50.0), hits: vec![(Rect::from_min_size(pos2(10.0, 10.0), vec2(20.0, 20.0)), Action::Cal(crate::calnav::Cmd::Today))] };
        let same = Block { shapes: vec![], size: b.size, hits: b.hits.clone() }.scaled(1.0);
        assert_eq!((same.size, same.hits[0].0), (b.size, b.hits[0].0));
        let big = b.scaled(1.5);
        assert_eq!(big.size, vec2(150.0, 75.0));
        assert_eq!(click(&big.hits, pos2(40.0, 40.0)), Some(Action::Cal(crate::calnav::Cmd::Today)), "та же кнопка — на увеличенном месте");
        // блок, перенесённый в общий список, кликается на новом месте
        let (mut shapes, mut hits) = (vec![], vec![]);
        big.widen(400.0).place(vec2(100.0, 0.0), &mut shapes, &mut hits);
        assert_eq!(click(&hits, pos2(140.0, 40.0)), Some(Action::Cal(crate::calnav::Cmd::Today)));
        assert_eq!(click(&hits, pos2(40.0, 40.0)), None);
        assert_eq!(column(&[], 4.0).size, Vec2::ZERO, "пустая колонка — нулевого размера");
    }

    #[test]
    fn clicks_toggle_and_handles_stay_inside_the_window() {
        for (size, inset, radius) in [(vec2(300.0, 200.0), MARGIN, 24.0), (vec2(120.0, 40.0), 0.0, 0.0), (vec2(120.0, 40.0), 0.0, 255.0)] {
            let c = badge_center(size, inset, radius);
            let area = Rect::from_min_size(Pos2::ZERO, size);
            // значок целиком в окне, в правом нижнем углу
            assert!(area.shrink(6.5).contains(c) && c.x > size.x - 10.0 && c.y > size.y - 10.0, "{size:?} {c:?}");
        }
        // состояние значка видно: при «кликах сквозь» — волны вокруг точки, при наведении — подсветка
        let m = M3::build("#3F51B5", false);
        let c = pos2(10.0, 10.0);
        assert!(touch_badge(c, true, &m, false).len() > touch_badge(c, false, &m, false).len());
        assert!(touch_badge(c, false, &m, true).len() > touch_badge(c, false, &m, false).len());

        // ручка отдельной карточки — сверху по центру, внутри карточки, даже у очень маленькой
        for size in [vec2(300.0, 200.0), vec2(40.0, 8.0)] {
            let h = card_handle(size);
            let area = Rect::from_min_size(Pos2::ZERO, size);
            assert!(area.contains_rect(h) && h.min.y == 0.0 && (h.center().x - size.x / 2.0).abs() < 0.01);
            assert!(h.contains(handle_bar(h).center()));
        }
        // ручка общей подложки — в нижнем поле, под карточками
        let h = widget_handle(vec2(300.0, 200.0));
        assert!(h.min.y >= 200.0 - MARGIN && h.max.y <= 200.0);
    }

    #[test]
    fn card_window_corners_follow_the_window() {
        let mut fx = Fx::new();
        for (corners, r) in [("square", 0.0), ("small", 4.0), ("round", 8.0)] {
            fx.cfg.theme.panel_corners = corners.into();
            assert_eq!(window_corner(&fx.cfg), r);
            // в окне карточки скругление не больше, чем у окна (иначе по углам видно стекло); в виджете — как задано
            assert_eq!(fx.ctx(true).corner(24.0), r as u8);
            assert_eq!(fx.ctx(false).corner(24.0), 24);
        }
        // пустая строка не ломает выравнивание по центру
        let g = fx.ctx(false).galley("", 14.0, 400);
        assert_eq!(ink_center(&g), g.size() / 2.0);
    }

    #[test]
    fn clock_cards_show_city_time_date_and_difference() {
        let mut fx = Fx::new();
        fx.only(true, false, false);
        fx.cfg.clocks.push(ClockEntry { id: "la".into(), time_zone: "America/Los_Angeles".into(), label: String::new() });
        for mode in ["column", "row", "grid"] {
            fx.cfg.layout.mode = mode.into();
            let s = fx.scene();
            // Москва 12:00, Токио 18:00, Лос-Анджелес 01:00 — у всех город и время с секундами
            for t in ["Москва", "Токио", "Лос-Анджелес", "12:00", "18:00", "01:00", ":00"] {
                assert!(has_text(&s.shapes, t), "{mode}: нет {t} в {:?}", texts(&s.shapes));
            }
            // день и ночь, разница с основным поясом; у основных часов разницы нет
            assert!(has_text(&s.shapes, "\u{E706}") && has_text(&s.shapes, "\u{E708}"));
            assert!(has_text(&s.shapes, &tc::format_diff(360, false)) && has_text(&s.shapes, &tc::format_diff(-660, false)));
            assert!(!texts(&s.shapes).contains(&tc::format_diff(0, false)));
            assert!(has_text(&s.shapes, &tc::format_date(fx.now, "Europe/Moscow", false)));
            assert!(s.hits.iter().all(|(r, a)| matches!(a, Action::Navigate(_)) && r.top() >= s.size.y - MARGIN - 33.0),
                "часы остаются свободны для перетаскивания");
            for dest in [crate::navigation::Destination::Planner, crate::navigation::Destination::Zones, crate::navigation::Destination::Settings] {
                assert!(can(&s.hits, &Action::Navigate(dest)));
            }
        }
        // «Вчера» / «Завтра» — только когда день другой (в 09:00 UTC везде 2 декабря)
        let (yesterday, tomorrow) = (tc::day_relation_label(-1, false), tc::day_relation_label(1, false));
        let s = fx.scene();
        assert!(!has_text(&s.shapes, &yesterday) && !has_text(&s.shapes, &tomorrow));
        fx.now = Utc.with_ymd_and_hms(2026, 12, 2, 20, 0, 0).unwrap();
        assert!(has_text(&fx.scene().shapes, &tomorrow), "в Токио уже 3-е");
        fx.now = Utc.with_ymd_and_hms(2026, 12, 2, 22, 0, 0).unwrap();
        assert!(has_text(&fx.scene().shapes, &yesterday), "в Москве 3-е, в Лос-Анджелесе ещё 2-е");
    }

    #[test]
    fn clock_card_parts_follow_format_settings() {
        let mut fx = Fx::new();
        fx.only(true, false, false);
        fx.m3 = M3::build("#3F51B5", true);
        fx.now = Utc.with_ymd_and_hms(2026, 12, 2, 20, 0, 0).unwrap();
        fx.cfg.format.hour12 = true;
        let s = fx.scene();
        assert!(has_text(&s.shapes, "11:00") && has_text(&s.shapes, "PM") && has_text(&s.shapes, "\u{E708}"));
        // только разница — шапка без значка и города; основные часы — первый город, не местные
        fx.cfg.format.show_day_night = false;
        fx.cfg.format.show_city = false;
        fx.cfg.local.show = false;
        assert!(has_text(&fx.scene().shapes, &tc::format_diff(360, false)));
        fx.cfg.local.show = true;
        // всё лишнее выключено — остаётся только время
        let f = &mut fx.cfg.format;
        (f.hour12, f.show_seconds, f.show_date, f.show_diff, f.show_day_night, f.show_city) = (false, false, false, false, false, false);
        fx.cfg.layout.emphasize_main = false;
        let clocks = clocks_block(&fx.ctx(false), fx.now, 0.0);
        assert_eq!(texts(&clocks.shapes), vec!["23:00", "05:00"]);
        assert!(clocks.hits.is_empty());
        // только город и разница — шапка без значка
        fx.cfg.format.show_diff = true;
        fx.cfg.format.show_city = true;
        let s = fx.scene();
        assert!(has_text(&s.shapes, "Токио") && !has_text(&s.shapes, "\u{E708}"));
        // только значок без города
        fx.cfg.format.show_city = false;
        fx.cfg.format.show_diff = false;
        fx.cfg.format.show_day_night = true;
        assert!(has_text(&fx.scene().shapes, "\u{E708}"));
    }

    #[test]
    fn grid_of_clocks_shows_every_city_even_with_one_column() {
        let mut fx = Fx::new();
        fx.only(true, false, false);
        fx.cfg.layout.mode = "grid".into();
        fx.cfg.layout.grid_columns = 0;
        fx.cfg.clocks.push(ClockEntry { id: "l".into(), time_zone: "Europe/London".into(), label: "Офис".into() });
        let s = fx.scene();
        assert!(["Москва", "Токио", "Офис"].iter().all(|t| has_text(&s.shapes, t)));
        // без выделения основных часов все идут сеткой
        fx.cfg.layout.emphasize_main = false;
        fx.cfg.layout.grid_columns = 5;
        let s = fx.scene();
        assert!(["Москва", "Токио", "Офис"].iter().all(|t| has_text(&s.shapes, t)));
    }

    #[test]
    fn no_clocks_and_no_blocks_explain_what_to_do() {
        let mut fx = Fx::new();
        fx.only(true, false, false);
        fx.cfg.local.show = false;
        fx.cfg.clocks.clear();
        assert!(has_text(&fx.scene().shapes, "Нет часов"));
        fx.only(false, false, false);
        let s = fx.scene();
        assert!(has_text(&s.shapes, "Все блоки скрыты") && s.hits.is_empty());
        fx.en = true;
        assert!(has_text(&fx.scene().shapes, "hidden"));
    }

    #[test]
    fn month_layout_grid_selects_days_and_switches_months() {
        let mut fx = Fx::new();
        let s = fx.scene();
        // все дни сетки (с соседними месяцами) кликаются
        assert_eq!(count(&s.hits, |a| matches!(a, Action::SelectDay(_))), 42);
        for a in [sel(today()), sel(day(12, 31)), sel(day(11, 30)), Action::Cal(crate::calnav::Cmd::Prev), Action::Cal(crate::calnav::Cmd::Next), Action::Cal(crate::calnav::Cmd::Today)] {
            assert!(can(&s.hits, &a), "{a:?}");
        }
        assert!(has_text(&s.shapes, "Декабрь") && has_text(&s.shapes, "2026"));
        // под сеткой — дела выбранного дня; пустой день — «Свободный день», клик открывает задачи
        assert!(has_text(&s.shapes, "Свободный день") && can(&s.hits, &Action::OpenTasks(today())));
        // список под сеткой можно выключить
        fx.cfg.calendar.show_day_list = false;
        let s = fx.scene();
        assert!(!has_text(&s.shapes, "Свободный день") && !can(&s.hits, &Action::OpenTasks(today())));
    }

    #[test]
    fn agenda_and_split_layouts() {
        let mut fx = Fx::new();
        fx.add_note(today(), note("a", "Позвонить"));
        fx.cfg.view.mode = "agenda".into();
        let s = fx.scene();
        assert!(has_text(&s.shapes, "Повестка") && has_text(&s.shapes, "Позвонить"));
        assert_eq!(count(&s.hits, |a| matches!(a, Action::SelectDay(_))), 0, "в повестке нет сетки");
        // сбоку от часов — то же содержимое
        fx.cfg.view.blocks = "side".into();
        assert!(has_text(&fx.scene().shapes, "Позвонить"));
        // часы списком — и в этой раскладке
        fx.cfg.view.free_clocks = "list".into();
        fx.m3 = M3::build("#3F51B5", true);
        let s = fx.scene();
        assert!(has_text(&s.shapes, "Часы") && has_text(&s.shapes, "Токио"));
        fx.cfg.view.free_clocks = "cards".into();

        // Split View: сетка и дела выбранного дня с «+»
        fx.cfg.view.mode = "split".into();
        fx.selected = day(12, 10);
        let s = fx.scene();
        assert!(can(&s.hits, &sel(today())) && can(&s.hits, &Action::OpenTasks(day(12, 10))));
        assert!(has_text(&s.shapes, "Заметок на этот день нет"));
        // без часов — сетка и дела всё равно рядом
        fx.cfg.view.show_clocks = false;
        let s = fx.scene();
        assert!(can(&s.hits, &sel(today())) && can(&s.hits, &Action::OpenTasks(day(12, 10))));
    }

    #[test]
    fn split_view_with_calendar_badge() {
        let mut fx = Fx::new();
        fx.cfg.view.mode = "split".into();
        fx.cfg.badges.calendar.on = true;
        let s = fx.scene();
        // свёрнут: один бейдж вместо сетки и списка
        assert_eq!(count(&s.hits, |a| matches!(a, Action::SelectDay(_))), 0);
        assert!(can(&s.hits, &Action::ExpandBadge(Card::Calendar)));
        // раскрыт: сетка, дела дня и кнопка «свернуть»
        fx.expanded.insert(Card::Calendar);
        let s = fx.scene();
        assert!(can(&s.hits, &sel(today())) && can(&s.hits, &Action::CollapseBadge(Card::Calendar)));
        assert!(has_text(&s.shapes, "Свободный день") || has_text(&s.shapes, "Заметок на этот день нет"));
        assert!(!can(&s.hits, &Action::ExpandBadge(Card::Calendar)));
    }

    #[test]
    fn badges_collapse_and_expand_every_block() {
        let mut fx = Fx::new();
        fx.cfg.pomodoro.enabled = true;
        for kind in [Card::Clocks, Card::Calendar, Card::Pomodoro] {
            match kind {
                Card::Clocks => fx.cfg.badges.clocks.on = true,
                Card::Calendar => fx.cfg.badges.calendar.on = true,
                _ => fx.cfg.badges.pomodoro.on = true,
            }
        }
        let s = fx.scene();
        for kind in [Card::Clocks, Card::Calendar, Card::Pomodoro] {
            assert!(can(&s.hits, &Action::ExpandBadge(kind)), "{kind:?}");
        }
        assert!(!can(&s.hits, &Action::Pomodoro(Cmd::Toggle)), "свёрнутый таймер — только бейдж");
        fx.expanded.insert(Card::Pomodoro);
        let s = fx.scene();
        assert!(can(&s.hits, &Action::Pomodoro(Cmd::Toggle)) && can(&s.hits, &Action::CollapseBadge(Card::Pomodoro)));
    }

    #[test]
    fn card_scale_enlarges_the_card_and_its_buttons() {
        let mut fx = Fx::new();
        fx.only(false, true, false);
        let width = |s: &Scene| s.hits.iter().find(|(_, a)| *a == sel(today())).unwrap().0.width();
        let normal = width(&fx.scene());
        fx.cfg.card_scale.calendar = 150.0;
        let s = fx.scene();
        assert!((width(&s) - normal * 1.5).abs() < 0.5);
        assert!(can(&s.hits, &sel(today())) && can(&s.hits, &Action::Cal(crate::calnav::Cmd::Next)));
    }

    #[test]
    fn pomodoro_card_buttons_follow_the_timer_state() {
        let mut fx = Fx::new();
        fx.only(false, false, true);
        // не запущен: 25:00, «Готов к фокусу», пропустить и сбросить нечего
        let s = fx.scene();
        assert!(has_text(&s.shapes, "25:00") && has_text(&s.shapes, "ГОТОВ К ФОКУСУ") && has_text(&s.shapes, "Классика 25/5"));
        assert!(can(&s.hits, &Action::Pomodoro(Cmd::Toggle)));
        assert!(!can(&s.hits, &Action::Pomodoro(Cmd::Skip)) && !can(&s.hits, &Action::Pomodoro(Cmd::Reset)));
        // идёт фокус на задаче: осталось 15:00, видно задачу, работают все кнопки
        fx.pomo = crate::pomodoro::State { phase: Phase::Work, running: true, started_at: fx.now_ms - 10 * 60_000, duration: 25 * 60_000, task: "Отчёт".into(), ..Default::default() };
        let s = fx.scene();
        assert!(has_text(&s.shapes, "15:00") && has_text(&s.shapes, "ФОКУС") && has_text(&s.shapes, "Отчёт"));
        assert!(has_text(&s.shapes, "\u{E769}"), "идёт — кнопка паузы");
        for cmd in [Cmd::Toggle, Cmd::Skip, Cmd::Reset] {
            assert!(can(&s.hits, &Action::Pomodoro(cmd)), "{cmd:?}");
        }
        // перерыв
        fx.pomo.phase = Phase::Short;
        fx.pomo.running = false;
        assert!(has_text(&fx.scene().shapes, "КОРОТКИЙ ПЕРЕРЫВ"));
        // Flowtime не запущен — секундомер с нуля
        fx.pomo = Default::default();
        fx.cfg.pomodoro.profile_id = "flowtime".into();
        assert!(has_text(&fx.scene().shapes, "00:00"));
    }

    #[test]
    fn pomodoro_card_hides_when_idle_or_detached() {
        let mut fx = Fx::new();
        fx.only(true, false, true);
        fx.cfg.pomodoro.show_when_idle = false;
        assert!(!can(&fx.scene().hits, &Action::Pomodoro(Cmd::Toggle)), "не запущен — не показывается");
        fx.pomo = crate::pomodoro::State { phase: Phase::Work, running: true, started_at: fx.now_ms, duration: 25 * 60_000, ..Default::default() };
        assert!(can(&fx.scene().hits, &Action::Pomodoro(Cmd::Toggle)));
        // в Split View и «справа от часов» — в правой колонке, но тоже есть
        fx.cfg.view.blocks = "side".into();
        assert!(can(&fx.scene().hits, &Action::Pomodoro(Cmd::Toggle)));
        fx.cfg.pomodoro.display = "detached".into();
        assert!(!can(&fx.scene().hits, &Action::Pomodoro(Cmd::Toggle)), "отдельным окном — не в виджете");
    }

    #[test]
    fn simple_pomodoro_ring_has_plus_minus_and_phase_switch() {
        let mut fx = Fx::new();
        fx.only(false, false, true);
        fx.cfg.view.free_pomodoro = "simple".into();
        let s = fx.scene();
        assert!(has_text(&s.shapes, "25:00") && has_text(&s.shapes, "Фокус") && has_text(&s.shapes, "Перерыв"));
        for cmd in [Cmd::Toggle, Cmd::Plus, Cmd::Minus, Cmd::Focus, Cmd::Break] {
            assert!(can(&s.hits, &Action::Pomodoro(cmd)), "{cmd:?}");
        }
        // перерыв идёт: оставшееся время и кнопка паузы
        fx.pomo = crate::pomodoro::State { phase: Phase::Short, running: true, started_at: fx.now_ms - 60_000, duration: 5 * 60_000, ..Default::default() };
        let s = fx.scene();
        assert!(has_text(&s.shapes, "04:00") && has_text(&s.shapes, "\u{E769}"));
        // Flowtime — без «−» и «+»: длительности нет
        fx.cfg.pomodoro.profile_id = "flowtime".into();
        let s = fx.scene();
        assert!(!can(&s.hits, &Action::Pomodoro(Cmd::Plus)) && !can(&s.hits, &Action::Pomodoro(Cmd::Minus)));
    }

    #[test]
    fn cards_in_a_row_show_enabled_cards() {
        let mut fx = Fx::new();
        fx.cfg.view.mode = "cards".into();
        fx.cfg.pomodoro.enabled = true;
        fx.cfg.checklist.items = vec![crate::config::ChecklistItem { id: "1".into(), text: "Молоко".into(), done: false }];
        let s = fx.scene();
        // часы списком, сетка месяца, Pomodoro и чек-лист
        assert!(has_text(&s.shapes, "Часы") && has_text(&s.shapes, "Токио") && has_text(&s.shapes, "Молоко"));
        for a in [sel(today()), Action::Pomodoro(Cmd::Toggle), Action::ToggleCheck("1".into())] {
            assert!(can(&s.hits, &a), "{a:?}");
        }
        // календарь повесткой
        fx.cfg.view.cards_calendar = "agenda".into();
        let s = fx.scene();
        assert!(has_text(&s.shapes, "Повестка") && !can(&s.hits, &sel(today())));
        // всё выключено — подсказка
        fx.cfg.view.show_checklist = false;
        fx.only(false, false, false);
        assert!(has_text(&fx.scene().shapes, "Все блоки скрыты"));
    }

    #[test]
    fn cards_in_a_row_respect_show_timer_when_idle() {
        // «Показывать таймер, когда он не запущен» выключено — в «Карточках в ряд» таймера без дела тоже нет
        let mut fx = Fx::new();
        fx.cfg.view.mode = "cards".into();
        fx.cfg.pomodoro.enabled = true;
        fx.cfg.pomodoro.show_when_idle = false;
        assert!(!can(&fx.scene().hits, &Action::Pomodoro(Cmd::Toggle)));
        fx.pomo = crate::pomodoro::State { phase: Phase::Work, running: true, started_at: fx.now_ms, duration: 25 * 60_000, ..Default::default() };
        assert!(can(&fx.scene().hits, &Action::Pomodoro(Cmd::Toggle)));
        fx.cfg.pomodoro.display = "detached".into();
        assert!(!can(&fx.scene().hits, &Action::Pomodoro(Cmd::Toggle)), "отдельным окном — не в ряду");
    }

    #[test]
    fn pill_shows_time_and_enabled_extras_and_has_no_clicks() {
        let mut fx = Fx::new();
        fx.cfg.view.mode = "pill".into();
        fx.add_note(today(), timed("a", "Созвон с командой", "15:00", "16:00"));
        fx.add_note(today(), Note { done: true, ..note("b", "Готово") });
        let s = fx.scene();
        // одна зона, основная — время без подписи; дата, неделя, одно открытое дело, ближайшее событие
        let t = texts(&s.shapes);
        assert!(t.contains(&"12:00:00".to_string()), "{t:?}");
        assert!(!has_text(&s.shapes, "Москва"));
        assert!(has_text(&s.shapes, "нед. 49") && has_text(&s.shapes, "дел: 1") && has_text(&s.shapes, "Созвон с командой"));
        assert!(has_text(&s.shapes, &crate::calendar::short_date(today(), false)));
        assert!(s.hits.is_empty(), "за капсулу её перетаскивают");
        // невыполненное со вчера тоже в счёте дел
        fx.add_note(today() - chrono::Duration::days(1), note("y", "Вчерашнее"));
        assert!(has_text(&fx.scene().shapes, "дел: 2"));
        // все зоны — с подписями; 12-часовой формат; таймер идёт
        fx.cfg.compact.display = "all".into();
        fx.cfg.format.hour12 = true;
        fx.cfg.compact.show_seconds = false;
        fx.cfg.pomodoro.enabled = true;
        fx.pomo = crate::pomodoro::State { phase: Phase::Long, running: true, started_at: fx.now_ms, duration: 15 * 60_000, ..Default::default() };
        let s = fx.scene();
        assert!(has_text(&s.shapes, "Москва") && has_text(&s.shapes, "12:00 PM") && has_text(&s.shapes, "Длинный перерыв 15:00"));
        // фокус идёт; ближайших событий нет — части нет
        fx.pomo.phase = Phase::Work;
        fx.snap.notes.clear();
        fx.m3 = M3::build("#3F51B5", true);
        let s = fx.scene();
        assert!(has_text(&s.shapes, "Фокус 15:00") && !has_text(&s.shapes, "Созвон"));
        fx.pomo.running = false;
        fx.pomo.accumulated = 10_000;
        assert!(has_text(&fx.scene().shapes, "Пауза 14:50"));
        // всё лишнее выключено, столбиком
        let cm = &mut fx.cfg.compact;
        (cm.show_date, cm.show_week, cm.show_tasks, cm.show_next_event, cm.vertical, cm.display) = (false, false, false, false, true, "single".into());
        fx.cfg.pomodoro.enabled = false;
        fx.cfg.format.hour12 = false;
        assert_eq!(texts(&fx.scene().shapes), vec!["12:00"]);
        // нет открытых дел — числа дел нет
        fx.cfg.compact.show_tasks = true;
        fx.snap.notes.clear();
        assert_eq!(texts(&fx.scene().shapes), vec!["12:00"]);
        // столбиком с датой — время над датой
        fx.cfg.compact.show_date = true;
        assert_eq!(texts(&fx.scene().shapes), vec!["12:00".to_string(), crate::calendar::short_date(today(), false)]);
    }

    #[test]
    fn free_cards_build_each_card_window() {
        let mut fx = Fx::new();
        fx.cfg.pomodoro.enabled = true;
        fx.cfg.checklist.items = vec![crate::config::ChecklistItem { id: "1".into(), text: "Молоко".into(), done: false }];
        let clocks = fx.card(Card::Clocks);
        assert!(has_text(&clocks.shapes, "Москва") && has_text(&clocks.shapes, "Токио"));
        fx.cfg.view.free_clocks = "list".into();
        assert!(has_text(&fx.card(Card::Clocks).shapes, "Часы"));
        assert!(can(&fx.card(Card::Calendar).hits, &sel(today())));
        fx.cfg.view.cards_calendar = "agenda".into();
        assert!(has_text(&fx.card(Card::Calendar).shapes, "Повестка"));
        assert!(!can(&fx.card(Card::Pomodoro).hits, &Action::Pomodoro(Cmd::Skip)));
        assert!(can(&fx.card(Card::Pomodoro).hits, &Action::Pomodoro(Cmd::Toggle)));
        fx.cfg.view.free_pomodoro = "simple".into();
        assert!(can(&fx.card(Card::Pomodoro).hits, &Action::Pomodoro(Cmd::Plus)));
        assert!(can(&fx.card(Card::Checklist).hits, &Action::ToggleCheck("1".into())));
    }

    #[test]
    fn free_card_badge_expands_and_collapses() {
        let mut fx = Fx::new();
        fx.cfg.badges.clocks.on = true;
        let s = fx.card(Card::Clocks);
        // свёрнут — всё окно один бейдж
        assert_eq!(s.hits.len(), 1);
        assert_eq!(click(&s.hits, (s.size / 2.0).to_pos2()), Some(Action::ExpandBadge(Card::Clocks)));
        fx.expanded.insert(Card::Clocks);
        fx.cfg.card_scale.clocks = 120.0;
        let s = fx.card(Card::Clocks);
        assert_eq!(s.hits[0].1, Action::CollapseBadge(Card::Clocks));
        assert!(can(&s.hits, &Action::CollapseBadge(Card::Clocks)) && has_text(&s.shapes, "Токио"));
    }

    #[test]
    fn long_event_title_in_the_pill_ends_with_ellipsis() {
        assert_eq!(shorten("Созвон", 28), "Созвон");
        let long = "Очень длинное название встречи с партнёрами";
        let cut = shorten(long, 28);
        assert_eq!(cut.chars().count(), 28);
        assert!(cut.ends_with('…'));
        assert_eq!(shorten(&"а".repeat(28), 28), "а".repeat(28), "ровно 28 — без многоточия");
    }
}
