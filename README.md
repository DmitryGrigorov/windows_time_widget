# Windows Time Widget — world time, calendar and focus for Windows

A transparent desktop widget in **Material Design 3 (Material You)** style: clocks for any IANA time zone, a calendar
with an agenda and tasks, external calendars (.ics), an official holiday calendar, meeting reminders and a live tray icon,
plus a Pomodoro timer with a deep-focus system. Written in **Rust + egui** — one portable file of about 10 MB and one
process, no Electron and no bundled browser; the palette comes from Material color utilities (HCT, Tonal Spot).
The interface is available in English and Russian.

<p align="center"><img src="docs/combined-split.png" width="560" alt="Split View with a shared background: clocks, month grid, Pomodoro and agenda"></p>

## Backstory

The idea came from the desktop widgets of macOS and Linux and from the simple, clean clocks on Xiaomi devices:
a glance at the desktop is enough to see the time in other cities, the date and what is coming up next. Such widgets
usually live only inside one operating system, and I wanted the same thing on Windows too — so this widget was born.

## Download

Download `WindowsTimeWidget-<version>.exe` from [Releases](https://github.com/DmitryGrigorov/windows_time_widget/releases)
and run it; there is no installer. The build is not signed, so SmartScreen warns on first start ("More info" → "Run anyway").
Settings and tasks live in `%APPDATA%\WorldClockWidgetNative`; on first start they are imported from the earlier Electron
version of the widget, if it was installed.

## Six detail modes

Switch with the button on the widget, from the tray menu or with a global hotkey (`Ctrl+Alt+W` by default).

**1. Mini badge** — a pill on top of all windows:

![Mini badge](docs/pill-rich.png)

It can also stack its parts in a column — "Mini badge in a column" in the right-click menu or "Arrangement" on the Home tab:

<img src="docs/pill-vertical.png" width="200" alt="Mini badge in a column">

| 2. Clock + agenda | 3. Clock + month grid | 4. Split View |
|---|---|---|
| <img src="docs/mode2-agenda.png" width="260"> | <img src="docs/mode3-month.png" width="260"> | <img src="docs/mode4-split.png" width="400"> |

- **Mini badge** — time in the chosen zones, the date and a countdown to the next event
  (`14:30 • Fri, Nov 27 • Call in 15 min`). Clicks on the digits go through to the window below; drag it by the ⋮⋮ handle.
- **Clock + agenda** — world time plus meetings and tasks for today, 3 days or a week, without the grid.
- **Clock + month grid** — today is highlighted with a `Primary` pill, event dots in calendar colors sit under the dates,
  holidays and weekends are highlighted, clicking a day shows its tasks. The calendar card switches between
  **Year | Month | Week**: a year is twelve mini-calendars (click one to open that month), a week shows seven days in
  large numbers. Click the month or the year in the header to pick another one right inside the card (years are paged
  by decade); arrows flip what is shown and **Today** jumps back. Switching and flipping animate smoothly.
- **Split View** — clocks and the grid on the left, the agenda of the selected day on the right: check tasks off and add
  new ones in a single line (`15:30 Call` creates a timed event, plain text creates a task).

**Calendar card: Year | Month | Week and pickers:**

| Month | Week | Year |
|:---:|:---:|:---:|
| <img src="docs/calendar-month.png" width="250" alt="Month mode"> | <img src="docs/calendar-week.png" width="250" alt="Week mode"> | <img src="docs/calendar-year.png" width="300" alt="Year mode: twelve mini-calendars"> |

| Month picker | Year picker (paged by decade) |
|:---:|:---:|
| <img src="docs/calendar-month-picker.png" width="250" alt="Month picker inside the card"> | <img src="docs/calendar-year-picker.png" width="250" alt="Year picker inside the card"> |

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

**When to show the mini badge.** To keep a detailed layout on the desktop and a small clock above other apps,
turn on automatic switching in **System** and choose **Mini badge** under **Mode over apps**.
The badge can show the date, week number, today's holiday, open task count, next meeting, "Do not disturb",
the Pomodoro timer with buttons; its opacity, screen corner and handle double-click action are configurable.

| Light theme | Calendar beside the clocks | Card badges |
|---|---|---|
| <img src="docs/mode4-split-light.png" width="360"> | <img src="docs/mode3-month-side.png" width="360"> | <img src="docs/badges.png" width="300"> |


**Desktop and over apps.** Choose where the widget appears in **System**. In **Theme**, adjust the colour, size,
widget opacity and background opacity for each state. Automatic switching follows the active window.

<p align="center"><img src="docs/settings-look.png" width="720" alt="Theme tab: widget window, ghost mode and the look of each state"></p>

**Right-click quick settings.** Right-click the widget, any card or the mini badge: layout, card view and scale,
Always on top (for the whole widget or for each separate card), Lock position, Click-through, Drag only by the handle,
Ghost (off / dim while the cursor is away / dim under the cursor, and how dim), Pomodoro, Do not disturb,
Calendar and settings, and Reset. On the mini badge — "Mini badge in a column".

**One workspace.** The three shortcuts below the whole widget open the last planner page, time comparison or settings
in the same window. In the separate cards layout they follow the clocks card. They move above the panel when there
isn't enough room below and stay hidden in mini mode. The top bar switches between **Calendar and tasks**, **Board**, **Time zones** and **Settings**.
The settings sidebar remembers the last section you visited. Use **Back** and **Forward** or `Alt+Left` and `Alt+Right`
to retrace your steps, including visits to settings sections. The window icon brings the desktop widget forward
temporarily. Use the sun or moon to switch the entire app
between light and dark. Choose **Settings → Theme → System** to follow Windows again.

**Settings.** Open **Home** to choose a layout and the blocks you want to see. Use the sidebar to adjust
clocks, the calendar, Pomodoro, fonts and the theme.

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


**Window behavior** (System tab): "Pin position" only stops accidental dragging — clicks and right-click keep working;
"Click-through" makes the widget ignore the mouse; "Bring the widget back" shows and centres a lost widget;
Ghost mode can be "bright on hover" (dim while the cursor is away) or "dim under the cursor".

<p align="center"><img src="docs/settings-system.png" width="720" alt="System tab: window behavior"></p>

## Tray

<p align="center"><img src="docs/notification.png" width="420" alt="Meeting reminder"></p>

- **Live icon** — a calendar sheet with today's date; the frame and digits are white on a dark taskbar and dark on a light one
  (read from `SystemUsesLightTheme` in the registry). Drawn in code for 100/125/150/200 % scaling.
- **Left click** brings the widget to the front for a few seconds. Hover over it to keep it there.
- **Tooltip** — full date, ISO week number, time in the chosen zones and the next meeting (Windows limits it to 127 characters).
- **Right click** opens the menu for settings, calendar, visibility, click-through, autostart and quit.
- **Hotkeys** can be changed in **System**. Use `Ctrl+Alt+W` to cycle layouts, `Ctrl+Alt+N` to add a task
  and `Ctrl+Alt+P` to start or pause Pomodoro when enabled.

## Calendars and meetings

<p align="center"><img src="docs/calendar.png" width="720" alt="Calendar window with tasks"></p>
<p align="center"><img src="docs/settings-calendar.png" width="720" alt="Calendar and sync settings"></p>

- **My planner** — local tasks and events (`notes.json`), timed or all-day, with a description.

### Tasks

- **Calendar & tasks** shows a timeline beside the daily list. In a narrow window, use **Schedule** to switch views.
  Scroll through all 24 hours. Drag across the timeline or click the start and end times to open the editor.
  For example, click 09:30 and then 12:00, choose **Meeting**, enter a title and select **Save**.
  Drag a saved one-off task to move it, or drag its top or bottom edge to adjust the time in 15-minute steps.
  Use **Undo** to reverse the change. Change the workday and lunch break in **Time zones**.
  The defaults are 10:00–20:00 with lunch from 13:00 to 14:00. Overlapping meetings count once.
- **Board** shows all one-off tasks and the selected day's recurring tasks. Enter an undated, untimed task here to
  put it in **Backlog**. Use the arrows to schedule it in the first available slot on the selected day, start work
  or mark it done. Click its date to open the calendar. **.ics** exports a single event to the `exports` folder
  in the widget data directory.
- **Time zones** compares cities for the selected date. Click or drag any timeline in 15-minute steps, or type the
  comparison time. Choose **Now** to return to the current date and time. **Add city** searches by city or time zone ID.
  Use the pencil to rename a city, the bin to remove it and **Restore** to bring it back. The comparison list is saved
  separately from widget clocks. Use the plus icon on a city to add it to the widget.
  **Set as work zone** keeps the instant being compared and adjusts the date when needed. Scheduled meetings stay in place.
  Try `Call with @Pete tomorrow 15:00 45 min in Berlin !high — agenda` or
  `Созвон с @Петей завтра 15:00 45 мин по Берлину !high — повестка`.
  The timeline and one-off editor use your work zone. The widget, series editor and reminders use Windows local time.

- **Natural-language quick add** — type the date, time, priority and tags right in the title; a live preview shows what was
  recognized: `tomorrow 3pm Call !! #work`, `Stand-up 10:00-10:15 every weekday`, `dec 5 Anna's birthday`,
  `in 2 weeks Pay rent !!!`, `Call (20:30)`. Russian works too: `завтра в 15:00 Созвон #работа`, `с 10 до 11 Планёрка`,
  `каждый понедельник Отчёт`. In the calendar, a task without a time or duration is all-day.
- **Save a task** with Enter or the **+** button. In the calendar, a task without a date goes on the selected day.
  Relative dates like “tomorrow” always count from today, even when you browse another month.
  Hiding local tasks on the widget turns off their reminders. You can still edit them in the calendar window.
- **Edit a task** by clicking its timeline block, board title or pencil button. The editor includes status, priority,
  repeat schedule, tags and notes. Meetings also have participants, a room, a link and an agenda. Saving a meeting
  does not send invitations. Save with **Ctrl+Enter** or cancel to discard changes.
  After starting focus from the planner, click the pencil on the Pomodoro card to edit that task without restarting the timer.
- **Checklist** is a separate list. Type a line and press Enter. Dates and times in the text stay plain text.
- **Repeating tasks** can be checked off per day. When deleting, choose one occurrence or the whole series.
- **Overdue tasks** from the past 30 days appear at the top of today's list. Select **To today** to move one.
- **External calendars** — "Connect a calendar" has a button per service with step-by-step instructions and a link to the
  right settings page: Google Calendar ("Secret address in iCal format"), Outlook / Microsoft 365 ("Publish a calendar"),
  Yandex and iCloud by their `.ics` link, plus any other `.ics` / `webcal://` link. Color and on/off per calendar, sync every
  N minutes and on demand. Our own iCalendar parser (`native/src/ics.rs`) handles IANA zones and Outlook's Windows zone names,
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
- **Sound** (synthesized in memory, fully local): soft gong / bell / system sound; background — white, pink or brown noise, rain,
  clock ticking, with volume; optionally only during work.
- **Tray**: while the timer runs, the icon becomes a progress ring with minutes (orange for work, teal for rest, dimmed when paused);
  the submenu has start/pause, reset, skip, a task picker from today's agenda, built-in / separate window, show/hide.
  The tooltip shows the timer. Hotkeys: `Ctrl+Alt+P` — start/pause, `Ctrl+Alt+O` — show/hide the mini timer.
- **Statistics**: sessions and pure focus time for the day and the week, an SVG chart by day, breakdown by tag and task.

<p align="center"><img src="docs/settings-stats.png" width="720" alt="Focus statistics"></p>

**Drift-free timing.** The timer (`native/src/pomodoro.rs`) stores timestamps, not a tick counter: when the phase started,
the time accumulated before the last pause and the phase length. Remaining = `duration − (accumulated + now − startedAt)`,
so CPU load, system sleep and skipped frames cause no drift.

## Data storage

All files live in `%APPDATA%\WorldClockWidgetNative\`:

| File | Contents |
|---|---|
| `config.json` | All settings: clocks, theme, fonts, layout and blocks, badges, mini badge, calendar and its sources, reminders, Pomodoro, hotkeys, window, autostart. Unknown fields are ignored and values are normalized on load; if the file cannot be read, saving is blocked until a successful reload and the app tries to back it up as `config.json.bad` |
| `notes.json` | Local tasks by date, including completion history and skipped occurrences. If the file cannot be read, the app pauses writes and offers **Reload tasks**. |
| `events-cache.json` | Expanded events of each calendar subscription with sync time and error |
| `production-cache.json` | isdayoff.ru answers per country and year (holiday calendar) |
| `pomodoro.json` | Timer state and session history |
| `crash.log` | Errors and the reason of an unexpected exit; after a crash the widget restarts itself |

## Project structure

```
native/
  src/main.rs          window, crash log and self-restart
  src/app.rs           state, frame, tray, menus, saving
  src/view.rs          widget scene from blocks (clocks, mini badge, Pomodoro, grid, agenda, day tasks); clicks → Action
  src/view_cal.rs      month grid and agenda;  view_cards.rs — badges and separate cards
  src/settings.rs      settings window;  taskswin.rs — tasks;  notifywin.rs — reminders
  src/menu.rs          right-click menu;  card_menu.rs — card menu items;  platform.rs — Win32, tray, glass
  logic with tests:    timecore, cities, config, tasks, agenda, taskparse, calendar, pomodoro, reminders, ics,
                       calsync, presets, theme, contexts (desktop / over apps), hotkeys, update, i18n
  scripts/live-test.ps1    live test with the real mouse (Ghost, badges, clicks toggle)
  scripts/compose-shots.py README screenshots on a wallpaper backdrop
```

## Time math

There are no offset tables: the IANA time zone database is built in (`chrono-tz`), and the UTC offset, the difference
from local time, Today / Yesterday / Tomorrow and day/night are computed from it. Daylight saving time is handled by the
same database.

## Build

Requires Rust (stable). From the `native` folder:

```powershell
cargo build --release
```

The file is `native\target\release\windows-time-widget.exe`. Tests:

```powershell
cargo test
```

Live test with the real mouse (moves the cursor for about a minute and a half; uses its own settings folder):

```powershell
powershell -ExecutionPolicy Bypass -File scripts\live-test.ps1
```

README images: transparent screenshots are placed on a wallpaper backdrop by a script (requires Pillow):

```powershell
python scripts/compose-shots.py <screenshots folder> ..\docs
```

## Autostart

Settings → System → "Start with Windows" writes the path to `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` with
`--autostart`. This opens the widget and tray icon. Use `--hidden` for a tray-only launch.

## Updates and privacy

Starting with 0.0.20 the widget checks [the update server](https://5.35.125.244/windows-time-widget/)
one minute after launch and every six hours. The request sends no settings or calendar data.
Under **Settings → System → Updates**, choose whether to check for releases and whether to install
them automatically. Existing configurations keep notification-only mode. New installations enable both.

The widget verifies the Ed25519 signature on the version and SHA-256 digest, then checks the downloaded
executable against that digest. The widget folder must be writable. The new executable takes effect
on the next launch. The previous binary stays beside it with the suffix .wtw-previous.
To roll back, quit the widget, rename the backup to an .exe and disable automatic installation.

## Known limitations

- **Google / Microsoft sign-in (OAuth) is not supported** — it needs registered apps and keys; use the secret `.ics` link.
  External calendars are read-only: their events can't be edited in the widget. CalDAV (Yandex, iCloud by app password)
  is not supported — use the calendar's `.ics` link.
- **The holiday calendar** depends on isdayoff.ru being reachable; on errors only fixed holidays are shown.
- **Glass** blurs the whole window rectangle (Windows composition), so window corners are at most slightly rounded.
- **"On the desktop"** pushes the window below the others (`SetWindowPos(HWND_BOTTOM)`); Win+D hides it as well.
- **The mini badge** is dragged manually by its handle; clicks on the rest of it go through to the window below.
- A hotkey may already be taken by another app — the settings show it ("Taken by another app").
- Fonts come from those installed in Windows; none are bundled (Google Sans has a restrictive license).
