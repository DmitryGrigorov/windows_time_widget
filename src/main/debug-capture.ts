import { app, BrowserWindow, type Menu } from 'electron'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

export interface CaptureHooks {
  widget: () => BrowserWindow | null
  openSettings: () => BrowserWindow
  openCalendar: () => BrowserWindow
  /** Показать всплывающее окно трея и вернуть его */
  flyout: () => BrowserWindow | null
  quick: () => BrowserWindow | null
  notify: () => BrowserWindow | null
  testNotification: () => void
  menus: () => Record<string, Menu | null>
  /** Меню ⋯ каждой карточки (для функционального теста) */
  cardMenus: () => Record<string, Menu>
  pomoWindow: () => BrowserWindow | null
  /** Окна режима «Отдельные карточки» */
  cardWindows: () => BrowserWindow[]
  /** Включено ли у окна системное размытие («стекло») */
  hasGlass: (win: BrowserWindow) => boolean
  /** Подменить положение курсора для слежения за наведением (null — настоящий курсор) */
  setFakeCursor: (p: { x: number; y: number } | null) => void
  /** Демо-история сессий за неделю (для графика статистики) */
  seedPomodoro: () => void
}

/**
 * Только для разработки: WCW_CAPTURE=<папка> npm start — сохраняет PNG-снимки всех окон и режимов,
 * дерево меню трея (menus.txt). Демо-данные пишутся только в dev-папку настроек.
 * WCW_ICS=<url> — дополнительно подключить внешний .ics для проверки синхронизации.
 */
/** Демо-тексты на языке снимков (WCW_LANG=en — английские) */
const EN = process.env.WCW_LANG === 'en'
const T = (ru: string, en: string) => (EN ? en : ru)

export async function debugCapture(h: CaptureHooks): Promise<void> {
  const dir = process.env.WCW_CAPTURE
  if (!dir || app.isPackaged) return
  mkdirSync(dir, { recursive: true })
  const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))
  const shot = async (win: BrowserWindow | null, name: string) => {
    // Перекрытое окно Chromium может не перерисовывать — выводим вперёд и даём кадр отрисоваться
    if (win && !win.isDestroyed() && win.isFocusable() && win.isVisible() && !win.isAlwaysOnTop()) {
      win.moveTop()
      win.webContents.invalidate()
      await wait(300)
    }
    // Ждём два кадра отрисовки (с ограничением по времени — у скрытых окон rAF может не прийти)
    if (win && !win.isDestroyed()) {
      await Promise.race([
        win.webContents.executeJavaScript('new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(() => r(1))))'),
        wait(1500)
      ])
    }
    // capturePage скрытого окна не завершается никогда — пропускаем такой снимок, а не вешаем весь захват
    if (!win || win.isDestroyed() || !win.isVisible()) return console.log('[capture] skipped (window hidden):', name)
    const img = await Promise.race([win.webContents.capturePage(), wait(5000).then(() => null)])
    if (img) writeFileSync(join(dir, `${name}.png`), img.toPNG())
    else console.log('[capture] timeout:', name)
  }
  await wait(2500)
  const settings = h.openSettings()
  // WCW_NARROW=1 — окно настроек минимальной ширины: проверка, что вёрстка не «скукоживается»
  if (process.env.WCW_NARROW) settings.setSize(760, 900)
  // WCW_POMO_TEST=1: проверка движка на реальном времени — сессия 1 мин → перерыв, история, лог в календарь
  if (process.env.WCW_POMO_TEST) {
    await wait(2500)
    const run = (code: string) => settings.webContents.executeJavaScript(code)
    await run(`window.api.updateConfig({ pomodoro: { enabled: true, logToCalendar: true, autoStartBreaks: true, profileId: 't1', profiles: [{ id: 't1', name: 'Тест', work: 1, short: 1, long: 1, cycles: 2, flow: false, flowRatio: 20 }] } })`)
    await run(`window.api.pomodoro('reset')`)
    await run(`window.api.pomodoro('start', { title: 'Тестовая задача', tag: 'qa' })`)
    const t0 = Date.now()
    console.log('[pomo-test] started', JSON.stringify(await run('window.api.getPomodoro()')))
    await wait(30_000)
    await run(`window.api.pomodoro('pause')`)
    await wait(5_000)
    await run(`window.api.pomodoro('resume')`)
    await wait(33_000)
    const s = await run('window.api.getPomodoro()')
    const hist = await run('window.api.getPomodoroHistory()')
    const ev = await run('window.api.getEvents()')
    const last = hist[hist.length - 1]
    const logged = (Object.values(ev.notes).flat() as { text: string }[]).filter((n) => n.text.includes('Тестовая задача'))
    console.log('[pomo-test] after', Math.round((Date.now() - t0) / 1000), 's: phase', s.phase, 'running', s.running, 'completedInSet', s.completedInSet, 'duration', s.duration)
    console.log('[pomo-test] last session', JSON.stringify(last), 'focus sec', last ? Math.round(last.ms / 1000) : null)
    console.log('[pomo-test] calendar block', JSON.stringify(logged))
    await run(`window.api.pomodoro('reset')`)
  }
  await wait(2500)
  const js = (code: string) => settings.webContents.executeJavaScript(code)
  // Демо-конфигурация для снимков (умолчания пользователя минималистичны: одни часы, Pomodoro выключен)
  await js(`window.api.updateConfig(${JSON.stringify({
    view: { autoSwitch: false, mode: 'month', topMode: 'pill' },
    window: { level: 'normal' },
    // WCW_THEME=light|dark — проверить все окна в нужной теме
    ...(process.env.WCW_THEME === 'light' || process.env.WCW_THEME === 'dark' ? { theme: { mode: process.env.WCW_THEME } } : {}),
    local: { show: true, label: '' },
    clocks: [
      { id: 'c-moscow', timeZone: 'Europe/Moscow', label: '' },
      { id: 'c-london', timeZone: 'Europe/London', label: '' },
      { id: 'c-ny', timeZone: 'America/New_York', label: '' },
      { id: 'c-tokyo', timeZone: 'Asia/Tokyo', label: '' }
    ],
    compact: {
      zones: [
        { id: 'm-local', timeZone: 'local', label: '' },
        { id: 'm-moscow', timeZone: 'Europe/Moscow', label: '' },
        { id: 'm-ny', timeZone: 'America/New_York', label: '' }
      ],
      display: 'all',
      orientation: 'row',
      showSeconds: false,
      fadeOnHover: true
    },
    pomodoro: { enabled: true, ambient: 'off' }
  })})`)
  await wait(800)

  // Демо-данные: события сегодня (одно — через 20 минут со ссылкой Meet), выполненная задача, завтра, через 3 дня
  await js(`(async () => {
    const k = (o) => { const d = new Date(); d.setDate(d.getDate() + o); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0') + '-' + String(d.getDate()).padStart(2, '0') }
    const hm = (min) => { const d = new Date(Date.now() + min * 60000); return String(d.getHours()).padStart(2, '0') + ':' + String(d.getMinutes()).padStart(2, '0') }
    const n = (text, extra = {}) => ({ id: Math.random().toString(36).slice(2), text, done: false, createdAt: Date.now(), ...extra })
    await window.api.setDayNotes(k(0), [
      n(${JSON.stringify(T('Созвон с Нью-Йорком', 'Call with New York'))}, { time: hm(20), endTime: hm(50), description: 'https://meet.google.com/abc-defg-hij' }),
      n(${JSON.stringify(T('Отправить отчёт', 'Send the report'))}, { done: true }),
      n(${JSON.stringify(T('Ревью дизайна', 'Design review'))}, { time: hm(180), endTime: hm(240), priority: 3, tags: [${JSON.stringify(T('работа', 'work'))}] })
    ])
    await window.api.setDayNotes(k(1), [n(${JSON.stringify(T('Планёрка', 'Stand-up'))}, { time: '10:00', endTime: '10:30', description: 'https://us02web.zoom.us/j/123456789' })])
    await window.api.setDayNotes(k(3), [n(${JSON.stringify(T('День рождения Ани', 'Anna’s birthday'))})])
    // Просроченная задача, повторяющаяся «по будням», приоритеты и теги — для снимков задач
    await window.api.setDayNotes(k(-2), [n(${JSON.stringify(T('Оплатить счёт за интернет', 'Pay the internet bill'))}, { priority: 2, tags: [${JSON.stringify(T('дом', 'home'))}] })])
    await window.api.setDayNotes(k(-7), [n(${JSON.stringify(T('Зарядка', 'Workout'))}, { time: '08:00', endTime: '08:20', repeat: 'daily', tags: [${JSON.stringify(T('здоровье', 'health'))}] })])
    const cfg = await window.api.getConfig()
    const url = ${JSON.stringify(process.env.WCW_ICS ?? '')}
    if (url && !cfg.calendar.sources.some((s) => s.url === url)) {
      await window.api.updateConfig({ calendar: { sources: [...cfg.calendar.sources, { id: 's-demo', name: ${JSON.stringify(T('Праздники (Google)', 'Holidays (Google)'))}, url, color: '#0B8043', enabled: true }] } })
    }
  })()`)
  await wait(6000)

  h.seedPomodoro()
  const original = await js('window.api.getConfig()')
  const modes: [string, object][] = [
    ['mode1-pill', { window: { level: 'normal' }, view: { mode: 'pill' } }],
    ['mode2-agenda', { window: { level: 'normal' }, view: { mode: 'agenda', blocks: 'below' } }],
    ['mode3-month', { window: { level: 'normal' }, view: { mode: 'month', blocks: 'below' } }],
    ['mode3-month-side', { window: { level: 'normal' }, view: { mode: 'month', blocks: 'side' } }],
    ['mode3-month-tabs', { window: { level: 'normal' }, view: { mode: 'month', blocks: 'tabs' } }],
    ['mode4-split', { window: { level: 'normal' }, view: { mode: 'split' } }],
    ['mode4-split-light', { window: { level: 'normal' }, view: { mode: 'split' }, theme: { mode: 'light', seedColor: '#009688', bgOpacity: 80 } }],
    ['combined-agenda', { window: { level: 'normal' }, view: { mode: 'agenda' }, layout: { cardStyle: 'combined' }, pomodoro: { visible: true, showWhenIdle: true } }],
    ['combined-split', { window: { level: 'normal' }, view: { mode: 'split' }, layout: { cardStyle: 'combined' } }],
    ['mode5-cards', { window: { level: 'normal' }, view: { mode: 'cards' }, checklist: { items: [
      { id: 'd1', text: T('Купить молоко', 'Buy milk'), done: false },
      { id: 'd2', text: T('Позвонить маме', 'Call mom'), done: true },
      { id: 'd3', text: T('Продлить домен', 'Renew the domain'), done: false }
    ] } }],
    ['mode5-cards-agenda', { window: { level: 'normal' }, view: { mode: 'cards', cardsCalendar: 'agenda', showChecklist: false } }],
    ['pill-rich', { window: { level: 'normal' }, view: { mode: 'pill' }, compact: { showWeek: true, showTasks: true, showHoliday: true, showDnd: true, pomodoroControls: true }, notifications: { dndUntil: Date.now() + 3_600_000 } }],
    // Свой вид состояния «рабочий стол»: цвет, масштаб 130 %, сплошной фон, непрозрачность 80 %
    ['look-desktop', { window: { level: 'normal' }, view: { mode: 'agenda', autoSwitch: false }, contexts: { desktop: { seedColor: '#E91E63', scale: 130, bgOpacity: 95, opacity: 80 } } }],
    ['look-pill-app', { window: { level: 'top' }, view: { mode: 'month', topMode: 'pill', autoSwitch: false }, contexts: { app: { enabled: true, seedColor: '#009688', scale: 150, bgOpacity: 100 } } }]
  ]
  // Авто-переключение: при захвате активно другое приложение → ожидаем «app» (мини-бейдж)
  await js(`window.api.updateConfig({ view: { autoSwitch: true, autoTrigger: 'active' } })`)
  await wait(2500)
  const auto = await js('window.api.getConfig()')
  console.log('[auto-test] autoState', auto.view.autoState, 'level', auto.window.level)
  await js(`window.api.replaceConfig(${JSON.stringify(original)})`)
  await wait(500)
  for (const [name, patch] of modes) {
    await js(`window.api.updateConfig(${JSON.stringify(patch)})`)
    await wait(1500)
    await shot(h.widget(), name)
    if (name.startsWith('look') || name === 'mode2-agenda' || name === 'mode1-pill') console.log('[look-test]', name, JSON.stringify(h.widget()?.getContentBounds()))
    await js(`window.api.replaceConfig(${JSON.stringify(original)})`)
    await wait(400)
  }

  // Режим «Отдельные карточки»: каждое окно карточки отдельным снимком + их положение на экране
  await js(`window.api.updateConfig({ window: { level: 'normal' }, view: { mode: 'free', autoSwitch: false }, pomodoro: { enabled: true, display: 'embedded', visible: true } })`)
  await wait(3500)
  for (const w of h.cardWindows()) {
    const kind = new URL(w.webContents.getURL()).hash.replace('#kind=', '')
    console.log('[free-test]', kind, 'visible', w.isVisible(), JSON.stringify(w.getBounds()))
    await shot(w, `free-${kind}`)
  }
  console.log('[free-test] widget visible', h.widget()?.isVisible())
  await js(`window.api.replaceConfig(${JSON.stringify(original)})`)
  await wait(800)

  // Бейджи карточек: в ряду карточек, в обычной раскладке и отдельными окнами
  const badgeAll = (vertical: boolean) => Object.fromEntries(['clocks', 'calendar', 'pomodoro', 'checklist'].map((k) => [k, { on: true, vertical, ...(k === 'clocks' ? { seconds: vertical, city: !vertical } : k === 'calendar' ? { month: true, year: vertical } : {}) }]))
  for (const [name, patch] of [
    ['badges-row-h', { view: { mode: 'cards' }, badges: badgeAll(false) }],
    ['badges-row-v', { view: { mode: 'cards' }, badges: badgeAll(true) }],
    ['badges-month-mixed', { view: { mode: 'month', blocks: 'side' }, badges: { ...badgeAll(true), calendar: { on: false } } }],
    ['clocks-no-city', { view: { mode: 'agenda' }, format: { showCity: false } }]
  ] as [string, object][]) {
    await js(`window.api.updateConfig(${JSON.stringify({ window: { level: 'normal' }, pomodoro: { enabled: true, display: 'embedded', visible: true, showWhenIdle: true }, ...patch })})`)
    await wait(1800)
    await shot(h.widget(), name)
    await js(`window.api.replaceConfig(${JSON.stringify(original)})`)
    await wait(500)
  }
  await js(`window.api.updateConfig(${JSON.stringify({ window: { level: 'normal' }, view: { mode: 'free', autoSwitch: false }, pomodoro: { enabled: true, display: 'embedded', visible: true }, badges: badgeAll(true) })})`)
  await wait(3500)
  for (const w of h.cardWindows()) await shot(w, `badge-free-${new URL(w.webContents.getURL()).hash.replace('#kind=', '')}`)
  await js(`window.api.updateConfig(${JSON.stringify({ badges: { clocks: { on: false }, calendar: { on: false }, pomodoro: { on: false }, checklist: { on: false } } })})`)
  await wait(2500)
  for (const w of h.cardWindows()) await shot(w, `handle-free-${new URL(w.webContents.getURL()).hash.replace('#kind=', '')}`)
  await js(`window.api.replaceConfig(${JSON.stringify(original)})`)
  await wait(800)

  // Pomodoro: фокус на задаче из повестки, затем карточка в хабе, сегмент в бейдже, отдельное окно
  await js(`window.api.pomodoro('start', { title: ${JSON.stringify(T('Созвон с Нью-Йорком', 'Call with New York'))}, tag: ${JSON.stringify(T('Звонки', 'Calls'))} })`)
  await wait(2500)
  const pomoShots: [string, object][] = [
    ['pomo-hub-split', { window: { level: 'normal' }, view: { mode: 'split' } }],
    ['pomo-hub-agenda', { window: { level: 'normal' }, view: { mode: 'agenda' } }],
    ['pomo-pill-badge', { window: { level: 'normal' }, view: { mode: 'pill' } }],
    ['pomo-cards', { window: { level: 'normal' }, view: { mode: 'cards', showChecklist: false } }]
  ]
  for (const [name, patch] of pomoShots) {
    await js(`window.api.updateConfig(${JSON.stringify(patch)})`)
    await wait(1500)
    await shot(h.widget(), name)
  }
  for (const style of ['card', 'pill']) {
    await js(`window.api.updateConfig({ pomodoro: { display: 'detached', visible: true, window: { style: '${style}' } } })`)
    await wait(2500)
    await shot(h.pomoWindow(), `pomo-window-${style}`)
  }
  await js(`window.api.replaceConfig(${JSON.stringify(original)})`)
  await wait(500)

  // «Главная» (быстрая настройка) открыта по умолчанию; в списке слева она первая, поэтому вкладка N — это [role=tab][N + 1]
  await wait(800)
  await shot(settings, 'settings-home')
  // Блок «Стиль часов» ниже первого экрана — подводим его к верху окна
  await js(`[...document.querySelectorAll('h6')].find((e) => /Стиль часов|Clock style/.test(e.textContent))?.scrollIntoView({ block: 'start' })`)
  await wait(600)
  await shot(settings, 'settings-home-styles')
  // Каждый стиль часов — на самом виджете (плитка на главной → снимок виджета)
  if (process.env.WCW_STYLES) {
    await js(`window.api.updateConfig({ window: { level: 'normal' }, view: { mode: 'agenda', autoSwitch: false } })`)
    const n = (await js(`[...document.querySelectorAll('h6')].find((e) => /Стиль часов|Clock style/.test(e.textContent))?.parentElement.querySelectorAll('button[aria-pressed]').length`)) as number
    for (let i = 0; i < n; i++) {
      const label = await js(`(() => { const b = [...document.querySelectorAll('h6')].find((e) => /Стиль часов|Clock style/.test(e.textContent)).parentElement.querySelectorAll('button[aria-pressed]')[${i}]; b.click(); return b.lastElementChild.textContent })()`)
      await wait(1800)
      const c = (await js('window.api.getConfig()')) as { fonts: { family: string; main: { size: number; weight: number } }; theme: { bgOpacity: number } }
      console.log('[style-test]', i, label, c.fonts.family, c.fonts.main.size, c.fonts.main.weight, 'bg', c.theme.bgOpacity, JSON.stringify(h.widget()?.getContentBounds()))
      await shot(h.widget(), `style-${i}`)
    }
    await js(`window.api.replaceConfig(${JSON.stringify(original)})`)
    await wait(800)
  }
  for (let i = 0; i < 9; i++) {
    await js(`document.querySelector('[role=tab][data-tab="${i}"]')?.click()`)
    await wait(1200)
    console.log(`[tab ${i}]`, await js(`document.querySelector('h5')?.textContent`))
    await shot(settings, `settings-${i + 1}`)
    if (process.env.WCW_NARROW) {
      // Все разделы раскрыты, снимки по экранам сверху вниз + проверка горизонтального переполнения
      await js(`[...document.querySelectorAll('button[aria-label]')].find((e) => /Развернуть все|Expand all/.test(e.getAttribute('aria-label')))?.click()`)
      await wait(900)
      const sc = `[...document.querySelectorAll('div')].filter((d) => getComputedStyle(d).overflowY === 'auto' && d.querySelector('h5'))[0]`
      const over = await js(`(() => { const root = ${sc}; const lim = root.getBoundingClientRect().right + 1; return [...root.querySelectorAll('*')].filter((e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.right > lim }).slice(0, 5).map((e) => e.tagName + ':' + (e.textContent || '').slice(0, 30)) })()`)
      console.log(`[narrow] tab ${i} overflow:`, JSON.stringify(over))
      const total = (await js(`${sc}.scrollHeight`)) as number
      for (let y = 0, n = 0; y < total && n < 6; y += 820, n++) {
        await js(`${sc}.scrollTo(0, ${y})`)
        await wait(350)
        await shot(settings, `narrow-${i + 1}-${n}`)
      }
    }
  }
  // Подключение календаря: панель Яндекса (CalDAV по паролю приложения)
  await js(`document.querySelector('[role=tab][data-tab="5"]')?.click()`)
  await wait(1000)
  await js(`[...document.querySelectorAll('.MuiChip-root')].find((c) => /Yandex|Яндекс/.test(c.textContent))?.click()`)
  await wait(800)
  await js(`[...document.querySelectorAll('div')].find((d) => getComputedStyle(d).overflowY === 'auto')?.scrollBy(0, 260)`)
  await wait(600)
  await shot(settings, 'settings-6-yandex')
  await js(`document.querySelector('[role=tab][data-tab="3"]')?.click()`)
  await wait(800)
  await js(`[...document.querySelectorAll('div')].find((d) => getComputedStyle(d).overflowY === 'auto')?.scrollBy(0, 640)`)
  await wait(600)
  await js(`window.__errs = []; const oe = console.error; console.error = (...a) => { window.__errs.push(a.map(String).join(' ').slice(0, 400)); oe(...a) }; window.addEventListener('error', (e) => window.__errs.push('onerror: ' + e.message))`)
  await js(`document.querySelector('[role=tab][data-tab="4"]')?.click()`)
  await wait(2000)
  console.log('[tab4] title:', await js(`document.querySelector('h5')?.textContent`), 'errors:', JSON.stringify(await js('window.__errs')))
  await shot(settings, 'settings-5-retry')
  await js(`document.querySelector('[role=tab][data-tab="7"]')?.click()`)
  await wait(1000)
  await shot(settings, 'settings-8b')
  // Статистика фокуса: раздел по умолчанию свёрнут — раскрываем и ставим его к верху окна
  await js(`(() => { const hd = [...document.querySelectorAll('[role=button][aria-expanded]')].find((e) => /Статистика|statistic/i.test(e.textContent)); if (!hd) return; if (hd.getAttribute('aria-expanded') !== 'true') hd.click(); setTimeout(() => hd.scrollIntoView({ block: 'start' }), 400) })()`)
  await wait(1200)
  await shot(settings, 'settings-8-stats')

  const cal = h.openCalendar()
  await wait(2500)
  await shot(cal, 'calendar')
  // Редактор задачи: клик по названию первой локальной задачи
  await cal.webContents.executeJavaScript(`[...document.querySelectorAll('[title]')].find((e) => e.getAttribute('title') === ${JSON.stringify(T('Нажмите, чтобы изменить', 'Click to edit'))})?.click()`)
  await wait(1200)
  await shot(cal, 'task-editor')
  await cal.webContents.executeJavaScript(`document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' })); window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))`)

  await js(`window.api.pomodoro('reset')`)
  const fl = h.flyout()
  await wait(2500)
  await shot(fl, 'flyout')
  fl?.hide()

  const q = h.quick()
  await wait(2500)
  await shot(q, 'quick-add')
  q?.close()

  h.testNotification()
  await wait(2500)
  await shot(h.notify(), 'notification')

  // Дерево пунктов меню трея и мини-бейджа — проверить переводы без скриншота
  const lines: string[] = []
  const dump = (m: Menu, depth: number) => {
    for (const it of m.items) {
      const mark =
        it.type === 'separator'
          ? '────'
          : `${it.type === 'checkbox' || it.type === 'radio' ? (it.checked ? '[x] ' : '[ ] ') : ''}${it.label}${it.accelerator ? `   (${it.accelerator})` : ''}${it.enabled ? '' : '  (disabled)'}`
      lines.push('  '.repeat(depth) + mark)
      if (it.submenu) dump(it.submenu, depth + 1)
    }
  }
  for (const [name, menu] of Object.entries(h.menus())) {
    lines.push(`== ${name} ==`)
    if (menu) dump(menu, 1)
  }
  writeFileSync(join(dir, 'menus.txt'), lines.join('\n'), 'utf8')
  console.log('[capture] saved to', dir)
}
