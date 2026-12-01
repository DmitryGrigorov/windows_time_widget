// Общая модель настроек для main-процесса и обоих окон.

export type LayoutMode = 'column' | 'row' | 'grid'
export type ThemeMode = 'light' | 'dark' | 'system'
export type WindowLevel = 'top' | 'normal' | 'desktop'
export type CardStyle = 'separate' | 'combined'

export interface ClockEntry {
  id: string
  timeZone: string
  /** Пользовательское имя ("Офис в Берлине"); пустая строка = имя по умолчанию */
  label: string
}

/** Специальное значение timeZone: «системный пояс этого компьютера» */
export const LOCAL_ZONE = 'local'

/**
 * Уровни детализации виджета:
 * pill — мини-бейдж (капсула), agenda — часы + повестка, month — часы + сетка месяца, split — часы и сетка слева, повестка справа,
 * cards — ряд одинаковых карточек (часы, календарь, Pomodoro, чек-лист) с меню ⋯,
 * free — те же блоки отдельными окнами: каждое перетаскивается по рабочему столу само по себе
 */
export type ViewMode = 'pill' | 'agenda' | 'month' | 'split' | 'cards' | 'free'
export const VIEW_MODES: ViewMode[] = ['pill', 'agenda', 'month', 'split', 'cards', 'free']

/** Карточки режима «Ряд карточек» (порядок отображения) */
export type CardKind = 'clocks' | 'calendar' | 'pomodoro' | 'checklist'
export const CARD_KINDS: CardKind[] = ['clocks', 'calendar', 'pomodoro', 'checklist']
export interface CardBadge {
  on: boolean
  vertical: boolean
}

/** Пункт чек-листа: простая задача без даты */
export interface ChecklistItem {
  id: string
  text: string
  done: boolean
}

export type CalendarProvider = 'google' | 'outlook' | 'yandex' | 'icloud' | 'other'
export const CALENDAR_PROVIDERS: CalendarProvider[] = ['google', 'outlook', 'yandex', 'icloud', 'other']

/**
 * Внешний календарь (только чтение): подписка на .ics по ссылке или календарь CalDAV
 * (Яндекс, iCloud — логин и пароль приложения; url — адрес коллекции календаря)
 */
export interface CalendarSource {
  id: string
  name: string
  url: string
  color: string
  enabled: boolean
  provider: CalendarProvider
  /** CalDAV: логин и пароль приложения, зашифрованный safeStorage (DPAPI) в main — открытым не хранится */
  caldav?: { user: string; secret: string }
}

export type ProductionCountry = 'ru' | 'by' | 'kz' | 'uz'

import { BUILTIN_PROFILES, type PomoProfile } from './pomodoro'
export type { PomoProfile }

export interface FontSpec {
  size: number
  weight: number
}

/**
 * Где сейчас виджет: desktop — на рабочем столе (при авто-переключении — пока активен рабочий стол,
 * без него — уровни «Обычное окно» и «Рабочий стол»), app — «внешний» виджет поверх приложений.
 */
export type WidgetContext = 'desktop' | 'app'
export const WIDGET_CONTEXTS: WidgetContext[] = ['desktop', 'app']

/** Оформление виджета в одном из состояний (поверх вкладки «Тема») */
export interface ContextLook {
  /** Показывать виджет в этом состоянии */
  enabled: boolean
  /** Исходный цвет Material You; пусто — из вкладки «Тема» */
  seedColor: string
  /** Непрозрачность подложки, 0..100; -1 — из вкладки «Тема» */
  bgOpacity: number
  /** Непрозрачность всего виджета, 20..100 */
  opacity: number
  /** Масштаб, % (50..200) */
  scale: number
}

export interface AppConfig {
  version: 1
  /** Оформление и видимость отдельно для рабочего стола и для виджета поверх приложений */
  contexts: Record<WidgetContext, ContextLook>
  /** Режим «Отдельные карточки»: сохранённые позиции окон карточек */
  cardWindows: Record<CardKind, { x?: number; y?: number }>
  /**
   * Вид «Бейдж» у блоков (во всех раскладках): самый компактный вид — только главное. vertical — столбиком.
   * Клик по бейджу раскрывает карточку целиком.
   */
  badges: {
    clocks: CardBadge & { seconds: boolean; city: boolean }
    calendar: CardBadge & { weekday: boolean; month: boolean; year: boolean; dot: boolean }
    pomodoro: CardBadge
    checklist: CardBadge
  }
  /** Режим «Отдельные карточки»: эта карточка всегда поверх всех окон, даже когда остальные на рабочем столе */
  cardsOnTop: Record<CardKind, boolean>
  /** Язык интерфейса */
  language: 'ru' | 'en'
  /** Главные (локальные) часы */
  /** timeZone: основной пояс часов (IANA); пусто — как в системе. От него считаются разницы «+3 ч» и «Завтра» */
  local: { show: boolean; label: string; timeZone: string }
  clocks: ClockEntry[]
  format: {
    hour12: boolean
    showSeconds: boolean
    showDate: boolean
    showDiff: boolean
    showDayNight: boolean
    /** Название города / пояса над временем */
    showCity: boolean
  }
  layout: {
    mode: LayoutMode
    gridColumns: number
    emphasizeMain: boolean
    cardStyle: CardStyle
    /**
     * Раскладки в две колонки («часы слева, календарь справа», Split View): выравнивать колонки по высоте —
     * последний блок короткой колонки растягивается до низа длинной, чтобы не было «ступеньки»
     */
    equalColumns: boolean
    gap: number
    padding: number
    radius: number
  }
  theme: {
    mode: ThemeMode
    /** Исходный цвет Material You (hex) */
    seedColor: string
    /** Прозрачность подложки, 0..100 */
    bgOpacity: number
    /** Непрозрачность текста, 0..100 */
    textOpacity: number
    /** Размытие подложки, px */
    blur: number
    /**
     * Стекло: Windows размывает то, что ЗА окном (обои, окна). Включено всегда — просто прозрачных виджетов нет
     * (решение пользователя: они сливаются с фоном); выключателя в интерфейсе нет, поле оставлено для тестов.
     * Прозрачным виджет бывает только в тусклом состоянии «Призрака». Размытие занимает всё окно, углы — системные.
     */
    backdrop: boolean
    /** Сила тени под цифрами, 0..100 */
    textShadow: number
  }
  fonts: {
    family: string
    main: FontSpec
    secondary: FontSpec
    label: FontSpec
  }
  /** Режимы детализации */
  view: {
    /** Режим на обычном уровне и на рабочем столе */
    mode: ViewMode
    /** Режим, когда виджет «Поверх всех окон»; same — как обычно */
    topMode: ViewMode | 'same'
    /** Как расположить блок календаря/повестки относительно часов */
    blocks: 'below' | 'side' | 'tabs'
    /** Сколько дней показывать в повестке */
    agendaHorizon: 'today' | '3days' | 'week'
    /** Какие блоки показывать в подробных режимах */
    showClocks: boolean
    showCalendar: boolean
    /** Карточка чек-листа (режим «Карточки») */
    showChecklist: boolean
    /** Что показывает карточка календаря в режиме «Карточки» */
    cardsCalendar: 'month' | 'agenda'
    /** Режим «Отдельные карточки»: часы крупными карточками или компактным списком */
    freeClocks: 'cards' | 'list'
    /** Режим «Отдельные карточки»: полная карточка Pomodoro (задача, быстрый старт) или простое кольцо */
    freePomodoro: 'full' | 'simple'
    /**
     * Авто: пока активен рабочий стол — подробный режим (mode) на своём уровне окна;
     * как только активно любое приложение — appMode (мини-бейдж) поверх окон
     */
    autoSwitch: boolean
    /** active — любое активное приложение; covered — только если окно приложения перекрывает виджет */
    autoTrigger: 'active' | 'covered'
    appMode: ViewMode
    /** Текущее состояние авто-переключения (ведёт main, в окнах только читается) */
    autoState: 'desktop' | 'app'
  }
  /** Мини-бейдж: компактная капсула поверх окон */
  compact: {
    /** Собственный список поясов мини-часов (не зависит от большого виджета) */
    zones: ClockEntry[]
    /** single — только рабочая зона, all — все из списка */
    display: 'single' | 'all'
    /** id рабочей зоны для режима single */
    activeId: string
    orientation: 'row' | 'column'
    fontSize: number
    showSeconds: boolean
    /** Клики по капсуле проходят сквозь неё (мышь ловит только ручка); выкл. — правая кнопка работает на всей капсуле */
    clickThrough: boolean
    /** Под курсором часы становятся почти прозрачными и пропускают клики */
    fadeOnHover: boolean
    fadeOpacity: number
    /** В капсуле: дата и таймер до ближайшего события */
    showDate: boolean
    showNextEvent: boolean
    /** Дополнительные сегменты капсулы */
    showWeek: boolean
    showTasks: boolean
    showHoliday: boolean
    showDnd: boolean
    showPomodoro: boolean
    /** Кнопки «Старт/Пауза» и «Пропустить» Pomodoro прямо в капсуле */
    pomodoroControls: boolean
    /** Непрозрачность капсулы, %; 0 — как у темы виджета */
    bgOpacity: number
    /** Угол, к которому прижимается капсула при сбросе позиции */
    anchor: 'top-right' | 'top-center' | 'top-left' | 'bottom-right' | 'bottom-center' | 'bottom-left'
    /** Двойной клик по ручке */
    gripAction: 'settings' | 'flyout' | 'calendar'
  }
  window: {
    level: WindowLevel
    /** Позиция закреплена: виджет нельзя перетащить, но клики и правая кнопка работают */
    locked: boolean
    /** Клики проходят сквозь виджет к окнам под ним (вернуть — из меню трея) */
    clickThrough: boolean
    /** Режим «Призрака»: виджет полупрозрачный */
    ghost: boolean
    /** Когда: away — пока курсор не на виджете (при наведении яркий), hover — наоборот, под курсором */
    ghostWhen: 'away' | 'hover'
    ghostOpacity: number
    /** Отдельные карточки перетаскиваются только за ручку сверху (иначе — за любое место) */
    dragHandle: boolean
    x?: number
    y?: number
    /** Отдельная позиция мини-часов */
    compactX?: number
    compactY?: number
  }
  /** Календарь, источники событий и производственный календарь */
  calendar: {
    /** 1 — неделя с понедельника, 0 — с воскресенья */
    weekStart: 0 | 1
    showWeekNumbers: boolean
    showAdjacent: boolean
    highlightWeekends: boolean
    /** Цвет точек событий и выходных; пусто — из темы */
    eventColor: string
    weekendColor: string
    /** Встроенный планировщик (задачи и события в notes.json) */
    localEnabled: boolean
    localColor: string
    sources: CalendarSource[]
    /** Период синхронизации внешних календарей, минут */
    syncMinutes: number
    production: { enabled: boolean; country: ProductionCountry; showShortened: boolean }
  }
  notifications: {
    enabled: boolean
    /** За сколько минут напоминать (0 — в момент начала) */
    leads: number[]
    /** Сколько секунд держать карточку; 0 — пока не закроют */
    durationSec: number
    /** «Не беспокоить» до этого момента (мс), 0 — выключено */
    dndUntil: number
    /** Искать ссылки Zoom / Meet / Teams / Телемост и показывать «Подключиться» */
    detectLinks: boolean
  }
  /** Pomodoro и фокус */
  pomodoro: {
    enabled: boolean
    /** embedded — блок в общем виджете; detached — отдельное плавающее окно */
    display: 'embedded' | 'detached'
    /** Показывать карточку таймера в хабе, даже когда таймер не запущен */
    showWhenIdle: boolean
    /** Мини-таймер виден (горячая клавиша «Показать/скрыть») */
    visible: boolean
    profileId: string
    /** Свои профили; встроенные пресеты — BUILTIN_PROFILES */
    profiles: PomoProfile[]
    autoStartBreaks: boolean
    autoStartWork: boolean
    pauseOnLock: boolean
    pauseOnAfk: boolean
    afkMinutes: number
    /** На время фокуса глушить напоминания о событиях без видеозвонка */
    muteDuringFocus: boolean
    /** Записывать завершённые сессии в календарь блоками времени */
    logToCalendar: boolean
    /** Отметить задачу выполненной после N сессий (0 — не отмечать) */
    autoCompleteAfter: number
    sound: 'gong' | 'bell' | 'system' | 'none'
    soundVolume: number
    ambient: 'off' | 'white' | 'pink' | 'brown' | 'rain' | 'tick'
    ambientVolume: number
    ambientOnlyFocus: boolean
    /** Цвета фаз; пусто — из темы (Primary для работы, Tertiary для отдыха) */
    workColor: string
    breakColor: string
    window: {
      style: 'pill' | 'card'
      scale: number
      opacity: number
      alwaysOnTop: boolean
      clickThrough: boolean
      x?: number
      y?: number
    }
  }
  /** Глобальные горячие клавиши (формат Electron Accelerator), пусто — не назначено */
  hotkeys: {
    cycleMode: string
    quickAdd: string
    flyout: string
    pomodoroToggle: string
    pomodoroWindow: string
  }
  system: {
    autostart: boolean
    /** Проверка новой версии на GitHub (только уведомление); skipped — версия, которую просили не предлагать */
    updates: { check: boolean; skipped: string }
  }
  /** Чек-лист: простые дела без даты */
  checklist: {
    items: ChecklistItem[]
    hideDone: boolean
  }
}

export const PALETTE_PRESETS: { name: string; color: string }[] = [
  { name: 'Indigo', color: '#3F51B5' },
  { name: 'Teal', color: '#009688' },
  { name: 'Deep Purple', color: '#673AB7' },
  { name: 'Orange', color: '#FF9800' },
  { name: 'Rose', color: '#E91E63' }
]

export const PRESET_FONTS = ['Roboto', 'Roboto Mono', 'Google Sans', 'Inter', 'JetBrains Mono']

/**
 * Настройки по умолчанию — сняты с рабочей конфигурации пользователя (29.11.2026).
 * Не переносились: позиции окон (x/y, compactX/Y) и автозапуск — они зависят от конкретного компьютера.
 */
export const DEFAULT_CONFIG: AppConfig = {
  version: 1,
  contexts: {
    desktop: { enabled: true, seedColor: '', bgOpacity: -1, opacity: 100, scale: 100 },
    app: { enabled: true, seedColor: '', bgOpacity: -1, opacity: 100, scale: 100 }
  },
  cardWindows: { clocks: {}, calendar: {}, pomodoro: {}, checklist: {} },
  badges: {
    clocks: { on: false, vertical: false, seconds: false, city: false },
    calendar: { on: false, vertical: false, weekday: true, month: false, year: false, dot: true },
    pomodoro: { on: false, vertical: false },
    checklist: { on: false, vertical: false }
  },
  cardsOnTop: { clocks: false, calendar: false, pomodoro: false, checklist: false },
  language: 'ru',
  local: { show: false, label: 'Хелсинки', timeZone: '' },
  clocks: [{ id: 'c-moscow', timeZone: 'Europe/Moscow', label: '' }],
  format: {
    hour12: false,
    showSeconds: true,
    showDate: true,
    showDiff: true,
    showDayNight: true,
    showCity: true
  },
  layout: {
    mode: 'column',
    gridColumns: 2,
    emphasizeMain: true,
    cardStyle: 'separate',
    equalColumns: true,
    gap: 8,
    padding: 16,
    radius: 24
  },
  theme: {
    mode: 'system',
    seedColor: '#3F51B5',
    bgOpacity: 55,
    textOpacity: 100,
    blur: 16,
    backdrop: true,
    textShadow: 0
  },
  fonts: {
    family: 'Roboto',
    main: { size: 56, weight: 300 },
    secondary: { size: 30, weight: 400 },
    label: { size: 13, weight: 500 }
  },
  view: {
    mode: 'month',
    topMode: 'same',
    blocks: 'below',
    agendaHorizon: '3days',
    showClocks: true,
    showCalendar: true,
    showChecklist: true,
    cardsCalendar: 'month',
    freeClocks: 'cards',
    freePomodoro: 'full',
    autoSwitch: false,
    autoTrigger: 'active',
    appMode: 'agenda',
    autoState: 'desktop'
  },
  compact: {
    zones: [
      { id: 'm-local', timeZone: LOCAL_ZONE, label: 'Хелсинки' },
      { id: 'm-moscow', timeZone: 'Europe/Moscow', label: '' }
    ],
    display: 'single',
    activeId: 'm-moscow',
    orientation: 'column',
    fontSize: 18,
    showSeconds: true,
    clickThrough: true,
    fadeOnHover: false,
    fadeOpacity: 15,
    showDate: true,
    showNextEvent: true,
    showWeek: true,
    showTasks: true,
    showHoliday: true,
    showDnd: true,
    showPomodoro: true,
    pomodoroControls: true,
    bgOpacity: 0,
    anchor: 'top-right',
    gripAction: 'flyout'
  },
  window: {
    level: 'desktop',
    locked: false,
    clickThrough: false,
    ghost: false,
    ghostWhen: 'away',
    ghostOpacity: 20,
    dragHandle: true
  },
  calendar: {
    weekStart: 1,
    showWeekNumbers: true,
    showAdjacent: true,
    highlightWeekends: true,
    eventColor: '',
    weekendColor: '',
    localEnabled: true,
    localColor: '#3F51B5',
    sources: [],
    syncMinutes: 30,
    production: { enabled: true, country: 'ru', showShortened: true }
  },
  notifications: { enabled: true, leads: [15, 5], durationSec: 0, dndUntil: 0, detectLinks: true },
  pomodoro: {
    enabled: false,
    display: 'embedded',
    showWhenIdle: true,
    visible: true,
    profileId: 'classic',
    profiles: [],
    autoStartBreaks: true,
    autoStartWork: false,
    pauseOnLock: true,
    pauseOnAfk: true,
    afkMinutes: 5,
    muteDuringFocus: true,
    logToCalendar: true,
    autoCompleteAfter: 0,
    sound: 'gong',
    soundVolume: 60,
    ambient: 'tick',
    ambientVolume: 35,
    ambientOnlyFocus: true,
    workColor: '',
    breakColor: '',
    window: { style: 'card', scale: 1, opacity: 100, alwaysOnTop: true, clickThrough: false }
  },
  hotkeys: { cycleMode: 'Ctrl+Alt+W', quickAdd: 'Ctrl+Alt+N', flyout: 'Ctrl+Alt+C', pomodoroToggle: 'Ctrl+Alt+P', pomodoroWindow: 'Ctrl+Alt+O' },
  system: { autostart: false, updates: { check: true, skipped: '' } },
  checklist: { items: [], hideDone: false }
}

type DeepPartial<T> = { [K in keyof T]?: T[K] extends object ? (T[K] extends unknown[] ? T[K] : DeepPartial<T[K]>) : T[K] }
export type ConfigPatch = DeepPartial<AppConfig>

const isPlainObject = (v: unknown): v is Record<string, unknown> =>
  typeof v === 'object' && v !== null && !Array.isArray(v)

/** Глубокое слияние: массивы заменяются целиком, неизвестные ключи отбрасываются */
export function mergeConfig<T>(base: T, patch: unknown): T {
  if (!isPlainObject(base) || !isPlainObject(patch)) return base
  const out: Record<string, unknown> = { ...base }
  for (const key of Object.keys(patch)) {
    const pv = patch[key]
    if (pv === undefined) continue
    if (!(key in base) && !['x', 'y', 'compactX', 'compactY'].includes(key)) continue
    const bv = (base as Record<string, unknown>)[key]
    out[key] = isPlainObject(bv) ? mergeConfig(bv, pv) : pv
  }
  return out as T
}

/** Приводит произвольный JSON (например, импортированный файл) к валидному конфигу */
function cleanEntry(c: ClockEntry, i: number): ClockEntry {
  return { id: typeof c.id === 'string' && c.id ? c.id : `z-${Date.now()}-${i}`, timeZone: c.timeZone, label: typeof c.label === 'string' ? c.label : '' }
}

const clamp = (v: unknown, min: number, max: number, def: number) =>
  typeof v === 'number' && Number.isFinite(v) ? Math.min(max, Math.max(min, v)) : def

/** Сброс настроек: вид и поведение — по умолчанию; города, календари, чек-лист, язык, горячие клавиши и автозапуск остаются */
export function resetKeepingData(cfg: AppConfig): AppConfig {
  return {
    ...structuredClone(DEFAULT_CONFIG),
    language: cfg.language,
    local: cfg.local,
    clocks: cfg.clocks,
    calendar: cfg.calendar,
    compact: { ...structuredClone(DEFAULT_CONFIG.compact), zones: cfg.compact.zones, activeId: cfg.compact.activeId },
    checklist: cfg.checklist,
    hotkeys: cfg.hotkeys,
    system: cfg.system
  }
}

/** Вид карточек по умолчанию: без бейджей, полные карточки, ни одна не закреплена поверх окон */
export const cardsLookDefaults = (): ConfigPatch => ({
  badges: structuredClone(DEFAULT_CONFIG.badges),
  cardsOnTop: structuredClone(DEFAULT_CONFIG.cardsOnTop),
  view: { freeClocks: DEFAULT_CONFIG.view.freeClocks, freePomodoro: DEFAULT_CONFIG.view.freePomodoro, cardsCalendar: DEFAULT_CONFIG.view.cardsCalendar }
})

/** Активный профиль Pomodoro (встроенный пресет или свой) */
export function activeProfile(cfg: AppConfig): PomoProfile {
  return [...BUILTIN_PROFILES, ...cfg.pomodoro.profiles].find((p) => p.id === cfg.pomodoro.profileId) ?? BUILTIN_PROFILES[0]
}

export function normalizeConfig(raw: unknown): AppConfig {
  const cfg = mergeConfig(structuredClone(DEFAULT_CONFIG), raw)
  const rawObj = isPlainObject(raw) ? raw : {}
  const rawCompact = isPlainObject(rawObj.compact) ? rawObj.compact : {}
  // Миграция с версии со «звёздочками»: избранные пояса становятся списком мини-часов
  if (!Array.isArray(rawCompact.zones) && Array.isArray(rawObj.clocks)) {
    const local = isPlainObject(rawObj.local) ? rawObj.local : {}
    const favs = (rawObj.clocks as Record<string, unknown>[]).filter((c) => isPlainObject(c) && c.favorite === true && typeof c.timeZone === 'string')
    if (favs.length || local.favorite === true) {
      cfg.compact.zones = [
        ...(local.favorite === true ? [{ id: 'm-local', timeZone: LOCAL_ZONE, label: typeof local.label === 'string' ? local.label : '' }] : []),
        ...favs.map((c) => ({ id: `m-${String(c.id)}`, timeZone: c.timeZone as string, label: typeof c.label === 'string' ? c.label : '' }))
      ]
    }
  }
  // Миграция: раньше «Заблокировать позицию» означало ещё и «клики сквозь виджет» — сохраняем прежнее поведение
  const rawWindow = isPlainObject(rawObj.window) ? rawObj.window : {}
  if (rawWindow.locked === true && rawWindow.clickThrough === undefined) cfg.window.clickThrough = true
  if (cfg.window.ghostWhen !== 'hover') cfg.window.ghostWhen = rawWindow.ghostWhen === undefined && rawWindow.ghost === true ? 'hover' : 'away'
  if (!Array.isArray(cfg.compact.zones)) cfg.compact.zones = []
  cfg.compact.zones = cfg.compact.zones.filter((c): c is ClockEntry => isPlainObject(c) && typeof c.timeZone === 'string').map(cleanEntry)
  if (cfg.language !== 'en') cfg.language = 'ru'
  // Миграция: старый переключатель мини-часов (compact.mode) и «календарь в виджете» → режимы детализации
  if (!isPlainObject(rawObj.view) && isPlainObject(rawObj.compact)) {
    const rawCal = isPlainObject(rawObj.calendar) ? rawObj.calendar : {}
    const base: ViewMode = rawCal.showInWidget === false ? 'agenda' : 'month'
    const old = rawCompact.mode
    cfg.view.mode = old === 'on' ? 'pill' : base
    cfg.view.topMode = old === 'off' ? 'same' : 'pill'
  }
  if (!VIEW_MODES.includes(cfg.view.mode)) cfg.view.mode = 'month'
  if (cfg.view.topMode !== 'same' && !VIEW_MODES.includes(cfg.view.topMode)) cfg.view.topMode = 'pill'
  if (!['below', 'side', 'tabs'].includes(cfg.view.blocks)) cfg.view.blocks = 'below'
  if (cfg.view.cardsCalendar !== 'agenda') cfg.view.cardsCalendar = 'month'
  if (cfg.view.freeClocks !== 'list') cfg.view.freeClocks = 'cards'
  if (cfg.view.freePomodoro !== 'simple') cfg.view.freePomodoro = 'full'
  if (!Array.isArray(cfg.checklist.items)) cfg.checklist.items = []
  cfg.checklist.items = cfg.checklist.items
    .filter((x): x is ChecklistItem => isPlainObject(x) && typeof x.text === 'string')
    .slice(0, 200)
    .map((x, i) => ({ id: typeof x.id === 'string' && x.id ? x.id : `ck-${Date.now()}-${i}`, text: x.text.slice(0, 500), done: x.done === true }))
  if (!['today', '3days', 'week'].includes(cfg.view.agendaHorizon)) cfg.view.agendaHorizon = '3days'
  if (!VIEW_MODES.includes(cfg.view.appMode)) cfg.view.appMode = 'pill'
  if (cfg.view.autoState !== 'app') cfg.view.autoState = 'desktop'
  if (cfg.view.autoTrigger !== 'covered') cfg.view.autoTrigger = 'active'
  if (!['top-right', 'top-center', 'top-left', 'bottom-right', 'bottom-center', 'bottom-left'].includes(cfg.compact.anchor)) cfg.compact.anchor = 'top-right'
  if (!['settings', 'flyout', 'calendar'].includes(cfg.compact.gripAction)) cfg.compact.gripAction = 'flyout'
  cfg.compact.bgOpacity = clamp(cfg.compact.bgOpacity, 0, 100, 0)
  const cal = cfg.calendar
  cal.weekStart = cal.weekStart === 0 ? 0 : 1
  if (!Array.isArray(cal.sources)) cal.sources = []
  cal.sources = cal.sources
    .filter((x): x is CalendarSource => isPlainObject(x) && typeof x.url === 'string')
    .map((x, i) => ({
      id: typeof x.id === 'string' && x.id ? x.id : `s-${Date.now()}-${i}`,
      name: typeof x.name === 'string' ? x.name : '',
      url: x.url.trim(),
      color: typeof x.color === 'string' && x.color ? x.color : '#0B8043',
      enabled: x.enabled !== false,
      provider: CALENDAR_PROVIDERS.includes(x.provider) ? x.provider : 'other',
      ...(isPlainObject(x.caldav) && typeof x.caldav.user === 'string' && typeof x.caldav.secret === 'string' ? { caldav: { user: x.caldav.user, secret: x.caldav.secret } } : {})
    }))
  if (!['ru', 'by', 'kz', 'uz'].includes(cal.production.country)) cal.production.country = 'ru'
  const n = cfg.notifications
  n.leads = Array.isArray(n.leads) ? [...new Set(n.leads.filter((v) => typeof v === 'number' && v >= 0 && v <= 1440))].sort((a, b) => b - a) : [15, 5]
  for (const k of ['cycleMode', 'quickAdd', 'flyout', 'pomodoroToggle', 'pomodoroWindow'] as const) if (typeof cfg.hotkeys[k] !== 'string') cfg.hotkeys[k] = ''
  const pm = cfg.pomodoro
  if (!Array.isArray(pm.profiles)) pm.profiles = []
  pm.profiles = pm.profiles
    .filter((p): p is PomoProfile => isPlainObject(p) && typeof p.id === 'string')
    .map((p) => ({
      id: p.id,
      name: typeof p.name === 'string' && p.name.trim() ? p.name.trim() : 'Мой профиль',
      work: clamp(p.work, 1, 240, 25),
      short: clamp(p.short, 1, 60, 5),
      long: clamp(p.long, 1, 120, 15),
      cycles: clamp(p.cycles, 1, 12, 4),
      flow: p.flow === true,
      flowRatio: clamp(p.flowRatio, 5, 60, 20)
    }))
  if (![...BUILTIN_PROFILES, ...pm.profiles].some((p) => p.id === pm.profileId)) pm.profileId = 'classic'
  pm.afkMinutes = clamp(pm.afkMinutes, 1, 60, 5)
  pm.autoCompleteAfter = clamp(pm.autoCompleteAfter, 0, 12, 0)
  pm.soundVolume = clamp(pm.soundVolume, 0, 100, 60)
  pm.ambientVolume = clamp(pm.ambientVolume, 0, 100, 35)
  pm.window.scale = clamp(pm.window.scale, 0.6, 2, 1)
  pm.window.opacity = clamp(pm.window.opacity, 20, 100, 100)
  if (!['embedded', 'detached'].includes(pm.display)) pm.display = 'embedded'
  if (cfg.compact.display !== 'single' && cfg.compact.display !== 'all') cfg.compact.display = 'all'
  if (!cfg.compact.zones.some((z) => z.id === cfg.compact.activeId)) cfg.compact.activeId = cfg.compact.zones[0]?.id ?? ''
  if (!Array.isArray(cfg.clocks)) cfg.clocks = []
  cfg.clocks = cfg.clocks
    .filter((c): c is ClockEntry => isPlainObject(c) && typeof c.timeZone === 'string')
    .map(cleanEntry)

  const t = cfg.theme
  t.bgOpacity = clamp(t.bgOpacity, 0, 100, 55)
  t.textOpacity = clamp(t.textOpacity, 10, 100, 100)
  t.blur = clamp(t.blur, 0, 60, 16)
  // Тени под цифрами больше нет (решение пользователя 30.11.2026: на стекле смотрится некрасиво); поле оставлено
  // ради старых файлов настроек и всегда равно 0
  t.textShadow = 0
  const cm = cfg.compact
  cm.fontSize = clamp(cm.fontSize, 10, 48, 18)
  cm.fadeOpacity = clamp(cm.fadeOpacity, 0, 90, 15)
  cal.syncMinutes = clamp(cal.syncMinutes, 5, 1440, 30)
  n.durationSec = clamp(n.durationSec, 0, 600, 0)
  n.dndUntil = clamp(n.dndUntil, 0, 8.64e15, 0)
  if (typeof cfg.local.timeZone !== 'string') cfg.local.timeZone = ''
  if (cfg.local.timeZone) {
    try {
      new Intl.DateTimeFormat('en', { timeZone: cfg.local.timeZone })
    } catch {
      cfg.local.timeZone = ''
    }
  }
  cfg.system.updates.check = cfg.system.updates.check !== false
  if (typeof cfg.system.updates.skipped !== 'string') cfg.system.updates.skipped = ''
  cfg.format.showCity = cfg.format.showCity !== false
  cfg.theme.backdrop = cfg.theme.backdrop !== false
  cfg.window.dragHandle = cfg.window.dragHandle !== false
  for (const k of CARD_KINDS) {
    // Бейджи: все поля — флаги; мусор заменяется умолчанием
    const def = DEFAULT_CONFIG.badges[k] as unknown as Record<string, boolean>
    const b = (isPlainObject(cfg.badges[k]) ? cfg.badges[k] : (cfg.badges[k] = structuredClone(DEFAULT_CONFIG.badges[k]) as never)) as unknown as Record<string, unknown>
    for (const f of Object.keys(def)) if (typeof b[f] !== 'boolean') b[f] = def[f]
    cfg.cardsOnTop[k] = cfg.cardsOnTop[k] === true
  }
  for (const k of CARD_KINDS) {
    const p = cfg.cardWindows[k]
    if (!isPlainObject(p)) cfg.cardWindows[k] = {}
    else for (const a of ['x', 'y'] as const) if (p[a] !== undefined && !Number.isFinite(p[a])) delete p[a]
  }
  for (const k of WIDGET_CONTEXTS) {
    const l = cfg.contexts[k]
    l.enabled = l.enabled !== false
    if (typeof l.seedColor !== 'string' || (l.seedColor && !/^#[0-9a-f]{6}$/i.test(l.seedColor))) l.seedColor = ''
    l.bgOpacity = l.bgOpacity === -1 ? -1 : clamp(l.bgOpacity, 0, 100, -1)
    l.opacity = clamp(l.opacity, 20, 100, 100)
    l.scale = clamp(l.scale, 50, 200, 100)
  }
  return cfg
}

/** В каком состоянии виджет сейчас: на рабочем столе или поверх приложений */
export function currentContext(cfg: AppConfig): WidgetContext {
  if (cfg.view.autoSwitch) return cfg.view.autoState === 'app' ? 'app' : 'desktop'
  return cfg.window.level === 'top' ? 'app' : 'desktop'
}

export const lookOf = (cfg: AppConfig, ctx: WidgetContext = currentContext(cfg)): ContextLook => cfg.contexts[ctx]

/** Конфиг с цветом и подложкой текущего состояния (для отрисовки виджета) */
export function withContextLook(cfg: AppConfig): AppConfig {
  const l = lookOf(cfg)
  if (!l.seedColor && l.bgOpacity < 0) return cfg
  const bg = l.bgOpacity >= 0 ? l.bgOpacity : undefined
  return {
    ...cfg,
    theme: { ...cfg.theme, ...(l.seedColor ? { seedColor: l.seedColor } : {}), ...(bg !== undefined ? { bgOpacity: bg } : {}) },
    // У мини-бейджа своя подложка (0 — как у темы): своё значение состояния важнее
    compact: bg !== undefined ? { ...cfg.compact, bgOpacity: bg } : cfg.compact
  }
}

/** Патч оформления состояния */
export const lookPatch = (ctx: WidgetContext, look: Partial<ContextLook>): ConfigPatch => ({ contexts: { [ctx]: look } })

/** Режим, который виджет показывает прямо сейчас (с учётом авто-переключения и уровня окна) */
export function effectiveMode(cfg: AppConfig): ViewMode {
  if (cfg.view.autoSwitch) return cfg.view.autoState === 'app' ? cfg.view.appMode : cfg.view.mode
  return cfg.window.level === 'top' && cfg.view.topMode !== 'same' ? cfg.view.topMode : cfg.view.mode
}

/** Уровень окна сейчас: при авто-переключении в приложениях — всегда «Поверх всех» */
export function effectiveLevel(cfg: AppConfig): WindowLevel {
  if (cfg.view.autoSwitch) return cfg.view.autoState === 'app' ? 'top' : cfg.window.level === 'top' ? 'desktop' : cfg.window.level
  return cfg.window.level
}

/** Патч, который меняет именно текущий режим (на уровне «Поверх всех» — topMode) */
export function modePatch(cfg: AppConfig, mode: ViewMode): ConfigPatch {
  if (cfg.view.autoSwitch) return cfg.view.autoState === 'app' ? { view: { appMode: mode } } : { view: { mode } }
  return cfg.window.level === 'top' && cfg.view.topMode !== 'same' ? { view: { topMode: mode } } : { view: { mode } }
}

export function nextMode(mode: ViewMode): ViewMode {
  return VIEW_MODES[(VIEW_MODES.indexOf(mode) + 1) % VIEW_MODES.length]
}

/** Показывать ли сейчас мини-бейдж вместо полного виджета */
export function isCompact(cfg: AppConfig): boolean {
  return effectiveMode(cfg) === 'pill'
}

export const isDnd = (cfg: AppConfig, now = Date.now()): boolean => cfg.notifications.dndUntil > now

import type { EventsSnapshot, NotifyCard } from './events'
import type { PomoSession, PomoTask, PomodoroState } from './pomodoro'

/** focus/break — подготовить фазу (на паузе); plus/minus — длительность текущей фазы ± шаг */
export type PomoCommand = 'start' | 'toggle' | 'pause' | 'resume' | 'reset' | 'skip' | 'stopFlow' | 'setTask' | 'focus' | 'break' | 'plus' | 'minus'
export const POMO_COMMANDS: PomoCommand[] = ['start', 'toggle', 'pause', 'resume', 'reset', 'skip', 'stopFlow', 'setTask', 'focus', 'break', 'plus', 'minus']

/** Состояние проверки новой версии (main → окна) */
export interface UpdateState {
  current: string
  /** Последняя опубликованная версия («1.2.0»), пусто — ещё не проверяли */
  latest: string
  newer: boolean
  /** Страница релиза */
  url: string
  /** Короткое описание релиза простым текстом */
  notes: string
  checking: boolean
  /** Время последней проверки (мс), 0 — не было */
  checkedAt: number
  error: string
  /** «Позже»: скрыто до следующего запуска или более новой версии */
  dismissed: boolean
}

/** API, которое preload выставляет в window.api */
export interface Note {
  id: string
  text: string
  done: boolean
  createdAt: number
  /** Время начала «HH:MM»; без него — задача на весь день */
  time?: string
  endTime?: string
  description?: string
  /** Приоритет: 1 — низкий, 2 — средний, 3 — высокий */
  priority?: 1 | 2 | 3
  tags?: string[]
  /** Повтор от даты, под которой задача хранится */
  repeat?: TaskRepeat
  /** Для повторяющихся задач — даты (YYYY-MM-DD), в которые экземпляр выполнен */
  doneOn?: string[]
}

export type TaskRepeat = 'daily' | 'weekdays' | 'weekly' | 'monthly' | 'yearly'
export const TASK_REPEATS: TaskRepeat[] = ['daily', 'weekdays', 'weekly', 'monthly', 'yearly']

export type NotesData = Record<string, Note[]>

export interface WidgetApi {
  getConfig(): Promise<AppConfig>
  updateConfig(patch: ConfigPatch): Promise<AppConfig>
  replaceConfig(cfg: AppConfig): Promise<AppConfig>
  onConfig(cb: (cfg: AppConfig) => void): () => void
  /** Виджет сообщает размер контента, чтобы окно подогналось */
  resizeWidget(width: number, height: number): void
  openSettings(): void
  resetPosition(): void
  /** Режим «Отдельные карточки»: собрать окна карточек в ряд в правом верхнем углу */
  arrangeCards(): void
  /** Окно отдельной карточки: бейдж раскрыт в карточку (временно, поверх соседних) или свёрнут обратно */
  cardExpanded(on: boolean): void
  /** Курсор над этим окном или ушёл с него — сообщает main (следит за положением курсора, пока включён «Призрак») */
  onHover(cb: (inside: boolean) => void): () => void
  /** Мини-часы: курсор над ручкой — окно ловит мышь, иначе клики проходят сквозь */
  setInteractive(interactive: boolean): void
  /** Ручное перетаскивание мини-часов за ручку */
  drag(phase: 'start' | 'move' | 'end'): void
  /** Меню быстрого выбора зоны (правый клик по ручке мини-часов) */
  showCompactMenu(): void
  /** Меню ⋯ карточки большого виджета (нативное, чтобы не обрезалось краем окна) */
  showCardMenu(card: CardKind): void
  /** Правый клик по свободному месту большого виджета: режим, «Поверх всех окон», «Можно перемещать», вид */
  showWidgetMenu(): void
  /** CalDAV: найти календари пользователя; secret — пароль, зашифрованный в main (для CalendarSource.caldav) */
  caldavDiscover(server: string, user: string, password: string): Promise<{ ok: boolean; error?: string; calendars: { url: string; name: string; color: string }[]; secret: string }>
  /** Main просит окно настроек открыть вкладку */
  onGotoTab(cb: (tab: number) => void): () => void
  exportConfig(): Promise<string | null>
  importConfig(): Promise<AppConfig | null>
  listSystemFonts(): Promise<string[]>
  configPath(): Promise<string>
  /** Заметки календаря: ключ — дата YYYY-MM-DD */
  getNotes(): Promise<NotesData>
  setDayNotes(date: string, notes: Note[]): Promise<NotesData>
  onNotes(cb: (notes: NotesData) => void): () => void
  /** Открыть окно календаря, при желании сразу на дате YYYY-MM-DD */
  openCalendar(date?: string, editId?: string): void
  onGotoDate(cb: (date: string, editId?: string) => void): () => void
  /** Повестка: локальные задачи + внешние календари + производственный календарь */
  getEvents(): Promise<EventsSnapshot>
  onEvents(cb: (snap: EventsSnapshot) => void): () => void
  syncCalendars(): Promise<void>
  /** Импорт .ics-файла в локальный планировщик; возвращает число событий */
  importIcs(): Promise<number | null>
  /** Открыть ссылку (только http/https) в браузере — «Подключиться» к встрече */
  openExternal(url: string): void
  openQuickAdd(date?: string): void
  /** Закрыть/спрятать текущее служебное окно (flyout, быстрое событие) */
  closeWindow(): void
  setMode(mode: ViewMode): void
  cycleMode(): void
  setDnd(mode: 'off' | 'hour' | 'day'): void
  toggleFlyout(): void
  onFlyoutShown(cb: () => void): () => void
  /** Значок трея с числом месяца (PNG для масштабов 100–200 %) */
  setTrayIcon(reps: { scale: number; dataUrl: string }[]): void
  getTaskbarLight(): Promise<boolean>
  getHotkeyStatus(): Promise<Record<keyof AppConfig['hotkeys'], 'ok' | 'busy' | 'invalid' | 'off'>>
  onNotifyCards(cb: (cards: NotifyCard[]) => void): () => void
  getNotifyCards(): Promise<NotifyCard[]>
  notifyAction(id: string, action: 'dismiss' | 'snooze' | 'dismissAll'): void
  testNotification(): void
  /** Проверка новой версии: состояние ведёт main */
  getUpdateState(): Promise<UpdateState>
  onUpdateState(cb: (s: UpdateState) => void): () => void
  /** «Проверить сейчас» */
  checkUpdate(): Promise<UpdateState>
  /** open — открыть страницу релиза в браузере (и скрыть карточку); later — скрыть до следующего запуска */
  updateAction(action: 'open' | 'later'): void
  /** Pomodoro: состояние живёт в main, окна только показывают и шлют команды */
  getPomodoro(): Promise<PomodoroState>
  onPomodoro(cb: (s: PomodoroState) => void): () => void
  pomodoro(cmd: PomoCommand, task?: PomoTask | null): void
  getPomodoroHistory(): Promise<PomoSession[]>
  clearPomodoroHistory(): Promise<void>
  /** Окно виджета проигрывает звуки (гонг/колокольчик) по сигналу из main */
  onChime(cb: (kind: string) => void): () => void
  previewSound(kind: string): void
}

declare global {
  interface Window {
    api: WidgetApi
  }
}
