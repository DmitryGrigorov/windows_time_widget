//! Локализация RU/EN: ключ — сама русская строка, для английского берётся перевод из словаря.
//! Язык глобальный (меняется из настроек), поэтому `t()` можно звать откуда угодно.
//! Основной словарь перенесён из версии на Electron (`i18n_en.rs`, правится руками).
use crate::i18n_en::EN;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static EN_ON: AtomicBool = AtomicBool::new(false);

pub fn set_lang(lang: &str) {
    EN_ON.store(lang == "en", Ordering::Relaxed);
}

pub fn is_en() -> bool {
    EN_ON.load(Ordering::Relaxed)
}

fn dict() -> &'static HashMap<&'static str, &'static str> {
    static D: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    D.get_or_init(|| EN.iter().chain(EXTRA.iter()).copied().collect())
}

/// Перевод на заданный язык (нужен тестам: глобальный язык в них не трогаем).
pub fn translate(key: &str, en: bool) -> String {
    if en {
        dict().get(key).map(|s| s.to_string()).unwrap_or_else(|| key.to_string())
    } else {
        key.to_string()
    }
}

/// Перевод строки. Если перевода нет — возвращается сам ключ.
pub fn t(key: &str) -> String {
    translate(key, is_en())
}

/// Перевод с подстановкой: tv("{n} ч", &[("n", "+3")]).
pub fn tv(key: &str, vars: &[(&str, &str)]) -> String {
    fill(t(key), vars)
}

pub fn fill(mut s: String, vars: &[(&str, &str)]) -> String {
    for (k, v) in vars {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

/// Есть ли у строки английский перевод (проверяется тестом: непереведённых строк интерфейса быть не должно).
pub fn has_translation(key: &str) -> bool {
    dict().contains_key(key)
}

/// Строки, которых не было в версии на Electron.
const EXTRA: &[(&str, &str)] = &[
    ("Показать / скрыть виджет", "Show / hide widget"),
    ("Автозапуск с Windows", "Start with Windows"),
    ("Мировое время", "World Clock"),
    ("Ряд", "Row"),
    ("Выделять главные часы", "Emphasize the main clock"),
    ("Первые часы крупнее и на цветной подложке", "The first clock is larger and on a coloured background"),
    ("Виджет возвращён на экран", "The widget is back on screen"),
    ("Первая карточка виджета; от неё считается разница во времени", "The first card of the widget; time differences are counted from it"),
    ("Показывать основные часы", "Show the main clock"),
    ("Подпись", "Label"),
    ("Своё имя", "Custom name"),
    ("Как в системе ({zone})", "Same as system ({zone})"),
    ("Свой пояс вместо системного", "Your own time zone instead of the system one"),
    ("Найти город или пояс…", "Find a city or time zone…"),
    ("Города", "Cities"),
    ("Дополнительные часы под основными", "Extra clocks below the main one"),
    ("Вниз", "Down"),
    ("Вверх", "Up"),
    ("Добавить город: начните вводить название…", "Add a city: start typing its name…"),
    ("Цвет Material You", "Material You colour"),
    ("Из одного цвета строится вся палитра виджета", "The whole widget palette is built from one colour"),
    ("Любой шрифт, установленный в Windows", "Any font installed in Windows"),
    ("Нет совпадений", "No matches"),
    ("Шрифт «{f}» не установлен — используется Segoe UI", "The font “{f}” is not installed — Segoe UI is used"),
    ("Подписи", "Labels"),
    ("Токио", "Tokyo"),
    ("Внутренние отступы (padding)", "Inner padding"),
    ("Расстояние между карточками (gap)", "Gap between cards"),
    ("Скругление углов (border-radius)", "Corner radius"),
    ("Окно виджета", "Widget window"),
    ("Виджет нельзя случайно сдвинуть; клики и правая кнопка работают", "The widget cannot be moved by accident; clicks and the right button still work"),
    ("Единственный режим, в котором виджет становится прозрачным", "The only mode in which the widget turns see-through"),
    ("Когда виджет тусклый", "When the widget is dim"),
    ("Пока курсор в стороне", "While the cursor is away"),
    ("Под курсором", "Under the cursor"),
    ("Непрозрачность в тусклом состоянии", "Opacity when dim"),
    ("Открыть папку с настройками", "Open the settings folder"),
    ("Да, сбросить", "Yes, reset"),
    ("Настройки сброшены", "Settings have been reset"),
    ("Справа от часов", "To the right of the clock"),
    ("Масштаб карточки", "Card scale"),
    ("Масштаб карточек", "Cards scale"),
    ("В этом состоянии виджет скрыт — включается во вкладке «Система»", "The widget is hidden in this state — switch it on in the System tab"),
    ("Показывать на рабочем столе", "Show on the desktop"),
    ("Показывать поверх приложений", "Show over apps"),
    ("Внизу виджета и каждой отдельной карточки есть ручка. Выключите, чтобы тянуть за любое место, кроме кнопок", "There is a handle at the bottom of the widget and of every separate card. Switch it off to drag by any place except buttons"),
    ("Список дел под календарём", "Task list under the calendar"),
    ("Дела выбранного дня под сеткой месяца", "Tasks of the selected day under the month grid"),
    ("Профиль, звуки, отдельное окно и статистика — на вкладке «Pomodoro»", "Profile, sounds, separate window and statistics are on the Pomodoro tab"),
    ("Таймер", "Timer"),
    ("Где показывать таймер", "Where to show the timer"),
    ("В режиме «Отдельные карточки» таймер всегда своей карточкой", "In the Separate cards layout the timer is always a card of its own"),
    ("В виджете", "In the widget"),
    ("Отдельное окно", "Separate window"),
    ("Звуки", "Sounds"),
    ("Звуки создаются на компьютере, без файлов и сети", "Sounds are made on the computer, without files or network"),
    ("Сигнал в конце этапа", "Signal at the end of a phase"),
    ("Гонг", "Gong"),
    ("Системный", "System"),
    ("Проверить", "Test"),
    ("Играет, пока идёт таймер", "Plays while the timer runs"),
    ("Только во время фокуса", "Only during focus"),
    ("На перерывах фон молчит", "Silent during breaks"),
    ("Минуты чистого фокуса по дням, без пауз", "Minutes of pure focus per day, without pauses"),
    ("Удалить всю историю сессий фокуса? Это нельзя отменить.", "Delete the whole focus session history? This cannot be undone."),
    ("Вид карточек", "Cards view"),
    ("Не беспокоить — до {t}", "Do not disturb — until {t}"),
    ("Карточки поверх всех окон", "Cards above all windows"),
    ("Отмеченные всегда сверху, остальные — на уровне окна виджета (например, на рабочем столе). «Призрак» действует на каждую", "The checked ones always stay on top, the rest keep the widget window level (for example, on the desktop). Ghost mode applies to each of them"),
    ("Показывать праздники и переносы", "Show holidays and moved days off"),
    ("Сокращённые дни", "Shortened days"),
    ("Не удалось загрузить переносы: {e}. Показаны только постоянные праздники", "Could not load the moved days: {e}. Only fixed holidays are shown"),
    ("неожиданный ответ сервиса", "unexpected answer from the service"),
    ("Вид на рабочем столе и поверх приложений", "Look on the desktop and over apps"),
    ("Где показывать виджет", "Where to show the widget"),
    ("Открыт рабочий стол — виджет лежит на нём. Активно окно программы — виджет поверх окон, в своём режиме и со своим видом", "The desktop is open: the widget lies on it. A program window is active: the widget is over the windows, in its own mode and with its own look"),
    ("Режим поверх приложений", "Mode over apps"),
    ("Сейчас не на экране — изменения увидите, когда виджет перейдёт в это состояние", "Not on screen now — you will see the changes when the widget switches to this state"),
    ("Выключено — цвет из темы", "Off — the colour comes from the theme"),
    ("Своя непрозрачность фона карточек", "Own card background opacity"),
    ("Выключено — как в теме", "Off — as in the theme"),
    ("Мини-бейдж — время, дата и номер недели. Блоки и расположение часов к нему не относятся", "The mini badge shows the time, date and week number. Blocks and the clock layout do not apply to it"),
    ("Мини-бейдж столбиком", "Mini badge in a column"),
    ("Вернуть клики", "Bring clicks back"),
    ("Призрак + клики сквозь", "Ghost + click-through"),
    ("Пока включены, виджет всегда прозрачный, как тусклый «Призрак». Зажмите клавишу из «Горячих клавиш» (Ctrl по умолчанию) — виджет вернётся. Выключить — значком в правом нижнем углу виджета или из меню значка в трее", "While it is on, the widget stays see-through like a dim Ghost. Hold the key chosen in Hotkeys (Ctrl by default) to bring it back. Turn it off with the icon in the widget's bottom-right corner or from the tray icon menu"),
    ("Вернуть виджет при «кликах сквозь»", "Bring the widget back during click-through"),
    ("Пока клавиша зажата, виджет не прозрачный и ловит мышь", "While the key is held, the widget is opaque and takes the mouse"),
    ("Правый Ctrl", "Right Ctrl"),
    ("Правый Alt", "Right Alt"),
    ("Настройки не сохраняются: нет доступа к файлу {p}", "Settings are not being saved: no access to {p}"),
    ("Задачи не сохраняются: нет доступа к файлу {p}", "Tasks are not being saved: no access to {p}"),
    ("Задача удалена", "Task deleted"),
    ("Допишите, что нужно сделать", "Add what needs to be done"),
    ("Ещё напоминаний: {n}", "More reminders: {n}"),
    ("Этот календарь уже добавлен", "This calendar is already added"),
    ("Пункт удалён", "Item deleted"),
    ("Удалено пунктов: {n}", "Items deleted: {n}"),
    ("Окончание должно быть позже начала", "End must be later than start"),
    ("Отменить", "Undo"),
    ("Всё сделано", "All done"),
    ("Календарь сейчас бейджем — видно в раскрытой карточке", "The calendar is a badge now — visible in the expanded card"),
    ("Часы сейчас бейджем — видно в раскрытой карточке", "The clock is a badge now — visible in the expanded card"),
    ("Заметно, когда часов несколько", "Noticeable when there are several clocks"),
    ("Насколько плотно подкрашены карточки и панель под ними", "How densely the cards and the panel under them are tinted"),
    ("Общая подложка", "Common backing"),
    ("Прозрачная", "Transparent"),
    ("Панель под карточками основного виджета. Прозрачная — между карточками видно то, что за виджетом; размытие Windows делает только на всё окно, поэтому карточки тогда тоже без размытия", "The panel under the cards of the main widget. Transparent: what is behind the widget shows between the cards; Windows blurs only a whole window, so the cards lose the blur too"),
    ("Подкраска всей панели под карточками; 0 % — без подкраски", "Tint of the whole panel under the cards; 0 % means no tint"),
    ("Сетка заметна, когда кроме главных часов есть ещё хотя бы двое: главные занимают всю ширину, остальные идут по колонкам", "The grid shows when there are at least two clocks besides the main one: the main clock takes the full width, the rest go in columns"),
    ("Работают в любой программе. Нажмите на поле и затем нужное сочетание; × — сбросить", "Work in any program. Click a field, then press the shortcut; × clears it"),
    ("Праздники, перенесённые выходные и сокращённые дни в сетке месяца. Данные — с isdayoff.ru и Nager.Date, раз в неделю", "Holidays, moved days off and shortened days in the month grid. Data from isdayoff.ru and Nager.Date, weekly"),
    ("Страны", "Countries"),
    ("Страны не выбраны — праздников в сетке не будет", "No countries chosen — the grid shows no holidays"),
    ("{c}: у сервиса нет данных об этой стране. Нажмите, чтобы убрать", "{c}: the service has no data for this country. Click to remove"),
    ("Убрать: {c}", "Remove: {c}"),
    ("Свернуть список ▴", "Collapse the list ▴"),
    ("Добавить страны ▾", "Add countries ▾"),
    ("Поиск страны", "Search for a country"),
    ("Выбрать все", "Select all"),
    ("Выбрать найденные ({n})", "Select found ({n})"),
    ("Очистить всё", "Clear all"),
    (" · с переносами", " · with moved days"),
    (" · нет данных", " · no data"),
    ("Россия, Беларусь, Казахстан и Узбекистан — с переносами и сокращёнными днями (isdayoff.ru). Другие страны — только праздники, названия по-английски (Nager.Date). Праздники всех выбранных стран показываются вместе", "Russia, Belarus, Kazakhstan and Uzbekistan include moved days off and shortened days (isdayoff.ru). Other countries have holidays only, named in English (Nager.Date). Holidays of all chosen countries are shown together"),
    ("Нажмите клавишу или сочетание…", "Press a key or a shortcut…"),
    ("Нажмите, чтобы записать сочетание", "Click to record a shortcut"),
    ("Esc — отмена", "Esc cancels"),
    ("Буквы, цифры и стрелки — только вместе с Ctrl, Alt или Shift. Esc — отмена", "Letters, digits and arrows need Ctrl, Alt or Shift. Esc cancels"),
    ("Следующий режим виджета", "Next widget mode"),
    ("Быстрая задача", "Quick task"),
    ("Pomodoro: старт / пауза", "Pomodoro: start / pause"),
    ("Сочетание занято другой программой или записано неверно", "The shortcut is taken by another program or written incorrectly"),
    ("Проверка…", "Checking…"),
    ("Не удалось проверить: {e}", "Could not check: {e}"),
    ("У вас последняя версия", "You have the latest version"),
    ("Проверять новую версию", "Check for a new version"),
    ("Только уведомление: программа ничего не скачивает и не устанавливает сама", "Notification only: the program downloads and installs nothing by itself"),
    ("Открыть страницу выпусков", "Open the releases page"),
    ("Отдельные карточки", "Separate cards"),
    ("Каждая карточка — своё окно: перетащите её мышью куда нужно", "Each card is its own window: drag it with the mouse wherever you need"),
    ("Углы общей подложки", "Corners of the common backing"),
    ("Их рисует Windows вместе с размытием, поэтому вариантов три, а не произвольный радиус", "Windows draws them together with the blur, so there are three options rather than a free radius"),
    ("Прямые", "Square"),
    ("Малые", "Small"),
    ("Обычные", "Regular"),
    ("Непрозрачность общей подложки", "Opacity of the common backing"),
    ("Подкраска всей стеклянной панели под карточками; 0 % — чистое стекло", "Tint of the whole glass panel under the cards; 0 % — plain glass"),
    ("Бейджи", "Badges"),
    ("Вертикальные", "Vertical"),
    ("Карточки в ряд", "Cards in a row"),
    ("Список пуст", "The list is empty"),
    ("Самый маленький вид карточки: по клику раскрывается, кружок в углу сворачивает обратно", "The smallest view of a card: a click expands it, the circle in the corner collapses it back"),
    ("Город", "City"),
    ("Задачи и события в виджете", "Tasks and events in the widget"),
    ("Хранятся на этом компьютере в notes.json", "Stored on this computer in notes.json"),
    ("Внешние календари", "External calendars"),
    ("Google, Outlook, Яндекс, iCloud — по секретной ссылке .ics", "Google, Outlook, Yandex, iCloud — via a secret .ics link"),
    ("Подключение по .ics работает только для чтения: виджет регулярно подтягивает расписание из ваших календарей, но создавать, менять и удалять события из виджета нельзя", "An .ics connection is read-only: the widget regularly pulls the schedule from your calendars, but events can't be created, edited or deleted from the widget"),
    ("Как получить ссылку .ics?", "How to get an .ics link?"),
    ("Google Календарь", "Google Calendar"),
    ("Outlook (веб / Microsoft 365)", "Outlook (web / Microsoft 365)"),
    ("Apple iCloud", "Apple iCloud"),
    ("Открыть {s}", "Open {s}"),
    ("Копировать шаги", "Copy the steps"),
    ("Шаги скопированы", "Steps copied"),
    ("Откройте **Настройки** (шестерёнка вверху справа).", "Open **Settings** (the gear at the top right)."),
    ("Слева, в разделе **Настройки моих календарей**, выберите нужный календарь.", "On the left, under **Settings for my calendars**, choose the calendar."),
    ("Откройте раздел **Интеграция календаря**.", "Open **Integrate calendar**."),
    ("Скопируйте **Секретный адрес в формате iCal**. Публичный адрес не берите: он открывает календарь всем.", "Copy the **Secret address in iCal format**. Don't take the public address: it opens the calendar to everyone."),
    ("Наведите курсор на календарь в левом меню и нажмите **шестерёнку** (Настройки).", "Hover over the calendar in the left menu and click the **gear** (Settings)."),
    ("Откройте вкладку **Экспорт**.", "Open the **Export** tab."),
    ("Скопируйте ссылку в формате **iCal** (.ics).", "Copy the link in **iCal** format (.ics)."),
    ("Откройте **Настройки** (шестерёнка) → **Календарь** → **Общие календари**.", "Open **Settings** (the gear) → **Calendar** → **Shared calendars**."),
    ("В блоке **Опубликовать календарь** выберите календарь и права **Просмотр всех сведений**, нажмите **Опубликовать**.", "Under **Publish a calendar**, choose the calendar and **Can view all details**, then click **Publish**."),
    ("Скопируйте ссылку **ICS**.", "Copy the **ICS** link."),
    ("Откройте **iCloud.com/calendar**.", "Open **iCloud.com/calendar**."),
    ("Нажмите значок **трансляции** (радиоволны) справа от нужного календаря.", "Click the **share** icon (radio waves) next to the calendar."),
    ("Включите **Публичный календарь** и скопируйте ссылку.", "Turn on **Public Calendar** and copy the link."),
    ("Ссылку **webcal://** можно вставить как есть — виджет сам заменит начало на **https://**.", "A **webcal://** link can be pasted as is — the widget replaces the start with **https://** itself."),
    ("Как получить двустороннюю синхронизацию (CRUD)?", "How to get two-way sync (CRUD)?"),
    ("Формат **.ics** — односторонний: календарь отдаёт файл с событиями, а принимать изменения обратно по этой ссылке не умеет.", "The **.ics** format is one-way: the calendar hands out a file of events and can't take changes back through that link."),
    ("Чтобы создавать, менять и удалять события, нужен другой способ подключения:", "To create, edit and delete events you need another kind of connection:"),
    ("1. **CalDAV** — есть у Яндекса, iCloud и Nextcloud. Нужны адрес сервера, логин и **пароль приложения**.", "1. **CalDAV** — offered by Yandex, iCloud and Nextcloud. It needs the server address, a login and an **app password**."),
    ("2. **OAuth 2.0 и REST API** — Google Calendar API и Microsoft Graph. Нужен вход в аккаунт и разрешение на запись событий (**calendar.events** у Google, **Calendars.ReadWrite** у Microsoft).", "2. **OAuth 2.0 and REST API** — Google Calendar API and Microsoft Graph. It needs signing in to the account and permission to write events (**calendar.events** for Google, **Calendars.ReadWrite** for Microsoft)."),
    ("В виджете сейчас внешние календари только читаются: CalDAV и Google / Microsoft API пока не поддерживаются. Задачи и события, которые можно создавать и менять, — во встроенном планировщике (раздел **Мой планировщик** выше); они хранятся на этом компьютере.", "For now the widget only reads external calendars: CalDAV and the Google / Microsoft APIs are not supported yet. Tasks and events you can create and edit live in the built-in planner (**My planner** above); they are stored on this computer."),
    ("Ошибка: {e}", "Error: {e}"),
    ("Событий: {n} · обновлено {t}", "Events: {n} · updated {t}"),
    ("Ещё не загружался", "Not loaded yet"),
    ("Календарей пока нет", "No calendars yet"),
    ("Секретная ссылка на календарь (.ics, https://…)", "Secret calendar link (.ics, https://…)"),
    ("Добавить календарь", "Add calendar"),
    ("Синхронизировать сейчас", "Sync now"),
    ("Нужна ссылка, которая начинается с https:// или webcal://", "The link must start with https:// or webcal://"),
    ("Обновлять каждые, минут", "Update every, minutes"),
    ("Напоминания", "Reminders"),
    ("Звук", "Sound"),
    ("Напоминать о событиях", "Remind about events"),
    ("Карточка в углу экрана поверх всех окон", "A card in the screen corner above all windows"),
    ("Заранее, минут", "Minutes in advance"),
    ("0 — не напоминать заранее", "0 — no advance reminder"),
    ("В момент начала", "At the start"),
    ("Началось", "Started"),
    ("Через {n} мин", "In {n} min"),
    ("Напоминание", "Reminder"),
    ("Отложить на 5 мин", "Snooze 5 min"),
    ("Таймер Pomodoro в виджете", "Pomodoro timer in the widget"),
    ("Профиль", "Profile"),
    ("Показывать таймер, когда он не запущен", "Show the timer when it is not running"),
    ("Звук в конце фазы", "Sound at the end of a phase"),
    ("нед. {n}", "wk {n}"),
    ("дел: {n}", "tasks: {n}"),
    ("Календарь и дела", "Calendar and tasks"),
    ("Повестка на", "Agenda for"),
    ("Неделю", "A week"),
    ("Распознано: {x}", "Recognised: {x}"),
    ("Изменить", "Edit"),
    ("Подключиться · {s}", "Join · {s}"),
    ("Время", "Time"),
    ("Повтор", "Repeat"),
    ("Теги через пробел", "Tags separated by spaces"),
    ("Описание, ссылка на встречу", "Description, meeting link"),
    ("через {n} дн.", "in {n} d"),
    ("{n} дн. назад", "{n} d ago"),
];

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    /// Русские строковые литералы файла (до блока тестов, без комментариев).
    fn russian_literals(src: &str) -> Vec<String> {
        let code = src.split("#[cfg(test)]").next().unwrap_or(src);
        let mut out = vec![];
        for line in code.lines() {
            let line = line.trim_start();
            if line.starts_with("//") {
                continue;
            }
            let chars: Vec<char> = line.chars().collect();
            let mut i = 0;
            while i < chars.len() {
                // комментарий в конце строки кода
                if chars[i] == '/' && chars.get(i + 1) == Some(&'/') {
                    break;
                }
                if chars[i] == '"' {
                    let mut s = String::new();
                    i += 1;
                    while i < chars.len() && chars[i] != '"' {
                        if chars[i] == '\\' && i + 1 < chars.len() {
                            i += 1;
                        }
                        s.push(chars[i]);
                        i += 1;
                    }
                    if s.chars().any(|c| ('а'..='я').contains(&c) || ('А'..='Я').contains(&c) || c == 'ё') {
                        out.push(s);
                    }
                }
                i += 1;
            }
        }
        out
    }

    /// То же, что `npm run check-i18n` у версии на Electron: у каждой русской строки интерфейса есть перевод.
    #[test]
    fn every_interface_string_is_translated() {
        let sources = [
            ("settings.rs", include_str!("settings.rs")),
            ("menu.rs", include_str!("menu.rs")),
            ("card_menu.rs", include_str!("card_menu.rs")),
            ("production.rs", include_str!("production.rs")),
            ("platform.rs", include_str!("platform.rs")),
            ("view.rs", include_str!("view.rs")),
            ("app.rs", include_str!("app.rs")),
            ("presets.rs", include_str!("presets.rs")),
            ("timecore.rs", include_str!("timecore.rs")),
            ("cities.rs", include_str!("cities.rs")),
            ("taskswin.rs", include_str!("taskswin.rs")),
            ("view_cards.rs", include_str!("view_cards.rs")),
            ("notifywin.rs", include_str!("notifywin.rs")),
            ("pomodoro.rs", include_str!("pomodoro.rs")),
            ("view_cal.rs", include_str!("view_cal.rs")),
            ("agenda.rs", include_str!("agenda.rs")),
        ];
        // сокращения дней недели и месяцев переводятся своими таблицами
        let skip = ["пн", "вт", "ср", "чт", "пт", "сб", "вс", "янв.", "февр.", "мар.", "апр.", "мая", "июн.", "июл.", "авг.", "сент.", "окт.", "нояб.", "дек."];
        let missing = untranslated(&sources, &skip);
        assert!(missing.is_empty(), "нет перевода:\n{}", missing.join("\n"));
    }

    fn untranslated(sources: &[(&str, &str)], skip: &[&str]) -> Vec<String> {
        let mut missing = vec![];
        for (file, src) in sources {
            for s in russian_literals(src) {
                if !skip.contains(&s.as_str()) && !has_translation(&s) {
                    missing.push(format!("{file}: {s}"));
                }
            }
        }
        missing
    }

    #[test]
    fn missing_translation_is_reported() {
        let src = "let a = tr(\"Сегодня\"); let b = tr(\"Строка без перевода у теста\");";
        assert_eq!(untranslated(&[("x.rs", src)], &[]), vec!["x.rs: Строка без перевода у теста".to_string()]);
        assert!(untranslated(&[("x.rs", src)], &["Строка без перевода у теста"]).is_empty());
    }

    #[test]
    fn russian_is_the_default_language() {
        set_lang("ru");
        assert!(!EN_ON.load(Ordering::Relaxed));
    }

    #[test]
    fn translate_and_fill() {
        assert_eq!(translate("Сегодня", true), "Today");
        assert_eq!(translate("Сегодня", false), "Сегодня");
        assert_eq!(translate("Строка без перевода", true), "Строка без перевода");
        assert_eq!(fill("Версия {v}".into(), &[("v", "2.0")]), "Версия 2.0");
    }
}
