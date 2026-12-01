// Меню ⋯ карточек большого виджета (как у виджетов Firefox): главные настройки карточки прямо на месте.
// Меню нативное — прозрачное окно виджета подогнано под контент, и всплывающее меню MUI обрезалось бы его краем.
import { Menu, type MenuItemConstructorOptions } from 'electron'
import {
  cardsLookDefaults,
  currentContext,
  effectiveLevel,
  effectiveMode,
  lookOf,
  lookPatch,
  PALETTE_PRESETS,
  type AppConfig,
  type CardKind,
  type ConfigPatch,
  type ContextLook
} from '../shared/config'
import { tr } from '../shared/i18n'
import { BUILTIN_PROFILES } from '../shared/pomodoro'
import { displayName } from '../renderer/src/lib/cities'
import { formatTime } from '../renderer/src/lib/time'
import { modeItems, type TrayActions } from './tray'

/** Популярные города для «Добавить город» (остальные — в настройках) */
const POPULAR_ZONES = [
  'Europe/London',
  'Europe/Berlin',
  'Europe/Paris',
  'Europe/Moscow',
  'Europe/Istanbul',
  'Asia/Dubai',
  'Asia/Kolkata',
  'Asia/Shanghai',
  'Asia/Tokyo',
  'Asia/Singapore',
  'Australia/Sydney',
  'America/New_York',
  'America/Chicago',
  'America/Denver',
  'America/Los_Angeles',
  'America/Sao_Paulo',
  'UTC'
]

export interface CardMenuDeps {
  getCfg(): AppConfig
  update(patch: ConfigPatch): void
  actions: TrayActions
  openCalendar(): void
  openQuickAdd(): void
  /** Вернуть отдельные карточки в общий ряд */
  arrangeCards(): void
  /** Сбросить все настройки (с подтверждением) */
  resetAll(): void
}

const CARD_TITLES: Record<CardKind, string> = {
  clocks: 'Часы',
  calendar: 'Календарь',
  pomodoro: 'Pomodoro',
  checklist: 'Чек-лист'
}

/** Видна ли карточка (в режиме «Карточки»; в остальных режимах те же флаги управляют блоками) */
export function cardVisible(cfg: AppConfig, card: CardKind): boolean {
  if (card === 'clocks') return cfg.view.showClocks
  if (card === 'calendar') return cfg.view.showCalendar
  if (card === 'checklist') return cfg.view.showChecklist
  return cfg.pomodoro.enabled && cfg.pomodoro.display === 'embedded' && cfg.pomodoro.visible
}

export function cardVisibilityPatch(card: CardKind, show: boolean): ConfigPatch {
  if (card === 'clocks') return { view: { showClocks: show } }
  if (card === 'calendar') return { view: { showCalendar: show } }
  if (card === 'checklist') return { view: { showChecklist: show } }
  return show ? { pomodoro: { enabled: true, display: 'embedded', visible: true } } : { pomodoro: { visible: false } }
}

function specificItems(card: CardKind, cfg: AppConfig, d: CardMenuDeps): MenuItemConstructorOptions[] {
  const set = (patch: ConfigPatch) => () => d.update(patch)
  if (card === 'clocks') {
    const now = new Date()
    const have = new Set(cfg.clocks.map((c) => c.timeZone))
    const add = POPULAR_ZONES.filter((z) => !have.has(z)).map<MenuItemConstructorOptions>((z) => {
      const t = formatTime(now, z, cfg.format.hour12, false)
      return {
        label: `${displayName(z, '')}\t${t.hm}${t.period ? ' ' + t.period : ''}`,
        click: () => d.update({ clocks: [...d.getCfg().clocks, { id: `c-${Date.now().toString(36)}`, timeZone: z, label: '' }] })
      }
    })
    return [
      { label: tr('Добавить город'), submenu: [...add, { type: 'separator' }, { label: tr('Другой город…'), click: () => d.actions.openSettings(0) }] },
      {
        label: tr('Убрать город'),
        enabled: cfg.clocks.length > 0,
        submenu: cfg.clocks.length
          ? cfg.clocks.map((c) => ({ label: displayName(c.timeZone, c.label), click: () => d.update({ clocks: d.getCfg().clocks.filter((x) => x.id !== c.id) }) }))
          : [{ label: '—', enabled: false }]
      },
      { type: 'separator' },
      { label: tr('12-часовой формат'), type: 'checkbox', checked: cfg.format.hour12, click: set({ format: { hour12: !cfg.format.hour12 } }) },
      { label: tr('Секунды'), type: 'checkbox', checked: cfg.format.showSeconds, click: set({ format: { showSeconds: !cfg.format.showSeconds } }) },
      { label: tr('Дата'), type: 'checkbox', checked: cfg.format.showDate, click: set({ format: { showDate: !cfg.format.showDate } }) },
      { label: tr('Название города'), type: 'checkbox', checked: cfg.format.showCity, click: set({ format: { showCity: !cfg.format.showCity } }) },
      { label: tr('Разница во времени'), type: 'checkbox', checked: cfg.format.showDiff, click: set({ format: { showDiff: !cfg.format.showDiff } }) },
      { label: tr('Индикатор дня и ночи'), type: 'checkbox', checked: cfg.format.showDayNight, click: set({ format: { showDayNight: !cfg.format.showDayNight } }) },
      { label: tr('Все настройки часов…'), click: () => d.actions.openSettings(0) }
    ]
  }
  if (card === 'calendar') {
    return [
      { label: tr('Номера недель'), type: 'checkbox', checked: cfg.calendar.showWeekNumbers, click: set({ calendar: { showWeekNumbers: !cfg.calendar.showWeekNumbers } }) },
      { label: tr('Дни соседних месяцев'), type: 'checkbox', checked: cfg.calendar.showAdjacent, click: set({ calendar: { showAdjacent: !cfg.calendar.showAdjacent } }) },
      { type: 'separator' },
      { label: tr('Быстрое событие / напоминание…'), click: () => d.openQuickAdd() },
      { label: tr('Календарь и заметки…'), click: () => d.openCalendar() },
      { label: tr('Все настройки календаря…'), click: () => d.actions.openSettings(5) }
    ]
  }
  if (card === 'pomodoro') {
    const pm = cfg.pomodoro
    const idle = d.actions.pomodoroState().phase === 'idle'
    return [
      ...[...BUILTIN_PROFILES, ...pm.profiles].map<MenuItemConstructorOptions>((p) => ({
        label: tr(p.name),
        type: 'radio',
        checked: pm.profileId === p.id,
        click: () => {
          d.update({ pomodoro: { profileId: p.id } })
          if (idle) d.actions.pomodoro('reset')
        }
      })),
      { type: 'separator' },
      { label: tr('Автостарт перерывов'), type: 'checkbox', checked: pm.autoStartBreaks, click: set({ pomodoro: { autoStartBreaks: !pm.autoStartBreaks } }) },
      { label: tr('Автостарт работы'), type: 'checkbox', checked: pm.autoStartWork, click: set({ pomodoro: { autoStartWork: !pm.autoStartWork } }) },
      { label: tr('Сбросить таймер'), enabled: !idle, click: () => d.actions.pomodoro('reset') },
      { label: tr('В отдельное окно'), click: () => d.actions.setPomodoroDisplay('detached') },
      { label: tr('Все настройки Pomodoro…'), click: () => d.actions.openSettings(7) }
    ]
  }
  const done = cfg.checklist.items.filter((x) => x.done).length
  return [
    { label: tr('Скрыть выполненные'), type: 'checkbox', checked: cfg.checklist.hideDone, click: set({ checklist: { hideDone: !cfg.checklist.hideDone } }) },
    {
      label: done ? tr('Удалить выполненные ({n})', { n: done }) : tr('Удалить выполненные'),
      enabled: done > 0,
      click: () => d.update({ checklist: { items: d.getCfg().checklist.items.filter((x) => !x.done) } })
    }
  ]
}

/**
 * «Вид карточки»: полная / компактная / бейдж, ориентация бейджа и что он показывает.
 * Полный и компактный виды различаются у часов и Pomodoro в режиме «Отдельные карточки», у календаря — в карточках.
 */
export function viewItems(card: CardKind, cfg: AppConfig, d: Pick<CardMenuDeps, 'update'>): MenuItemConstructorOptions[] {
  const mode = effectiveMode(cfg)
  const b = cfg.badges[card] as AppConfig['badges'][CardKind] & Record<string, boolean>
  const badge = (p: Record<string, boolean>) => ({ badges: { [card]: p } }) as ConfigPatch
  const full = (label: string, checked: boolean, view: ConfigPatch['view'] = {}): MenuItemConstructorOptions => ({
    label,
    type: 'radio',
    checked: !b.on && checked,
    click: () => d.update({ ...badge({ on: false }), view })
  })
  const items: MenuItemConstructorOptions[] = []
  if (card === 'clocks' && mode === 'free') {
    items.push(full(tr('Крупные карточки'), cfg.view.freeClocks === 'cards', { freeClocks: 'cards' }), full(tr('Компактный список'), cfg.view.freeClocks === 'list', { freeClocks: 'list' }))
  } else if (card === 'pomodoro' && mode === 'free') {
    items.push(full(tr('Полная карточка'), cfg.view.freePomodoro === 'full', { freePomodoro: 'full' }), full(tr('Простое кольцо'), cfg.view.freePomodoro === 'simple', { freePomodoro: 'simple' }))
  } else if (card === 'calendar' && (mode === 'free' || mode === 'cards')) {
    items.push(full(tr('Сетка месяца'), cfg.view.cardsCalendar === 'month', { cardsCalendar: 'month' }), full(tr('Повестка'), cfg.view.cardsCalendar === 'agenda', { cardsCalendar: 'agenda' }))
  } else items.push(full(tr('Полная'), true))
  items.push({ label: tr('Бейдж'), type: 'radio', checked: b.on, click: () => d.update(badge({ on: true })) })
  items.push(
    { type: 'separator' },
    { label: tr('Бейдж горизонтальный'), type: 'radio', checked: !b.vertical, enabled: b.on, click: () => d.update(badge({ vertical: false })) },
    { label: tr('Бейдж вертикальный'), type: 'radio', checked: b.vertical, enabled: b.on, click: () => d.update(badge({ vertical: true })) }
  )
  const opts = BADGE_OPTIONS[card]
  if (opts.length) {
    items.push({ type: 'separator' }, { label: tr('В бейдже показывать'), enabled: false })
    for (const [key, label] of opts) items.push({ label: tr(label), type: 'checkbox', checked: b[key], enabled: b.on, click: () => d.update(badge({ [key]: !b[key] })) })
  }
  return items
}

/** Что можно включить в бейдже каждой карточки: поле настроек и подпись (ключ перевода) */
export const BADGE_OPTIONS: Record<CardKind, [string, string][]> = {
  clocks: [
    ['seconds', 'Секунды'],
    ['city', 'Название города']
  ],
  calendar: [
    ['weekday', 'День недели'],
    ['month', 'Месяц'],
    ['year', 'Год'],
    ['dot', 'Точка «есть дела сегодня»']
  ],
  pomodoro: [],
  checklist: []
}

/** «Сбросить»: расстановка карточек, вид карточек, вид текущего состояния и все настройки */
export function resetItems(cfg: AppConfig, d: Pick<CardMenuDeps, 'update' | 'arrangeCards' | 'resetAll'>): MenuItemConstructorOptions[] {
  const ctx = currentContext(cfg)
  return [
    { label: tr('Расставить карточки заново'), enabled: effectiveMode(cfg) === 'free', click: () => d.arrangeCards() },
    { label: tr('Вид карточек — как в начале'), click: () => d.update(cardsLookDefaults()) },
    { label: ctx === 'desktop' ? tr('Размер, цвет и фон на рабочем столе') : tr('Размер, цвет и фон поверх приложений'), click: () => d.update(lookPatch(ctx, { seedColor: '', bgOpacity: -1, opacity: 100, scale: 100 })) },
    { type: 'separator' },
    { label: tr('Сбросить все настройки…'), click: () => d.resetAll() }
  ]
}

/** Номер вкладки настроек «Рабочий стол и поверх окон» */
export const LOOK_TAB = 8

const SCALES = [75, 90, 100, 115, 130, 150]
const BG_OPACITIES = [0, 25, 50, 75, 100]
const OPACITIES = [40, 60, 80, 100]

/**
 * Быстрые настройки окна и вида для правого клика (большой виджет, карточки, мини-бейдж):
 * «Поверх всех окон», «Можно перемещать», авто-переключение и оформление текущего состояния.
 */
export function windowItems(cfg: AppConfig, d: Pick<CardMenuDeps, 'getCfg' | 'update' | 'actions'>): MenuItemConstructorOptions[] {
  const ctx = currentContext(cfg)
  const look = lookOf(cfg)
  const set = (l: Partial<ContextLook>) => () => d.update(lookPatch(ctx, l))
  const top = effectiveLevel(cfg) === 'top'
  const auto = cfg.view.autoSwitch
  return [
    {
      label: auto ? tr('Поверх всех окон (выключит авто-переключение)') : tr('Поверх всех окон'),
      type: 'checkbox',
      checked: top,
      click: () => d.update({ window: { level: top ? 'desktop' : 'top' }, ...(auto ? { view: { autoSwitch: false } } : {}) })
    },
    {
      label: tr('Можно перемещать'),
      type: 'checkbox',
      checked: !cfg.window.locked,
      click: () => d.update({ window: { locked: !d.getCfg().window.locked } })
    },
    {
      label: tr('Клики сквозь виджет'),
      sublabel: tr('Вернуть — из меню значка в трее'),
      type: 'checkbox',
      checked: cfg.window.clickThrough,
      click: () => d.update({ window: { clickThrough: !d.getCfg().window.clickThrough } })
    },
    {
      label: tr('Авто: рабочий стол ↔ поверх приложений'),
      type: 'checkbox',
      checked: auto,
      click: () => d.update({ view: { autoSwitch: !d.getCfg().view.autoSwitch } })
    },
    {
      label: tr('Призрак'),
      submenu: [
        { label: tr('Выключен'), type: 'radio' as const, checked: !cfg.window.ghost, click: () => d.update({ window: { ghost: false } }) },
        { label: tr('Тусклый, пока курсор в стороне'), type: 'radio' as const, checked: cfg.window.ghost && cfg.window.ghostWhen === 'away', click: () => d.update({ window: { ghost: true, ghostWhen: 'away' } }) },
        { label: tr('Тусклый под курсором'), type: 'radio' as const, checked: cfg.window.ghost && cfg.window.ghostWhen === 'hover', click: () => d.update({ window: { ghost: true, ghostWhen: 'hover' } }) }
      ]
    },
    { type: 'separator' },
    { label: ctx === 'desktop' ? tr('Вид на рабочем столе') : tr('Вид поверх приложений'), enabled: false },
    {
      label: tr('Размер'),
      submenu: SCALES.map((s) => ({ label: `${s} %`, type: 'radio' as const, checked: look.scale === s, click: set({ scale: s }) }))
    },
    {
      label: tr('Цвет'),
      submenu: [
        { label: tr('Из темы'), type: 'radio' as const, checked: !look.seedColor, click: set({ seedColor: '' }) },
        { type: 'separator' as const },
        ...PALETTE_PRESETS.map((p) => ({ label: p.name, type: 'radio' as const, checked: look.seedColor.toLowerCase() === p.color.toLowerCase(), click: set({ seedColor: p.color }) })),
        { label: tr('Свой цвет…'), click: () => d.actions.openSettings(LOOK_TAB) }
      ]
    },
    {
      label: tr('Фон'),
      submenu: [
        { label: tr('Из темы'), type: 'radio' as const, checked: look.bgOpacity < 0, click: set({ bgOpacity: -1 }) },
        { type: 'separator' as const },
        ...BG_OPACITIES.map((v) => ({ label: v === 0 ? tr('Без фона') : `${v} %`, type: 'radio' as const, checked: look.bgOpacity === v, click: set({ bgOpacity: v }) }))
      ]
    },
    {
      label: tr('Непрозрачность виджета'),
      submenu: OPACITIES.map((v) => ({ label: `${v} %`, type: 'radio' as const, checked: look.opacity === v, click: set({ opacity: v }) }))
    },
    { label: ctx === 'desktop' ? tr('Скрыть на рабочем столе') : tr('Скрыть поверх приложений'), click: set({ enabled: false }) },
    { label: tr('Настроить вид…'), click: () => d.actions.openSettings(LOOK_TAB) }
  ]
}

export function cardMenu(card: CardKind, d: CardMenuDeps): Menu {
  const cfg = d.getCfg()
  const kinds: CardKind[] = ['clocks', 'calendar', 'pomodoro', 'checklist']
  const free = effectiveMode(cfg) === 'free'
  return Menu.buildFromTemplate([
    { label: tr(CARD_TITLES[card]), enabled: false },
    { label: tr('Вид карточки'), submenu: viewItems(card, cfg, d) },
    { type: 'separator' },
    ...specificItems(card, cfg, d),
    { type: 'separator' },
    ...(free
      ? ([
          { label: tr('Эта карточка — поверх всех окон'), type: 'checkbox', checked: cfg.cardsOnTop[card], click: () => d.update({ cardsOnTop: { [card]: !d.getCfg().cardsOnTop[card] } } as ConfigPatch) },
          { label: tr('Перетаскивать только за ручку'), type: 'checkbox', checked: cfg.window.dragHandle, click: () => d.update({ window: { dragHandle: !d.getCfg().window.dragHandle } }) },
          { type: 'separator' }
        ] as MenuItemConstructorOptions[])
      : []),
    {
      label: tr('Карточки'),
      submenu: kinds.map((k) => ({
        label: tr(CARD_TITLES[k]),
        type: 'checkbox' as const,
        checked: cardVisible(cfg, k),
        click: () => d.update(cardVisibilityPatch(k, !cardVisible(d.getCfg(), k)))
      }))
    },
    { label: tr('Режим виджета'), submenu: modeItems(cfg, d.actions) },
    { label: tr('Окно и вид'), submenu: windowItems(cfg, d) },
    { label: tr('Сбросить'), submenu: resetItems(cfg, d) },
    { label: tr('Скрыть карточку'), click: () => d.update(cardVisibilityPatch(card, false)) }
  ])
}
