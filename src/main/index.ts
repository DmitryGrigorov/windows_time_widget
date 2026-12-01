import { app, BrowserWindow, dialog, ipcMain, Menu, nativeImage, nativeTheme, screen, shell } from 'electron'
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { currentContext, effectiveLevel, effectiveMode, isCompact, lookOf, lookPatch, modePatch, nextMode, type AppConfig, type ConfigPatch, type ViewMode, type WindowLevel } from '../shared/config'
import { dateKey, isSafeUrl, itemsForDay, type EventsSnapshot } from '../shared/events'
import { parseIcs } from '../shared/ics'
import { CalendarSync } from './calendar-sync'
import { Popups } from './popups'
import { Reminders, type NotifyCard } from './reminders'
import { Hotkeys, taskbarIsLight } from './system-integration'
import { PomodoroEngine } from './pomodoro-engine'
import { PomoWindow } from './pomo-window'
import { CardWindows } from './card-windows'
import { UpdateChecker } from './update-check'
import { ghostDimmed, HoverWatcher, setFakeCursor } from './hover'
import type { UpdateState } from '../shared/config'
import { discoverCalendars, encryptSecret } from './caldav'
import { AutoSwitcher } from './auto-switch'
import { isFocusPhase, type PomoSession, type PomoTask, type PomodoroState } from '../shared/pomodoro'
import type { PomoCommand } from '../shared/config'
import { getAutostart, launchedHidden, setAutostart } from './autostart'
import { ConfigStore } from './config-store'
import { NotesStore } from './notes-store'
import type { Note } from '../shared/config'
import { listSystemFonts } from './fonts'
import { AppTray, compactZoneItems, endOfToday, modeItems, type TrayActions } from './tray'
import { hasGlass, sendToBottom, setGlass } from './win32'
import { debugCapture } from './debug-capture'
import { cardMenu, cardVisible, resetItems, windowItems, type CardMenuDeps } from './card-menu'
import { debugTest } from './debug-test'
import { debugMatrix } from './debug-matrix'
import { debugProbe } from './debug-probe'
import { debugGlass } from './debug-glass'
import { CARD_KINDS, resetKeepingData, type CardKind } from '../shared/config'
import { setLang, tr } from '../shared/i18n'
import { setMainZone } from '../renderer/src/lib/time'

// ---------------------------------------------------------------- bootstrap
// Режим разработки живёт в отдельной папке: не конфликтует с установленной версией
// (single-instance lock) и не трогает её config.json
if (!app.isPackaged) app.setPath('userData', join(app.getPath('appData'), 'World Clock Widget (dev)'))
// Только для разработки: WCW_USERDATA=<папка> — чистая папка данных (например, для снимков README)
if (!app.isPackaged && process.env.WCW_USERDATA) app.setPath('userData', process.env.WCW_USERDATA)
if (!app.requestSingleInstanceLock()) {
  app.quit()
  process.exit(0)
}
app.setAppUserModelId('com.worldclock.widget')

const resourcesDir = app.isPackaged ? join(process.resourcesPath, 'resources') : join(__dirname, '../../resources')
const preload = join(__dirname, '../preload/index.js')

let store: ConfigStore
let widget: BrowserWindow | null = null
let settings: BrowserWindow | null = null
let calendar: BrowserWindow | null = null
let notes: NotesStore
let tray: AppTray | null = null
let sync: CalendarSync
let popups: Popups
let reminders: Reminders
let hotkeys: Hotkeys
let pomo: PomodoroEngine
let pomoWin: PomoWindow
let cardWins: CardWindows
let updater: UpdateChecker
let hover: HoverWatcher
let autoSwitch: AutoSwitcher
let quitting = false
/** Мини-часы без сохранённой позиции прижимаются к правому верхнему углу после первого ресайза */
let anchorCompactTopRight = false

function loadPage(win: BrowserWindow, page: 'widget' | 'settings' | 'calendar' | 'flyout' | 'quick' | 'notify' | 'pomo' | 'card', hash = ''): void {
  const devUrl = process.env.ELECTRON_RENDERER_URL
  if (!app.isPackaged && devUrl) void win.loadURL(`${devUrl}/${page}.html${hash ? '#' + hash : ''}`)
  else void win.loadFile(join(__dirname, `../renderer/${page}.html`), { hash })
}

// ---------------------------------------------------------------- widget window
function centerPosition(width: number, height: number): { x: number; y: number } {
  const wa = screen.getPrimaryDisplay().workArea
  return { x: Math.round(wa.x + (wa.width - width) / 2), y: Math.round(wa.y + (wa.height - height) / 2) }
}

/** Сохранённая позиция валидна, только если она попадает на один из подключённых мониторов */
function isOnScreen(x: number, y: number): boolean {
  return screen.getAllDisplays().some(({ workArea: a }) => x >= a.x - 50 && y >= a.y - 50 && x < a.x + a.width - 40 && y < a.y + a.height - 40)
}

/** Позиция мини-бейджа по выбранному углу экрана (по умолчанию — правый верхний) */
function topRightPosition(width: number, height = widget?.getSize()[1] ?? 60): { x: number; y: number } {
  const wa = screen.getPrimaryDisplay().workArea
  const anchor = store.get().compact.anchor
  const m = 24
  const x = anchor.endsWith('left') ? wa.x + m : anchor.endsWith('center') ? Math.round(wa.x + (wa.width - width) / 2) : wa.x + wa.width - width - m
  const y = anchor.startsWith('bottom') ? wa.y + wa.height - height - m : wa.y + m
  return { x, y }
}

/** Сохранённая позиция для текущего режима (у мини-часов и полного виджета они разные) */
function savedPosition(cfg: AppConfig): { x: number; y: number } | null {
  const compact = isCompact(cfg)
  const x = compact ? cfg.window.compactX : cfg.window.x
  const y = compact ? cfg.window.compactY : cfg.window.y
  return x !== undefined && y !== undefined && isOnScreen(x, y) ? { x, y } : null
}

function savePosition(x: number, y: number): void {
  store.update({ window: isCompact(store.get()) ? { compactX: x, compactY: y } : { x, y } })
}

/** Ставит окно на место, сохранённое для текущего режима */
function placeWidget(cfg: AppConfig): void {
  if (!widget) return
  const saved = savedPosition(cfg)
  if (saved) {
    widget.setPosition(saved.x, saved.y)
    anchorCompactTopRight = false
  } else if (isCompact(cfg)) {
    anchorCompactTopRight = true
    const { x, y } = topRightPosition(widget.getSize()[0])
    widget.setPosition(x, y)
  } else {
    const [w, h] = widget.getSize()
    const { x, y } = centerPosition(w, h)
    widget.setPosition(x, y)
  }
}

function createWidget(): void {
  const cfg = store.get()
  const width = 360
  const height = 420
  const pos = savedPosition(cfg) ?? (isCompact(cfg) ? topRightPosition(width) : centerPosition(width, height))
  anchorCompactTopRight = isCompact(cfg) && !savedPosition(cfg)

  widget = new BrowserWindow({
    ...pos,
    width,
    height,
    show: false,
    frame: false,
    transparent: true,
    backgroundColor: '#00000000',
    hasShadow: false,
    resizable: false,
    maximizable: false,
    minimizable: false,
    fullscreenable: false,
    skipTaskbar: true,
    focusable: true,
    title: 'World Clock Widget',
    icon: join(resourcesDir, 'icon.png'),
    // Окно виджета всегда существует — оно же играет звуки Pomodoro (Web Audio без жеста пользователя)
    webPreferences: { preload, sandbox: true, backgroundThrottling: false, autoplayPolicy: 'no-user-gesture-required' }
  })

  widget.once('ready-to-show', () => {
    applyWindowBehaviour(store.get())
    syncVisibility(store.get())
  })

  // Позиция сохраняется после перетаскивания
  let moveTimer: NodeJS.Timeout | null = null
  widget.on('moved', () => {
    if (moveTimer) clearTimeout(moveTimer)
    moveTimer = setTimeout(() => {
      if (!widget) return
      const [x, y] = widget.getPosition()
      anchorCompactTopRight = false
      savePosition(x, y)
      if (!isCompact(store.get())) autoSwitch.fullBounds = widget.getBounds()
    }, 300)
  })

  // «Рабочий стол»: после любого клика по виджету снова уходим вниз
  widget.on('focus', () => {
    if (effectiveLevel(store.get()) === 'desktop') setTimeout(() => widget && sendToBottom(widget), 50)
  })

  widget.on('close', (e) => {
    if (!quitting) {
      e.preventDefault()
      hiddenByUser = true
      syncVisibility(store.get())
      refreshTray()
    }
  })

  loadPage(widget, 'widget')
}

function applyWindowBehaviour(cfg: AppConfig): void {
  if (!widget) return
  const level: WindowLevel = effectiveLevel(cfg)
  widget.setAlwaysOnTop(level === 'top', 'screen-saver')
  if (level === 'desktop') sendToBottom(widget)
  // «Клики сквозь виджет» (window.clickThrough) — отдельно от закрепления позиции (window.locked): закреплённый виджет
  // по-прежнему ловит клики и правую кнопку. forward:true оставляет события mousemove, чтобы «Призрак» и затухание
  // мини-часов реагировали на наведение. Мини-бейдж по умолчанию пропускает клики (compact.clickThrough):
  // мышь ловит только ручка (см. widget:interactive).
  widget.setIgnoreMouseEvents(passThrough(cfg), { forward: true })
  // «Стекло»: системное размытие за окном — всегда, кроме тусклого состояния «Призрака» (там виджет прозрачный)
  setGlass(widget, cfg.theme.backdrop && !ghostDimmed(widget, cfg))
  // Перетаскивание всегда ручное (IPC widget:drag): системная drag-область перехватывала бы правую кнопку
  widget.setMovable(true)
  cardWins?.apply(cfg)
}

/** Пропускает ли окно основного виджета клики сквозь себя */
function passThrough(cfg: AppConfig): boolean {
  return cfg.window.clickThrough || (isCompact(cfg) && cfg.compact.clickThrough)
}

/**
 * «Вернуть виджет на экран»: показывает, включает текущее состояние, снимает «клики сквозь» и закрепление,
 * ставит в центр (мини-бейдж — в свой угол), а окна отдельных карточек — в исходный ряд.
 */
function rescueWidget(): void {
  hiddenByUser = false
  const cfg = store.get()
  update({
    ...lookPatch(currentContext(cfg), { enabled: true, opacity: 100, scale: 100 }),
    window: { clickThrough: false, locked: false },
    cardWindows: cardWins.resetPositions()
  })
  resetPosition()
  refreshTray()
}

/** «Скрыть виджет» из трея (или закрытие окна): прячет и основной виджет, и окна карточек */
let hiddenByUser = false

/**
 * Что сейчас на экране: основной виджет или (режим «Отдельные карточки») окна карточек.
 * Выключенное состояние (рабочий стол / поверх приложений) и «Скрыть виджет» прячут всё.
 */
function syncVisibility(cfg: AppConfig): void {
  if (!widget || widget.isDestroyed()) return
  const on = !hiddenByUser && lookOf(cfg).enabled
  // Все карточки выключены — показываем основной виджет с подсказкой «Все блоки скрыты», иначе на экране не осталось бы ничего
  const free = effectiveMode(cfg) === 'free' && CARD_KINDS.some((k) => cardVisible(cfg, k))
  if (on && !free) {
    if (!widget.isVisible()) {
      widget.showInactive()
      if (effectiveLevel(cfg) === 'desktop') sendToBottom(widget)
    }
  } else if (widget.isVisible()) widget.hide()
  cardWins.sync(cfg, on && free)
}

function resetPosition(): void {
  if (!widget) return
  const [w, h] = widget.getSize()
  const { x, y } = isCompact(store.get()) ? topRightPosition(w) : centerPosition(w, h)
  widget.setPosition(x, y)
  savePosition(x, y)
  hiddenByUser = false
  syncVisibility(store.get())
}

/** После изменения размера окно не должно вылезать за край монитора */
function keepOnScreen(): void {
  if (!widget) return
  const b = widget.getBounds()
  const wa = screen.getDisplayMatching(b).workArea
  const x = Math.max(wa.x, Math.min(b.x, wa.x + wa.width - b.width))
  const y = Math.max(wa.y, Math.min(b.y, wa.y + wa.height - b.height))
  if (x !== b.x || y !== b.y) widget.setPosition(x, y)
}

/** Фон непрозрачных окон до отрисовки: по теме приложения (тёмная/светлая/как в Windows) */
function windowBg(): string {
  const mode = store.get().theme.mode
  const dark = mode === 'system' ? nativeTheme.shouldUseDarkColors : mode === 'dark'
  return dark ? '#121318' : '#FBF8FF'
}

// ---------------------------------------------------------------- settings window
function openSettings(tab?: number): BrowserWindow {
  if (settings && !settings.isDestroyed()) {
    if (settings.isMinimized()) settings.restore()
    settings.show()
    settings.focus()
    if (tab !== undefined) settings.webContents.send('settings:goto', tab)
    return settings
  }
  settings = new BrowserWindow({
    width: 980,
    height: 720,
    minWidth: 760,
    minHeight: 560,
    show: false,
    autoHideMenuBar: true,
    title: tr('Мировое время — Настройки'),
    icon: join(resourcesDir, 'icon.png'),
    backgroundColor: windowBg(),
    webPreferences: { preload, sandbox: true }
  })
  settings.removeMenu()
  settings.once('ready-to-show', () => settings?.show())
  settings.on('closed', () => (settings = null))
  loadPage(settings, 'settings', tab !== undefined ? `tab=${tab}` : '')
  return settings
}

// ---------------------------------------------------------------- calendar window
function openCalendar(date?: string, editId?: string): BrowserWindow {
  if (calendar && !calendar.isDestroyed()) {
    if (calendar.isMinimized()) calendar.restore()
    calendar.show()
    calendar.focus()
    if (date) calendar.webContents.send('calendar:goto', date, editId)
    return calendar
  }
  calendar = new BrowserWindow({
    width: 1000,
    height: 700,
    minWidth: 720,
    minHeight: 520,
    show: false,
    autoHideMenuBar: true,
    title: tr('Календарь — Мировое время'),
    icon: join(resourcesDir, 'icon.png'),
    backgroundColor: windowBg(),
    webPreferences: { preload, sandbox: true }
  })
  calendar.removeMenu()
  calendar.once('ready-to-show', () => calendar?.show())
  calendar.on('closed', () => (calendar = null))
  loadPage(calendar, 'calendar', date ? `date=${date}${editId ? `&edit=${encodeURIComponent(editId)}` : ''}` : '')
  return calendar
}

// ---------------------------------------------------------------- config changes
function broadcast(cfg: AppConfig): void {
  for (const win of BrowserWindow.getAllWindows()) {
    if (!win.isDestroyed()) win.webContents.send('config:changed', cfg)
  }
}

function refreshTray(): void {
  if (!tray) return
  const cfg = store.get()
  const ok = (k: keyof AppConfig['hotkeys']) => (hotkeys?.status[k] === 'ok' ? cfg.hotkeys[k] : undefined)
  try {
    tray.update(cfg, { cycleMode: ok('cycleMode'), quickAdd: ok('quickAdd'), pomodoroToggle: ok('pomodoroToggle') })
  } catch (err) {
    // Неверная комбинация в подсказке меню не должна ломать трей
    console.error('tray menu', err)
    tray.update(cfg)
  }
  tray.updateTooltip(cfg, snapshot())
}

// ---------------------------------------------------------------- events
function snapshot(): EventsSnapshot {
  return sync.snapshot(store.get(), notes.get())
}

/** Разослать окнам свежую повестку и обновить трей */
function broadcastEvents(): void {
  const snap = snapshot()
  for (const win of BrowserWindow.getAllWindows()) if (!win.isDestroyed()) win.webContents.send('events:changed', snap)
  tray?.updateTooltip(store.get(), snap)
}

function setMode(mode: ViewMode): void {
  hiddenByUser = false
  update(modePatch(store.get(), mode))
}

function setDnd(mode: 'off' | 'hour' | 'day'): void {
  update({ notifications: { dndUntil: mode === 'off' ? 0 : mode === 'hour' ? Date.now() + 3_600_000 : endOfToday() } })
}

/** Звук конца этапа: гонг/колокольчик синтезирует окно виджета (Web Audio), «системный» — сигнал Windows */
function playChime(kind: string): void {
  if (kind === 'none') return
  if (kind === 'system') return shell.beep()
  if (widget && !widget.isDestroyed()) widget.webContents.send('pomodoro:chime', kind)
}

// ---------------------------------------------------------------- pomodoro
function onPomodoroState(s: PomodoroState): void {
  for (const win of BrowserWindow.getAllWindows()) if (!win.isDestroyed()) win.webContents.send('pomodoro:changed', s)
  refreshTray()
}

function hm(ms: number): string {
  const d = new Date(ms)
  return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`
}

/** Завершена сессия фокуса: блок времени в календарь и автоотметка задачи */
function onPomodoroSession(session: PomoSession, s: PomodoroState): void {
  const cfg = store.get()
  let changed = false
  if (cfg.pomodoro.logToCalendar) {
    notes.addMany([
      {
        date: dateKey(new Date(session.start)),
        note: {
          id: `pomo-${session.start.toString(36)}`,
          text: `🍅 ${session.title || tr('Фокус')}`,
          done: true,
          createdAt: Date.now(),
          time: hm(session.start),
          endTime: hm(session.end),
          description: [session.tag ? `#${session.tag}` : '', tr('Сессия фокуса: {n} мин', { n: Math.round(session.ms / 60_000) })].filter(Boolean).join(' · ')
        }
      }
    ])
    changed = true
  }
  const t = s.task
  const n = cfg.pomodoro.autoCompleteAfter
  if (t?.noteId && t.dateKey && n > 0 && s.taskSessions >= n) {
    const list = notes.get()[t.dateKey] ?? []
    if (list.some((x) => x.id === t.noteId && !x.done)) {
      notes.setDay(t.dateKey, list.map((x) => (x.id === t.noteId ? { ...x, done: true } : x)))
      changed = true
    }
  }
  if (changed) {
    for (const win of BrowserWindow.getAllWindows()) if (!win.isDestroyed()) win.webContents.send('notes:changed', notes.get())
    broadcastEvents()
  }
}

function pomodoroCommand(cmd: PomoCommand, task?: PomoTask | null): void {
  if (!store.get().pomodoro.enabled) return
  pomo.command(cmd, task)
}

/** «Показать/скрыть мини-таймер»: в отдельном режиме — окно, во встроенном — карточка в хабе */
function togglePomodoroVisible(): void {
  const cfg = store.get()
  if (cfg.pomodoro.display === 'detached') update({ pomodoro: { visible: !cfg.pomodoro.visible } })
  else update({ pomodoro: { showWhenIdle: !cfg.pomodoro.showWhenIdle, visible: true } })
}

function showCards(cards: NotifyCard[]): void {
  popups.showNotify(cards.length > 0 || !!updater?.offered())
  popups.ensureNotify().webContents.send('notify:cards', cards)
}

/** Проверка новой версии изменилась: окна, карточка-уведомление (то же окно, что у напоминаний), пункт трея */
function onUpdateState(s: UpdateState): void {
  for (const win of BrowserWindow.getAllWindows()) if (!win.isDestroyed()) win.webContents.send('update:changed', s)
  popups.showNotify(reminders.cards.length > 0 || updater.offered())
  refreshTray()
}

function openUpdatePage(): void {
  void shell.openExternal(updater.state.url)
  updater.dismiss()
}

function applyConfig(prev: AppConfig, next: AppConfig): void {
  setMainZone(next.local.timeZone)
  hover?.sync(next)
  if (prev.theme.mode !== next.theme.mode) {
    for (const w of [settings, calendar, popups?.quick]) if (w && !w.isDestroyed()) w.setBackgroundColor(windowBg())
  }
  if (prev.language !== next.language) {
    setLang(next.language)
    settings?.setTitle(tr('Мировое время — Настройки'))
    calendar?.setTitle(tr('Календарь — Мировое время'))
  }
  const modeChanged = isCompact(prev) !== isCompact(next)
  if (effectiveLevel(prev) !== effectiveLevel(next) || prev.window.locked !== next.window.locked || passThrough(prev) !== passThrough(next) || prev.window.clickThrough !== next.window.clickThrough || modeChanged) applyWindowBehaviour(next)
  autoSwitch.sync(next)
  // Новый угол привязки мини-бейджа — сразу переставляем капсулу
  if (prev.compact.anchor !== next.compact.anchor && isCompact(next)) setTimeout(resetPosition, 50)
  if (modeChanged) placeWidget(next)
  syncVisibility(next)
  // Стекло зависит от темы и «Призрака» — пересчитывается при любой смене настроек (повторный вызов ничего не стоит)
  if (widget && !widget.isDestroyed()) setGlass(widget, next.theme.backdrop && !ghostDimmed(widget, next))
  cardWins.apply(next)
  // Календари: новые/изменённые подписки синхронизируем сразу, удалённые чистим из кэша
  if (JSON.stringify(prev.calendar) !== JSON.stringify(next.calendar) || prev.notifications.detectLinks !== next.notifications.detectLinks) {
    for (const id of sync.prune(next)) {
      const src = next.calendar.sources.find((s) => s.id === id)
      if (src?.enabled && src.url) void sync.syncSource(src)
    }
    const p0 = prev.calendar.production
    const p1 = next.calendar.production
    if (p1.enabled && (!p0.enabled || p0.country !== p1.country)) void sync.syncProduction(p1.country)
    if (prev.calendar.syncMinutes !== next.calendar.syncMinutes) sync.schedule(next)
    broadcastEvents()
  }
  hotkeys.apply(next)
  if (JSON.stringify(prev.pomodoro) !== JSON.stringify(next.pomodoro)) pomoWin.sync(next)
  if (prev.pomodoro.enabled && !next.pomodoro.enabled) pomo.reset()
  if (prev.system.autostart !== next.system.autostart) {
    try {
      setAutostart(next.system.autostart)
    } catch (err) {
      console.error('Не удалось изменить автозапуск', err)
    }
  }
  broadcast(next)
  refreshTray()
  // Сняли или поставили «Пропустить версию» — пересчитать карточку обновления
  if (prev.system.updates.skipped !== next.system.updates.skipped) updater?.refresh()
}

function update(patch: ConfigPatch): AppConfig {
  const prev = store.get()
  const next = store.update(patch)
  applyConfig(prev, next)
  return next
}

function replace(raw: unknown): AppConfig {
  const prev = store.get()
  const next = store.replace(raw)
  applyConfig(prev, next)
  return next
}

// Действия, общие для меню трея и меню мини-часов
const trayActions: TrayActions = {
  openSettings: (tab) => void openSettings(tab),
  openCalendar: () => void openCalendar(),
  openQuickAdd: () => popups.openQuickAdd(),
  pomodoro: (cmd, task) => pomodoroCommand(cmd, task),
  pomodoroState: () => pomo.state,
  todayItems: () => itemsForDay(snapshot(), store.get(), dateKey(new Date())),
  setPomodoroDisplay: (display) => update({ pomodoro: { display, visible: true } }),
  togglePomodoroVisible,
  toggleFlyout: (bounds) => popups.toggleFlyout(bounds ?? tray?.bounds()),
  setMode,
  setDnd,
  toggleLock: () => update({ window: { locked: !store.get().window.locked } }),
  updateOffer: () => (updater?.offered() ? updater.state.latest : null),
  openUpdate: openUpdatePage,
  toggleClickThrough: () => update({ window: { clickThrough: !store.get().window.clickThrough } }),
  resetPosition: rescueWidget,
  toggleWidget: () => {
    if (!widget) return
    if (widget.isVisible() || cardWins.anyVisible()) hiddenByUser = true
    else {
      hiddenByUser = false
      // «Показать» в выключенном состоянии включает его обратно — иначе виджет тут же снова спрячется
      const cfg = store.get()
      if (!lookOf(cfg).enabled) update(lookPatch(currentContext(cfg), { enabled: true }))
    }
    syncVisibility(store.get())
    refreshTray()
  },
  isWidgetVisible: () => !!widget?.isVisible() || cardWins.anyVisible(),
  setLevel: (level) => update({ window: { level } }),
  setCompactZone: (id) => update({ compact: id ? { display: 'single', activeId: id } : { display: 'all' } }),
  setAutostart: (enabled) => update({ system: { autostart: enabled } }),
  quit: () => {
    quitting = true
    app.quit()
  }
}

/** Меню правого клика по ручке мини-часов */
function compactMenu(): Menu {
  const cfg = store.get()
  return Menu.buildFromTemplate([
      { label: tr('Рабочая зона'), enabled: false },
      ...compactZoneItems(cfg, trayActions),
      { type: 'separator' },
      { label: tr('Режим виджета'), submenu: modeItems(cfg, trayActions) },
      { label: tr('Быстрое событие / напоминание…'), click: () => popups.openQuickAdd() },
      { label: tr('Календарь и заметки…'), click: () => openCalendar() },
      { label: tr('Окно и вид'), submenu: windowItems(cfg, windowMenuDeps) },
      {
        label: tr('Клики сквозь мини-бейдж'),
        type: 'checkbox',
        checked: cfg.compact.clickThrough,
        click: () => update({ compact: { clickThrough: !store.get().compact.clickThrough } })
      },
      { label: tr('Настроить мини-бейдж…'), click: () => openSettings(4) }
    ])
}

/** «Сбросить все настройки…» из меню виджета: с подтверждением; города, календари, задачи и язык остаются */
async function resetAllSettings(): Promise<void> {
  if (!process.env.WCW_TEST) {
    const r = await dialog.showMessageBox({
      type: 'question',
      buttons: [tr('Сбросить'), tr('Отмена')],
      defaultId: 1,
      cancelId: 1,
      message: tr('Сбросить все настройки?'),
      detail: tr('Вид и поведение виджета вернутся к исходным. Города, календари, задачи, чек-лист и язык останутся.')
    })
    if (r.response !== 0) return
  }
  await replace(resetKeepingData(store.get()))
  rescueWidget()
}

const cardDeps: CardMenuDeps = {
  getCfg: () => store.get(),
  update: (patch: ConfigPatch) => void update(patch),
  actions: trayActions,
  openCalendar: () => openCalendar(),
  openQuickAdd: () => popups.openQuickAdd(),
  arrangeCards: () => void update({ cardWindows: cardWins.resetPositions() }),
  resetAll: () => void resetAllSettings()
}
const windowMenuDeps = cardDeps

/** Правый клик по свободному месту большого виджета: режим, окно и вид, настройки */
function widgetMenu(): Menu {
  const cfg = store.get()
  return Menu.buildFromTemplate([
    { label: tr('Режим виджета'), submenu: modeItems(cfg, trayActions) },
    { type: 'separator' },
    ...windowItems(cfg, windowMenuDeps),
    { type: 'separator' },
    { label: tr('Сбросить'), submenu: resetItems(cfg, cardDeps) },
    { label: tr('Календарь и заметки…'), click: () => openCalendar() },
    { label: tr('Настройки…'), click: () => openSettings() }
  ])
}

// ---------------------------------------------------------------- IPC
function registerIpc(): void {
  ipcMain.handle('config:get', () => store.get())
  ipcMain.handle('config:update', (_e, patch: ConfigPatch) => update(patch))
  ipcMain.handle('config:replace', (_e, cfg: AppConfig) => replace(cfg))
  ipcMain.handle('config:path', () => store.path)
  ipcMain.handle('fonts:list', () => listSystemFonts())
  // CalDAV: найти календари; пароль сразу шифруется (safeStorage) и обратно отдаётся только шифр
  ipcMain.handle('caldav:discover', async (_e, server: string, user: string, password: string) => {
    try {
      const calendars = await discoverCalendars(String(server), String(user), String(password))
      return { ok: true, calendars, secret: encryptSecret(String(password)) }
    } catch (err) {
      return { ok: false, error: String((err as Error).message || err), calendars: [], secret: '' }
    }
  })

  ipcMain.on('widget:resize', (e, w: number, h: number) => {
    const sender = BrowserWindow.fromWebContents(e.sender)
    if (sender && popups.isOwnWindow(sender)) return popups.resize(sender, w, h)
    if (sender && sender === pomoWin.win) return pomoWin.resize(w, h)
    if (sender && cardWins.kindOf(sender)) return cardWins.resize(sender, w, h)
    if (!widget || widget.isDestroyed() || sender !== widget) return
    const width = Math.max(80, Math.min(4000, Math.ceil(w)))
    const height = Math.max(40, Math.min(4000, Math.ceil(h)))
    const [cw, ch] = widget.getContentSize()
    if (cw !== width || ch !== height) {
      // resizable:false блокирует и программный ресайз на Windows — временно снимаем
      widget.setResizable(true)
      widget.setContentSize(width, height)
      widget.setResizable(false)
      if (!isCompact(store.get())) autoSwitch.fullBounds = widget.getBounds()
      if (anchorCompactTopRight && isCompact(store.get())) {
        const p = topRightPosition(widget.getSize()[0])
        widget.setPosition(p.x, p.y)
      } else {
        keepOnScreen()
      }
    }
  })
  // Перетаскивание мини-часов: позиция считается по курсору в main, без координат из рендерера
  let dragOrigin: { cx: number; cy: number; wx: number; wy: number } | null = null
  ipcMain.on('widget:drag', (e, phase: 'start' | 'move' | 'end') => {
    const sender = BrowserWindow.fromWebContents(e.sender)
    const isPomo = !!sender && sender === pomoWin.win
    const cardKind = cardWins.kindOf(sender)
    const target = isPomo || cardKind ? sender : widget
    if (!target || target.isDestroyed() || (!isPomo && store.get().window.locked)) return
    const c = screen.getCursorScreenPoint()
    if (phase === 'start') {
      const [wx, wy] = target.getPosition()
      dragOrigin = { cx: c.x, cy: c.y, wx, wy }
    } else if (dragOrigin) {
      target.setPosition(dragOrigin.wx + c.x - dragOrigin.cx, dragOrigin.wy + c.y - dragOrigin.cy)
      if (phase === 'end') {
        dragOrigin = null
        const [x, y] = target.getPosition()
        if (isPomo) update({ pomodoro: { window: { x, y } } })
        else if (cardKind) update({ cardWindows: { [cardKind]: cardWins.settle(target) } })
        else {
          anchorCompactTopRight = false
          savePosition(x, y)
        }
      }
    }
  })
  // Правый клик по ручке мини-часов — меню быстрого выбора рабочей зоны
  ipcMain.on('compact:menu', () => {
    if (!widget || widget.isDestroyed()) return
    compactMenu().popup({ window: widget })
  })
  /** Окно, в котором показать меню: основной виджет или окно карточки (режим «Отдельные карточки») */
  const menuHost = (e: Electron.IpcMainEvent): BrowserWindow | null => {
    const sender = BrowserWindow.fromWebContents(e.sender)
    if (!sender || sender.isDestroyed()) return null
    return sender === widget || cardWins.kindOf(sender) ? sender : null
  }
  ipcMain.on('widget:menu', (e) => {
    const host = menuHost(e)
    if (host) widgetMenu().popup({ window: host })
  })
  // Меню ⋯ карточки большого виджета
  ipcMain.on('card:menu', (e, card: CardKind) => {
    const host = menuHost(e)
    if (!host || !CARD_KINDS.includes(card)) return
    cardMenu(card, cardDeps).popup({ window: host })
  })
  // Бейдж в окне отдельной карточки раскрыли в карточку / свернули обратно
  ipcMain.on('card:expanded', (e, on: boolean) => {
    const sender = BrowserWindow.fromWebContents(e.sender)
    if (sender && cardWins.kindOf(sender)) cardWins.setExpanded(sender, on === true)
  })
  ipcMain.on('widget:interactive', (e, interactive: boolean) => {
    const sender = BrowserWindow.fromWebContents(e.sender)
    if (sender && sender === pomoWin.win) return pomoWin.setInteractive(store.get(), interactive)
    if (!widget || widget.isDestroyed() || sender !== widget) return
    const cfg = store.get()
    // В заблокированном режиме ручка не ловит мышь (это решает окно), а кнопки таймера в капсуле — работают
    if (!isCompact(cfg)) return
    // Капсула без «кликов сквозь» ловит мышь целиком — переключать нечего
    if (!cfg.compact.clickThrough && !cfg.window.clickThrough) return
    widget.setIgnoreMouseEvents(!interactive, { forward: true })
  })
  ipcMain.on('settings:open', () => openSettings())
  ipcMain.on('calendar:open', (_e, date?: string, editId?: string) => openCalendar(typeof date === 'string' ? date : undefined, typeof editId === 'string' ? editId : undefined))
  ipcMain.handle('notes:get', () => notes.get())
  ipcMain.handle('notes:set', (_e, date: string, list: Note[]) => {
    const data = notes.setDay(date, list)
    for (const win of BrowserWindow.getAllWindows()) if (!win.isDestroyed()) win.webContents.send('notes:changed', data)
    broadcastEvents()
    return data
  })
  ipcMain.handle('events:get', () => snapshot())
  ipcMain.handle('calendar:sync', async () => {
    await sync.syncAll(store.get(), true)
    broadcastEvents()
  })
  // Импорт .ics из файла: события копируются в локальный планировщик
  ipcMain.handle('calendar:import-ics', async (e) => {
    const parent = BrowserWindow.fromWebContents(e.sender)
    const opts = { title: tr('Импорт .ics'), properties: ['openFile' as const], filters: [{ name: 'iCalendar', extensions: ['ics', 'ical', 'ifb'] }] }
    const res = parent ? await dialog.showOpenDialog(parent, opts) : await dialog.showOpenDialog(opts)
    if (res.canceled || !res.filePaths[0]) return null
    try {
      const text = readFileSync(res.filePaths[0], 'utf8')
      const now = Date.now()
      const events = parseIcs(text, 'import', now - 365 * 86_400_000, now + 730 * 86_400_000)
      const hm = (ms: number) => `${String(new Date(ms).getHours()).padStart(2, '0')}:${String(new Date(ms).getMinutes()).padStart(2, '0')}`
      notes.addMany(
        events.map((ev) => ({
          date: dateKey(new Date(ev.start)),
          note: {
            id: `imp-${Math.random().toString(36).slice(2, 10)}`,
            text: ev.title,
            done: false,
            createdAt: now,
            ...(ev.allDay ? {} : { time: hm(ev.start), endTime: ev.end > ev.start ? hm(ev.end) : undefined }),
            description: [ev.location, ev.url, ev.description].filter(Boolean).join('\n')
          }
        }))
      )
      broadcastEvents()
      return events.length
    } catch (err) {
      dialog.showErrorBox(tr('Импорт .ics'), String(err))
      return null
    }
  })
  ipcMain.on('shell:open', (_e, url: string) => {
    if (typeof url === 'string' && isSafeUrl(url)) void shell.openExternal(url)
  })
  ipcMain.on('quick:open', (_e, date?: string) => popups.openQuickAdd(typeof date === 'string' ? date : undefined))
  ipcMain.on('win:close', (e) => {
    const win = BrowserWindow.fromWebContents(e.sender)
    if (win === popups.flyout) win?.hide()
    else if (win && popups.isOwnWindow(win)) win.close()
  })
  ipcMain.on('mode:set', (_e, mode: ViewMode) => setMode(mode))
  ipcMain.on('mode:cycle', () => setMode(nextMode(effectiveMode(store.get()))))
  ipcMain.on('dnd:set', (_e, mode: 'off' | 'hour' | 'day') => setDnd(mode))
  // Значок трея с числом месяца рисует окно виджета (canvas) и присылает PNG для разных масштабов
  ipcMain.on('tray:icon', (_e, reps: { scale: number; dataUrl: string }[]) => {
    if (!Array.isArray(reps) || !tray) return
    const img = nativeImage.createEmpty()
    for (const r of reps) if (typeof r?.dataUrl === 'string' && r.dataUrl.startsWith('data:image/png')) img.addRepresentation({ scaleFactor: r.scale, dataURL: r.dataUrl })
    tray.setImage(img)
  })
  ipcMain.handle('system:taskbar-light', () => taskbarIsLight())
  ipcMain.handle('hotkeys:status', () => hotkeys.status)
  ipcMain.on('notify:action', (_e, id: string, action: 'dismiss' | 'snooze' | 'dismissAll') => reminders.action(id, action))
  ipcMain.on('notify:test', () => reminders.test(tr('Пример встречи')))
  ipcMain.handle('update:get', () => updater.state)
  ipcMain.handle('update:check', () => updater.check())
  ipcMain.on('update:action', (_e, action: 'open' | 'later') => (action === 'open' ? openUpdatePage() : updater.dismiss()))
  ipcMain.handle('notify:get', () => reminders.cards)
  ipcMain.on('flyout:toggle', () => popups.toggleFlyout(tray?.bounds()))
  ipcMain.handle('pomodoro:get', () => pomo.state)
  ipcMain.on('pomodoro:cmd', (_e, cmd: PomoCommand, task?: PomoTask | null) => pomodoroCommand(cmd, task))
  ipcMain.handle('pomodoro:history', () => pomo.history)
  ipcMain.handle('pomodoro:clear-history', () => pomo.clearHistory())
  ipcMain.on('sound:preview', (_e, kind: string) => playChime(kind))
  ipcMain.on('widget:reset-position', () => rescueWidget())
  ipcMain.on('cards:arrange', () => void update({ cardWindows: cardWins.resetPositions() }))

  ipcMain.handle('config:export', async () => {
    const parent = settings ?? undefined
    const opts = {
      title: tr('Экспорт настроек'),
      defaultPath: 'world-clock-settings.json',
      filters: [{ name: 'JSON', extensions: ['json'] }]
    }
    const res = parent ? await dialog.showSaveDialog(parent, opts) : await dialog.showSaveDialog(opts)
    if (res.canceled || !res.filePath) return null
    const { x: _x, y: _y, compactX: _cx, compactY: _cy, ...windowRest } = store.get().window
    writeFileSync(res.filePath, JSON.stringify({ ...store.get(), window: windowRest }, null, 2), 'utf8')
    return res.filePath
  })

  ipcMain.handle('config:import', async () => {
    const opts = {
      title: tr('Импорт настроек'),
      properties: ['openFile' as const],
      filters: [{ name: 'JSON', extensions: ['json'] }]
    }
    const res = settings ? await dialog.showOpenDialog(settings, opts) : await dialog.showOpenDialog(opts)
    if (res.canceled || !res.filePaths[0]) return null
    try {
      const data = JSON.parse(readFileSync(res.filePaths[0], 'utf8'))
      // позицию окна и автозапуск с этой машины не перетираем
      const cur = store.get()
      return replace({ ...data, window: { ...data.window, x: cur.window.x, y: cur.window.y, compactX: cur.window.compactX, compactY: cur.window.compactY }, system: cur.system })
    } catch (err) {
      dialog.showErrorBox(tr('Импорт настроек'), `${tr('Файл не похож на настройки виджета.')}
${String(err)}`)
      return null
    }
  })
}

// ---------------------------------------------------------------- lifecycle
app.on('second-instance', () => openSettings())

// В режиме разработки пробрасываем ошибки рендереров в консоль main-процесса
app.on('web-contents-created', (_e, wc) => {
  if (app.isPackaged) return
  wc.on('console-message', (details) => {
    if (details.level === 'error' || details.level === 'warning') console.log(`[renderer:${details.level}]`, details.message)
  })
})

app.on('window-all-closed', () => {
  // Приложение живёт в трее — не выходим при закрытии окон
})

app.on('before-quit', () => {
  quitting = true
  store?.flush()
  notes?.flush()
  sync?.stop()
  updater?.stop()
  reminders?.stop()
  pomo?.stop()
  autoSwitch?.stop()
  hotkeys?.dispose()
})

void app.whenReady().then(() => {
  store = new ConfigStore()
  // Первый запуск: язык по системе (русская Windows — RU, иначе EN)
  if (store.isFirstRun) store.update({ language: app.getLocale().toLowerCase().startsWith('ru') ? 'ru' : 'en' })
  // Только для разработки: WCW_LANG=en|ru — язык для снимков окон
  if (!app.isPackaged && process.env.WCW_LANG) store.update({ language: process.env.WCW_LANG === 'en' ? 'en' : 'ru' })
  setLang(store.get().language)
  setMainZone(store.get().local.timeZone)
  notes = new NotesStore()
  sync = new CalendarSync(() => broadcastEvents())
  popups = new Popups(preload, join(resourcesDir, 'icon.png'), loadPage, windowBg)
  reminders = new Reminders(() => store.get(), snapshot, showCards, (it) => {
    // Защита фокуса: во время рабочей сессии всплывают только встречи со ссылкой на видеозвонок
    const cfg = store.get()
    return cfg.pomodoro.enabled && cfg.pomodoro.muteDuringFocus && pomo.state.running && isFocusPhase(pomo.state.phase) && !it.joinUrl
  })
  pomo = new PomodoroEngine({
    getCfg: () => store.get(),
    onState: onPomodoroState,
    onPhaseEnd: () => playChime(store.get().pomodoro.sound),
    onSession: onPomodoroSession
  })
  pomo.attachSystem()
  autoSwitch = new AutoSwitcher(
    () => store.get(),
    (state) => update({ view: { autoState: state } })
  )
  autoSwitch.sync(store.get())
  pomoWin = new PomoWindow(preload, join(resourcesDir, 'icon.png'), loadPage, (x, y) => update({ pomodoro: { window: { x, y } } }))
  cardWins = new CardWindows(
    preload,
    join(resourcesDir, 'icon.png'),
    (win, kind) => loadPage(win, 'card', `kind=${kind}`),
    // Карточку отодвинули от соседней — запоминаем новое место
    (positions) => void update({ cardWindows: positions })
  )
  hover = new HoverWatcher(
    () => [widget, ...cardWins.all()],
    // Курсор пришёл или ушёл: «Призрак» тускнеет — стекло снимается, становится ярким — возвращается
    (win) => setGlass(win, store.get().theme.backdrop && !ghostDimmed(win, store.get()))
  )
  hover.sync(store.get())
  updater = new UpdateChecker(() => store.get(), onUpdateState)
  hotkeys = new Hotkeys({
    cycleMode: () => setMode(nextMode(effectiveMode(store.get()))),
    quickAdd: () => popups.openQuickAdd(),
    flyout: () => popups.toggleFlyout(tray?.bounds()),
    pomodoroToggle: () => pomodoroCommand('toggle'),
    pomodoroWindow: () => togglePomodoroVisible()
  })
  hotkeys.apply(store.get())

  // Реальное состояние автозапуска берём из реестра (могли выключить в Диспетчере задач)
  try {
    const actual = getAutostart()
    if (actual !== store.get().system.autostart) store.update({ system: { autostart: actual } })
  } catch {
    /* не Windows */
  }

  registerIpc()
  createWidget()

  tray = new AppTray(join(resourcesDir, process.platform === 'win32' ? 'tray.ico' : 'tray.png'), trayActions)
  refreshTray()
  // Время в меню и подсказке трея должно быть актуальным; «Не беспокоить» само выключается по времени
  setInterval(refreshTray, 30_000)

  void sync.syncAll(store.get())
  sync.schedule(store.get())
  reminders.start()
  updater.start()
  pomoWin.sync(store.get())

  // Тема Windows поменялась — окна с режимом «Системная» перерисуются по media query,
  // но фон окна настроек обновляем вручную
  nativeTheme.on('updated', () => {
    settings?.setBackgroundColor(windowBg())
    calendar?.setBackgroundColor(windowBg())
  })

  // Первый запуск — показываем настройки; автозапуск (--hidden) — только виджет и трей
  if (store.isFirstRun && !launchedHidden()) openSettings()
  if (store.isFirstRun) store.flush()

  const devHooks = {
    cardMenus: () =>
      Object.fromEntries(
        CARD_KINDS.map((k) => [
          `card-${k}`,
          cardMenu(k, cardDeps)
        ])
      ),
    widget: () => widget,
    openSettings: () => openSettings(),
    openCalendar: () => openCalendar(),
    flyout: () => {
      popups.toggleFlyout(tray?.bounds())
      return popups.flyout
    },
    quick: () => {
      popups.openQuickAdd()
      return popups.quick
    },
    notify: () => popups.notify,
    testNotification: () => reminders.test(tr('Пример встречи')),
    menus: () => ({ tray: tray?.menu ?? null, compact: compactMenu(), widget: widgetMenu() }),
    pomoWindow: () => pomoWin.win,
    cardWindows: () => cardWins.all(),
    hasGlass,
    setFakeCursor,
    seedPomodoro: () => {
      if (pomo.history.length) return
      const tags = process.env.WCW_LANG === 'en'
        ? [['Code review', 'Dev'], ['Report', 'Work'], ['Spanish', 'Study'], ['Call', 'Calls']]
        : [['Код-ревью', 'Разработка'], ['Отчёт', 'Работа'], ['Английский', 'Учёба'], ['Созвон', 'Звонки']]
      for (let d = 6; d >= 0; d--) {
        const n = [3, 5, 2, 6, 4, 1, 3][6 - d]
        for (let i = 0; i < n; i++) {
          const [title, tag] = tags[(d + i) % tags.length]
          const start = Date.now() - d * 86_400_000 - (i + 1) * 40 * 60_000
          pomo.history.push({ start, end: start + 25 * 60_000, ms: (20 + ((d * 7 + i * 3) % 6)) * 60_000, kind: 'work', title, tag })
        }
      }
    }
  }
  void debugCapture(devHooks)
  void debugTest(devHooks)
  void debugMatrix(devHooks)
  void debugProbe(devHooks)
  void debugGlass(devHooks)
})
