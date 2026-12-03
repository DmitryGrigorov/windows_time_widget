# World Clock Widget — заметки для Claude

Десктопный виджет мирового времени для Windows 10/11 в стиле Material Design 3 (Material You).
Пользователь общается по-русски; интерфейс двуязычный (RU/EN). Подробное описание возможностей — в [README.md](README.md).

## Две версии в одном репозитории

- **`src/` — версия на Electron (1.x)**: рабочая, стоит у пользователя. Всё ниже в этом файле — про неё.
- **`native/` — переписывание на Rust + egui (2.0.0-alpha), начато 30.11.2026** по решению пользователя: цель —
  избавиться от встроенного Chromium и Electron. Читать первым: `RUST_PROMPT.md` (стек, архитектура, «грабли», способ
  проверки — промпт пользователя) и раздел «Этап 8» в `PLAN.md` (порядок переноса, что сделано). Образец архитектуры —
  соседний проект пользователя `E:\works\widget_currencies`. Команды (из папки `native`): `cargo build` (без
  предупреждений), `cargo test`, `cargo build --release`; таблицы переводов и городов — `node scripts/gen-tables.mjs`
  (берёт их из `src/`, руками `i18n_en.rs` и `cities_data.rs` не править). Перед сборкой остановить запущенный
  `world-clock-widget.exe`. Тестовый запуск — с отдельным `%APPDATA%`, чтобы не трогать настройки пользователя.
  Тесты вёрстки и дизайн при переносе не переносятся — только проверки поведения.

  Устройство `native/src`: `main.rs` (окно), `app.rs` (состояние, кадр, трей, меню, сохранение), `view.rs` +
  `view_cal.rs` (сцена виджета из блоков: часы, мини-бейдж, Pomodoro, сетка, повестка, дела дня; клики — `Action`),
  `settings.rs` / `taskswin.rs` / `notifywin.rs` (окна настроек, задач, напоминаний — immediate viewport),
  логика с тестами: `timecore`, `cities`, `config`, `tasks`, `agenda`, `taskparse`, `calendar`, `pomodoro`, `reminders`,
  `ics`, `calsync`, `presets`, `theme`, `contexts` (два состояния «рабочий стол / поверх приложений»,
  авто-переключение по активному окну; виджет рисуется по `App.eff` — настройкам текущего состояния), `hotkeys` (глобальные сочетания, `RegisterHotKey` в своём потоке), `update`
  (уведомление о новой версии, ничего не скачивает), `i18n` (+ тест «у каждой русской строки есть перевод» — новые строки в `EXTRA`).
  Ловушки, на которые уже наступили: `with_visible(true)` у корневого окна делает окно пустым на экране; снимок
  `PrintWindow` этого не показывает — проверять снимком настоящего экрана (`CopyFromScreen`); срезы строк по байтам
  (`s[..n]`) на не-ASCII тексте — паника, использовать `get(..n)`; недокументированную `SetWindowCompositionAttribute`
  брать через `GetProcAddress` (в библиотеке импорта её нет).
  Меню правого клика — `menu.rs` (`build` / `apply` / `is_menu_id`): клик приходит общим обработчиком событий меню
  (`platform.rs`), и он пропускает только идентификаторы с префиксами из `menu::PREFIXES` (`m:`, `v:`, `s:`, `r:`) —
  новый префикс без записи туда молча не работает (так было с «Видом карточки», «Масштабом» и «Сбросить» до 0.0.1).
  Проверка всего пути вживую: `WCW_TEST_MENU_AFTER=<сек>` открывает то же меню, пункт выбирается клавиатурой.
  Дочерние окна (настройки, задачи, напоминание, карточки) открывать только через `app::show_child`: если Windows не дала
  создать окно или OpenGL-контекст (игра, сброс драйвера), egui паникует «the user callback was never called» — она
  ловится, окно пробует через секунду (поэтому `panic = "unwind"`). Прочие паники хук в `main.rs` пишет в `crash.log`
  (там же ошибки eframe/winit и причина выхода), программа перезапускается сама (≤5 раз подряд). Проверка:
  `WCW_TEST_SKIP_VIEWPORT=<n>`, `WCW_TEST_PANIC_AFTER=<сек>` (только debug).
  Живой функциональный тест мышью: `scripts/live-test.ps1 [-Config <config.json>] [-Only widget|free]` (debug-сборка,
  ~1,5 мин, двигает настоящий курсор) — «Призрак», раскрытие бейджей, значок «клики сквозь» и Ctrl на основном виджете
  и отдельных карточках. Программа по `WCW_TEST_STATE=<файл>` пишет своё состояние и области кнопок в экранных px
  (`<файл>.cards` — для карточек). Файлы настроек — без BOM (загрузка BOM теперь терпит, битый файл → `config.json.bad`).
  Окна карточек ищутся по заголовку (`platform::find_window`) — у другой копии программы заголовки те же.
  Выпуски: нумерация начата заново с 0.0.0 (01.12.2026), история `main` сведена в один коммит.

## Стек

- **Electron 41** (main + preload + 7 страниц-рендереров), **electron-vite 6** (Vite 8), **electron-builder 26**.
- **React 19 + TypeScript 7 + MUI v6** (`@mui/material@^6` закреплён намеренно — в задании был v5/v6; v9 не ставить без запроса).
- Цвета M3: `@material/material-color-utilities` (`SchemeTonalSpot`), шрифты офлайн из `@fontsource/*`.
- **koffi** (FFI) — единственная runtime-зависимость: `SetWindowPos(HWND_BOTTOM)` для режима «на рабочем столе».
  Всё остальное — в `devDependencies`, потому что рендерер бандлится Vite (так установщик меньше).

## Команды

| Команда | Что делает |
|---|---|
| `npm run dev` | разработка с hot reload |
| `npm start` | собрать и запустить (`electron-vite preview`) |
| `npm run typecheck` | `tsc --noEmit` — запускать после каждой правки |
| `npm run check-i18n` | у каждой строки `tr('…')` есть английский перевод (должно быть `missing: 0`) |
| `npm run icon` | перегенерировать иконки (`scripts/make-icon.mjs`, без зависимостей) |
| `npm run dist` | иконки + сборка + NSIS-установщик и portable в `release\` |

### Сборка .exe — известные проблемы

- Цель **portable** иногда зависает или ждёт «output file is locked» (файл занят запущенной portable-копией или антивирусом).
  Надёжный путь — собирать по очереди с таймаутом:
  ```
  npx electron-vite build
  npx electron-builder --win nsis
  npx electron-builder --win portable --prepackaged release/win-unpacked
  ```
  Перед сборкой удалить `release/*.7z` (остатки прерванной сборки).
- Сборка не подписана — SmartScreen предупреждает при первом запуске.

### Установка у пользователя

- Пользователь ставит виджет установщиком: `%LOCALAPPDATA%\Programs\World Clock Widget\World Clock Widget.exe`;
  иногда запускает и portable из `release\`.
- Приложение single-instance: пока запущена старая копия (установленная или portable), новая не стартует.
- Обновление: закрыть процессы `World Clock Widget` / `WorldClockWidget-*` → `"release\World Clock Widget Setup 1.1.5.exe" /S` → запустить exe.
  **Закрывать запущенную копию пользователя и переустанавливать — только с его согласия.**

## Архитектура

```
src/shared/      общий код main + окон (импортировать относительными путями — см. ниже)
  config.ts      AppConfig, DEFAULT_CONFIG, mergeConfig/normalizeConfig (+ миграции), effectiveMode/modePatch/isCompact, isDnd,
                 currentContext/lookOf/withContextLook (вид «рабочий стол / поверх приложений»), тип window.api
  events.ts      повестка: EventsSnapshot, itemsForDay, agendaDays, nextEvent, countdown, findMeetingLink, isoWeek, NotifyCard
  ics.ts         разбор .ics (TZID IANA/Windows, RRULE, EXDATE, RECURRENCE-ID) → ExtEvent[]
  production.ts  isdayoff-коды → праздники/переносы/сокращённые дни; названия праздников RU/BY/KZ/UZ
  i18n.ts        tr(), setLang(), locale(), plural(); i18n-en.ts — словарь EN
src/main/        main-процесс
  index.ts       окна (widget, settings, calendar), IPC, applyConfig, trayActions, compactMenu, snapshot()/broadcastEvents()
  calendar-sync.ts  загрузка .ics-подписок и isdayoff, calendar-cache.json, периодическая синхронизация
  reminders.ts   напоминания каждые 20 с, «Отложить», DND
  popups.ts      flyout у трея (прячется на blur), окно «Быстрое событие», окно карточек-напоминаний
  system-integration.ts  SystemUsesLightTheme (тема панели задач), глобальные горячие клавиши (globalShortcut)
  config-store.ts / notes-store.ts   config.json и notes.json в userData (атомарная запись, debounce)
  tray.ts        меню трея, подсказка (≤127 символов), значок; compactZoneItems()/modeItems() — общие пункты
  autostart.ts   setLoginItemSettings, флаг --hidden, PORTABLE_EXECUTABLE_FILE
  win32.ts       koffi → SetWindowPos; fonts.ts — системные шрифты из реестра
  debug-capture.ts  только dev: PNG-снимки окон/режимов и дерево меню (см. «Проверка»)
src/preload/index.ts   contextBridge → window.api (sandbox: true)
src/renderer/          страницы: widget, settings, calendar, flyout, quick, notify (.html + src/<page>/main.tsx)
  src/lib/       time.ts, cities.ts, compact.ts, calendar.ts (useEvents, quickAddNote), theme.ts, pageTheme.tsx, useConfig.ts
  src/widget/    WorldClock (часы), CompactClock (мини-бейдж), DetailView (режимы 2–4), CalendarBlocks (сетка, повестка, день), trayIcon (canvas)
  src/settings/  main.tsx (navigation rail, переключатель RU/EN) + tabs/: Clocks, Theme, Fonts, System, Top, Calendar, Notify
  src/calendar/  окно календаря: сетка + задачи/события дня
```

Pomodoro: источник истины — `PomodoroEngine` в main (`pomodoro-engine.ts`, `pomodoro.json`); окна шлют команды
`window.api.pomodoro(cmd, task)` и получают `pomodoro:changed`. Остаток считается по отметкам времени (`shared/pomodoro.ts`),
а не тиками. Звуки (Web Audio, `lib/audio.ts`) и значок трея с кольцом играет/рисует окно виджета — оно существует всегда.
Отдельное окно — `pomo-window.ts` + страница `pomo`; IPC `widget:drag` / `widget:interactive` / `widget:resize` различают окна по отправителю.
Встроенный режим: карточка в `DetailView`, сегмент в `CompactClock`, `FocusButton` в `AgendaRow` (через `PomodoroContext`).
Проверка движка на реальном времени: `WCW_POMO_TEST=1 WCW_CAPTURE=<папка> npx electron-vite preview` (≈70 с, строки `[pomo-test]` в консоли).

Авто-переключение (`view.autoSwitch`): `auto-switch.ts` опрашивает активное окно (`win32.getForeground`, koffi), пишет
`view.autoState` = `desktop`/`app` в конфиг; `effectiveMode`/`effectiveLevel` учитывают его (app → `view.appMode` поверх окон,
desktop → `view.mode` на `window.level`). Окна своего процесса, панель задач и Alt+Tab состояние не меняют.
При `layout.cardStyle = 'combined'` общую подложку рисует `DetailView` (у `WorldClock` проп `bare`).

Режим `cards` (5-й): `widget/Cards.tsx` — ряд карточек (часы списком, календарь `view.cardsCalendar`, простой Pomodoro,
чек-лист `cfg.checklist.items`, видимость — `view.showClocks/showCalendar/showChecklist`, `pomodoro.visible`).
Окно настроек: вкладка «Главная» (`tabs/HomeTab.tsx`, быстрая настройка плитками: раскладка, блоки, уровень окна, тема) —
номер `HOME` последний в `TABS` (номера вкладок используют `openSettings(n)` и `LOOK_TAB`, новые — только в конец), но в списке
слева она первая (`GROUPS`); вкладку N в тестах открывать как `[role=tab][data-tab="N"]`. Все `Section` (settings/ui.tsx)
сворачиваются: значок + название, состояние в `localStorage` (`wcw.section.<название>`), `defaultOpen` у первой важной секции
вкладки; «Развернуть/Свернуть все» — контекст `SectionsSignal`. Новой секции задавать `icon`.
Режим `free` (6-й, «Отдельные карточки»): основной виджет прячется, каждая видимая карточка (`cardVisible`) — своё окно
(`main/card-windows.ts`, страница `card.html#kind=…`, `renderer/src/card/main.tsx`). Перетаскивание ручное (`widget:drag`,
порог 4 px, не с кнопок/полей), позиция — `cardWindows[kind].x/y`; IPC `widget:resize` / `card:menu` / `widget:menu`
различают окна карточек по отправителю. Что на экране, решает `syncVisibility(cfg)` в index.ts (`hiddenByUser` — «Скрыть виджет»).
Два состояния виджета (`contexts.desktop` / `contexts.app`, вкладка настроек 8 «Вид», `LookTab.tsx`): `currentContext(cfg)` —
при авто-переключении по `view.autoState`, без него `app` = уровень `top`. У каждого: `enabled` (main прячет окна,
`syncVisibility`; «Показать виджет» в трее включает состояние обратно), `seedColor` ('' — из темы), `bgOpacity`
(-1 — из темы), `opacity`, `scale` (CSS `zoom` на `#root` окна виджета — `webContents.setZoomFactor` общий для всего origin).
Цвет/подложку подставляет `withContextLook` в `widget/main.tsx`. Быстрые настройки правого клика — `windowItems()` в
`card-menu.ts` (подменю «Окно и вид» у карточек и мини-бейджа; правый клик по свободному месту — `widget:menu`).
Меню ⋯ и правый клик по блокам — **нативное** меню из main (`card-menu.ts`, IPC `card:menu`): MUI-меню обрезалось бы краем
окна, подогнанного под контент. Простой Pomodoro шлёт команды `focus`/`break`/`plus`/`minus` (готовят фазу на паузе, меняют `duration`).

Режимы детализации: `view.mode` (обычный уровень и рабочий стол) и `view.topMode` (уровень «Поверх всех»; `same` — как обычно).
Текущий режим — `effectiveMode(cfg)`; сменить именно его — `modePatch(cfg, mode)`. `isCompact` = режим `pill`.
События: окна получают `EventsSnapshot` (notes + внешние события + особые дни) через `events:get` / `events:changed`.
Значок трея с числом рисует окно виджета (`trayIcon.ts`) и шлёт PNG в main (`tray:icon`).

Поток данных: окно → `window.api.updateConfig(patch)` → main мёржит и нормализует, пишет `config.json`,
применяет побочные эффекты (уровень окна, click-through, автозапуск, позиция) → рассылает `config:changed` во все окна.
Окно настроек использует `useOptimisticConfig` (локальное состояние сразу, broadcast игнорируется, пока есть неподтверждённые изменения).

## Важные решения и подводные камни

- **Время** считается только через `Intl.DateTimeFormat({ timeZone })` (`lib/time.ts`), без таблиц смещений.
  Локальная зона у пользователя — `Etc/GMT-2` (знак POSIX инвертирован, показывается как «UTC+2»).
- **Мини-бейдж** (режим `pill`, настройки в `compact`): свой список зон `compact.zones` (`timeZone: 'local'` = системная зона),
  `display: single|all`, `activeId`, `showDate`, `showNextEvent`.
  Окно всегда `setIgnoreMouseEvents(true, { forward: true })`; мышь ловит только ручка (IPC `widget:interactive`),
  перетаскивание ручное (IPC `widget:drag`, позиция по `screen.getCursorScreenPoint()`), не через `-webkit-app-region`.
  У мини-часов и большого виджета разные сохранённые позиции (`window.compactX/Y` и `window.x/y`).
- **Большой виджет**: окно подгоняется под контент (ResizeObserver → `widget:resize`). Перетаскивание **ручное**
  (`lib/useWindowDrag.ts` → IPC `widget:drag`), как у карточек и мини-бейджа: системная drag-область
  (`-webkit-app-region: drag`) перехватывает правую кнопку и показывает системное меню окна вместо меню виджета — не возвращать.
  `window.locked` — только «закрепить позицию» (клики и ПКМ работают); «клики сквозь виджет» — отдельное `window.clickThrough`
  (у мини-бейджа своё `compact.clickThrough`, по умолчанию включено). «Вернуть виджет на экран» — `rescueWidget()` в index.ts
  (IPC `widget:reset-position`): показывает, включает состояние, снимает закрепление и «клики сквозь», центрирует.
  «Призрак»: `window.ghostWhen` = `away` (тусклый, пока курсор в стороне) или `hover`; расчёт — `ghostOpacity()` там же.
  Шрифт задавайте явно (`fontFamily: fontStack(...)`): в прозрачных окнах нет CssBaseline, иначе текст будет с засечками.
- **Задачи** (`Note`): `time/endTime/description/priority(1–3)/tags/repeat/doneOn`. Повторяющаяся задача хранится один раз
  на дате начала серии, выполнение — по дням в `doneOn` (`occursOn`/`noteDoneOn` в events.ts, `AgendaItem.baseDateKey`).
  Просроченные — `overdueItems` (неповторяющиеся невыполненные за 30 дней). Разбор фраз «завтра 15:00 Созвон !! #работа» —
  `shared/taskParse.ts` (`parseTask`); операции — `lib/calendar.ts` (`saveNote`, `moveItem`, `toggleItemDone`…),
  UI — `lib/tasksUi.tsx` (`TaskRow`, `useTaskEditor`, `TaskQuickInput`). Клик по задаче в виджете → `openCalendar(date, editId)`.
- **Календари**: внешние события только для чтения; локальные — в `notes.json` (`Note.time/endTime/description`).
  OAuth Google/Microsoft не реализован (нужны ключи приложений): Google и Outlook — секретная ссылка .ics. Яндекс и iCloud —
  ещё CalDAV по паролю приложения (`main/caldav.ts`, только чтение: principal → calendar-home-set → PROPFIND, события — REPORT
  calendar-query; `CalendarSource.caldav = { user, secret }`, secret — пароль, зашифрованный `safeStorage`, расшифровка только
  в main; UI — `settings/tabs/CalendarConnect.tsx`). Живьём CalDAV проверен только до ответа 401/403 (нет учётных данных). Производственный
  календарь — isdayoff.ru (`0` рабочий, `1` нерабочий, `2` сокращённый; проверено на 2026 году), кэш 7 дней.
- Строки-ключи в таблицах (`production.ts`, `MODE_LABELS` в tray.ts, `MODE_TITLES` в widget/main.tsx, `MODE_OPTIONS` в FontsTab,
  `MODE_NAMES` в LookTab — новый режим добавлять во все)
  переводятся через `tr(переменная)`; `check-i18n.mjs` собирает их как все русские литералы этих файлов.
- **i18n**: ключ — русская строка: `tr('Сегодня')`, `tr('Неделя {n}', { n })`. Новую строку — обязательно добавить в
  `src/shared/i18n-en.ts` и прогнать `npm run check-i18n`. Каждое окно вызывает `setLang(cfg.language)` в начале рендера;
  main — при старте и в `applyConfig`. Для дат — `locale()`, не `'ru-RU'`.
  Переключатель языка — **только в настройках** (просьба пользователя), в виджете его быть не должно.
- **Модули из `renderer/src/lib`, которые импортирует main** (`compact.ts`, `cities.ts`, `time.ts`, `calendar.ts`), должны
  импортировать `shared/*` **относительным путём**, а не `@shared/...` — иначе в бандле main появляется второй экземпляр
  `i18n.ts` с собственным языком (был баг: русские названия городов в английском меню трея).
- **Умолчания** (`DEFAULT_CONFIG`) — снимок рабочих настроек пользователя от 29.11.2026 (по его просьбе): авто-переключение
  выключено, уровень «рабочий стол», режим «Часы + сетка месяца», виджет поверх приложений выключен (`contexts.app.enabled`),
  без «Призрака», неделя в мини-бейдже, Москва + локальная «Хелсинки», Pomodoro выключен. Без позиций окон и автозапуска.
- **Конфиг**: новые поля добавлять в `AppConfig` + `DEFAULT_CONFIG`; валидацию и миграции — в `normalizeConfig`
  (например, старые «звёздочки» `favorite` → `compact.zones`). `mergeConfig` отбрасывает ключи, которых нет в умолчаниях
  (исключения: `x`, `y`, `compactX`, `compactY`).
- **Тёмная тема и системные элементы**: значки полей `type=date/time`, полосы прокрутки рисуются по CSS `color-scheme` —
  её ставит `applyColorScheme(dark, transparent)` (lib/theme.ts) в каждом окне (в прозрачных — на `#root`). Фон окон до
  отрисовки — `windowBg()` в main по `theme.mode`, а не по теме Windows. Проверка тем: `WCW_THEME=light|dark` при захвате.
- **Проверка новой версии** (`main/update-check.ts`, `UpdateChecker`): только уведомление, ничего не скачивает. Через минуту
  после старта и раз в 6 ч спрашивает `api.github.com/.../releases/latest` (черновики не отдаются), сравнивает тег с
  `app.getVersion()`. Состояние `UpdateState` → окна (`update:get` / `update:changed`), карточка в окне напоминаний
  (`notify/main.tsx`), пункт в начале меню трея, раздел «Обновления» на вкладке «Система» и подвал «Главной» со ссылкой на
  GitHub (`settings/tabs/Updates.tsx`). `system.updates.check` / `skipped`. Dev: `WCW_FAKE_VERSION=0.0.1` — притвориться старой
  версией; при `WCW_TEST` фоновая проверка отключена. Телеметрии в приложении нет.
- **Стили часов** — данные в `shared/clockStyles.ts` (`CLOCK_STYLES`, `clockStylePatch`, `clockStyleActive`): каждый стиль задаёт
  шрифт, размеры, секунды/дату, подложку и тень целиком. Плитки — в `HomeTab`; тест сверяет виджет с теми же данными.
- **Основной часовой пояс** — `local.timeZone` ('' = системный). `lib/time.ts`: `setMainZone()` вызывают все окна и main рядом
  с `setLang()`, читают `mainZone()`; от него считаются «+3 ч» и «Завтра», на него указывает зона `local` мини-бейджа.
  Повестка и напоминания по-прежнему в системном времени.
- **Две колонки** (`view.blocks = side`, режим `split`): `layout.equalColumns` (по умолчанию вкл.) — последний блок короткой
  колонки растягивается до низа длинной; список дел (`DayPanel` / `AgendaList` с `fill`) занимает высоту соседней колонки и
  прокручивается (`scrollProps`, класс `wcw-scroll`). За полосу прокрутки окно не тянется (`onScrollbar` в `useWindowDrag`).
- **Виджет больше экрана** сам уменьшается целиком (`fit` в `widget/main.tsx`, с гистерезисом — без него масштаб «дрожал»).
- **Настройки «налегке»**: пояснения (подзаголовки разделов и подсказки строк) скрыты по умолчанию и видны в `title`;
  включаются кнопкой «?» в шапке (`HintsContext`, `localStorage wcw.hints`). Шапка `Section` не переносится: значок слева,
  стрелка справа, действие переносится под текст. Вёрстку в узком окне проверять: `WCW_NARROW=1 WCW_CAPTURE=<папка>`.
- **Отдельные карточки**: виды `view.freeClocks` (cards|list), `view.freePomodoro` (full|simple), `view.cardsCalendar`;
  раздел «Отдельные карточки» на вкладке «Вид», «Собрать в ряд» — IPC `cards:arrange`. Без единой карточки показывается
  основной виджет с подсказкой «Все блоки скрыты».
- **Наведение («Призрак»)** определяет только main: `main/hover.ts` (`HoverWatcher`) раз в 120 мс сверяет курсор с рамками
  окон и шлёт `widget:hover`; окна своим `mouseenter/mouseleave` не верят (они теряются — виджет «залипал» ярким).
  Таймер есть только при включённом «Призраке». В тестах курсор подменяется (`setFakeCursor`).
- **Отдельные карточки не накладываются** (`card-windows.ts`): несдвинутые стоят в общем ряду, который считается по
  настоящим размерам окон (`flow`); брошенная на соседнюю или выросшая карточка отодвигается (`resolve`), новое место
  сохраняется. Положение из настроек применяется и к уже открытому окну.
- **PLAN.md** в корне — рабочий план доработок, собранный с пользователем (этапы, решения, открытые вопросы).
  **RUST_PROMPT.md** — промпт пользователя для переписывания на Rust + egui (этап 8): читать первым, когда дойдёт до него.
  `debug-probe.ts` (`WCW_PROBE`, `WCW_PROBE_CONFIG`, `WCW_PROBE_PRESETS`) — разовые исследования ошибок на чужих настройках.
- **Прошедшие события** сегодняшнего дня уходят вниз списка и рисуются приглушённо: `isPast` / `orderByNow` в `shared/events.ts`,
  время — `useMinute()` (lib/calendar.ts), строка помечается `data-past`. Порядок: без времени и предстоящие → прошедшие →
  выполненные; просроченные по-прежнему сверху. Другие дни не переставляются.
- **Пресеты прозрачности** — данные в `shared/presets.ts` (`GLASS_PRESETS`: цифры / прозрачность / стекло / сплошной),
  кнопки на вкладке «Тема» (`data-preset`), активный подсвечен; тест сверяет виджет с теми же данными.
- **Бейджи** (`widget/Badges.tsx`): самый компактный вид блока, `badges[kind]` (`on`, `vertical`, флаги содержимого).
  `BadgeSlot` оборачивает блок везде (DetailView, CardsRow, окно карточки): выключен — рисует блок как есть, включён —
  бейдж; клик раскрывает (`data-badge-open`), кнопка `data-badge-collapse` или 6 с без курсора сворачивают. Окно карточки
  сообщает main о раскрытии (`card:expanded`, в layout-эффекте — раньше нового размера): `CardWindows.setExpanded` помнит
  рамку бейджа, раскрытое окно соседей не двигает и место не сохраняет. Полный/компактный вид — прежние `view.freeClocks`,
  `view.freePomodoro`, `view.cardsCalendar`. Подписи опций бейджа — `BADGE_OPTIONS` (card-menu.ts и LookTab.tsx).
- **Ручка карточки** (`window.dragHandle`): в окне отдельной карточки тянуть можно только за `[data-drag-handle]`
  (ручка `data-grip` сверху или сам бейдж) — `useWindowDrag(disabled, handleOnly)`; `draggedRecently()` гасит клик после
  перетаскивания. `cardsOnTop[kind]` — одна карточка поверх всех окон (`onTop` / `atBottom` в card-windows.ts).
- **Меню**: «Вид карточки» — `viewItems`, «Сбросить» — `resetItems` (card-menu.ts); зависимости меню — один объект
  `cardDeps` в index.ts. Полный сброс — `resetKeepingData` (shared/config.ts), из меню — с подтверждением
  (при `WCW_TEST` без него).
- **Меню настроек** — три группы (`GROUPS` в settings/main.tsx: Главное / Функции / Внешность), заголовок группы —
  `GroupLabel` внутри `Tabs`. Порядок в списке не связан с номерами вкладок: в тестах и захвате вкладку открывать по
  номеру — `[role=tab][data-tab="N"]`, а не по месту в списке. Вкладка «Вид»: `whereOf` / `wherePatch` (LookTab.tsx) —
  выбор «на рабочем столе / поверх приложений / авто»; у неактивного состояния — `data-inactive-note` и «Показать сейчас».
- **Скругления MUI**: `theme.shape.borderRadius = 4`, т.е. `borderRadius: 3` в `sx` = 12px.
- **Blur** (`backdrop-filter`) не размывает рабочий стол за прозрачным окном — это ограничение Chromium.
- **Просто прозрачных виджетов нет** (решение пользователя 30.11.2026: «путаются с задним фоном»): стекло включено
  всегда и везде, выключателя нет; прозрачность — только тусклое состояние «Призрака» (тогда main снимает размытие:
  `ghostDimmed` в hover.ts). Не возвращать пресеты без размытия.
- **Захват экрана ради оформления не делать** (пробовали «liquid glass» с преломлением: окно показывало под карточками
  живой захват экрана; пользователь 30.11.2026 велел удалить — «это тупость», под стеклом бегал двойник курсора, который
  из захвата Chromium не убирается, а окно пропадало со снимков экрана). «Жидкий» вид — только блик, кромка и отсвет
  (`v.gloss`, `v.border`, `v.rim`).
- **Стекло** (`theme.backdrop`, по умолчанию `true`): то, что за окном, размывает Windows — `setGlass()` в win32.ts
  (`SetWindowCompositionAttribute`, accent blur + системные скруглённые углы DWM). Размытие занимает всё окно, обрезать
  его по форме нельзя (проверено: `SetWindowRgn`, `win.setShape`), `setBackgroundMaterial` на прозрачном окне даёт серую
  заливку. Поэтому окно и есть панель: в окне карточки и мини-бейджа поля 0 и радиус ≤ 8 px (`GLASS_RADIUS`).
  Блик и светлая кромка — `v.gloss` / `v.border` в `visuals()`. Опыты и снимок настоящего экрана:
  `WCW_GLASS=<папка>` (+ `WCW_GLASS_ONLY=widget` — виджет и карточки над узорной подложкой), `debug-glass.ts`;
  `capturePage` системное размытие не видит. Тесты и матрица идут с `theme.backdrop = false`, стекло проверяет шаг «пресеты».
- Dev-режим хранит данные в `%APPDATA%\World Clock Widget (dev)` — не конфликтует с установленной копией.
- Иконка: коралловый скруглённый квадрат с листом календаря и часами — пользователь просил отличать её от синих «часов».

## Проверка изменений

Экрана пользователя не видно (computer-use не находит Electron-приложение), поэтому визуальная проверка — через dev-захват:

```
WCW_LANG=en WCW_CAPTURE=<папка> npx electron-vite preview
```

Через ~1 мин в папке появятся `mode1-pill … mode4-split*.png`, `settings-1..7.png`, `settings-7b.png`, `calendar.png`,
`flyout.png`, `quick-add.png`, `notification.png` и `menus.txt` (дерево меню трея и мини-бейджа с горячими клавишами),
в консоли — `[capture] saved to …`. После этого закрыть `electron`. Перед захватом добавляются демо-задачи (только в dev-папке).
`WCW_ICS=<url>` дополнительно подключает внешний календарь, например публичные праздники Google:
`https://calendar.google.com/calendar/ical/ru.russian%23holiday%40group.v.calendar.google.com/public/basic.ics`.
**Снимки для README** — README на английском, снимки тоже должны быть на английском интерфейсе:
`WCW_LANG=en WCW_USERDATA=<чистая папка> WCW_ICS=<праздники США .ics> WCW_CAPTURE=<папка> npx electron-vite preview`,
затем `python scripts/compose-shots.py <папка> docs` (кладёт прозрачные снимки на «обои»). Демо-данные debug-capture
переключаются по `WCW_LANG`; ссылка на праздники США: `.../ical/en.usa%23holiday%40group.v.calendar.google.com/public/basic.ics`.
Перекрытые окна Chromium может не перерисовывать — `shot()` в debug-capture выводит окно вперёд перед снимком
(иначе на снимке остаётся прошлая вкладка). Захват также логирует `[auto-test] autoState` (при активном другом приложении — `app`).
Перетаскивание, click-through, автозапуск, горячие клавиши, «рабочий стол» и реальный клик по трею так не проверить —
об этом нужно прямо говорить пользователю. Разбор .ics можно проверить отдельно: скомпилировать `src/shared/ics.ts`
через `npx tsc <файл> --ignoreConfig --outDir <tmp> --module esnext` и вызвать `parseIcs` на тестовом файле.

**Функциональный тест** (`src/main/debug-test.ts`, только dev): `WCW_TEST=<папка> npx electron-vite preview` — ~2,5 мин,
558 проверок на настоящих окнах (с `WCW_FAKE_VERSION=0.0.1` — и уведомление о новой версии) dev-копии: режимы и окна, состояния и уровни, пункты меню (вызов `click()`), плитки главной
и разделы настроек, язык, разбор задач, Pomodoro, .ics и ошибки CalDAV, служебные окна, нормализация конфига, ввод через
`webContents.sendInputEvent`, ошибки консоли. Итог — `results.txt` и строки `[test] FAIL …` в консоли; после — закрыть `electron`.
Тест не двигает настоящий курсор: реальное перемещение окна мышью, click-through и «рабочий стол» он не покрывает.

**Матрица состояний** (`src/main/debug-matrix.ts`, только dev): `WCW_MATRIX=<папка> npx electron-vite preview` — ~5 мин,
776 состояний: каждый стиль часов × 6 раскладок × 16 сочетаний «Что показывать» (+ мини-бейдж). В каждом: на экране ровно
нужные блоки (по `data-block`), окно подогнано под содержимое, ничего не торчит справа, окно не больше экрана, колонки
(`data-col`) не накладываются и выровнены по низу, нет ошибок консоли. Итог — `matrix.txt` / `matrix-full.txt`.
Запускать после любой правки вёрстки виджета: именно она поймала зацикливание подгонки под экран (React #185).
Два dev-теста одновременно не запускать — каждый закрывает чужой `electron`.

## Стиль работы с пользователем

- Отвечать по-русски, кратко; после изменений пересобирать `.exe` и предлагать переустановить.
- Git-репозитория нет — не инициализировать и не коммитить без просьбы.
