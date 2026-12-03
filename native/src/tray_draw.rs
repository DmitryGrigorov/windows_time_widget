//! Значок трея — листок календаря с сегодняшним числом. Рамка и кольца — коралловые, без заливки шапки
//! (просьба пользователя 01.12), число — по центру листка цветом текста панели задач (белое на тёмной, тёмное на светлой).
//! Фигуры рисуются здесь со сглаживанием по расстоянию до края; цифры даёт `text_mask` (GDI, `platform`).

const ACCENT: [u8; 3] = [0xE8, 0x48, 0x4F];

/// Расстояние от точки до скруглённого прямоугольника: < 0 — внутри.
fn rrect_dist(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let qx = (px - cx).abs() - (w / 2.0 - r);
    let qy = (py - cy).abs() - (h / 2.0 - r);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

fn coverage(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// Наложить цвет с покрытием `a` (0..1) на пиксель RGBA (без предумножения).
fn blend(px: &mut [u8], rgb: [u8; 3], a: f32) {
    if a <= 0.0 {
        return;
    }
    let da = px[3] as f32 / 255.0;
    let oa = a + da * (1.0 - a);
    for i in 0..3 {
        let c = (rgb[i] as f32 * a + px[i] as f32 * da * (1.0 - a)) / oa;
        px[i] = c.round() as u8;
    }
    px[3] = (oa * 255.0).round() as u8;
}

/// Геометрия листка для размера `size`: (x, y, w, h, радиус, высота шапки) — в тех же долях, что у Electron.
pub fn page(size: u32) -> (f32, f32, f32, f32, f32, f32) {
    let s = size as f32 / 32.0;
    (2.5 * s, 4.5 * s, size as f32 - 5.0 * s, size as f32 - 6.5 * s, 5.0 * s, 7.0 * s)
}

/// Значок `size`×`size` RGBA. `mask` — покрытие цифр (0..255) построчно, `size`×`size`, или пусто.
pub fn draw(size: u32, light_taskbar: bool, mask: &[u8]) -> Vec<u8> {
    let fg: [u8; 3] = if light_taskbar { [0x1B, 0x1B, 0x1F] } else { [0xFF, 0xFF, 0xFF] };
    let s = size as f32 / 32.0;
    let (x, y, w, h, r, _) = page(size);
    let line = (2.2 * s).max(1.0);
    let rings = [x + w * 0.3, x + w * 0.7];
    let mut out = vec![0u8; (size * size * 4) as usize];
    for py in 0..size {
        for px in 0..size {
            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
            let i = ((py * size + px) * 4) as usize;
            let p = &mut out[i..i + 4];
            let d = rrect_dist(fx, fy, x, y, w, h, r);
            // контур листка
            blend(p, ACCENT, coverage(d.abs() - line / 2.0));
            // кольца сверху
            for cx in rings {
                blend(p, ACCENT, coverage(rrect_dist(fx, fy, cx - 1.3 * s, 1.5 * s, 2.6 * s, 6.0 * s, 1.3 * s)));
            }
            // число
            if let Some(m) = mask.get((py * size + px) as usize) {
                blend(p, fg, *m as f32 / 255.0);
            }
        }
    }
    out
}

/// Размер шрифта числа (px): двузначное чуть мельче, чтобы поместилось.
pub fn digit_px(size: u32, day: u32) -> f32 {
    let s = size as f32 / 32.0;
    if day >= 10 { 15.5 * s } else { 17.0 * s }
}

/// Иконка приложения — красный календарь (окна, панель задач, файл .exe): белый листок с красной шапкой и
/// красной рамкой, тёмно-красные кольца, по центру крупная чёрная «7» (`digit` — её покрытие, size×size).
/// Фон прозрачный. Нужна только генератору `write_app_icon`: готовые файлы лежат в `assets`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn app_icon(size: u32, digit: &[u8]) -> Vec<u8> {
    const RED: [u8; 3] = [0xE5, 0x39, 0x35];
    const RING: [u8; 3] = [0x8E, 0x16, 0x1B];
    const WHITE: [u8; 3] = [0xFF, 0xFF, 0xFF];
    const INK: [u8; 3] = [0x1B, 0x1B, 0x1F];
    let (bx, by, bw, bh, br, band) = app_page(size);
    let k = size as f32 / 256.0;
    let line = (8.0 * k).max(1.0);
    let mut out = vec![0u8; (size * size * 4) as usize];
    for py in 0..size {
        for px in 0..size {
            let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
            let i = ((py * size + px) * 4) as usize;
            let p = &mut out[i..i + 4];
            let d = rrect_dist(fx, fy, bx, by, bw, bh, br);
            blend(p, WHITE, coverage(d));
            // красная шапка — верх листка
            blend(p, RED, coverage(d) * (by + band - fy + 0.5).clamp(0.0, 1.0));
            // красная рамка: листок не теряется на белом фоне
            blend(p, RED, coverage(d.abs() - line / 2.0) * coverage(d - line / 2.0).max(0.0));
            if let Some(m) = digit.get((py * size + px) as usize) {
                blend(p, INK, *m as f32 / 255.0);
            }
            // кольца поверх шапки
            for cx in [bx + bw * 0.3, bx + bw * 0.7] {
                blend(p, RING, coverage(rrect_dist(fx, fy, cx - 11.0 * k, 12.0 * k, 22.0 * k, 50.0 * k, 11.0 * k)));
            }
        }
    }
    out
}

/// Листок иконки приложения: (x, y, ширина, высота, радиус, высота шапки).
#[cfg_attr(not(test), allow(dead_code))]
pub fn app_page(size: u32) -> (f32, f32, f32, f32, f32, f32) {
    let k = size as f32 / 256.0;
    (20.0 * k, 34.0 * k, 216.0 * k, 202.0 * k, 34.0 * k, 58.0 * k)
}

/// ICO из PNG-картинок (так Windows хранит иконки начиная с Vista): `images` — (размер, PNG).
#[cfg_attr(not(test), allow(dead_code))]
pub fn ico(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0, 0, 1, 0];
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (size, png) in images {
        let s = if *size >= 256 { 0 } else { *size as u8 };
        out.extend_from_slice(&[s, s, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in images {
        out.extend_from_slice(png);
    }
    out
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    fn at(img: &[u8], size: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * size + x) * 4) as usize;
        [img[i], img[i + 1], img[i + 2], img[i + 3]]
    }

    #[test]
    fn coral_outline_and_rings_without_a_filled_header() {
        let img = draw(32, false, &[]);
        assert_eq!(img.len(), 32 * 32 * 4);
        // углы — прозрачные
        assert_eq!(at(&img, 32, 0, 31)[3], 0);
        // шапки нет: под верхним краем листка пусто
        assert_eq!(at(&img, 32, 16, 9)[3], 0);
        // середина листка без числа — прозрачная
        assert_eq!(at(&img, 32, 16, 20)[3], 0);
        // контур слева и снизу и кольца — коралловые
        for (x, y) in [(2, 20), (16, 30), (9, 3)] {
            let p = at(&img, 32, x, y);
            assert!(p[3] > 150 && p[0] > 200 && p[1] < 120, "({x},{y}) {p:?}");
        }
    }

    #[test]
    fn digits_are_drawn_from_the_mask() {
        let mut mask = vec![0u8; 32 * 32];
        mask[20 * 32 + 16] = 255;
        let img = draw(32, false, &mask);
        assert_eq!(at(&img, 32, 16, 20), [255, 255, 255, 255]);
        assert!(digit_px(32, 7) > digit_px(32, 17));
        assert_eq!(page(16).2, 16.0 - 2.5, "доли те же при любом размере");
    }

    #[test]
    fn app_icon_is_a_red_calendar_on_transparent_background() {
        let mut digit = vec![0u8; 256 * 256];
        digit[150 * 256 + 128] = 255;
        let img = app_icon(256, &digit);
        assert_eq!(at(&img, 256, 2, 250)[3], 0, "фон прозрачный");
        let band = at(&img, 256, 128, 70);
        assert!(band[0] > 200 && band[1] < 80 && band[3] == 255, "красная шапка {band:?}");
        assert_eq!(at(&img, 256, 60, 200), [255, 255, 255, 255], "белая страница");
        let edge = at(&img, 256, 22, 150);
        assert!(edge[0] > 200 && edge[1] < 90, "красная рамка {edge:?}");
        assert_eq!(at(&img, 256, 128, 150), [0x1B, 0x1B, 0x1F, 255], "число чёрное");
        let ico = ico(&[(16, vec![1, 2, 3]), (256, vec![4, 5])]);
        assert_eq!(&ico[..6], &[0, 0, 1, 0, 2, 0]);
        assert_eq!(ico[6 + 16], 0, "256 записывается как 0");
        assert_eq!(u32::from_le_bytes(ico[18..22].try_into().unwrap()), 38, "данные первой картинки — после заголовков");
        assert_eq!(ico.len(), 38 + 5);
    }

    /// Иконка приложения рисуется целиком (PNG и ICO всех размеров) — во временную папку.
    /// Перерисовать `assets/icon.png` и `assets/icon.ico`: `WCW_WRITE_ICON=1 cargo test write_app_icon`.
    #[test]
    fn write_app_icon() {
        let png = |size: u32| {
            // «7» по центру белой части листка, крупно; рисует Windows (GDI)
            let (x, y, w, h, _, band) = app_page(size);
            let rect = [x as i32, (y + band) as i32, (x + w) as i32, (y + h) as i32];
            let digit = crate::platform::text_mask(size, "7", (h - band) * 0.82, rect);
            let mut buf = std::io::Cursor::new(vec![]);
            image::RgbaImage::from_raw(size, size, app_icon(size, &digit)).unwrap().write_to(&mut buf, image::ImageFormat::Png).unwrap();
            buf.into_inner()
        };
        let dir = if std::env::var_os("WCW_WRITE_ICON").is_some() { std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets") } else { crate::config::test_dir("app-icon") };
        std::fs::write(dir.join("icon.png"), png(256)).unwrap();
        let sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256];
        std::fs::write(dir.join("icon.ico"), ico(&sizes.map(|s| (s, png(s))))).unwrap();
        let img = image::open(dir.join("icon.png")).unwrap().into_rgba8();
        assert_eq!(img.dimensions(), (256, 256));
        // «7» нарисована: в белой части листка есть тёмные точки
        assert!(img.pixels().filter(|p| p.0 == [0x1B, 0x1B, 0x1F, 255]).count() > 500);
        let ico_bytes = std::fs::read(dir.join("icon.ico")).unwrap();
        assert_eq!(u16::from_le_bytes([ico_bytes[4], ico_bytes[5]]), sizes.len() as u16);
    }

    #[test]
    fn short_digit_mask_draws_the_page_without_a_number() {
        // маска числа не нарисовалась (нет памяти GDI) — листок всё равно рисуется, без сбоя
        let full = draw(32, false, &[]);
        assert_eq!(full.len(), 32 * 32 * 4);
        assert!(full.chunks(4).any(|p| p[3] > 0));
    }

    #[test]
    fn app_icon_without_digit_mask_still_draws() {
        let img = app_icon(32, &[]);
        assert_eq!(img.len(), 32 * 32 * 4);
        assert!(img.chunks(4).any(|p| p[3] > 0));
    }
}
