//! Шрифты Windows: список семейств из реестра и загрузка нужного семейства в egui.
//! egui не умеет выбирать толщину внутри семейства, поэтому для виджета регистрируются
//! отдельные семейства «w300»…«w800» — каждое указывает на ближайшее начертание.
use egui::{FontData, FontDefinitions, FontFamily};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

const KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts";

pub const WEIGHTS: [u32; 6] = [300, 400, 500, 600, 700, 800];

#[derive(Clone, Debug)]
struct Face {
    family: String,
    weight: u32,
    italic: bool,
    file: PathBuf,
}

fn fonts_dir() -> PathBuf {
    fonts_dir_in(std::env::var_os("WINDIR"))
}

fn fonts_dir_in(windir: Option<std::ffi::OsString>) -> PathBuf {
    windir.map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("Fonts")
}

const STYLES: &[(&str, u32)] = &[
    (" ExtraLight", 200),
    (" Thin", 100),
    (" Semilight", 350),
    (" SemiLight", 350),
    (" Light", 300),
    (" Regular", 400),
    (" Medium", 500),
    (" Semibold", 600),
    (" SemiBold", 600),
    (" Demibold", 600),
    (" ExtraBold", 800),
    (" Bold", 700),
    (" Black", 900),
    (" Heavy", 900),
];

/// "Segoe UI Semibold Italic (TrueType)" -> ("Segoe UI", 600, italic)
fn parse_name(raw: &str) -> Vec<(String, u32, bool)> {
    let base = raw.split(" (").next().unwrap_or(raw);
    base.split(" & ")
        .filter_map(|part| {
            let mut s = part.trim().to_string();
            let mut weight = 400;
            let mut italic = false;
            loop {
                let before = s.len();
                for suf in [" Italic", " Oblique"] {
                    if let Some(x) = s.strip_suffix(suf) {
                        s = x.to_string();
                        italic = true;
                    }
                }
                for (suf, w) in STYLES {
                    if let Some(x) = s.strip_suffix(suf) {
                        s = x.to_string();
                        if weight == 400 {
                            weight = *w;
                        }
                    }
                }
                for suf in [" Condensed", " Narrow"] {
                    if let Some(x) = s.strip_suffix(suf) {
                        s = x.to_string();
                    }
                }
                if s.len() == before {
                    break;
                }
            }
            (!s.is_empty() && !s.starts_with('@')).then_some((s, weight, italic))
        })
        .collect()
}

fn faces() -> &'static Vec<Face> {
    static F: std::sync::OnceLock<Vec<Face>> = std::sync::OnceLock::new();
    F.get_or_init(|| {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        use winreg::RegKey;
        // шрифты для всех (HKLM) и установленные только для пользователя (HKCU, полный путь к файлу)
        let entries = [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER]
            .into_iter()
            .filter_map(|root| RegKey::predef(root).open_subkey(KEY).ok())
            .flat_map(|key| key.enum_values().flatten().map(|(name, value)| (name, value.to_string())).collect::<Vec<_>>());
        faces_from(entries, &fonts_dir())
    })
}

/// Записи реестра (название, файл) → начертания. Файл без пути — в папке шрифтов Windows; не TrueType/OpenType
/// (растровые .fon) egui не прочитает — пропускаются.
fn faces_from(entries: impl Iterator<Item = (String, String)>, dir: &std::path::Path) -> Vec<Face> {
    let mut out = Vec::new();
    for (name, file) in entries {
        let file = file.trim_matches('"');
        let path = if file.contains('\\') { PathBuf::from(file) } else { dir.join(file) };
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if !matches!(ext.as_str(), "ttf" | "otf" | "ttc") {
            continue;
        }
        for (family, weight, italic) in parse_name(&name) {
            out.push(Face { family, weight, italic, file: path.clone() });
        }
    }
    out
}

/// Семейства шрифтов Windows для выбора в настройках.
pub fn system_families() -> Vec<String> {
    faces().iter().map(|f| f.family.clone()).collect::<BTreeSet<_>>().into_iter().collect()
}

/// Файл ближайшего по толщине прямого (не курсивного) начертания семейства.
fn face_file(family: &str, weight: u32) -> Option<PathBuf> {
    nearest(faces(), family, weight)
}

fn nearest(faces: &[Face], family: &str, weight: u32) -> Option<PathBuf> {
    // при равенстве расстояний берём более жирное: 500 → 600 у Segoe UI выглядит ближе к Medium
    faces
        .iter()
        .filter(|f| f.family.eq_ignore_ascii_case(family) && !f.italic)
        .min_by_key(|f| ((f.weight as i32 - weight as i32).abs(), if f.weight >= weight { 0 } else { 1 }))
        .map(|f| f.file.clone())
}

fn load(path: &PathBuf, cache: &mut BTreeMap<PathBuf, String>, defs: &mut FontDefinitions) -> Option<String> {
    if let Some(name) = cache.get(path) {
        return Some(name.clone());
    }
    let bytes = std::fs::read(path).ok()?;
    let name = format!("file:{}", path.display());
    defs.font_data.insert(name.clone(), Arc::new(FontData::from_owned(bytes)));
    cache.insert(path.clone(), name.clone());
    Some(name)
}

/// Имя семейства egui для толщины виджета.
pub fn weight_family(weight: u32) -> FontFamily {
    let w = WEIGHTS.iter().min_by_key(|x| (**x as i32 - weight as i32).abs()).copied().unwrap_or(400);
    FontFamily::Name(format!("w{w}").into())
}

/// Семейство для значков (Segoe Fluent Icons / MDL2 Assets).
pub fn icons() -> FontFamily {
    FontFamily::Name("icons".into())
}

/// Полужирный шрифт интерфейса настроек.
pub fn ui_bold() -> FontFamily {
    FontFamily::Name("ui-bold".into())
}

/// Собирает шрифты: интерфейс на Segoe UI, виджет — выбранное семейство по толщинам,
/// запасные шрифты для ₽, стрелок и прочих символов.
pub fn build(widget_family: &str) -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    let mut cache = BTreeMap::new();
    let ui_regular = face_file("Segoe UI", 400).and_then(|p| load(&p, &mut cache, &mut defs));
    let ui_semibold = face_file("Segoe UI", 600).and_then(|p| load(&p, &mut cache, &mut defs));
    let symbols = ["seguisym.ttf"]
        .iter()
        .filter_map(|f| load(&fonts_dir().join(f), &mut cache, &mut defs))
        .collect::<Vec<_>>();
    let icon_font = ["SegoeIcons.ttf", "segmdl2.ttf"]
        .iter()
        .find_map(|f| load(&fonts_dir().join(f), &mut cache, &mut defs));

    // встроенные шрифты egui, которые есть в этой версии (набор меняется от версии к версии)
    let builtin: Vec<String> = ["Ubuntu-Light", "NotoEmoji-Regular", "emoji-icon-font", "egui-icons"]
        .iter()
        .filter(|n| defs.font_data.contains_key(**n))
        .map(|n| n.to_string())
        .collect();
    let fallback = |first: Option<String>| -> Vec<String> {
        let mut v: Vec<String> = first.into_iter().collect();
        v.extend(ui_regular.clone());
        v.extend(symbols.iter().cloned());
        v.extend(builtin.iter().cloned());
        v.dedup();
        v
    };

    defs.families.insert(FontFamily::Proportional, fallback(ui_regular.clone()));
    defs.families.insert(ui_bold(), fallback(ui_semibold.or(ui_regular.clone())));
    let mut mono = vec![];
    mono.extend(face_file("Consolas", 400).and_then(|p| load(&p, &mut cache, &mut defs)));
    mono.extend(fallback(None));
    defs.families.insert(FontFamily::Monospace, mono);
    defs.families.insert(icons(), icon_font.into_iter().chain(fallback(None)).collect());

    for w in WEIGHTS {
        let own = face_file(widget_family, w).or_else(|| face_file("Segoe UI", w));
        let first = own.and_then(|p| load(&p, &mut cache, &mut defs));
        defs.families.insert(weight_family(w), fallback(first));
    }
    defs
}

/// Есть ли семейство в системе.
pub fn has_family(name: &str) -> bool {
    faces().iter().any(|f| f.family.eq_ignore_ascii_case(name))
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    #[test]
    fn registry_names() {
        assert_eq!(parse_name("Segoe UI Semibold Italic (TrueType)"), [("Segoe UI".to_string(), 600, true)]);
        assert_eq!(parse_name("Segoe UI (TrueType)"), [("Segoe UI".to_string(), 400, false)]);
        assert_eq!(parse_name("Arial Narrow Bold Oblique"), [("Arial".to_string(), 700, true)]);
        // в .ttc несколько семейств через « & »
        assert_eq!(parse_name("Cambria & Cambria Math (TrueType)"), [("Cambria".to_string(), 400, false), ("Cambria Math".to_string(), 400, false)]);
        // первая найденная толщина главнее: «Light Condensed Bold» не бывает, но порядок предсказуем
        assert_eq!(parse_name("Bahnschrift Light Condensed")[0], ("Bahnschrift".to_string(), 300, false));
        // вертикальные (@) и пустые имена — не семейства
        assert!(parse_name("@MS Gothic (TrueType)").is_empty());
        assert!(parse_name(" (TrueType)").is_empty());
    }

    #[test]
    fn faces_from_registry_entries() {
        let dir = std::path::Path::new(r"C:\Fonts");
        let entries = [
            ("Segoe UI (TrueType)", "segoeui.ttf"),
            ("Segoe UI Bold (TrueType)", "\"segoeuib.ttf\""),
            ("My Font (OpenType)", r"C:\Users\u\AppData\Local\Microsoft\Windows\Fonts\my.OTF"),
            ("Courier 10,12,15", "COURE.FON"),
            ("Без расширения", "noext"),
        ]
        .map(|(a, b)| (a.to_string(), b.to_string()));
        let f = faces_from(entries.into_iter(), dir);
        assert_eq!(f.len(), 3, "растровые и без расширения пропускаются");
        assert_eq!(f[0].file, dir.join("segoeui.ttf"));
        assert_eq!(f[1].file, dir.join("segoeuib.ttf"), "кавычки снимаются");
        assert_eq!(f[2].file, PathBuf::from(r"C:\Users\u\AppData\Local\Microsoft\Windows\Fonts\my.OTF"), "полный путь — как есть");
        assert_eq!((f[1].family.as_str(), f[1].weight), ("Segoe UI", 700));
    }

    #[test]
    fn nearest_weight() {
        let face = |w: u32, italic: bool| Face { family: "F".into(), weight: w, italic, file: PathBuf::from(format!("{w}{italic}")) };
        let list = [face(300, false), face(400, false), face(600, false), face(700, true)];
        let pick = |w| nearest(&list, "f", w).unwrap().display().to_string();
        assert_eq!(pick(400), "400false");
        assert_eq!(pick(500), "600false", "при равенстве — более жирное");
        assert_eq!(pick(700), "600false", "курсив не берётся");
        assert_eq!(pick(100), "300false");
        assert_eq!(nearest(&list, "Другой", 400), None);
    }

    #[test]
    fn family_names() {
        assert_eq!(weight_family(450), FontFamily::Name("w400".into()));
        assert_eq!(weight_family(1000), FontFamily::Name("w800".into()));
        assert_eq!(weight_family(0), FontFamily::Name("w300".into()));
        assert_eq!(icons(), FontFamily::Name("icons".into()));
        assert_eq!(ui_bold(), FontFamily::Name("ui-bold".into()));
        assert!(fonts_dir().ends_with("Fonts"));
    }

    /// Шрифты этой Windows (реестр и папка Fonts только читаются).
    #[test]
    fn system_fonts_are_loaded() {
        let families = system_families();
        assert!(families.iter().any(|f| f == "Segoe UI"), "Segoe UI есть в любой Windows 10/11");
        assert!(families.windows(2).all(|w| w[0] < w[1]), "по алфавиту без повторов");
        assert!(has_family("segoe ui"));
        assert!(!has_family("Нет Такого Шрифта"));
        let defs = build("Нет Такого Шрифта");
        for w in WEIGHTS {
            let list = &defs.families[&weight_family(w)];
            assert!(list[0].starts_with("file:"), "неизвестное семейство заменяется на Segoe UI");
        }
        assert!(defs.families[&icons()][0].to_lowercase().contains("icons") || defs.families[&icons()][0].to_lowercase().contains("mdl2"));
        assert!(defs.families[&FontFamily::Monospace][0].to_lowercase().contains("consola"));
        let prop = &defs.families[&FontFamily::Proportional];
        assert!(prop.windows(2).all(|w| w[0] != w[1]), "без повторов подряд");
        // один файл загружается один раз
        let mut cache = BTreeMap::new();
        let mut d = FontDefinitions::default();
        let path = face_file("Segoe UI", 400).unwrap();
        let a = load(&path, &mut cache, &mut d).unwrap();
        let n = d.font_data.len();
        assert_eq!(load(&path, &mut cache, &mut d), Some(a));
        assert_eq!(d.font_data.len(), n);
        assert_eq!(load(&PathBuf::from(r"C:\нет\такого.ttf"), &mut cache, &mut d), None);
    }

    #[test]
    fn two_weight_words_keep_the_last_one() {
        // «Semibold Light»: снаружи — Light, он и считается начертанием
        assert_eq!(parse_name("Demo Semibold Light (TrueType)"), vec![("Demo".to_string(), 300, false)]);
    }

    #[test]
    fn fonts_folder_without_windir() {
        assert_eq!(fonts_dir_in(None), PathBuf::from(r"C:\Windows\Fonts"));
        assert_eq!(fonts_dir_in(Some("D:\\Win".into())), PathBuf::from(r"D:\Win\Fonts"));
    }
}
