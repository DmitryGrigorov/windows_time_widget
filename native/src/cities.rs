//! Названия городов для часовых поясов: своя подпись → таблица популярных зон → имя из идентификатора IANA.
use crate::cities_data::CITIES;
use crate::i18n::{fill, translate};

/// Имя из идентификатора: «America/New_York» → «New York», «Etc/GMT-2» → «UTC+2» (знак у POSIX инвертирован).
fn from_id(tz: &str) -> String {
    if let Some(rest) = tz.strip_prefix("Etc/GMT") {
        if let Some(n) = rest.strip_prefix('-') {
            if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) {
                return format!("UTC+{n}");
            }
        }
        if let Some(n) = rest.strip_prefix('+') {
            if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) {
                return format!("UTC−{n}");
            }
        }
    }
    if matches!(tz, "Etc/UTC" | "Etc/UCT" | "Etc/GMT" | "Etc/Zulu" | "Etc/Universal" | "Etc/Greenwich") {
        return "UTC".into();
    }
    tz.rsplit('/').next().unwrap_or(tz).replace('_', " ")
}

pub fn city_name(tz: &str, en: bool) -> String {
    let row = CITIES.iter().find(|c| c.0 == tz);
    let name = row.map(|c| if en { c.3 } else { c.1 }).unwrap_or("");
    if name.is_empty() {
        from_id(tz)
    } else {
        name.to_string()
    }
}

/// Имя для карточки: пользовательское → из таблицы → из IANA.
pub fn display_name(tz: &str, label: &str, en: bool) -> String {
    let l = label.trim();
    if l.is_empty() {
        city_name(tz, en)
    } else {
        l.to_string()
    }
}

/// Подпись основных часов. Свой основной пояс — просто город: «местным» это время уже не назвать.
pub fn local_display_name(main_zone: &str, custom_main: bool, label: &str, en: bool) -> String {
    let l = label.trim();
    if !l.is_empty() {
        return l.to_string();
    }
    let city = city_name(main_zone, en);
    if custom_main {
        city
    } else {
        fill(translate("Местное время · {city}", en), &[("city", &city)])
    }
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn names_from_table_and_id() {
        assert_eq!(city_name("Europe/Moscow", false), "Москва");
        assert_eq!(city_name("Europe/Moscow", true), "Moscow");
        assert_eq!(city_name("Asia/Kolkata", true), "Mumbai / Delhi");
        assert_eq!(city_name("America/Argentina/Buenos_Aires", true), "Buenos Aires");
        assert_eq!(city_name("Etc/GMT-2", false), "UTC+2");
        assert_eq!(city_name("Etc/GMT+5", false), "UTC−5");
        assert_eq!(city_name("Etc/UTC", true), "UTC");
    }

    #[test]
    fn custom_label_wins() {
        assert_eq!(display_name("Europe/Moscow", "  Офис ", false), "Офис");
        assert_eq!(local_display_name("Europe/Helsinki", false, "Дом", false), "Дом");
        assert_eq!(local_display_name("Europe/Helsinki", true, "", false), "Хельсинки");
        assert_eq!(local_display_name("Europe/Helsinki", false, "", false), "Местное время · Хельсинки");
        assert_eq!(local_display_name("Europe/Helsinki", false, "", true), "Local time · Helsinki");
    }

    #[test]
    fn posix_offsets_and_odd_etc_names() {
        assert_eq!(from_id("Etc/GMT-2"), "UTC+2");
        assert_eq!(from_id("Etc/GMT+5"), "UTC−5");
        assert_eq!(from_id("Etc/GMT"), "UTC");
        // без числа после знака — не смещение
        assert_ne!(from_id("Etc/GMT-"), "UTC+");
        assert_ne!(from_id("Etc/GMT+x"), "UTC−x");
    }
}
