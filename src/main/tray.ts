import { Menu, Tray, nativeImage, type MenuItemConstructorOptions, type NativeImage, type Rectangle } from 'electron'
import { effectiveMode, VIEW_MODES, type AppConfig, type ViewMode, type WindowLevel } from '../shared/config'
import { countdown, formatHm, isoWeek, nextEvent, type EventsSnapshot } from '../shared/events'
import { locale, tr } from '../shared/i18n'
import type { AgendaItem } from '../shared/events'
import type { PomoCommand } from '../shared/config'
import { displayMs, formatClock, PHASE_LABELS, type PomoTask, type PomodoroState } from '../shared/pomodoro'

function pomodoroTitle(s: PomodoroState): string {
  if (s.phase === 'idle') return tr('Pomodoro')
  return `🍅 Pomodoro — ${formatClock(displayMs(s))}${s.running ? '' : ` (${tr('пауза')})`}`
}
import { compactVisibleZones, compactZoneName, resolveZone } from '../renderer/src/lib/compact'
import { formatTime } from '../renderer/src/lib/time'

export interface TrayActions {
  openSettings(tab?: number): void
  openCalendar(): void
  openQuickAdd(): void
  toggleFlyout(bounds?: Rectangle): void
  toggleLock(): void
  toggleClickThrough(): void
  /** Версия, которую стоит предложить (новее и не пропущена), или null */
  updateOffer(): string | null
  openUpdate(): void
  resetPosition(): void
  toggleWidget(): void
  isWidgetVisible(): boolean
  setLevel(level: WindowLevel): void
  setMode(mode: ViewMode): void
  /** id зоны — показать только её; null — показать все */
  setCompactZone(id: string | null): void
  setDnd(mode: 'off' | 'hour' | 'day'): void
  setAutostart(enabled: boolean): void
  quit(): void
  pomodoro(cmd: PomoCommand, task?: PomoTask | null): void
  pomodoroState(): PomodoroState
  todayItems(): AgendaItem[]
  setPomodoroDisplay(display: 'embedded' | 'detached'): void
  togglePomodoroVisible(): void
}

/** Подменю Pomodoro: старт/пауза, сброс, пропуск, задача из повестки, режим отображения */
export function pomodoroItems(cfg: AppConfig, a: TrayActions, hotkey?: string): MenuItemConstructorOptions[] {
  const s = a.pomodoroState()
  const idle = s.phase === 'idle'
  const head = idle
    ? tr('Таймер не запущен')
    : `${tr(PHASE_LABELS[s.phase])} · ${formatClock(displayMs(s))}${s.running ? '' : ` (${tr('пауза')})`}`
  const tasks = a.todayItems().filter((i) => !i.done)
  return [
    { label: head, enabled: false },
    {
      label: idle ? tr('▶ Старт фокуса') : s.running ? tr('⏸ Пауза') : tr('▶ Продолжить'),
      click: () => a.pomodoro('toggle'),
      ...(hotkey ? { accelerator: hotkey, registerAccelerator: false } : {})
    },
    ...(s.phase === 'flow' ? [{ label: tr('⏹ Завершить поток и отдохнуть'), click: () => a.pomodoro('stopFlow') }] : []),
    { label: tr('⏭ Пропустить этап'), enabled: !idle, click: () => a.pomodoro('skip') },
    { label: tr('↺ Сбросить'), enabled: !idle, click: () => a.pomodoro('reset') },
    { type: 'separator' },
    {
      label: s.task ? tr('Задача: {t}', { t: s.task.title.slice(0, 40) }) : tr('Задача из повестки'),
      submenu: [
        ...(tasks.length
          ? tasks.slice(0, 12).map<MenuItemConstructorOptions>((it) => ({
              label: `${it.start !== undefined ? formatHm(it.start, cfg.format.hour12) + '  ' : ''}${it.title.slice(0, 50)}`,
              type: 'radio',
              checked: !!s.task && s.task.title === it.title,
              click: () => a.pomodoro('start', { title: it.title, tag: '', ...(it.noteId ? { noteId: it.noteId, dateKey: it.dateKey } : {}) })
            }))
          : [{ label: tr('На сегодня задач нет'), enabled: false }]),
        { type: 'separator' },
        { label: tr('Без задачи'), enabled: !!s.task, click: () => a.pomodoro('setTask', null) }
      ]
    },
    { type: 'separator' },
    { label: tr('Встроен в основной виджет'), type: 'radio', checked: cfg.pomodoro.display === 'embedded', click: () => a.setPomodoroDisplay('embedded') },
    { label: tr('Отдельное плавающее окно'), type: 'radio', checked: cfg.pomodoro.display === 'detached', click: () => a.setPomodoroDisplay('detached') },
    { label: tr('Показать/скрыть мини-таймер'), click: () => a.togglePomodoroVisible() },
    { label: tr('Настройки Pomodoro…'), click: () => a.openSettings(7) }
  ]
}

/** Подписи режимов детализации (русская строка — ключ перевода) */
export const MODE_LABELS: Record<ViewMode, string> = {
  pill: 'Мини-бейдж',
  agenda: 'Часы + повестка',
  month: 'Часы + сетка месяца',
  split: 'Split View: часы, сетка и повестка',
  cards: 'Карточки: часы, календарь, Pomodoro, чек-лист',
  free: 'Отдельные карточки — двигать по рабочему столу'
}

/** Быстрый выбор зоны мини-бейджа: общий для трея и правого клика по ручке */
export function compactZoneItems(cfg: AppConfig, a: TrayActions): MenuItemConstructorOptions[] {
  const now = new Date()
  const single = cfg.compact.display === 'single'
  const zones = cfg.compact.zones
  if (!zones.length) return [{ label: tr('Список пуст — добавьте пояса в настройках'), enabled: false }]
  return [
    ...zones.map<MenuItemConstructorOptions>((z) => {
      const t = formatTime(now, resolveZone(z.timeZone), cfg.format.hour12, false)
      return {
        label: `${compactZoneName(z)}\t${t.hm}${t.period ? ' ' + t.period : ''}`,
        type: 'radio',
        checked: single && cfg.compact.activeId === z.id,
        click: () => a.setCompactZone(z.id)
      }
    }),
    { type: 'separator' },
    { label: tr('Показать все ({n})', { n: zones.length }), type: 'radio', checked: !single, click: () => a.setCompactZone(null) }
  ]
}

export function modeItems(cfg: AppConfig, a: TrayActions, hotkey?: string): MenuItemConstructorOptions[] {
  const cur = effectiveMode(cfg)
  return VIEW_MODES.map((m, i) => ({
    label: `${i + 1}. ${tr(MODE_LABELS[m])}`,
    type: 'radio' as const,
    checked: cur === m,
    click: () => a.setMode(m),
    ...(hotkey && m === cur ? { accelerator: hotkey, registerAccelerator: false } : {})
  }))
}

/** Конец текущего дня (для «Не беспокоить до конца дня») */
export function endOfToday(): number {
  const d = new Date()
  d.setHours(23, 59, 59, 999)
  return d.getTime()
}

export class AppTray {
  private tray: Tray
  /** Последнее собранное меню (для отладочной выгрузки) */
  menu: Menu | null = null
  tooltip = ''

  constructor(iconPath: string, private actions: TrayActions) {
    this.tray = new Tray(nativeImage.createFromPath(iconPath))
    this.tray.setToolTip(tr('Мировое время'))
    // Левый клик — всплывающее окно «Часы + Календарь», правый — меню
    this.tray.on('click', (_e, bounds) => actions.toggleFlyout(bounds))
  }

  bounds(): Rectangle {
    return this.tray.getBounds()
  }

  setImage(img: NativeImage): void {
    if (!img.isEmpty()) this.tray.setImage(img)
  }

  /** Пересобирает меню — при изменении конфига, событий и раз в минуту */
  update(cfg: AppConfig, hotkeys: { cycleMode?: string; quickAdd?: string; pomodoroToggle?: string } = {}): void {
    const a = this.actions
    const level = cfg.window.level
    const dndOn = cfg.notifications.dndUntil > Date.now()
    const dndUntilText = dndOn ? formatHm(cfg.notifications.dndUntil, cfg.format.hour12) : ''
    const offer = a.updateOffer()
    const menu = Menu.buildFromTemplate([
      ...(offer ? [{ label: tr('Доступна версия {v} — скачать', { v: offer }), click: () => a.openUpdate() }, { type: 'separator' as const }] : []),
      ...(cfg.pomodoro.enabled ? [{ label: pomodoroTitle(a.pomodoroState()), submenu: pomodoroItems(cfg, a, hotkeys.pomodoroToggle) }] : []),
      { label: tr('Режим виджета'), submenu: modeItems(cfg, a, hotkeys.cycleMode) },
      { label: a.isWidgetVisible() ? tr('Скрыть виджет') : tr('Показать виджет'), click: () => a.toggleWidget() },
      { type: 'separator' },
      {
        label: tr('Быстрое событие / напоминание…'),
        click: () => a.openQuickAdd(),
        ...(hotkeys.quickAdd ? { accelerator: hotkeys.quickAdd, registerAccelerator: false } : {})
      },
      { label: tr('Календарь и заметки…'), click: () => a.openCalendar() },
      {
        label: dndOn ? tr('Не беспокоить — до {t}', { t: dndUntilText }) : tr('Не беспокоить'),
        submenu: [
          { label: tr('Выключено'), type: 'radio', checked: !dndOn, click: () => a.setDnd('off') },
          { label: tr('На 1 час'), type: 'radio', checked: false, click: () => a.setDnd('hour') },
          { label: tr('До конца дня'), type: 'radio', checked: dndOn && cfg.notifications.dndUntil >= endOfToday() - 1000, click: () => a.setDnd('day') }
        ]
      },
      { type: 'separator' },
      { label: tr('Вернуть виджет на экран'), click: () => a.resetPosition() },
      { label: tr('Закрепить позицию'), type: 'checkbox', checked: cfg.window.locked, click: () => a.toggleLock() },
      { label: tr('Клики сквозь виджет'), type: 'checkbox', checked: cfg.window.clickThrough, click: () => a.toggleClickThrough() },
      {
        label: tr('Уровень окна'),
        submenu: [
          { label: tr('Поверх всех окон'), type: 'radio', checked: level === 'top', click: () => a.setLevel('top') },
          { label: tr('Обычное окно'), type: 'radio', checked: level === 'normal', click: () => a.setLevel('normal') },
          { label: tr('На уровне рабочего стола'), type: 'radio', checked: level === 'desktop', click: () => a.setLevel('desktop') }
        ]
      },
      { label: tr('Рабочая зона мини-бейджа'), submenu: [...compactZoneItems(cfg, a), { type: 'separator' }, { label: tr('Настроить мини-бейдж…'), click: () => a.openSettings(4) }] },
      { type: 'separator' },
      {
        label: tr('Автозапуск с Windows'),
        type: 'checkbox',
        checked: cfg.system.autostart,
        click: (item) => a.setAutostart(item.checked)
      },
      { label: tr('Настройки…'), click: () => a.openSettings() },
      { label: tr('Выход'), click: () => a.quit() }
    ])
    this.menu = menu
    this.tray.setContextMenu(menu)
  }

  /**
   * Подсказка: полная дата, неделя, время в выбранных поясах, ближайшая встреча.
   * Windows обрезает подсказку значка трея до 127 символов — строки ужимаются.
   */
  updateTooltip(cfg: AppConfig, snap: EventsSnapshot): void {
    const now = new Date()
    const date = new Intl.DateTimeFormat(locale(), { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' }).format(now)
    const line1 = `${date.charAt(0).toUpperCase()}${date.slice(1)} · ${tr('нед. {n}', { n: isoWeek(now) })}`
    const zones = compactVisibleZones(cfg).slice(0, 3)
    const line2 = zones
      .map((z) => {
        const t = formatTime(now, resolveZone(z.timeZone), cfg.format.hour12, false)
        return `${compactZoneName(z).replace(/^.*· /, '')} ${t.hm}${t.period ? ' ' + t.period : ''}`
      })
      .join(' · ')
    const ev = nextEvent(snap, cfg, now.getTime())
    let line3 = ''
    if (ev) {
      const head = `▸ ${formatHm(ev.start!, cfg.format.hour12)} `
      const tail = ` (${countdown(ev, now.getTime(), cfg.format.hour12)})`
      line3 = head + ev.title + tail
    }
    // Таймер важнее ближайшей встречи — показываем его первой строкой
    const ps = this.actions.pomodoroState()
    const pomoLine =
      cfg.pomodoro.enabled && ps.phase !== 'idle'
        ? `🍅 ${formatClock(displayMs(ps))} · ${tr(PHASE_LABELS[ps.phase])}${ps.running ? '' : ` (${tr('пауза')})`}${ps.task ? ` · ${ps.task.title.slice(0, 24)}` : ''}`
        : ''
    if (pomoLine) line3 = pomoLine
    const lines = [line1, line2, line3].filter(Boolean)
    let text = lines.join('\n')
    if (text.length > 127 && line3) {
      const room = 127 - (line1.length + line2.length + 2) - 1
      text = [line1, line2, room > 8 ? line3.slice(0, room - 1) + '…' : ''].filter(Boolean).join('\n')
    }
    if (text.length > 127) text = text.slice(0, 126) + '…'
    if (cfg.window.clickThrough && text.length < 100) text += `\n${tr('клики идут сквозь виджет')}`
    this.tooltip = text
    this.tray.setToolTip(text)
  }

  destroy(): void {
    this.tray.destroy()
  }
}
