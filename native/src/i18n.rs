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
    ("Планировщик", "Planner"),
    ("Назад", "Back"),
    ("Вперёд", "Forward"),
    ("Windows Time Widget — Планировщик и настройки", "Windows Time Widget — Planner and settings"),
    ("Сравнить время", "Compare times"),
    ("Включить светлую тему", "Switch to light theme"),
    ("Включить тёмную тему", "Switch to dark theme"),
    ("Открыть доску", "Open board"),
    ("Время сравнения", "Compare time"),
    ("Предыдущий день", "Previous day"),
    ("Следующий день", "Next day"),
    ("Рабочее время", "Working time"),
    ("Смена рабочего пояса не переносит встречи.", "Changing the work time zone does not reschedule meetings."),
    ("Ничего не найдено. Попробуйте другое название или код пояса.", "No results. Try a different name or time zone ID."),
    ("В списке", "Already added"),
    ("Оставьте поле пустым, чтобы вернуть название города.", "Leave blank to restore the original city name."),
    ("Переименовать", "Rename"),
    ("Сделать рабочим", "Set as work zone"),
    ("Мои города", "My cities"),
    ("+ Добавить город", "+ Add city"),
    ("Удалено", "Removed"),
    ("Добавьте город, чтобы сравнить время.", "Add a city to compare times."),
    ("Выберите время на любой шкале", "Select a time on any timeline"),
    ("День", "Day"),
    ("Ночь", "Night"),
    ("Настройки недоступны. Повторите загрузку в настройках.", "Configuration unavailable. Retry loading in Settings."),
    ("Статус", "Status"),
    ("Изменить задачу в фокусе", "Edit focused task"),
    ("Время серии меняется в редакторе", "Edit the series time in the form"),
    ("Пояс редактора отличается от рабочего. Измените время в форме.", "The editor uses a different time zone. Adjust the time in the form."),
    ("Сначала сохраните или отмените открытый черновик.", "Save or cancel the open draft first."),
    ("В этом интервале уже есть другое дело", "Another item overlaps this time slot"),
    ("Потяните блок для переноса или его край для изменения времени", "Drag the block to move it or drag an edge to resize it"),
    ("Ссылка на встречу", "Meeting link"),
    ("Место или переговорная", "Location or room"),
    ("Участники и место", "Participants and location"),
    ("Имена или адреса участников", "Participant names or email addresses"),
    ("Участники сохранены только в карточке. Приглашения не отправляются.", "Participants are saved locally. No invitations will be sent."),
    ("Описание", "Description"),
    ("Изменения затронут всю серию. Дата и время начала указаны по Windows.", "Changes apply to the whole series. Start date and time use Windows local time."),
    ("Создание", "New item"),
    ("Редактирование", "Edit item"),
    ("Укажите дату в формате ГГГГ-ММ-ДД", "Enter a date as YYYY-MM-DD"),
    ("Укажите ссылку с https:// или http://", "Enter a link starting with https:// or http://"),
    ("Задача изменилась. Откройте её заново.", "This task has changed. Open it again."),
    ("Закрыть редактор", "Close editor"),
    ("Шкала дня", "Day timeline"),
    ("Создать…", "New…"),
    ("Редактор", "Editor"),
    ("Время изменено", "Time changed"),
    ("Щёлкните по времени окончания или потяните край выделения", "Click the end time or drag the edge of the selection"),
    ("Выделите время мышью или щёлкните по началу и концу", "Drag to select a time range or click the start and end times"),
    ("Расписание", "Schedule"),
    ("Дела дня", "Day agenda"),
    ("Созвон с @Петей завтра 15:00 45 мин по Берлину !high — повестка", "Call with @Pete tomorrow 15:00 45 min in Berlin !high — agenda"),
    ("Бэклог", "Backlog"),
    ("Экспорт .ics", "Export .ics"),
    ("Время Windows", "Windows time"),
    ("В календаре", "Scheduled"),
    ("В работе", "In progress"),
    ("Готово", "Done"),
    ("Календарь и задачи", "Calendar & tasks"),
    ("Доска", "Board"),
    ("Часовые пояса", "Time zones"),
    ("Другой пояс…", "More zones…"),
    ("Рабочий пояс", "Work zone"),
    ("Рабочий день", "Workday"),
    ("Обед", "Lunch"),
    ("с", "from"),
    ("до", "to"),
    ("Выберите час для сравнения на выбранную дату. Изменение пояса не переносит встречи.", "Compare a time on the selected date. Switching zones keeps meetings at the same instant."),
    ("Нажмите на город в результатах поиска, чтобы выбрать рабочий пояс.", "Choose a city in the search results to set the work zone."),
    ("Добавить на виджет", "Add to widget"),
    ("Выбрать", "Select"),
    ("Время пропущено при переводе часов", "Time skipped by DST"),
    ("ч", "h"),
    ("мин", "min"),
    ("Свободно", "Free"),
    ("Открыть папку", "Open folder"),
    ("Проверьте время встречи", "Check meeting time"),
    ("Сохранено", "Saved"),
    ("Ошибка экспорта", "Export failed"),
    ("Нет подходящего свободного интервала. Выберите другой день или укажите время.", "No available slot. Choose another day or enter a start time."),
    ("Неоднозначное или пропущенное время при переводе часов. Укажите другое время.", "Ambiguous or skipped time during a clock change. Choose another time."),
    ("Новые задачи без даты попадают в бэклог. Повторы показаны за выбранный день.", "Undated tasks go to backlog. Recurring tasks show the selected day."),
    ("Нет задач", "No tasks"),
    ("Встреча", "Meeting"),
    ("Вернуть", "Restore"),
    ("Добавлено", "Added"),
    ("Отменено", "Undone"),
    ("Ближайшие", "Upcoming"),
    ("Задачи", "Tasks"),
    ("Задачи на сегодня", "Today’s tasks"),
    ("На сегодня задач нет — добавьте их в календаре", "No tasks for today — add them in the calendar"),
    ("Добавить задачу (Enter)", "Add task (Enter)"),
    ("Введите время от 00:00 до 23:59", "Enter a time from 00:00 to 23:59"),
    ("Локальные задачи видны только здесь. Напоминания о них выключены.", "Local tasks are only shown here. Reminders for them are off."),
    ("Показать / скрыть виджет", "Show / hide widget"),
    ("Автозапуск с Windows", "Start with Windows"),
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
    ("Виджет бледнеет, чтобы не заслонять то, что под ним", "The widget fades so it doesn't cover what is under it"),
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
    ("Ручка находится снизу у виджета и сверху у отдельных карточек. Выключите опцию, чтобы тянуть за любое место, кроме кнопок", "The handle is at the bottom of the widget and at the top of separate cards. Turn this off to drag anywhere except on buttons."),
    ("Две колонки", "Split View"),
    ("Не удалось изменить автозапуск. {e}", "Could not change startup settings. {e}"),
    ("Не удалось прочитать config.json. Настройки и чек-лист защищены от перезаписи.", "Could not read config.json. Settings and checklist are protected from being overwritten."),
    ("Загрузить настройки повторно", "Reload settings"),
    ("Не удалось прочитать notes.json. Запись задач приостановлена, исходный файл сохранён.", "Could not read notes.json. Task saving is paused. The original file is unchanged."),
    ("Загрузить задачи повторно", "Reload tasks"),
    ("Чек-лист недоступен. Повторите загрузку в настройках.", "Checklist unavailable. Reload settings to try again."),
    ("Ответ не содержит корректного календаря iCalendar", "The response is not a valid iCalendar feed"),
    ("Только в этот день", "This occurrence only"),
    ("Удалить повторяющуюся задачу?", "Delete recurring task?"),
    ("+ Задача", "+ Task"),
    ("Список дел под календарём", "Task list under the calendar"),
    ("Дела выбранного дня под сеткой месяца", "Tasks of the selected day under the month grid"),
    ("Профиль, звуки, отдельное окно и статистика — на вкладке «Pomodoro»", "Profile, sounds, separate window and statistics are on the Pomodoro tab"),
    ("Таймер", "Timer"),
    ("Где показывать таймер", "Where to show the timer"),
    ("В режиме «Отдельные карточки» таймер всегда своей карточкой", "In the Separate cards layout the timer is always a card of its own"),
    ("В виджете", "In the widget"),
    ("Отдельное окно", "Separate window"),
    ("Звуки", "Sounds"),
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
    ("Панель под карточками основного виджета. «Прозрачная» убирает и размытие под карточками", "The panel under the main widget's cards. Transparent also removes the blur under the cards"),
    ("Подкраска всей панели под карточками; 0 % — без подкраски", "Tint of the whole panel under the cards; 0 % means no tint"),
    ("Сетка заметна, когда кроме главных часов есть ещё хотя бы двое: главные занимают всю ширину, остальные идут по колонкам", "The grid shows when there are at least two clocks besides the main one: the main clock takes the full width, the rest go in columns"),
    ("Работают в любой программе. Нажмите на поле и затем нужное сочетание; × — сбросить", "Work in any program. Click a field, then press the shortcut; × clears it"),
    ("Праздники, перенесённые выходные и сокращённые дни в сетке месяца", "Holidays, moved days off and shortened days in the month grid"),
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
    ("Россия, Беларусь, Казахстан и Узбекистан — с переносами и сокращёнными днями. Другие страны — только праздники, названия по-английски. Праздники всех выбранных стран показываются вместе", "Russia, Belarus, Kazakhstan and Uzbekistan come with moved days off and shortened days. Other countries have holidays only, named in English. Holidays of all chosen countries are shown together"),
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
    ("Через минуту после запуска и затем каждые шесть часов", "One minute after startup and then every six hours"),
    ("Устанавливать автоматически", "Install automatically"),
    ("Новая версия запустится при следующем открытии виджета", "The new version will run next time you open the widget"),
    ("Версия {v} установлена. Перезапустите виджет", "Version {v} installed. Restart the widget"),
    ("Открыть страницу выпусков", "Open the releases page"),
    ("Отдельные карточки", "Separate cards"),
    ("Каждая карточка — своё окно: перетащите её мышью куда нужно", "Each card is its own window: drag it with the mouse wherever you need"),
    ("Углы общей подложки", "Corners of the common backing"),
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
    ("Хранятся на этом компьютере", "Stored on this computer"),
    ("Внешние календари", "External calendars"),
    ("Google, Outlook, Яндекс, iCloud — по секретной ссылке .ics", "Google, Outlook, Yandex, iCloud — via a secret .ics link"),
    ("Внешние календари только читаются: события в них из виджета не создать и не изменить. Свои задачи и события — в «Моём планировщике»", "External calendars are read-only: you can't create or change their events from the widget. Your own tasks and events go in “My planner”"),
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
            ("planner_ui.rs", include_str!("taskswin/planner_ui.rs")),
            ("zones.rs", include_str!("taskswin/zones.rs")),
            ("navigation.rs", include_str!("navigation.rs")),
            ("editor.rs", include_str!("taskswin/editor.rs")),
            ("timeline.rs", include_str!("taskswin/timeline.rs")),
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
