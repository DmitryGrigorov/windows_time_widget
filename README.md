# World Clock Widget — world time, calendar and focus for Windows

A transparent desktop widget in **Material Design 3 (Material You)** style: clocks for any IANA time zone, a calendar
with an agenda and tasks, external calendars (.ics), an official holiday calendar, meeting reminders and a live tray icon,
plus a Pomodoro timer with a deep-focus system. Stack: **Electron 41 + React 19 + TypeScript + MUI v6**;
palette by `@material/material-color-utilities` (HCT, Tonal Spot). The interface is available in English and Russian.

<p align="center"><img src="docs/combined-split.png" width="560" alt="Split View with a shared background: clocks, month grid, Pomodoro and agenda"></p>

## Native version (Rust) — the one in Releases

The widget has been rewritten in **Rust + egui** (`native/`): no Electron and no bundled Chromium — **one portable
file of about 8 MB and one process**. Download `WorldClockWidget-<version>.exe` from
[Releases](https://github.com/DmitryGrigorov/windows_time_widget/releases) and run it; there is no installer. The build
is not signed, so SmartScreen warns on first start.

- Same features as described below: clocks, the six layouts, card badges and separate card windows, month grid,
  agenda and tasks, `.ics` calendars, the official holiday calendar, reminders with do-not-disturb, Pomodoro with
  statistics and synthesized sounds, glass backdrop and ghost mode, desktop / over-apps states with auto-switch,
  global hotkeys, a tray icon with today's date, RU / EN.
- On first start it imports settings and tasks from the Electron version; its own data lives in
  `%APPDATA%\WorldClockWidgetNative`.
- Not ported yet: CalDAV (Yandex, iCloud by app password).
- Build: `cd native`, then `cargo build --release`; tests — `cargo test`.

The rest of this README describes the original Electron version (`src/`), which the native one follows feature by
feature; screenshots are from it.

## Six detail modes

Switch with the button on the widget, from the tray menu or with a global hotkey (`Ctrl+Alt+W` by default).

**1. Mini badge** — a pill on top of all windows:

![Mini badge](docs/pill-rich.png)

| 2. Clock + agenda | 3. Clock + month grid | 4. Split View |
|---|---|---|
| <img src="docs/mode2-agenda.png" width="260"> | <img src="docs/mode3-month.png" width="260"> | <img src="docs/mode4-split.png" width="400"> |

- **Mini badge** — time in the chosen zones, the date and a countdown to the next event
  (`14:30 • Fri, Nov 27 • Call in 15 min`). Clicks on the digits go through to the window below; drag it by the ⋮⋮ handle.
- **Clock + agenda** — world time plus meetings and tasks for today, 3 days or a week, without the grid.
- **Clock + month grid** — today is highlighted with a `Primary` pill, event dots in calendar colors sit under the dates,
  holidays and weekends are highlighted, clicking a day shows its tasks.
- **Split View** — clocks and the grid on the left, the agenda of the selected day on the right: check tasks off and add
  new ones in a single line (`15:30 Call` creates a timed event, plain text creates a task).

**5. Cards** — a row of equal cards: a clock list, the calendar (month grid or agenda), a simple Pomodoro and a checklist:

<p align="center"><img src="docs/mode5-cards.png" width="760" alt="Cards mode: clocks, calendar, Pomodoro and checklist"></p>

- Every card has a **⋯ menu** (or right-click) with its own settings right on the widget: add or remove a city,
  12/24-hour format and seconds; month grid or agenda, week numbers; Pomodoro preset, auto-start, move to a separate window;
  hide or delete completed checklist items. The same menu turns any card on or off and switches the widget mode.
  Right-click works on the blocks of the other modes too.
- **Simple Pomodoro** — press ▶ in the ring; `−` / `+` change the current phase length (5-minute steps, 1 minute for short
  ones); **Focus / Break** switch the phase.
- **Checklist** — "Add an item", check items off, delete with ×: quick to-dos without dates (stored in `config.json`).

**6. Separate cards** — the clocks, the calendar, Pomodoro and the checklist each in its own window: drag any card by
any spot except buttons and fields and place it anywhere on the desktop; each card remembers its position
(`cardWindows` in the config). Which cards are shown, the window level, locking and the look of the current state
work as for the main widget; the ⋯ menu and right-click are available on every card. Each card has view variants: clocks as large cards or a compact list, the calendar as a month grid or an agenda, Pomodoro as a full card or a simple ring (card ⋯ menu or Settings → Look → Separate cards, where "Arrange in a row" also lines the cards up again).

<p align="center"><img src="docs/mode6-free.png" width="760" alt="Separate cards placed around the desktop"></p>

| Calendar as agenda | Pomodoro running |
|---|---|
| <img src="docs/mode5-cards-agenda.png" width="420"> | <img src="docs/pomo-cards.png" width="420"> |

The calendar block can sit below the clocks, beside them or in tabs; the Clocks, Calendar & agenda and Pomodoro blocks
can be turned on and off separately. With the "Shared" background, one card sits under the whole widget.

**When to show the mini badge** ("On top" tab): automatically, only when the widget is "Always on top", always or never.
In automatic mode the main process checks the active Windows window every 400 ms (`GetForegroundWindow` via koffi):
the desktop (`Progman`/`WorkerW`) gets the detailed mode at desktop level; any app (or only one that covers the widget)
gets the mini badge on top. The taskbar, Start, Alt+Tab and the widget's own windows don't change the state.
The badge can show the date, week number, today's holiday, open task count, next meeting, "Do not disturb",
the Pomodoro timer with buttons; its opacity, screen corner and handle double-click action are configurable.

| Light theme | Calendar beside the clocks | Tabs |
|---|---|---|
| <img src="docs/mode4-split-light.png" width="360"> | <img src="docs/mode3-month-side.png" width="360"> | <img src="docs/mode3-month-tabs.png" width="240"> |

<p align="center"><img src="docs/settings-badge.png" width="720" alt="Mini badge settings"></p>

**Desktop and over apps** ("Look" tab). The widget on the desktop and the widget over apps are two states with their own
settings: each can be switched off (the widget hides in that state) and has its own mode, colour (or the Theme colour),
size (50–200 %, CSS `zoom` of the widget page), widget opacity and background opacity (or the Theme value). With
auto-switch on, the state follows the active window; without it, "Always on top" is the "over apps" state.

<p align="center"><img src="docs/settings-look.png" width="720" alt="Look tab: desktop and over-apps states"></p>

**Right-click quick settings.** Right-click on an empty spot of the widget, on any block or card, or on the mini badge
handle → "Window & look": Always on top, Movable (pins the position; clicks and right-click keep working), Click-through,
auto-switch, Ghost, and the size, colour, background and opacity of the current state, plus "Hide here".

**Settings.** The window opens on **Home** — quick setup with large tiles: layout (clocks on top and calendar below,
side by side, cards, separate cards, mini badge), what to show, where to show and appearance, plus shortcuts to every tab.
On the other tabs each section collapses to an "icon + title" row ("Expand all" / "Collapse all"); what you opened is remembered.

<p align="center"><img src="docs/settings-home.png" width="720" alt="Settings home: quick setup tiles"></p>

**Two columns.** In the "clocks left, calendar right" and Split View layouts "Align columns by height" (on by default)
stretches the last block of the shorter column to the bottom of the longer one, and a long task list scrolls inside the
height of the neighbouring column instead of stretching the widget. "One shared background" puts a single card under
everything. A widget that would be taller or wider than the screen is scaled down as a whole.

**Main time zone.** Settings → Time zones: the main clock can follow a zone different from Windows — time differences
("+3 h", "Tomorrow") are then counted from it.

**Clock styles** on Home are complete presets — font, sizes, seconds and date, card background: Large, Regular, Compact,
Bold without seconds, Thin, Monospace, Terminal and Digits only (no background, just floating digits).
The app version is always shown at the bottom of the navigation; the menu collapses to icons.

<p align="center"><img src="docs/settings-clock-styles.png" width="720" alt="Clock style presets"></p>

**Window behavior** (System tab): "Pin position" only stops accidental dragging — clicks and right-click keep working;
"Click-through" makes the widget ignore the mouse; "Bring the widget back" shows and centres a lost widget;
Ghost mode can be "bright on hover" (dim while the cursor is away) or "dim under the cursor".

<p align="center"><img src="docs/settings-system.png" width="720" alt="System tab: window behavior"></p>

## Tray

| Pop-up calendar (left click) | Reminder | Quick event |
|---|---|---|
| <img src="docs/flyout.png" width="300"> | <img src="docs/notification.png" width="320"> | <img src="docs/quick-add.png" width="320"> |

- **Live icon** — a calendar sheet with today's date; the frame and digits are white on a dark taskbar and dark on a light one
  (read from `SystemUsesLightTheme` in the registry). Drawn on canvas for 100/125/150/200 % scaling.
- **Flyout** — a left click opens "Clock + calendar + today's tasks" above the icon (aware of the taskbar position);
  it hides when it loses focus.
- **Tooltip** — full date, ISO week number, time in the chosen zones and the next meeting (Windows limits it to 127 characters).
- **Menu** — modes 1–4, show/hide the widget, "Quick event / reminder…", calendar, "Do not disturb"
  (1 hour / until end of day), click-through, reset position, window level, mini badge working zone, autostart, settings, quit.
- **Hotkeys** (global, editable on the System tab): `Ctrl+Alt+W` — mode, `Ctrl+Alt+N` — quick event, `Ctrl+Alt+C` — flyout.

## Calendars and meetings

<p align="center"><img src="docs/calendar.png" width="720" alt="Calendar window with tasks"></p>
<p align="center"><img src="docs/settings-calendar.png" width="720" alt="Calendar and sync settings"></p>
<p align="center"><img src="docs/settings-calendar-connect.png" width="720" alt="Connect a calendar: Yandex by CalDAV with an app password"></p>

- **My planner** — local tasks and events (`notes.json`), timed or all-day, with a description.

### Tasks

<p align="center"><img src="docs/task-editor.png" width="640" alt="Task editor"></p>

- **Natural-language quick add** — type the date, time, priority and tags right in the title; a live preview shows what was
  recognized: `tomorrow 3pm Call !! #work`, `Stand-up 10:00-10:15 every weekday`, `dec 5 Anna's birthday`,
  `in 2 weeks Pay rent !!!`, `Call (20:30)`. Russian works too: `завтра в 15:00 Созвон #работа`, `с 10 до 11 Планёрка`,
  `каждый понедельник Отчёт`. Without a time the task is all-day.
- **Task editor** — click a task title (in the widget, the flyout or the calendar): title, date with Today / Tomorrow / +1 week
  shortcuts, all-day or start–end time, priority (low / medium / high flags), repeat (daily, weekdays, weekly, monthly, yearly),
  tags with autocomplete, description or meeting link.
- **Repeating tasks** are completed per day — checking today's instance doesn't touch tomorrow's.
- **Overdue** — unfinished tasks from the last 30 days are shown at the top of today with "To today" / "Move all to today".
- **Task menu** — edit, move to today / tomorrow / a week ahead, duplicate, delete. Tasks are sorted by time, then priority.
- **External calendars** — "Connect a calendar" has a button per service with step-by-step instructions and a link to the
  right settings page: Google Calendar ("Secret address in iCal format"), Outlook / Microsoft 365 ("Publish a calendar"),
  Yandex and iCloud — either by `.ics` link or by **CalDAV with an app password** (the calendar stays private: the app finds
  your calendars, you tick the ones to show; the app password is stored only encrypted with Windows DPAPI via `safeStorage`
  and is sent only to `caldav.yandex.ru` / `caldav.icloud.com`), plus any other `.ics` / `webcal://` link. Color and on/off per calendar, sync every
  N minutes and on demand. Our own iCalendar parser (`src/shared/ics.ts`) handles IANA zones and Outlook's Windows zone names,
  `RRULE` (DAILY/WEEKLY/MONTHLY/YEARLY, INTERVAL, COUNT, UNTIL, BYDAY, BYMONTHDAY, BYMONTH), `EXDATE`, moved instances
  (`RECURRENCE-ID`) and all-day events. Importing an `.ics` file copies its events into the planner.
- **Official holiday calendar** (Russia, Belarus, Kazakhstan, Uzbekistan) — public holidays, moved days off,
  working Saturdays and shortened days. Moves are decreed every year, so the data comes from `isdayoff.ru`
  (one code string per year, cached for a week); holiday names are built in. Offline, only the fixed holidays are shown.
- **Reminders** — Material You cards in the bottom-right corner 0/5/10/15/30/60 minutes ahead (several at once), "Snooze 5 min",
  "Join". "Do not disturb" for an hour or until the end of the day.
- **Video meetings** — Zoom, Google Meet, Microsoft Teams, Yandex Telemost and Jitsi links are found in the event description,
  location and URL; a "Join" button appears in the agenda, the calendar and the reminder (only `http(s)` links are opened).

## Pomodoro and deep focus

| Built into the hub (Split View) | Agenda with "Focus" buttons | Separate window: card / pill |
|---|---|---|
| <img src="docs/pomo-hub-split.png" width="400"> | <img src="docs/pomo-hub-agenda.png" width="260"> | <img src="docs/pomo-window-card.png" width="300"><br><img src="docs/pomo-window-pill.png" width="280"> |

![Mini badge with the timer](docs/pomo-pill-badge.png)

<p align="center"><img src="docs/settings-pomodoro.png" width="720" alt="Pomodoro and focus tab"></p>

- **Two display modes** (Pomodoro tab): **built into the main widget** — a card with a circular progress bar in the hub,
  a `🍅 24:15 • Code review • Session 2/4` segment in the mini badge instead of the next event, and a `⏱ Focus` button on
  every agenda task; **a separate floating window** — a frameless transparent window (pill or card) with its own position,
  60–200 % scale, opacity, "always on top" and click-through (only the buttons and the handle catch the mouse).
- **Presets** 25/5/15×4, 50/10/30×4, 90/20, **Flowtime** (counts up, rest = N % of the time worked) and custom profiles.
- **Tasks and tags**: start from any calendar/agenda task (the timer is bound to it), quick input like `Code review #work`,
  auto-complete the task after N sessions.
- **Focus protection**: auto-start breaks and work; auto-pause when Windows is locked (`Win + L`), asleep or idle
  (AFK detector based on the system idle timer; idle time is not counted), auto-resume when you are back;
  during work only reminders for meetings with a video call link pop up.
- **Time blocking**: a finished session is written to "My planner" as a `🍅 Task` block with the actual time.
- **Sound** (Web Audio, fully local): soft gong / bell / system sound; background — white, pink or brown noise, rain,
  clock ticking, with volume; optionally only during work.
- **Tray**: while the timer runs, the icon becomes a progress ring with minutes (orange for work, teal for rest, dimmed when paused);
  the submenu has start/pause, reset, skip, a task picker from today's agenda, built-in / separate window, show/hide.
  The tooltip shows the timer. Hotkeys: `Ctrl+Alt+P` — start/pause, `Ctrl+Alt+O` — show/hide the mini timer.
- **Statistics**: sessions and pure focus time for the day and the week, an SVG chart by day, breakdown by tag and task.

<p align="center"><img src="docs/settings-stats.png" width="720" alt="Focus statistics"></p>

**Drift-free timing.** The engine (`src/main/pomodoro-engine.ts`) stores timestamps, not a tick counter: `startedAt`,
`accumulated` (time elapsed before the last pause) and `duration`. Remaining = `duration − (accumulated + now − startedAt)`.
`setTimeout` only wakes the engine near the end of a phase (at most a minute ahead) and rechecks against `Date.now()`,
so CPU load, system sleep and window throttling cause no drift. Windows receive the state only when it changes
(`pomodoro:changed`) and recompute the digits once a second themselves.

## Data storage

All files live in `%APPDATA%\World Clock Widget\` (in development mode — `World Clock Widget (dev)`):

| File | Contents |
|---|---|
| `config.json` | All settings (`AppConfig` in `src/shared/config.ts`): clocks, theme, fonts, `view` (modes, block layout, agenda range, auto-switch), `compact` (mini badge), `calendar` (grid, colors, `sources[]`, holiday calendar, sync period), `notifications` (reminders, DND, link detection), `pomodoro`, `hotkeys`, window, autostart. Saved atomically with a 250 ms debounce; older versions are migrated in `normalizeConfig` |
| `notes.json` | Local planner: `{ "2026-11-27": [{ id, text, done, time?, endTime?, description? }] }` |
| `calendar-cache.json` | Local cache: expanded events of each subscription (window −60…+400 days) with sync time and error, isdayoff.ru answers per country and year |
| `pomodoro.json` | Timer state (phase, timestamps, task, session number) and 120 days of session history: `{ start, end, ms, kind, title, tag }` |

The `pomodoro` section of `config.json` ties the timer to the rest of the app: `display` (`embedded`/`detached`), `profileId` and
`profiles[]`, automation (`autoStartBreaks`, `autoStartWork`, `pauseOnLock`, `pauseOnAfk`, `afkMinutes`), integration
(`muteDuringFocus`, `logToCalendar`, `autoCompleteAfter`), sound (`sound`, `ambient`, volumes), phase colors (`workColor`/`breakColor`,
empty — theme Primary/Tertiary) and `window` (style, scale, opacity, on top, click-through, position).
The timer inherits opacity, blur and fonts from the shared `theme` and `fonts`, and takes tasks from the same agenda (`EventsSnapshot`).

```
config.json ─┐                                    ┌─▶ widget / flyout / settings / calendar / notify / pomo
notes.json ──┼─▶ main: CalendarSync.snapshot() ───┤   (IPC events:changed)
cache.json ──┘   = notes + external + days        └─▶ tray (tooltip), Reminders (every 20 s)

pomodoro.json ─▶ main: PomodoroEngine ─(pomodoro:changed)─▶ all windows; widget: sound + tray icon
                  ▲ powerMonitor (lock/suspend/idle)   └─▶ session → notes.json (time blocking), task auto-complete
```

## Project structure

```
src/shared/            code shared by main and the windows
  config.ts            AppConfig, defaults, merge/normalize/migrations, modes (effectiveMode, modePatch), window.api type
  events.ts            unified agenda: itemsForDay, agendaDays, nextEvent, countdown, meeting links, isoWeek
  ics.ts               .ics parsing and recurrence expansion
  production.ts        holiday calendar: isdayoff codes → holidays, moved days, shortened days
  pomodoro.ts          phases, presets, state, remaining/progress math, "task #tag" parsing
  i18n.ts / i18n-en.ts tr(), language, English dictionary
src/main/
  index.ts             windows, IPC, applying config, tray actions
  calendar-sync.ts     .ics and holiday calendar download, cache, periodic sync
  reminders.ts         reminders, snooze, do not disturb
  popups.ts            tray flyout, quick event, reminder cards window
  auto-switch.ts       desktop ⇄ app detection for the automatic mini badge
  pomodoro-engine.ts   drift-free timer, cycles and Flowtime, auto-pause (lock/AFK), history, pomodoro.json
  pomo-window.ts       separate floating Pomodoro window
  system-integration.ts  taskbar theme, global hotkeys
  tray.ts              menu, tooltip, icon; config-store / notes-store / autostart / win32 / fonts
src/renderer/          pages: widget, settings, calendar, flyout, quick, notify, pomo
  src/widget/          WorldClock, CompactClock (mini badge), DetailView (modes 2–4), CalendarBlocks, Pomodoro (card,
                       pill, Focus button), trayIcon (date / progress ring)
  src/settings/tabs/   Clocks, Theme, Fonts (+modes), System (+hotkeys), Top (mini badge), Calendar, Notify, Pomodoro
  src/lib/             time, cities, compact, calendar (+useEvents), audio (Web Audio), usePomodoro, theme, pageTheme, useConfig
```

## Time math

There are no offset tables: `Intl.DateTimeFormat({ timeZone }).formatToParts()` gives the calendar parts of a moment,
from which the UTC offset, the difference from local time, Today / Yesterday / Tomorrow and day/night are computed.
Daylight saving time comes from the ICU database automatically. Seconds tick on the second boundary; digits use `tabular-nums`.

## Run and build

Requires Node.js 20+.

```powershell
npm install
```

```powershell
npm run dev
```

Installer and portable build:

```powershell
npm run dist
```

`release\` will contain `World Clock Widget Setup 1.1.5.exe` (NSIS) and `WorldClockWidget-1.1.5-portable.exe`.
If the portable target hangs or waits for "output file is locked", build the targets one by one:

```powershell
npx electron-vite build; npx electron-builder --win nsis; npx electron-builder --win portable --prepackaged release/win-unpacked
```

Checks: `npm run typecheck`, `npm run check-i18n`. Screenshots of every window and mode plus the tray menu tree (`menus.txt`),
in English, using a clean data folder:

```powershell
$env:WCW_LANG = "en"; $env:WCW_USERDATA = "$PWD\shots-data"; $env:WCW_CAPTURE = "$PWD\shots"; npm start
```

README images: transparent screenshots are placed on a wallpaper backdrop by a script (requires Pillow):

```powershell
python scripts/compose-shots.py shots docs
```

The build is not code-signed, so SmartScreen warns on first launch.

## Autostart

`app.setLoginItemSettings({ openAtLogin, path, args: ['--hidden'] })` → `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
With `--hidden` only the widget and the tray icon open; for the portable build the path from `PORTABLE_EXECUTABLE_FILE` is used.

## Updates and privacy

The app checks GitHub for a newer release a minute after start and then every 6 hours, and only **notifies**: a card in the
corner with "Download" (opens the release page in the browser), "Later" and "Skip this version", plus an item in the tray menu.
Nothing is downloaded or installed automatically; the check can be turned off in Settings → System → Updates.
There is no telemetry: the app contacts only `api.github.com` (update check), your calendar links / CalDAV servers and `isdayoff.ru`.

<p align="center"><img src="docs/update-notice.png" width="360" alt="Meeting reminder and the new-version card"></p>

## Known limitations

- **Google / Microsoft sign-in (OAuth) is not supported** — it needs registered apps and keys; use the secret `.ics` link.
  External calendars (`.ics` and CalDAV) are read-only: their events can't be edited in the widget.
- **The holiday calendar** depends on isdayoff.ru being reachable; on errors only fixed holidays are shown.
- **Blur** (`backdrop-filter`) does not blur the desktop behind a transparent window — a Chromium limitation.
- **"On the desktop"** pushes the window below the others (`SetWindowPos(HWND_BOTTOM)`); Win+D hides it as well.
- **The mini badge** is dragged manually by its handle; clicks on the rest of it go through to the window below.
- A hotkey may already be taken by another app — the settings show it ("Taken by another app").
- Google Sans is not bundled (license); Roboto is used instead when it isn't installed.
