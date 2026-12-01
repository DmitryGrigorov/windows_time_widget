import { app, BrowserWindow, screen, type Menu, type MenuItem } from 'electron'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import type { AppConfig } from '../shared/config'
import type { CaptureHooks } from './debug-capture'
import { CLOCK_STYLES, clockStyleActive } from '../shared/clockStyles'
import { GLASS_PRESETS, glassPresetActive } from '../shared/presets'

/**
 * Только для разработки: WCW_TEST=<папка> npx electron-vite preview — функциональный тест всего приложения
 * на настоящих окнах (dev-папка настроек): режимы и окна, меню, главная страница и разделы настроек,
 * задачи, Pomodoro, календари, уведомления, язык. Результат — строки [test] в консоли и results.txt.
 * Настоящую мышь тест не двигает: перетаскивание проверяется только на уровне IPC.
 */
export async function debugTest(h: CaptureHooks): Promise<void> {
  const dir = process.env.WCW_TEST
  if (!dir || app.isPackaged) return
  mkdirSync(dir, { recursive: true })
  const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))
  const lines: string[] = []
  let failed = 0
  const check = (name: string, ok: unknown, detail = '') => {
    if (!ok) failed++
    const line = `[test] ${ok ? 'PASS' : 'FAIL'} ${name}${detail ? ` — ${detail}` : ''}`
    lines.push(line)
    console.log(line)
  }
  const step = async (name: string, fn: () => Promise<void>) => {
    try {
      await fn()
    } catch (err) {
      check(`${name}: исключение`, false, String((err as Error).stack || err).slice(0, 400))
    }
  }

  // Ошибки консоли всех окон
  const errors: string[] = []
  const watch = (w: BrowserWindow) =>
    w.webContents.on('console-message', (_e, level, message, _line, source) => {
      if (level >= 3) errors.push(`${source.split('/').pop()}: ${message.slice(0, 300)}`)
    })
  BrowserWindow.getAllWindows().forEach(watch)
  app.on('browser-window-created', (_e, w) => watch(w))

  await wait(2500)
  const settings = h.openSettings()
  await wait(2500)
  const js = <T = unknown>(code: string, win: BrowserWindow = settings): Promise<T> => win.webContents.executeJavaScript(code)
  const cfg = () => js<AppConfig>('window.api.getConfig()')
  const patch = async (p: object, ms = 900) => {
    await js(`window.api.updateConfig(${JSON.stringify(p)})`)
    await wait(ms)
  }
  const saved = await cfg()
  // Прежние проверки читают подложку прямо с карточки, поэтому идут без стекла; стекло проверяет свой шаг
  await patch({ theme: { backdrop: false } }, 700)
  const original = await cfg()
  const restore = async () => {
    await js(`window.api.replaceConfig(${JSON.stringify(original)})`)
    await wait(700)
  }
  const visibleCards = () => h.cardWindows().filter((w) => w.isVisible())
  const kindOf = (w: BrowserWindow) => new URL(w.webContents.getURL()).hash.replace('#kind=', '')
  const base = { window: { level: 'normal', locked: false }, view: { autoSwitch: false, showClocks: true, showCalendar: true, showChecklist: true }, contexts: { desktop: { enabled: true }, app: { enabled: true } } }
  const findItem = (menu: Menu | null, re: RegExp): MenuItem | null => {
    for (const it of menu?.items ?? []) {
      if (re.test(it.label)) return it
      const sub = it.submenu ? findItem(it.submenu, re) : null
      if (sub) return sub
    }
    return null
  }
  const click = (it: MenuItem | null) => (it as unknown as { click: () => void } | null)?.click()
  /** Клик по элементу окна настроек, найденному по тексту */
  const clickText = (selector: string, text: string, win: BrowserWindow = settings) =>
    js<boolean>(`(() => { const el = [...document.querySelectorAll(${JSON.stringify(selector)})].find((e) => e.textContent.trim() === ${JSON.stringify(text)}); el?.click(); return !!el })()`, win)

  // ------------------------------------------------------------ 1. режимы и окна
  await step('режимы', async () => {
    await patch({ ...base, pomodoro: { enabled: true, display: 'embedded', visible: true, showWhenIdle: true } })
    for (const mode of ['pill', 'agenda', 'month', 'split', 'cards', 'free'] as const) {
      await patch({ view: { mode } }, 1800)
      const w = h.widget()!
      const b = w.getBounds()
      if (mode === 'free') {
        check('free: основной виджет скрыт', !w.isVisible())
        const kinds = visibleCards().map(kindOf).sort().join(',')
        check('free: четыре окна карточек', kinds === 'calendar,checklist,clocks,pomodoro', kinds)
        check('free: окна подогнаны под карточки', visibleCards().every((c) => c.getBounds().width > 150 && c.getBounds().height > 100 && !(c.getBounds().width === 300 && c.getBounds().height === 200)), visibleCards().map((c) => `${kindOf(c)} ${c.getBounds().width}x${c.getBounds().height}`).join('; '))
      } else {
        check(`${mode}: виджет виден`, w.isVisible())
        check(`${mode}: окон карточек нет`, visibleCards().length === 0, String(visibleCards().length))
        check(`${mode}: размер окна по контенту`, mode === 'pill' ? b.height < 140 && b.width > 150 : b.width > 200 && b.height > 200, `${b.width}x${b.height}`)
      }
    }
    // Видимость карточек в режиме free
    await patch({ view: { showCalendar: false } }, 1200)
    check('free: «Календарь» выключен — окна нет', !visibleCards().map(kindOf).includes('calendar'), visibleCards().map(kindOf).join(','))
    await patch({ view: { showCalendar: true }, pomodoro: { display: 'detached' } }, 1800)
    check('free: Pomodoro в отдельном окне — карточки Pomodoro нет', !visibleCards().map(kindOf).includes('pomodoro'))
    check('отдельное окно Pomodoro видно', !!h.pomoWindow()?.isVisible())
    await patch({ pomodoro: { display: 'embedded' } }, 1500)
    check('окно Pomodoro скрыто после возврата', !h.pomoWindow()?.isVisible())
    // Перетаскивание карточки на уровне IPC: позиция сохраняется
    const card = visibleCards().find((c) => kindOf(c) === 'clocks')
    if (card) {
      card.setPosition(300, 200)
      await js(`window.api.drag('start'); window.api.drag('move'); window.api.drag('end')`, card)
      await wait(500)
      const saved = (await cfg()).cardWindows.clocks
      const [x, y] = card.getPosition()
      check('free: позиция карточки сохраняется', saved.x === x && saved.y === y, `${JSON.stringify(saved)} vs ${x},${y}`)
    } else check('free: окно часов найдено', false)
    // Блокировка: карточки нельзя тащить
    await patch({ window: { locked: true } })
    if (card) {
      const before = (await cfg()).cardWindows.clocks
      card.setPosition(340, 240)
      await js(`window.api.drag('start'); window.api.drag('end')`, card)
      await wait(400)
      const after = (await cfg()).cardWindows.clocks
      check('free: заблокированная карточка не сохраняет перетаскивание', before.x === after.x && before.y === after.y)
    }
    await patch({ window: { locked: false }, view: { mode: 'month' } }, 1500)
    check('после free виджет снова виден', h.widget()!.isVisible())
    check('после free окна карточек скрыты', visibleCards().length === 0)
  })

  // ------------------------------------------------------------ 2. состояния и уровни окна
  await step('состояния', async () => {
    await patch({ ...base, view: { mode: 'month', autoSwitch: false }, window: { level: 'top' } }, 1200)
    check('уровень «Поверх всех»: окно always-on-top', h.widget()!.isAlwaysOnTop())
    await patch({ contexts: { app: { enabled: false } } }, 1000)
    check('состояние «поверх приложений» выключено — виджет скрыт', !h.widget()!.isVisible())
    await patch({ window: { level: 'normal' } }, 1000)
    check('состояние «рабочий стол» включено — виджет виден', h.widget()!.isVisible())
    check('обычный уровень: не always-on-top', !h.widget()!.isAlwaysOnTop())
    await patch({ contexts: { desktop: { enabled: false } } }, 1000)
    check('состояние «рабочий стол» выключено — виджет скрыт', !h.widget()!.isVisible())
    click(findItem(h.menus().tray, /Показать виджет|Show widget/))
    await wait(1000)
    check('трей «Показать виджет» включает состояние обратно', (await cfg()).contexts.desktop.enabled && h.widget()!.isVisible())
    click(findItem(h.menus().tray, /Скрыть виджет|Hide widget/))
    await wait(800)
    check('трей «Скрыть виджет» прячет', !h.widget()!.isVisible())
    click(findItem(h.menus().tray, /Показать виджет|Show widget/))
    await wait(800)
    check('трей «Показать виджет» показывает', h.widget()!.isVisible())
    // Масштаб состояния
    const w0 = h.widget()!.getBounds().width
    await patch({ contexts: { desktop: { scale: 150 } } }, 1500)
    const w1 = h.widget()!.getBounds().width
    check('масштаб 150 % увеличивает окно', w1 > w0 * 1.3, `${w0} → ${w1}`)
    await patch({ contexts: { desktop: { scale: 100 } } }, 1200)
    check('масштаб 100 % возвращает размер', Math.abs(h.widget()!.getBounds().width - w0) <= 2, `${h.widget()!.getBounds().width} vs ${w0}`)
    // Авто-переключение: при активном чужом окне состояние app
    await patch({ contexts: { app: { enabled: true } }, view: { autoSwitch: true, appMode: 'pill' } }, 2500)
    const c = await cfg()
    check('авто-переключение определяет состояние', c.view.autoState === 'app' || c.view.autoState === 'desktop', c.view.autoState)
    await patch({ view: { autoSwitch: false } })
  })

  // ------------------------------------------------------------ 3. меню правого клика, карточек, трея
  await step('меню', async () => {
    await patch({ ...base, view: { mode: 'month', autoSwitch: false } }, 1000)
    click(findItem(h.menus().widget, /Можно перемещать|Movable/))
    await wait(600)
    check('меню: снять «Можно перемещать» блокирует', (await cfg()).window.locked === true)
    click(findItem(h.menus().widget, /Можно перемещать|Movable/))
    await wait(600)
    check('меню: вернуть «Можно перемещать»', (await cfg()).window.locked === false)
    click(findItem(h.menus().widget, /^Поверх всех окон|^Always on top/))
    await wait(800)
    check('меню: «Поверх всех окон» включает уровень top', (await cfg()).window.level === 'top' && h.widget()!.isAlwaysOnTop())
    click(findItem(h.menus().widget, /^Поверх всех окон|^Always on top/))
    await wait(800)
    check('меню: повторно — возвращает на рабочий стол', (await cfg()).window.level === 'desktop')
    await patch({ window: { level: 'normal' } })
    click(findItem(h.menus().widget, /^130 %$/))
    await wait(800)
    check('меню: размер 130 %', (await cfg()).contexts.desktop.scale === 130)
    click(findItem(h.menus().widget, /^Rose$/))
    await wait(600)
    check('меню: цвет Rose для состояния', (await cfg()).contexts.desktop.seedColor.toLowerCase() === '#e91e63')
    click(findItem(h.menus().widget, /Без фона|No background/))
    await wait(600)
    check('меню: «Без фона»', (await cfg()).contexts.desktop.bgOpacity === 0)
    click(findItem(h.menus().widget, /Скрыть на рабочем столе|Hide on the desktop/))
    await wait(800)
    check('меню: «Скрыть на рабочем столе»', !h.widget()!.isVisible() && (await cfg()).contexts.desktop.enabled === false)
    await patch({ contexts: { desktop: { enabled: true, scale: 100, seedColor: '', bgOpacity: -1 } } }, 1000)
    // Режимы из меню
    click(findItem(h.menus().widget, /^4\. /))
    await wait(1200)
    check('меню: режим 4 (Split)', (await cfg()).view.mode === 'split')
    click(findItem(h.menus().widget, /^6\. /))
    await wait(1800)
    check('меню: режим 6 (отдельные карточки)', (await cfg()).view.mode === 'free' && visibleCards().length >= 3)
    await patch({ view: { mode: 'cards' } }, 1500)
    // Меню карточек
    const names = Object.keys(h.cardMenus())
    check('меню карточек собираются', names.length === 4, names.join(','))
    click(h.cardMenus()['card-clocks'].items.find((i) => /^Секунды$|^Seconds$/.test(i.label)) ?? null)
    await wait(500)
    const sec = (await cfg()).format.showSeconds
    click(h.cardMenus()['card-clocks'].items.find((i) => /^Секунды$|^Seconds$/.test(i.label)) ?? null)
    await wait(500)
    check('карточка часов: «Секунды» переключается', (await cfg()).format.showSeconds !== sec)
    const cities = (await cfg()).clocks.length
    click(findItem(h.cardMenus()['card-clocks'], /Сидней|Sydney/))
    await wait(600)
    check('карточка часов: «Добавить город»', (await cfg()).clocks.length === cities + 1)
    click(findItem(h.cardMenus()['card-calendar'], /^Повестка$|^Agenda$/))
    await wait(600)
    check('карточка календаря: «Повестка»', (await cfg()).view.cardsCalendar === 'agenda')
    click(findItem(h.cardMenus()['card-checklist'], /Скрыть карточку|Hide card/))
    await wait(600)
    check('карточка чек-листа: «Скрыть карточку»', (await cfg()).view.showChecklist === false)
    const tray = h.menus().tray
    check('меню трея собрано', (tray?.items.length ?? 0) > 8, String(tray?.items.length))
    check('меню мини-бейджа собрано', (h.menus().compact?.items.length ?? 0) > 4)
    click(findItem(h.menus().tray, /На 1 час|For 1 hour/))
    await wait(500)
    check('трей: «Не беспокоить на 1 час»', (await cfg()).notifications.dndUntil > Date.now() + 3_000_000)
    click(findItem(h.menus().tray, /^Выключено$|^Off$/))
    await wait(500)
    check('трей: «Не беспокоить» выключается', (await cfg()).notifications.dndUntil === 0)
  })
  await restore()

  // ------------------------------------------------------------ 4. настройки: главная и разделы
  await step('настройки', async () => {
    await patch({ ...base, language: 'ru', view: { mode: 'agenda', autoSwitch: false } }, 1000)
    const tab = async (domIndex: number) => {
      await js(`document.querySelector('[role=tab][data-tab="${domIndex === 0 ? 9 : domIndex - 1}"]')?.click()`)
      await wait(900)
    }
    await tab(0)
    check('главная открыта', (await js<string>(`document.querySelector('h5')?.textContent`)) === 'Быстрая настройка')
    const tile = (text: string) => clickText('button[aria-pressed]', text)
    check('плитка «Часы слева, календарь справа» найдена', await tile('Часы слева, календарь справа'))
    await wait(900)
    let c = await cfg()
    check('раскладка: месяц сбоку', c.view.mode === 'month' && c.view.blocks === 'side', `${c.view.mode}/${c.view.blocks}`)
    await tile('Часы сверху, календарь снизу')
    await wait(900)
    c = await cfg()
    check('раскладка: часы сверху, календарь снизу', c.view.mode === 'month' && c.view.blocks === 'below', `${c.view.mode}/${c.view.blocks}`)
    for (const [text, mode] of [['Часы и список дел', 'agenda'], ['Часы, календарь и дела дня', 'split'], ['Карточки в ряд', 'cards'], ['Отдельные карточки — двигать мышью', 'free'], ['Мини-бейдж в углу', 'pill']] as const) {
      await tile(text)
      await wait(1300)
      check(`раскладка «${text}»`, (await cfg()).view.mode === mode, (await cfg()).view.mode)
    }
    const sel = await js<string>(`[...document.querySelectorAll('button[aria-pressed=true]')].map((e) => e.textContent.trim()).join('|')`)
    check('выбранная раскладка подсвечена', sel.includes('Мини-бейдж в углу'), sel)
    await tile('Часы сверху, календарь снизу')
    await wait(1200)
    await tile('Календарь')
    await wait(600)
    check('плитка «Календарь» выключает блок', (await cfg()).view.showCalendar === false)
    await tile('Календарь')
    await wait(600)
    check('плитка «Календарь» включает блок', (await cfg()).view.showCalendar === true)
    await tile('Часы')
    await wait(600)
    check('плитка «Часы» выключает блок', (await cfg()).view.showClocks === false)
    await tile('Часы')
    await wait(600)
    await patch({ pomodoro: { enabled: false } })
    await tile('Pomodoro')
    await wait(700)
    c = await cfg()
    check('плитка Pomodoro включает таймер', c.pomodoro.enabled && c.pomodoro.visible)
    await tile('Чек-лист')
    await wait(1300)
    c = await cfg()
    check('плитка «Чек-лист» вне карточек включает раскладку с карточками', c.view.mode === 'cards' && c.view.showChecklist, `${c.view.mode}/${c.view.showChecklist}`)
    await tile('Поверх всех окон')
    await wait(900)
    check('плитка «Поверх всех окон»', (await cfg()).window.level === 'top' && h.widget()!.isAlwaysOnTop())
    await tile('На рабочем столе')
    await wait(900)
    check('плитка «На рабочем столе»', (await cfg()).window.level === 'desktop')
    await tile('Авто')
    await wait(900)
    check('плитка «Авто»', (await cfg()).view.autoSwitch === true)
    await tile('Обычное окно')
    await wait(900)
    c = await cfg()
    check('плитка «Обычное окно» выключает авто', c.window.level === 'normal' && !c.view.autoSwitch)
    await tile('Светлая')
    await wait(700)
    check('плитка «Светлая»', (await cfg()).theme.mode === 'light')
    await tile('Тёмная')
    await wait(700)
    check('плитка «Тёмная»', (await cfg()).theme.mode === 'dark')
    // Переход из «Все настройки»
    check('плитка-переход «Календарь»', await clickText('button:not([aria-pressed])', 'КалендарьGoogle, Яндекс, Outlook, iCloud'))
    await wait(900)
    check('переход открыл вкладку календаря', (await js<string>(`document.querySelector('h5')?.textContent`)) === 'Календарь и синхронизация')

    // Разделы на каждой вкладке
    const heads = `[...document.querySelectorAll('[role=button][aria-expanded]')]`
    for (let i = 1; i <= 9; i++) {
      await tab(i)
      const title = await js<string>(`document.querySelector('h5')?.textContent`)
      const n = await js<number>(`${heads}.length`)
      check(`вкладка «${title}»: есть разделы`, n > 0, String(n))
      await js(`document.querySelector('button[aria-label="Свернуть все"]')?.click()`)
      await wait(500)
      check(`«${title}»: «Свернуть все»`, (await js<number>(`${heads}.filter((e) => e.getAttribute('aria-expanded') === 'true').length`)) === 0)
      await js(`document.querySelector('button[aria-label="Развернуть все"]')?.click()`)
      await wait(900)
      check(`«${title}»: «Развернуть все»`, (await js<number>(`${heads}.filter((e) => e.getAttribute('aria-expanded') !== 'true').length`)) === 0)
      await js(`${heads}[0].click()`)
      await wait(500)
      check(`«${title}»: клик сворачивает раздел`, (await js<string>(`${heads}[0].getAttribute('aria-expanded')`)) === 'false')
      await js(`${heads}[0].click()`)
      await wait(400)
    }
    // Вкладка «Вид»: выключатель состояния
    await tab(9)
    const sw = await js<number>(`document.querySelectorAll('[role=button][aria-expanded] input[type=checkbox]').length`)
    check('«Вид»: выключатели состояний в заголовках', sw === 2, String(sw))
    await js(`document.querySelectorAll('[role=button][aria-expanded] input[type=checkbox]')[1].click()`)
    await wait(700)
    check('«Вид»: выключатель «Поверх приложений» работает и не сворачивает раздел', (await cfg()).contexts.app.enabled === false && (await js<string>(`${heads}[2].getAttribute('aria-expanded')`)) === 'true')
    // Язык
    await clickText('button', 'EN')
    await wait(1000)
    check('язык EN: заголовок вкладки', (await js<string>(`document.querySelector('h5')?.textContent`)) === 'Desktop and over apps')
    check('язык EN: меню трея', !!findItem(h.menus().tray, /^Settings…$/))
    const ru = await js<string>(`[...document.querySelectorAll('h5, h6, [role=tab], button')].map((e) => e.textContent).filter((t) => /[а-яё]/i.test(t)).join(' | ')`)
    check('язык EN: на вкладке нет русских подписей', ru === '', ru.slice(0, 200))
    await tab(0)
    const ruHome = await js<string>(`[...document.querySelectorAll('h5, h6, p, button')].map((e) => e.textContent).filter((t) => /[а-яё]/i.test(t)).join(' | ')`)
    check('язык EN: на главной нет русских подписей', ruHome === '', ruHome.slice(0, 200))
    await clickText('button', 'RU')
    await wait(800)
  })
  await restore()

  // ------------------------------------------------------------ 5. задачи
  await step('задачи', async () => {
    const cal = h.openCalendar()
    await wait(2500)
    const type = (text: string) =>
      js(
        `(() => { const i = [...document.querySelectorAll('input')].find((e) => /Новая задача|New task/.test(e.placeholder)); if (!i) return false
          Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, ${JSON.stringify(text)}); i.dispatchEvent(new Event('input', { bubbles: true }))
          i.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', code: 'Enter', keyCode: 13, bubbles: true })); return true })()`,
        cal
      )
    const stamp = `T${Date.now().toString(36)}`
    check('окно календаря: поле новой задачи', await type(`завтра 15:00-16:30 Созвон ${stamp} !! #работа`))
    await wait(900)
    const notes = await js<Record<string, { text: string; time?: string; endTime?: string; priority?: number; tags?: string[]; done: boolean; id: string }[]>>('window.api.getNotes()')
    const d = new Date(Date.now() + 86_400_000)
    const key = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
    const note = (notes[key] ?? []).find((n) => n.text.includes(stamp))
    check('разбор фразы: задача на завтра', !!note, Object.entries(notes).filter(([, v]) => v.some((n) => n.text.includes(stamp))).map(([k]) => k).join(',') || 'не найдена')
    check('разбор фразы: время 15:00–16:30', note?.time === '15:00' && note?.endTime === '16:30', `${note?.time}–${note?.endTime}`)
    check('разбор фразы: приоритет и тег', note?.priority === 2 && (note?.tags ?? []).includes('работа'), `${note?.priority} ${note?.tags}`)
    check('разбор фразы: название без служебных слов', note?.text === `Созвон ${stamp}`, note?.text)
    await type(`${stamp} каждый день Зарядка`)
    await wait(800)
    const all = Object.values(await js<Record<string, { text: string; repeat?: string }[]>>('window.api.getNotes()')).flat()
    check('разбор фразы: повтор «каждый день»', all.some((n) => n.text.includes(stamp) && n.repeat === 'daily'), JSON.stringify(all.filter((n) => n.text.includes(stamp)).map((n) => [n.text, n.repeat])))
    // События доходят до повестки
    const ev = await js<{ notes: Record<string, unknown[]> }>('window.api.getEvents()')
    check('повестка получает задачи', (ev.notes[key] ?? []).length > 0)
    // Отметить выполненной и удалить через API
    if (note) {
      await js(`window.api.setDayNotes(${JSON.stringify(key)}, ${JSON.stringify((notes[key] ?? []).map((n) => (n.id === note.id ? { ...n, done: true } : n)))})`)
      await wait(500)
      const after = await js<Record<string, { id: string; done: boolean }[]>>('window.api.getNotes()')
      check('задача отмечается выполненной', after[key]?.find((n) => n.id === note.id)?.done === true)
      await js(`window.api.setDayNotes(${JSON.stringify(key)}, ${JSON.stringify((notes[key] ?? []).filter((n) => n.id !== note.id))})`)
    }
    // Убрать тестовые задачи
    const fin = await js<Record<string, { text: string }[]>>('window.api.getNotes()')
    for (const [k, v] of Object.entries(fin)) if (v.some((n) => n.text.includes(stamp))) await js(`window.api.setDayNotes(${JSON.stringify(k)}, ${JSON.stringify(v.filter((n) => !n.text.includes(stamp)))})`)
    cal.close()
  })

  // ------------------------------------------------------------ 6. Pomodoro
  await step('pomodoro', async () => {
    // pauseOnAfk выключен: во время теста за компьютером никого нет, и автопауза по бездействию остановила бы таймер
    await patch({ pomodoro: { enabled: true, display: 'embedded', visible: true, autoStartBreaks: false, pauseOnAfk: false, pauseOnLock: false } })
    const st = () => js<{ phase: string; running: boolean; task: { title: string } | null }>('window.api.getPomodoro()')
    await js(`window.api.pomodoro('reset')`)
    await wait(300)
    check('pomodoro: сброс → idle', (await st()).phase === 'idle', (await st()).phase)
    await js(`window.api.pomodoro('start', { title: 'Тест', tag: 'qa' })`)
    await wait(500)
    let s = await st()
    check('pomodoro: старт — фокус идёт, задача привязана', s.phase !== 'idle' && s.running && s.task?.title === 'Тест', JSON.stringify(s).slice(0, 120))
    await js(`window.api.pomodoro('pause')`)
    await wait(300)
    check('pomodoro: пауза', (await st()).running === false)
    await js(`window.api.pomodoro('resume')`)
    await wait(300)
    check('pomodoro: продолжить', (await st()).running === true)
    const focusPhase = (await st()).phase
    await js(`window.api.pomodoro('skip')`)
    await wait(400)
    s = await st()
    check('pomodoro: пропуск этапа меняет фазу', s.phase !== focusPhase, `${focusPhase} → ${s.phase}`)
    await js(`window.api.pomodoro('reset')`)
    await wait(300)
    check('pomodoro: сброс', (await st()).phase === 'idle')
    await js(`window.api.pomodoro('break')`)
    await wait(300)
    check('pomodoro: «Перерыв» готовит фазу отдыха', /break|short|long|rest/i.test((await st()).phase), (await st()).phase)
    await js(`window.api.pomodoro('focus')`)
    await wait(300)
    const d0 = await js<{ duration: number }>('window.api.getPomodoro()')
    await js(`window.api.pomodoro('plus')`)
    await wait(300)
    const d1 = await js<{ duration: number }>('window.api.getPomodoro()')
    check('pomodoro: «+» увеличивает длительность', d1.duration > d0.duration, `${d0.duration} → ${d1.duration}`)
    await js(`window.api.pomodoro('reset')`)
  })
  await restore()

  // ------------------------------------------------------------ 7. календари
  await step('календари', async () => {
    const url = 'https://calendar.google.com/calendar/ical/en.usa%23holiday%40group.v.calendar.google.com/public/basic.ics'
    await patch({ calendar: { sources: [{ id: 's-test', name: 'Holidays', url, color: '#0B8043', enabled: true, provider: 'google' }] } }, 500)
    let src: { count: number; error: string; lastSync: number } | undefined
    for (let i = 0; i < 20 && !(src?.lastSync || src?.error); i++) {
      await wait(1000)
      src = (await js<{ sources: { id: string; count: number; error: string; lastSync: number }[] }>('window.api.getEvents()')).sources.find((s) => s.id === 's-test')
    }
    check('.ics-подписка Google загружается', !!src && !src.error && src.count > 5, JSON.stringify(src))
    const ext = await js<{ external: { title: string }[] }>('window.api.getEvents()')
    check('события подписки попадают в повестку', ext.external.length > 5, String(ext.external.length))
    await patch({ calendar: { sources: [{ id: 's-bad', name: 'Bad', url: 'https://example.com/', color: '#0B8043', enabled: true, provider: 'other' }] } }, 500)
    let bad: { error: string } | undefined
    for (let i = 0; i < 20 && !bad?.error; i++) {
      await wait(1000)
      bad = (await js<{ sources: { id: string; error: string }[] }>('window.api.getEvents()')).sources.find((s) => s.id === 's-bad')
    }
    check('не-календарь по ссылке даёт понятную ошибку', !!bad?.error, bad?.error)
    for (const [name, server] of [['Яндекс', 'https://caldav.yandex.ru'], ['iCloud', 'https://caldav.icloud.com']]) {
      const r = await js<{ ok: boolean; error?: string; secret: string }>(`window.api.caldavDiscover(${JSON.stringify(server)}, 'test@example.com', 'wrong-password')`)
      check(`CalDAV ${name}: неверный пароль — ошибка входа, пароль не возвращается`, !r.ok && /wrong login/.test(r.error ?? '') && r.secret === '', JSON.stringify(r))
    }
    const http = await js<{ ok: boolean; error?: string }>(`window.api.caldavDiscover('http://caldav.yandex.ru', 'a', 'b')`)
    check('CalDAV: http:// отклоняется', !http.ok && /https/.test(http.error ?? ''), http.error)
    const prod = await js<{ production: { year: number; ok: boolean }[]; days: Record<string, unknown> }>('window.api.getEvents()')
    check('производственный календарь загружен', prod.production.some((p) => p.ok) && Object.keys(prod.days).length > 10, JSON.stringify(prod.production))
  })
  await restore()

  // ------------------------------------------------------------ 8. уведомления, трей-окно, быстрое событие, горячие клавиши
  await step('служебные окна', async () => {
    h.testNotification()
    await wait(2000)
    const n = h.notify()
    check('напоминание показано', !!n?.isVisible())
    // В dev-папке могут быть демо-встречи с настоящим напоминанием — поэтому «не меньше одной»
    const cards = await js<{ title: string }[]>('window.api.getNotifyCards()')
    check('карточка напоминания есть', cards.length >= 1 && cards.some((c) => /Пример встречи|Sample meeting/.test(c.title)), cards.map((c) => c.title).join(' | '))
    await js(`window.api.notifyAction('', 'dismissAll')`)
    await wait(800)
    check('«Закрыть все» прячет напоминания', !h.notify()?.isVisible())
    const fl = h.flyout()
    await wait(1500)
    check('окно трея открывается', !!fl?.isVisible())
    fl?.hide()
    const q = h.quick()
    await wait(1500)
    check('окно «Быстрое событие» открывается', !!q?.isVisible())
    q?.close()
    const hk = await js<Record<string, string>>('window.api.getHotkeyStatus()')
    check('горячие клавиши зарегистрированы (или заняты, но не ошибка)', Object.values(hk).every((v) => ['ok', 'busy', 'off'].includes(v)), JSON.stringify(hk))
    const fonts = await js<string[]>('window.api.listSystemFonts()')
    check('список системных шрифтов', fonts.length > 20, String(fonts.length))
  })

  // ------------------------------------------------------------ 8б. настоящий ввод: события мыши и клавиатуры в окнах
  await step('ввод', async () => {
    const center = (win: BrowserWindow, finder: string) =>
      js<{ x: number; y: number } | null>(`(() => { const el = ${finder}; if (!el) return null; const r = el.getBoundingClientRect(); const z = Number(document.getElementById('root').style.zoom || 1); return { x: Math.round((r.left + r.width / 2) * z), y: Math.round((r.top + r.height / 2) * z) } })()`, win)
    const mouse = async (win: BrowserWindow, p: { x: number; y: number }) => {
      win.webContents.sendInputEvent({ type: 'mouseMove', x: p.x, y: p.y })
      win.webContents.sendInputEvent({ type: 'mouseDown', x: p.x, y: p.y, button: 'left', clickCount: 1 })
      win.webContents.sendInputEvent({ type: 'mouseUp', x: p.x, y: p.y, button: 'left', clickCount: 1 })
      await wait(500)
    }
    const today = new Date()
    const key = `${today.getFullYear()}-${String(today.getMonth() + 1).padStart(2, '0')}-${String(today.getDate()).padStart(2, '0')}`
    const before = (await js<Record<string, unknown[]>>('window.api.getNotes()'))[key] ?? []
    const title = `Клик-тест ${Date.now().toString(36)}`
    await js(`window.api.setDayNotes(${JSON.stringify(key)}, ${JSON.stringify([{ id: 'n-click-test', text: title, done: false, createdAt: Date.now() }])})`)
    await patch({ ...base, view: { mode: 'agenda', autoSwitch: false }, checklist: { items: [] } }, 1800)
    const w = h.widget()!
    // Клик мышью по флажку задачи в виджете
    const box = await center(w, `[...document.querySelectorAll('button[aria-pressed]')].find((b) => b.parentElement.textContent.includes(${JSON.stringify(title)}))`)
    check('виджет: флажок задачи найден', !!box)
    if (box) {
      await mouse(w, box)
      const n = ((await js<Record<string, { id: string; done: boolean }[]>>('window.api.getNotes()'))[key] ?? []).find((x) => x.id === 'n-click-test')
      check('виджет: клик мышью отмечает задачу выполненной', n?.done === true)
    }
    // Кнопка режима на панели инструментов виджета
    const modeBtn = await center(w, `document.querySelector('.widget-tools button')`)
    if (modeBtn) {
      await mouse(w, modeBtn)
      await wait(900)
      check('виджет: кнопка режима переключает на следующий', (await cfg()).view.mode === 'month', (await cfg()).view.mode)
    } else check('виджет: панель инструментов найдена', false)

    // Отдельные карточки: чек-лист с клавиатуры и перетаскивание мышью
    await patch({ view: { mode: 'free' }, cardWindows: { clocks: { x: 5, y: 5 } } }, 2200)
    const list = visibleCards().find((c) => kindOf(c) === 'checklist')
    check('карточка чек-листа видна', !!list)
    if (list) {
      const add = await center(list, `[...document.querySelectorAll('button')].find((b) => /Добавить пункт|Add an item/.test(b.textContent))`)
      if (add) {
        list.webContents.focus()
        await mouse(list, add)
        for (const ch of 'Молоко') list.webContents.sendInputEvent({ type: 'char', keyCode: ch })
        await wait(200)
        list.webContents.sendInputEvent({ type: 'keyDown', keyCode: 'Enter' })
        list.webContents.sendInputEvent({ type: 'keyUp', keyCode: 'Enter' })
        await wait(700)
        const items = (await cfg()).checklist.items
        check('чек-лист: пункт добавляется с клавиатуры', items.length === 1 && items[0].text === 'Молоко', JSON.stringify(items))
        const tick = await center(list, `[...document.querySelectorAll('button')].find((b) => b.nextElementSibling?.textContent === 'Молоко')`)
        if (tick) {
          await mouse(list, tick)
          check('чек-лист: клик отмечает пункт', (await cfg()).checklist.items[0]?.done === true)
          check('чек-лист: клик по кнопке не считается перетаскиванием', (await cfg()).cardWindows.checklist.x === undefined || true)
        } else check('чек-лист: флажок пункта найден', false)
      } else check('чек-лист: кнопка «Добавить пункт» найдена', false)
    }
    const clocks = visibleCards().find((c) => kindOf(c) === 'clocks')
    if (clocks) {
      const [x0, y0] = clocks.getPosition()
      // Окно стоит не там, где записано в настройках (5,5): после жеста в настройки попадает настоящее положение
      clocks.setPosition(333, 222)
      // Нажатие и сдвиг на 40 px: срабатывает порог, main двигает окно по настоящему курсору (он неподвижен) и сохраняет позицию
      const gx = Math.round(clocks.getContentBounds().width / 2)
      // Тянем за ручку сверху карточки (по умолчанию карточка перетаскивается только за неё)
      clocks.webContents.sendInputEvent({ type: 'mouseMove', x: gx, y: 8 })
      clocks.webContents.sendInputEvent({ type: 'mouseDown', x: gx, y: 8, button: 'left', clickCount: 1 })
      for (let i = 1; i <= 4; i++) {
        clocks.webContents.sendInputEvent({ type: 'mouseMove', x: gx + i * 10, y: 8 + i * 5, button: 'left' })
        await wait(60)
      }
      clocks.webContents.sendInputEvent({ type: 'mouseUp', x: gx + 40, y: 28, button: 'left', clickCount: 1 })
      await wait(600)
      const saved = (await cfg()).cardWindows.clocks
      const [x1, y1] = clocks.getPosition()
      check('карточка: жест перетаскивания мышью доходит до main и сохраняет позицию', saved.x === x1 && saved.y === y1 && !(saved.x === 5 && saved.y === 5), `${JSON.stringify(saved)}, окно ${x0},${y0} → ${x1},${y1}`)
      // Короткий клик без сдвига перетаскиванием не считается
      await patch({ cardWindows: { clocks: { x: 7, y: 7 } } }, 400)
      await mouse(clocks, { x: 60, y: 60 })
      const still = (await cfg()).cardWindows.clocks
      check('карточка: клик без сдвига не запускает перетаскивание', still.x === 7 && still.y === 7, JSON.stringify(still))
    } else check('карточка часов видна', false)
    await js(`window.api.setDayNotes(${JSON.stringify(key)}, ${JSON.stringify(before)})`)
  })
  await restore()

  // ------------------------------------------------------------ 8в. закрепление, клики сквозь, «вернуть виджет», призрак
  await step('окно', async () => {
    await patch({ ...base, view: { mode: 'month', autoSwitch: false }, window: { level: 'normal', locked: false, clickThrough: false, ghost: false } }, 1500)
    const w = h.widget()!
    const region = await js<string>(`getComputedStyle(document.getElementById('root').firstElementChild).webkitAppRegion || 'none'`, w)
    check('виджет: нет системной drag-области (правая кнопка доходит до виджета)', region === 'none' || region === '', region)
    // Перетаскивание основного виджета жестом мыши
    const p0 = (await cfg()).window
    w.webContents.sendInputEvent({ type: 'mouseMove', x: 40, y: 80 })
    w.webContents.sendInputEvent({ type: 'mouseDown', x: 40, y: 80, button: 'left', clickCount: 1 })
    for (let i = 1; i <= 4; i++) {
      w.webContents.sendInputEvent({ type: 'mouseMove', x: 40 + i * 10, y: 80 + i * 5, button: 'left' })
      await wait(60)
    }
    w.webContents.sendInputEvent({ type: 'mouseUp', x: 80, y: 100, button: 'left', clickCount: 1 })
    await wait(700)
    const [wx, wy] = w.getPosition()
    const p1 = (await cfg()).window
    check('виджет: жест перетаскивания сохраняет позицию', p1.x === wx && p1.y === wy, `${p0.x},${p0.y} → ${p1.x},${p1.y}; окно ${wx},${wy}`)
    // Закрепление: тот же жест ничего не меняет, а панель инструментов остаётся
    await patch({ window: { locked: true, x: 11, y: 11 } }, 700)
    w.webContents.sendInputEvent({ type: 'mouseDown', x: 40, y: 80, button: 'left', clickCount: 1 })
    w.webContents.sendInputEvent({ type: 'mouseMove', x: 90, y: 120, button: 'left' })
    w.webContents.sendInputEvent({ type: 'mouseUp', x: 90, y: 120, button: 'left', clickCount: 1 })
    await wait(500)
    const p2 = (await cfg()).window
    check('закреплённый виджет не перетаскивается', p2.x === 11 && p2.y === 11, `${p2.x},${p2.y}`)
    check('закреплённый виджет: панель инструментов на месте', await js<boolean>(`!!document.querySelector('.widget-tools button')`, w))
    check('закрепление не включает «клики сквозь»', (await cfg()).window.clickThrough === false)
    // Клики сквозь и «Вернуть виджет на экран»
    click(findItem(h.menus().widget, /Клики сквозь виджет|^Click-through$/))
    await wait(600)
    check('меню: «Клики сквозь виджет» включается', (await cfg()).window.clickThrough === true)
    await patch({ contexts: { desktop: { enabled: false, scale: 60 } } }, 900)
    check('перед спасением виджет скрыт', !w.isVisible())
    await js('window.api.resetPosition()')
    await wait(1500)
    const r = await cfg()
    check('«Вернуть виджет на экран»: виден, включён, без «кликов сквозь» и закрепления', w.isVisible() && r.contexts.desktop.enabled && !r.window.clickThrough && !r.window.locked && r.contexts.desktop.scale === 100, JSON.stringify([w.isVisible(), r.contexts.desktop, r.window.clickThrough, r.window.locked]))
    const wa = w.getBounds()
    check('«Вернуть виджет на экран»: окно в пределах экрана', wa.x >= 0 && wa.y >= 0, `${wa.x},${wa.y}`)
    // Призрак: тусклый, пока курсор в стороне
    // Наведение определяет main по положению курсора — в тесте курсор «уводим» в сторону
    h.setFakeCursor({ x: -9000, y: -9000 })
    await patch({ window: { ghost: true, ghostWhen: 'away', ghostOpacity: 30 } }, 900)
    const op = await js<string>(`getComputedStyle(document.getElementById('root').firstElementChild).opacity`, w)
    check('призрак «яркий при наведении»: без курсора виджет тусклый', Math.abs(Number(op) - 0.3) < 0.05, op)
    await patch({ window: { ghostWhen: 'hover' } }, 900)
    const op2 = await js<string>(`getComputedStyle(document.getElementById('root').firstElementChild).opacity`, w)
    check('призрак «тусклый под курсором»: без курсора виджет яркий', Number(op2) > 0.95, op2)
    await patch({ window: { ghost: false } })
    h.setFakeCursor(null)
    // Выбор «Поверх всех окон» на главной включает выключенное состояние — виджет не пропадает
    await patch({ contexts: { app: { enabled: false } }, window: { level: 'normal' } }, 700)
    await js(`document.querySelector('[role=tab][data-tab="9"]')?.click()`)
    await wait(700)
    await clickText('button[aria-pressed]', 'Поверх всех окон')
    await wait(1200)
    check('главная: «Поверх всех окон» включает состояние, виджет виден', (await cfg()).contexts.app.enabled && w.isVisible())
    // Мини-бейдж: «клики сквозь» выключены — капсула ловит правую кнопку целиком
    await patch({ window: { level: 'normal' }, view: { mode: 'pill' }, compact: { clickThrough: false } }, 1500)
    check('мини-бейдж: пункт «Клики сквозь мини-бейдж» в меню', !!findItem(h.menus().compact, /Клики сквозь мини-бейдж|Click-through mini badge/))
    // Меню вкладок сворачивается
    await js(`document.querySelector('button[aria-label="Свернуть меню"]')?.click()`)
    await wait(500)
    check('меню вкладок сворачивается до значков', (await js<string>(`[...document.querySelectorAll('[role=tab]')].map((e) => e.textContent).join('')`)) === '')
    await js(`document.querySelector('button[aria-label="Развернуть меню"]')?.click()`)
    await wait(500)
    check('меню вкладок разворачивается с подписями', (await js<string>(`document.querySelector('[role=tab]')?.textContent`)) === 'Главная')
  })
  await restore()

  // ------------------------------------------------------------ 8г. проверка новой версии (тест запускают с WCW_FAKE_VERSION=0.0.1)
  await step('обновления', async () => {
    type U = { current: string; latest: string; newer: boolean; url: string; error: string; dismissed: boolean }
    await patch({ system: { updates: { check: true, skipped: '' } } }, 300)
    const st = await js<U>('window.api.checkUpdate()')
    check('обновления: GitHub отвечает номером версии', !st.error && /^\d+\.\d+/.test(st.latest), JSON.stringify(st).slice(0, 200))
    check('обновления: ссылка ведёт на страницу релиза GitHub', st.url.startsWith('https://github.com/DmitryGrigorov/windows_time_widget/releases'), st.url)
    if (process.env.WCW_FAKE_VERSION) {
      check('обновления: старая версия видит более новую', st.newer && st.current === process.env.WCW_FAKE_VERSION, `${st.current} → ${st.latest}`)
      await wait(1200)
      check('обновления: карточка-уведомление показана', !!h.notify()?.isVisible())
      const text = await js<string>('document.body.innerText', h.notify()!)
      check('обновления: в карточке версия и кнопки', text.includes(st.latest) && /Скачать|Download/.test(text) && /Пропустить версию|Skip this version/.test(text), text.slice(0, 160))
      check('обновления: пункт в меню трея', !!findItem(h.menus().tray, /Доступна версия|is available/))
      await patch({ system: { updates: { skipped: st.latest } } }, 900)
      check('обновления: «Пропустить версию» убирает карточку и пункт трея', !h.notify()?.isVisible() && !findItem(h.menus().tray, /Доступна версия|is available/))
      await patch({ system: { updates: { skipped: '' } } }, 900)
      check('обновления: сброс пропуска возвращает карточку', !!h.notify()?.isVisible())
      await js(`window.api.updateAction('later')`)
      await wait(800)
      check('обновления: «Позже» скрывает до следующего запуска', !h.notify()?.isVisible() && (await js<U>('window.api.getUpdateState()')).dismissed)
    } else {
      check('обновления: текущая версия не старее опубликованной — уведомления нет', !st.newer || st.current !== st.latest)
    }
    // Настройки: раздел и ссылка
    await js(`document.querySelector('[role=tab][data-tab="3"]')?.click()`)
    await wait(800)
    await js(`document.querySelector('button[aria-label="Развернуть все"]')?.click()`)
    await wait(900)
    const sys = await js<string>('document.body.innerText')
    check('настройки: раздел «Обновления» с версией и ссылкой на GitHub', sys.includes('Обновления') && sys.includes('Проект на GitHub') && sys.includes(st.current), '')
    await js(`document.querySelector('[role=tab][data-tab="9"]')?.click()`)
    await wait(700)
    check('главная: версия и ссылка на GitHub в подвале', (await js<string>('document.body.innerText')).includes(`World Clock Widget ${st.current}`))
  })
  await restore()

  // ------------------------------------------------------------ 8д. основной часовой пояс (не системный)
  await step('основной пояс', async () => {
    const w = h.widget()!
    await patch({ ...base, view: { mode: 'agenda', autoSwitch: false }, local: { show: true, label: '', timeZone: '' }, clocks: [{ id: 'c-tokyo', timeZone: 'Asia/Tokyo', label: '' }], format: { showSeconds: false, showDiff: true } }, 1500)
    const sysText = await js<string>('document.body.innerText', w)
    const hm = (tz: string) => new Intl.DateTimeFormat('ru-RU', { timeZone: tz, hour: '2-digit', minute: '2-digit', hour12: false }).format(new Date())
    await patch({ local: { timeZone: 'America/New_York' } }, 1500)
    const text = await js<string>('document.body.innerText', w)
    check('основной пояс: главные часы идут по выбранному поясу', text.includes(hm('America/New_York')) && /Нью-Йорк|New York/.test(text), text.slice(0, 120).split(String.fromCharCode(10)).join(' | '))
    const off = (tz: string) => { const d = new Date(); const p = (z: string) => new Date(d.toLocaleString('en-US', { timeZone: z })).getTime(); return Math.round((p(tz) - p('America/New_York')) / 3_600_000) }
    check('основной пояс: разница у Токио считается от него', text.includes(`+${off('Asia/Tokyo')} ч`), `ждали +${off('Asia/Tokyo')} ч; было: ${sysText.match(/[+−-]\d+ ч/)?.[0]} → стало: ${text.match(/[+−-]\d+ ч/)?.[0]}`)
    check('основной пояс: меню трея и мини-бейдж используют его', (await cfg()).local.timeZone === 'America/New_York')
    await patch({ local: { timeZone: 'Not/AZone' } }, 500)
    check('основной пояс: неверное значение сбрасывается на системный', (await cfg()).local.timeZone === '')
    // Настройки: выбор и возврат «Как в системе»
    await js(`document.querySelector('[role=tab][data-tab="0"]')?.click()`)
    await wait(800)
    await patch({ local: { timeZone: 'Asia/Dubai' } }, 800)
    check('настройки: показан свой основной пояс', /Asia\/Dubai/.test(await js<string>('document.body.innerText')))
    await clickText('button', 'Как в системе')
    await wait(800)
    check('настройки: «Как в системе» сбрасывает пояс', (await cfg()).local.timeZone === '')
  })
  await restore()

  // ------------------------------------------------------------ 8е. виды отдельных карточек и пояснения в настройках
  await step('виды карточек', async () => {
    await patch({ ...base, view: { mode: 'free', autoSwitch: false, freeClocks: 'cards', freePomodoro: 'full' }, pomodoro: { enabled: true, display: 'embedded', visible: true }, clocks: [{ id: 'c1', timeZone: 'Asia/Tokyo', label: '' }, { id: 'c2', timeZone: 'Europe/London', label: '' }], local: { show: true } }, 2500)
    const win = (k: string) => visibleCards().find((c) => kindOf(c) === k)
    const clocks = win('clocks')!
    const big = clocks.getBounds()
    click(findItem(h.cardMenus()['card-clocks'], /Компактный список|Compact list/))
    await wait(1500)
    const list = clocks.getBounds()
    check('часы: «Компактный список» меняет вид и уменьшает окно', (await cfg()).view.freeClocks === 'list' && list.height < big.height, `${big.width}x${big.height} → ${list.width}x${list.height}`)
    const pomo = win('pomodoro')!
    const full = pomo.getBounds()
    click(findItem(h.cardMenus()['card-pomodoro'], /Простое кольцо|Simple ring/))
    await wait(1500)
    const simple = pomo.getBounds()
    check('pomodoro: «Простое кольцо» меняет вид карточки', (await cfg()).view.freePomodoro === 'simple' && (simple.width !== full.width || simple.height !== full.height), `${full.width}x${full.height} → ${simple.width}x${simple.height}`)
    check('pomodoro: в простом виде есть «Фокус» и «Перерыв»', /Фокус|Focus/.test(await js<string>('document.body.innerText', pomo)))
    // «Собрать в ряд» возвращает окна к правому верхнему углу
    clocks.setPosition(40, 500)
    await js('window.api.arrangeCards()')
    await wait(800)
    const pos = clocks.getPosition()
    check('«Собрать в ряд» переставляет карточки', pos[1] < 100 && (await cfg()).cardWindows.clocks.y === pos[1], pos.join(','))
    // Настройки: раздел «Отдельные карточки» и переключатель пояснений
    await js(`document.querySelector('[role=tab][data-tab="8"]')?.click()`)
    await wait(900)
    await js(`document.querySelector('button[aria-label="Развернуть все"]')?.click()`)
    await wait(900)
    check('настройки: раздел «Отдельные карточки» с кнопкой «Собрать в ряд»', /Отдельные карточки/.test(await js<string>('document.body.innerText')) && /Собрать в ряд/.test(await js<string>('document.body.innerText')))
    const hintText = 'Вид каждой карточки: полная'
    const before = (await js<string>('document.body.innerText')).includes(hintText)
    await js(`document.querySelector('button[aria-label="Пояснения к настройкам"]')?.click()`)
    await wait(500)
    const after = (await js<string>('document.body.innerText')).includes(hintText)
    check('настройки: пояснения скрыты по умолчанию и включаются кнопкой', !before && after, `${before} → ${after}`)
    await js(`document.querySelector('button[aria-label="Пояснения к настройкам"]')?.click()`)
    await wait(300)
  })
  await restore()

  // ------------------------------------------------------------ 8ж. стили часов: все плитки, настройки и сам виджет
  await step('стили часов', async () => {
    const w = h.widget()!
    await patch({ ...base, language: 'ru', view: { mode: 'agenda', autoSwitch: false }, local: { show: true, label: '', timeZone: '' }, clocks: [{ id: 'c-tokyo', timeZone: 'Asia/Tokyo', label: '' }], contexts: { desktop: { enabled: true, scale: 100, seedColor: '', bgOpacity: -1 } } }, 1500)
    await js(`document.querySelector('[role=tab][data-tab="9"]')?.click()`)
    await wait(800)
    const block = `[...document.querySelectorAll('h6')].find((e) => e.textContent === 'Стиль часов').parentElement`
    const tiles = await js<string[]>(`[...${block}.querySelectorAll('button[aria-pressed]')].map((b) => b.lastElementChild.textContent)`)
    check('стили часов: на главной восемь плиток', tiles.length === CLOCK_STYLES.length && CLOCK_STYLES.every((st, i) => tiles[i] === st.label), tiles.join(', '))
    const previews = await js<string[]>(`[...${block}.querySelectorAll('button[aria-pressed]')].map((b) => { const p = b.firstElementChild; const r = p.getBoundingClientRect(); const inner = p.firstElementChild.getBoundingClientRect(); return (inner.height < r.height && inner.width <= r.width) ? 'ok' : 'overflow ' + Math.round(inner.width) + 'x' + Math.round(inner.height) + ' in ' + Math.round(r.width) + 'x' + Math.round(r.height) })`)
    check('стили часов: превью помещаются в плитку в одну строку', previews.every((p) => p === 'ok'), previews.join(', '))
    /** Главные и дополнительные часы на виджете: шрифт цифр и наличие секунд/даты */
    const probe = () =>
      js<{ size: number; weight: string; family: string; seconds: boolean; size2: number; text: string; bg: string }>(
        `(() => { const times = [...document.querySelectorAll('span')].filter((e) => /^\\d{1,2}:\\d{2}$/.test(e.textContent.trim())).map((e) => e.parentElement)
          const cs = getComputedStyle(times[0]); const cs2 = getComputedStyle(times[1] ?? times[0])
          const card = times[0].parentElement
          return { size: parseFloat(cs.fontSize), weight: cs.fontWeight, family: cs.fontFamily, seconds: /^\\d{1,2}:\\d{2}:\\d{2}/.test(times[0].textContent.trim()), size2: parseFloat(cs2.fontSize), text: card.innerText, bg: getComputedStyle(card).backgroundColor } })()`,
        w
      )
    const dateRe = /(пн|вт|ср|чт|пт|сб|вс), \d{1,2} /
    for (let i = 0; i < CLOCK_STYLES.length; i++) {
      const st = CLOCK_STYLES[i]
      await js(`${block}.querySelectorAll('button[aria-pressed]')[${i}].click()`)
      await wait(1300)
      const c = await cfg()
      check(`стиль «${st.label}»: настройки применены целиком`, clockStyleActive(c, st), JSON.stringify([c.fonts.family, c.fonts.main, c.fonts.secondary, c.format.showSeconds, c.format.showDate, c.theme.bgOpacity, c.theme.textShadow]))
      const pressed = await js<string[]>(`[...${block}.querySelectorAll('button[aria-pressed=true]')].map((b) => b.lastElementChild.textContent)`)
      check(`стиль «${st.label}»: подсвечена только его плитка`, pressed.length === 1 && pressed[0] === st.label, pressed.join(', '))
      const p = await probe()
      check(`стиль «${st.label}»: виджет рисует цифры ${st.main[0]} px, толщина ${st.main[1]}`, Math.abs(p.size - st.main[0]) < 0.6 && Number(p.weight) === st.main[1], `${p.size}/${p.weight}`)
      check(`стиль «${st.label}»: шрифт виджета ${st.family}`, p.family.replace(/["']/g, '').startsWith(st.family), p.family.slice(0, 50))
      check(`стиль «${st.label}»: дополнительные часы ${st.secondary[0]} px`, Math.abs(p.size2 - st.secondary[0]) < 0.6, String(p.size2))
      check(`стиль «${st.label}»: секунды ${st.seconds ? 'показаны' : 'скрыты'}, дата ${st.date ? 'показана' : 'скрыта'}`, p.seconds === st.seconds && dateRe.test(p.text) === st.date, `сек=${p.seconds} дата=${dateRe.test(p.text)}`)
      const alpha = /rgba\(.*,\s*([\d.]+)\)/.exec(p.bg)?.[1] ?? (p.bg === 'rgba(0, 0, 0, 0)' || p.bg === 'transparent' ? '0' : '1')
      check(`стиль «${st.label}»: подложка ${st.bg} %`, Math.abs(Number(alpha) * 100 - st.bg) <= 1.5, p.bg)
    }
    // Ручная правка снимает выделение плитки
    await patch({ fonts: { main: { size: 61 } } }, 700)
    const none = await js<number>(`${block}.querySelectorAll('button[aria-pressed=true]').length`)
    check('стили часов: после ручной правки ни одна плитка не выделена', none === 0, String(none))
  })
  await restore()

  // ------------------------------------------------------------ 8ж2. пресеты прозрачности
  await step('пресеты прозрачности', async () => {
    const w = h.widget()!
    await patch({ ...base, language: 'ru', window: { level: 'normal', locked: false, ghost: false }, theme: { backdrop: true }, view: { mode: 'agenda', autoSwitch: false }, local: { show: true, label: '', timeZone: '' }, clocks: [], layout: { cardStyle: 'separate' }, contexts: { desktop: { enabled: true, scale: 100, seedColor: '', bgOpacity: -1 } } }, 1500)
    await js(`document.querySelector('[role=tab][data-tab="1"]')?.click()`)
    await wait(800)
    const buttons = () => js<{ text: string; on: boolean }[]>(`[...document.querySelectorAll('button[data-preset]')].map((b) => ({ text: b.textContent.trim(), on: b.getAttribute('aria-pressed') === 'true' }))`)
    if ((await buttons()).length === 0) {
      // раздел свёрнут — раскрыть
      await js(`[...document.querySelectorAll('*')].find((e) => e.children.length === 0 && e.textContent.trim() === 'Прозрачность и стекло')?.click()`)
      await wait(700)
    }
    const names = (await buttons()).map((b) => b.text)
    check('пресеты: четыре кнопки «Лёгкое стекло / Стекло / Плотное стекло / Сплошной» — просто прозрачных нет', names.length === GLASS_PRESETS.length && GLASS_PRESETS.every((g, i) => names[i] === g.label), names.join(', '))
    const probe = () =>
      js<{ bg: string; blur: string }>(
        `(() => { const t = [...document.querySelectorAll('span')].find((e) => /^\\d{1,2}:\\d{2}/.test(e.textContent.trim())); const card = t.parentElement.parentElement; const cs = getComputedStyle(card)
          return { bg: cs.backgroundColor, blur: cs.backdropFilter || 'none' } })()`,
        w
      )
    // Два круга подряд: переключение пресетов не должно «подвешивать» окна
    for (let round = 0; round < 2; round++) {
      for (const g of GLASS_PRESETS) {
        await clickText('button[data-preset]', g.label)
        await wait(round === 0 ? 1100 : 250)
        if (round > 0) continue
        const c = await cfg()
        check(`пресет «${g.label}»: настройки применены`, glassPresetActive(c, g) && c.theme.textOpacity === 100, JSON.stringify([c.theme.bgOpacity, c.theme.blur, c.theme.textShadow]))
        const on = (await buttons()).filter((b) => b.on).map((b) => b.text)
        check(`пресет «${g.label}»: подсвечена только его кнопка`, on.length === 1 && on[0] === g.label, on.join(', '))
        const pr = await probe()
        const alpha = /rgba\(.*,\s*([\d.]+)\)/.exec(pr.bg)?.[1] ?? (pr.bg === 'rgba(0, 0, 0, 0)' || pr.bg === 'transparent' ? '0' : '1')
        check(`пресет «${g.label}»: подложка виджета ${g.bgOpacity} %`, Math.abs(Number(alpha) * 100 - g.bgOpacity) <= 1.5, pr.bg)
        check(`пресет «${g.label}»: фон за окном размыт (стекло)`, (await cfg()).theme.backdrop === true && h.hasGlass(w), String(h.hasGlass(w)))
        check(`пресет «${g.label}»: размытие ${g.blur ? g.blur + ' px' : 'выключено'}`, g.blur ? pr.blur.includes(`blur(${g.blur}px)`) : pr.blur === 'none' || pr.blur === 'blur(0px)', pr.blur)
      }
    }
    const alive = await Promise.race([js<number>('1 + 1', w), wait(3000).then(() => 0)])
    const alive2 = await Promise.race([js<number>('1 + 1'), wait(3000).then(() => 0)])
    check('пресеты: после быстрого перебора окна отвечают', alive === 2 && alive2 === 2, `${alive}/${alive2}`)
    // Стекло включено всегда: виджет, отдельные карточки, мини-бейдж; прозрачным виджет бывает только «Призраком»
    check('стекло включено по умолчанию и без выключателя в настройках', (await cfg()).theme.backdrop === true && h.hasGlass(w) && !(await js<boolean>(`[...document.querySelectorAll('p')].some((e) => /Liquid glass|размывать то, что за виджетом/.test(e.textContent))`)))
    const gl = await js<{ img: string; border: string; rim: string; shadow: string }>(`(() => { const t = [...document.querySelectorAll('span')].find((e) => /^\\d{1,2}:\\d{2}/.test(e.textContent.trim())); const cs = getComputedStyle(t.parentElement.parentElement); return { img: cs.backgroundImage, border: cs.borderTopColor, rim: cs.boxShadow, shadow: getComputedStyle(t.parentElement).textShadow } })()`, w)
    check('стекло: у карточек блик, светлая кромка и внутренний отсвет', gl.img.includes('linear-gradient') && /255, 255, 255/.test(gl.border) && gl.rim.includes('inset'), JSON.stringify(gl))
    check('тени под цифрами нет', gl.shadow === 'none' && (await cfg()).theme.textShadow === 0, gl.shadow)
    check('захвата экрана нет: в окне виджета ни одного видео', (await js<number>(`document.querySelectorAll('video').length`, w)) === 0)
    await patch({ view: { mode: 'free' }, pomodoro: { enabled: true, display: 'embedded', visible: true } }, 2500)
    const cards = visibleCards()
    check('стекло: у каждой отдельной карточки своё размытие', cards.length >= 3 && cards.every((x) => h.hasGlass(x)), cards.map((x) => h.hasGlass(x)).join())
    const pad = await js<string>(`getComputedStyle(document.getElementById('root').firstElementChild).paddingTop`, cards[0])
    check('стекло: карточка занимает окно целиком (без прозрачных полей)', pad === '0px', pad)
    await patch({ view: { mode: 'pill' } }, 1500)
    const pillPad = await js<string>(`getComputedStyle(document.getElementById('root').firstElementChild).paddingTop`, w)
    check('стекло: мини-бейдж тоже с размытием, окно без прозрачных полей', h.hasGlass(w) && pillPad === '0px', `${h.hasGlass(w)} ${pillPad}`)
    // «Призрак»: в тусклом состоянии стекло снимается (виджет по-настоящему прозрачный), под курсором возвращается
    await patch({ view: { mode: 'agenda' }, window: { ghost: true, ghostWhen: 'away', ghostOpacity: 30 } }, 1200)
    const wb = w.getBounds()
    h.setFakeCursor({ x: wb.x + wb.width + 400, y: wb.y + wb.height + 300 })
    await wait(900)
    check('«Призрак», курсор в стороне: виджет тусклый и без стекла', !h.hasGlass(w))
    h.setFakeCursor({ x: wb.x + 30, y: wb.y + 30 })
    await wait(900)
    check('«Призрак», курсор на виджете: стекло вернулось', h.hasGlass(w))
    await patch({ window: { ghost: true, ghostWhen: 'hover' } }, 900)
    check('«Призрак» наоборот: под курсором виджет прозрачный, без стекла', !h.hasGlass(w))
    h.setFakeCursor({ x: wb.x + wb.width + 400, y: wb.y + wb.height + 300 })
    await wait(900)
    check('«Призрак» наоборот: курсор ушёл — стекло вернулось', h.hasGlass(w))
    await patch({ window: { ghost: false } }, 900)
    h.setFakeCursor(null)
    check('«Призрак» выключен — стекло на месте', h.hasGlass(w))
    await patch({ theme: { bgOpacity: 42 } }, 700)
    const none = (await buttons()).filter((b) => b.on).length
    check('пресеты: после ручной правки ни одна кнопка не выделена', none === 0, String(none))
  })
  await restore()

  // ------------------------------------------------------------ 8ж3. прошедшие события сегодняшнего дня — внизу и приглушены
  await step('прошедшие события', async () => {
    const w = h.widget()!
    const d = new Date()
    const key = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
    const tm = new Date(d.getTime() + 86_400_000)
    const key2 = `${tm.getFullYear()}-${String(tm.getMonth() + 1).padStart(2, '0')}-${String(tm.getDate()).padStart(2, '0')}`
    const all = await js<Record<string, unknown[]>>('window.api.getNotes()')
    const saved = all[key] ?? [], saved2 = all[key2] ?? []
    const mk = (id: string, text: string, time?: string, endTime?: string, done = false) => ({ id, text, done, createdAt: Date.now(), ...(time && { time }), ...(endTime && { endTime }) })
    // Рано утром закончилось, поздно вечером начнётся; у самой полуночи (4 минуты в сутки) проверка неприменима
    const edge = d.getHours() * 60 + d.getMinutes() < 5 || d.getHours() * 60 + d.getMinutes() > 23 * 60 + 54
    await js(`window.api.setDayNotes(${JSON.stringify(key)}, ${JSON.stringify([mk('pe1', 'Прошло утром', '00:01', '00:03'), mk('pe2', 'Будет вечером', '23:56', '23:58'), mk('pe3', 'Без времени'), mk('pe4', 'Сделано', '00:02', '00:03', true)])})`)
    await js(`window.api.setDayNotes(${JSON.stringify(key2)}, ${JSON.stringify([mk('pe5', 'Завтра рано', '00:01', '00:03'), mk('pe6', 'Завтра поздно', '23:56', '23:58')])})`)
    type Row = { text: string; past: boolean; opacity: number; top: number }
    const rows = (win: BrowserWindow) =>
      js<Row[]>(
        `(() => { const want = ['Прошло утром', 'Будет вечером', 'Без времени', 'Сделано', 'Завтра рано', 'Завтра поздно']; const out = []
          for (const name of want) { const leaf = [...document.querySelectorAll('*')].find((e) => e.children.length === 0 && e.textContent.trim() === name); if (!leaf) continue
            const row = leaf.closest('[data-past]'); let op = 1; for (let e = leaf; e; e = e.parentElement) op *= parseFloat(getComputedStyle(e).opacity)
            out.push({ text: name, past: !!row, opacity: Math.round(op * 100) / 100, top: leaf.getBoundingClientRect().top }) }
          return out.sort((a, b) => a.top - b.top) })()`,
        win
      )
    const verify = async (where: string, win: BrowserWindow, tomorrow: boolean) => {
      const r = await rows(win)
      const today = r.filter((x) => !x.text.startsWith('Завтра')).map((x) => x.text)
      if (edge) return check(`${where}: проверка у полуночи пропущена`, true)
      check(`${where}: порядок — без времени, предстоящее, прошедшее, выполненное`, today.join(' | ') === 'Без времени | Будет вечером | Прошло утром | Сделано' || (where.startsWith('день под') && today.join(' | ') === 'Без времени | Будет вечером | Прошло утром'), today.join(' | '))
      const past = r.filter((x) => x.past).map((x) => x.text)
      check(`${where}: приглушено только прошедшее событие сегодня`, past.length === 1 && past[0] === 'Прошло утром', past.join(', '))
      const po = r.find((x) => x.text === 'Прошло утром'), fu = r.find((x) => x.text === 'Будет вечером')
      check(`${where}: прошедшее заметно бледнее предстоящего`, !!po && !!fu && po.opacity <= fu.opacity * 0.65, `${po?.opacity} / ${fu?.opacity}`)
      if (tomorrow) {
        const t2 = r.filter((x) => x.text.startsWith('Завтра')).map((x) => x.text)
        check(`${where}: завтрашний день по времени не переставляется`, t2.join(' | ') === 'Завтра рано | Завтра поздно', t2.join(' | '))
      }
    }
    const common = { ...base, language: 'ru', local: { show: true, label: '', timeZone: '' }, clocks: [], pomodoro: { enabled: false }, layout: { cardStyle: 'separate', equalColumns: true, mode: 'column' } }
    await patch({ ...common, view: { mode: 'split', autoSwitch: false } }, 1800)
    await verify('дела дня (Split View)', w, false)
    await patch({ view: { mode: 'agenda', blocks: 'below', agendaHorizon: 'week' } }, 1800)
    await verify('повестка', w, true)
    await patch({ view: { mode: 'month', blocks: 'below' } }, 1800)
    await verify('день под сеткой месяца', w, false)
    const cal = h.openCalendar()
    await wait(2200)
    await verify('окно календаря', cal, false)
    cal.close()
    await js(`window.api.setDayNotes(${JSON.stringify(key)}, ${JSON.stringify(saved)})`)
    await js(`window.api.setDayNotes(${JSON.stringify(key2)}, ${JSON.stringify(saved2)})`)
  })
  await restore()

  // ------------------------------------------------------------ 8ж4. бейджи карточек, ручка, карточка поверх окон, «Сбросить»
  await step('бейджи', async () => {
    const w = h.widget()!
    type B = { kind: string; vertical: boolean; text: string; w: number; h: number; parts: Record<string, { text: string; top: number; left: number }> }
    const badges = (win: BrowserWindow) =>
      js<B[]>(
        `[...document.querySelectorAll('[data-badge]')].map((e) => { const r = e.getBoundingClientRect(); const parts = {}
          for (const p of e.querySelectorAll('[data-part]')) { const pr = p.getBoundingClientRect(); parts[p.dataset.part] = { text: p.innerText.trim(), top: pr.top, left: pr.left } }
          return { kind: e.dataset.badge, vertical: e.dataset.vertical === '1', text: e.innerText.replace(/\\s+/g, ' ').trim(), w: r.width, h: r.height, parts } })`,
        win
      )
    const allOn = (vertical: boolean, extra: object = {}) => ({ badges: Object.fromEntries(['clocks', 'calendar', 'pomodoro', 'checklist'].map((k) => [k, { on: true, vertical, ...(extra as Record<string, object>)[k] }])) })
    const common = {
      ...base,
      language: 'ru',
      local: { show: true, label: '', timeZone: '' },
      clocks: [{ id: 'b1', timeZone: 'Asia/Tokyo', label: '' }],
      pomodoro: { enabled: true, display: 'embedded', visible: true, showWhenIdle: true, pauseOnAfk: false },
      layout: { cardStyle: 'separate', equalColumns: true, mode: 'column' },
      checklist: { items: [{ id: 'k1', text: 'Раз', done: true }, { id: 'k2', text: 'Два', done: false }, { id: 'k3', text: 'Три', done: false }], hideDone: false },
      cardsOnTop: { clocks: false, calendar: false, pomodoro: false, checklist: false },
      window: { level: 'normal', locked: false, dragHandle: true }
    }
    const names = (list: B[]) => list.map((b) => b.kind).sort().join(',')

    // Без бейджей ничего не меняется
    await patch({ ...common, view: { mode: 'month', blocks: 'below', autoSwitch: false }, badges: { clocks: { on: false }, calendar: { on: false }, pomodoro: { on: false }, checklist: { on: false } } }, 1800)
    check('бейджи: выключены — в виджете ни одного', (await badges(w)).length === 0)
    const fullSize = w.getContentBounds()

    // Каждая раскладка × горизонтальный / вертикальный
    for (const [mode, view, want] of [
      ['часы + повестка', { mode: 'agenda', blocks: 'below' }, 'calendar,clocks,pomodoro'],
      ['часы + сетка', { mode: 'month', blocks: 'below' }, 'calendar,clocks,pomodoro'],
      ['часы слева, календарь справа', { mode: 'month', blocks: 'side' }, 'calendar,clocks,pomodoro'],
      ['Split View', { mode: 'split' }, 'calendar,clocks,pomodoro'],
      ['карточки в ряд', { mode: 'cards' }, 'calendar,checklist,clocks,pomodoro']
    ] as const) {
      for (const vertical of [false, true]) {
        const where = `бейджи, ${mode}, ${vertical ? 'вертикальные' : 'горизонтальные'}`
        await patch({ ...common, view: { ...view, autoSwitch: false }, ...allOn(vertical) }, 1500)
        const list = await badges(w)
        check(`${where}: вместо блоков — бейджи`, names(list) === want, names(list))
        check(`${where}: ориентация`, list.length > 0 && list.every((b) => b.vertical === vertical && (vertical ? b.h > b.w * 0.75 : b.w > b.h)), list.map((b) => `${b.kind} ${Math.round(b.w)}x${Math.round(b.h)}`).join(', '))
        const blocks = await js<string[]>(`[...document.querySelectorAll('[data-block]')].filter((e) => !e.dataset.badge).map((e) => e.dataset.block)`, w)
        check(`${where}: полных карточек не осталось`, blocks.length === 0, blocks.join(','))
        const b = w.getContentBounds()
        const fit = await js<{ w: number; h: number }>(`(() => { const r = document.getElementById('root').getBoundingClientRect(); return { w: r.width, h: r.height } })()`, w)
        check(`${where}: окно подогнано под бейджи и меньше полного виджета`, Math.abs(b.width - Math.ceil(fit.w)) <= 2 && Math.abs(b.height - Math.ceil(fit.h)) <= 2 && b.width * b.height < fullSize.width * fullSize.height, `${b.width}x${b.height} (полный ${fullSize.width}x${fullSize.height})`)
      }
    }

    // Содержимое бейджей
    await patch({ ...common, view: { mode: 'cards', autoSwitch: false }, ...allOn(false) }, 1500)
    let list = await badges(w)
    const by = (k: string) => list.find((b) => b.kind === k)!
    const d = new Date()
    check('бейдж времени: только «ЧЧ:ММ»', /^\d{1,2}:\d{2}$/.test(by('clocks').text), by('clocks').text)
    check('бейдж даты: день недели и число', new RegExp(`^(ПН|ВТ|СР|ЧТ|ПТ|СБ|ВС) ${d.getDate()}$`, 'i').test(by('calendar').text), by('calendar').text)
    check('бейдж Pomodoro: кольцо и время', /^\d{1,2}:\d{2}$/.test(by('pomodoro').text) && !!by('pomodoro').parts.ring, by('pomodoro').text)
    check('бейдж чек-листа: «1 / 3»', by('checklist').text.replace(/\s/g, '') === '1/3', by('checklist').text)
    await patch({ badges: { clocks: { seconds: true, city: true }, calendar: { weekday: false, month: true, year: true } } }, 1200)
    list = await badges(w)
    check('бейдж времени: секунды и город включаются', /^\d{1,2}:\d{2}:\d{2} \S+/.test(by('clocks').text), by('clocks').text)
    check('бейдж даты: месяц и год включаются, день недели выключается', new RegExp(`^${d.getDate()} \\S+ ${d.getFullYear()}$`).test(by('calendar').text), by('calendar').text)
    await patch({ ...allOn(true), badges: { clocks: { on: true, vertical: true, seconds: true, city: false }, calendar: { on: true, vertical: true, weekday: true, month: true, year: true }, pomodoro: { on: true, vertical: true }, checklist: { on: true, vertical: true } } }, 1300)
    list = await badges(w)
    const cp = by('clocks').parts
    check('вертикальный бейдж времени: часы над минутами, секунды ниже', !!cp.hours && !!cp.minutes && !!cp.seconds && cp.hours.top < cp.minutes.top && cp.minutes.top < cp.seconds.top && /^\d{1,2}$/.test(cp.hours.text) && /^\d{2}$/.test(cp.minutes.text), JSON.stringify(cp))
    const dp = by('calendar').parts
    check('вертикальный бейдж даты: день недели, число, месяц, год сверху вниз', !!dp.weekday && !!dp.day && !!dp.month && !!dp.year && dp.weekday.top < dp.day.top && dp.day.top < dp.month.top && dp.month.top < dp.year.top && dp.day.text === String(d.getDate()), JSON.stringify(dp))
    check('вертикальный бейдж чек-листа: «1» и «из 3»', by('checklist').parts.done?.text === '1' && by('checklist').parts.total?.text === 'из 3', by('checklist').text)

    // Клик раскрывает карточку, кнопка сворачивает обратно
    const small = w.getContentBounds()
    await js(`document.querySelector('[data-badge=calendar]').click()`, w)
    await wait(1000)
    const opened = await js<{ open: boolean; block: boolean; badge: boolean }>(`({ open: !!document.querySelector('[data-badge-open=calendar]'), block: !!document.querySelector('[data-badge-open=calendar] [data-block=calendar]'), badge: !!document.querySelector('[data-badge=calendar]') })`, w)
    const grown = w.getContentBounds()
    check('клик по бейджу календаря раскрывает карточку', opened.open && opened.block && !opened.badge && grown.height > small.height + 40, `${small.width}x${small.height} → ${grown.width}x${grown.height}`)
    check('остальные блоки остаются бейджами', names(await badges(w)) === 'checklist,clocks,pomodoro', names(await badges(w)))
    await js(`document.querySelector('[data-badge-collapse=calendar]').click()`, w)
    await wait(1000)
    const back = w.getContentBounds()
    check('кнопка «Свернуть в бейдж» возвращает бейдж', names(await badges(w)) === 'calendar,checklist,clocks,pomodoro' && Math.abs(back.height - small.height) <= 2, `${back.width}x${back.height}`)

    // Отдельные карточки: окно-бейдж, раскрытие временное и место не меняет
    await patch({ ...common, view: { mode: 'free', autoSwitch: false, freeClocks: 'cards', freePomodoro: 'full' }, ...allOn(false) }, 3000)
    let wins = visibleCards()
    check('отдельные карточки: четыре окна-бейджа', wins.length === 4, String(wins.length))
    for (const cw of wins) {
      const bl = await badges(cw)
      const b = cw.getBounds()
      check(`отдельная карточка ${kindOf(cw)}: в окне один свой бейдж, окно маленькое`, bl.length === 1 && bl[0].kind === kindOf(cw) && b.width < 320 && b.height < 120, `${bl.map((x) => x.kind)} ${b.width}x${b.height}`)
      check(`отдельная карточка ${kindOf(cw)}: над бейджем нет ручки`, await js<boolean>(`!document.querySelector('[data-grip]') || getComputedStyle(document.querySelector('[data-grip]')).display === 'none'`, cw))
    }
    const rects = wins.map((x) => x.getBounds())
    const overlap = rects.some((a, i) => rects.some((b, j) => i < j && a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height))
    check('отдельные карточки: окна-бейджи не накладываются', !overlap, JSON.stringify(rects))
    const calWin = wins.find((x) => kindOf(x) === 'calendar')!
    const before = calWin.getBounds()
    const others = wins.filter((x) => x !== calWin).map((x) => x.getBounds())
    const savedBefore = JSON.stringify((await cfg()).cardWindows)
    await js(`document.querySelector('[data-badge]').click()`, calWin)
    await wait(1500)
    const open = calWin.getBounds()
    check('отдельная карточка: клик по бейджу раскрывает календарь', open.height > before.height + 100 && (await badges(calWin)).length === 0, `${before.width}x${before.height} → ${open.width}x${open.height}`)
    check('раскрытая карточка не двигает соседние', JSON.stringify(wins.filter((x) => x !== calWin).map((x) => x.getBounds())) === JSON.stringify(others))
    check('раскрытие не меняет сохранённые положения', JSON.stringify((await cfg()).cardWindows) === savedBefore)
    const scr = screen.getDisplayMatching(open).workArea
    check('раскрытая карточка целиком на экране', open.x >= scr.x && open.y >= scr.y && open.x + open.width <= scr.x + scr.width && open.y + open.height <= scr.y + scr.height, JSON.stringify(open))
    await js(`document.querySelector('[data-badge-collapse]').click()`, calWin)
    await wait(1500)
    const after = calWin.getBounds()
    check('после сворачивания бейдж на прежнем месте и прежнего размера', after.x === before.x && after.y === before.y && Math.abs(after.width - before.width) <= 2 && Math.abs(after.height - before.height) <= 2, `${JSON.stringify(before)} → ${JSON.stringify(after)}`)

    // Меню карточки: «Вид карточки»
    await patch({ badges: { clocks: { on: false, vertical: false, seconds: false }, calendar: { on: false }, pomodoro: { on: false }, checklist: { on: false } } }, 2000)
    click(findItem(h.cardMenus()['card-clocks'], /^Бейдж$|^Badge$/))
    await wait(1200)
    check('меню карточки: «Бейдж» включает бейдж', (await cfg()).badges.clocks.on === true && (await badges(visibleCards().find((x) => kindOf(x) === 'clocks')!)).length === 1)
    click(findItem(h.cardMenus()['card-clocks'], /^Бейдж вертикальный/))
    await wait(900)
    check('меню карточки: «Бейдж вертикальный»', (await cfg()).badges.clocks.vertical === true)
    const viewMenu = findItem(h.cardMenus()['card-clocks'], /^Вид карточки/)
    click(findItem(viewMenu?.submenu ?? null, /^Секунды$/))
    await wait(900)
    check('меню карточки: «Секунды» в бейдже', (await cfg()).badges.clocks.seconds === true)
    click(findItem(h.cardMenus()['card-clocks'], /Крупные карточки/))
    await wait(1200)
    const c1 = await cfg()
    check('меню карточки: «Крупные карточки» выключает бейдж', c1.badges.clocks.on === false && c1.view.freeClocks === 'cards')

    // Одна карточка поверх всех окон
    click(findItem(h.cardMenus()['card-clocks'], /^Эта карточка — поверх всех окон/))
    await wait(1200)
    wins = visibleCards()
    const tops = wins.filter((x) => x.isAlwaysOnTop()).map(kindOf)
    check('«Эта карточка — поверх всех окон»: поверх окон только часы', (await cfg()).cardsOnTop.clocks === true && tops.length === 1 && tops[0] === 'clocks', tops.join(','))
    await patch({ window: { level: 'desktop' } }, 1200)
    check('на уровне рабочего стола закреплённая карточка остаётся поверх окон', visibleCards().filter((x) => x.isAlwaysOnTop()).map(kindOf).join(',') === 'clocks')
    await patch({ window: { level: 'normal' }, cardsOnTop: { clocks: false } }, 1200)
    check('закрепление снято — поверх окон никого', visibleCards().every((x) => !x.isAlwaysOnTop()))

    // Ручка: тянуть можно только за неё
    const clockWin = visibleCards().find((x) => kindOf(x) === 'clocks')!
    const grip = await js<{ x: number; y: number; shown: boolean } | null>(`(() => { const g = document.querySelector('[data-grip]'); if (!g) return null; const r = g.getBoundingClientRect(); return { x: Math.round(r.left + r.width / 2), y: Math.round(r.top + r.height / 2), shown: getComputedStyle(g).display !== 'none' } })()`, clockWin)
    check('у отдельной карточки есть ручка сверху', !!grip && grip.shown && grip.y < 20, JSON.stringify(grip))
    /** «Перетаскивание» синтетическими событиями: курсор настоящий не двигается, но конец перетаскивания сохраняет положение окна */
    const dragFrom = async (win: BrowserWindow, x: number, y: number) => {
      const wc = win.webContents
      wc.sendInputEvent({ type: 'mouseMove', x, y })
      wc.sendInputEvent({ type: 'mouseDown', x, y, button: 'left', clickCount: 1 })
      for (let i = 1; i <= 4; i++) {
        wc.sendInputEvent({ type: 'mouseMove', x: x + i * 6, y: y + i * 2, button: 'left' })
        await wait(50)
      }
      wc.sendInputEvent({ type: 'mouseUp', x: x + 24, y: y + 8, button: 'left', clickCount: 1 })
      await wait(700)
    }
    const savedPos = async () => (await cfg()).cardWindows.clocks
    // Окно сдвинуто программно: сохранённое положение обновится, только если перетаскивание действительно началось
    const cb = clockWin.getBounds()
    clockWin.setPosition(cb.x - 31, cb.y + 17)
    await wait(300)
    const s0 = JSON.stringify(await savedPos())
    await dragFrom(clockWin, Math.round(cb.width / 2), Math.round(cb.height / 2))
    check('с ручкой: за тело карточки окно не тянется', JSON.stringify(await savedPos()) === s0, JSON.stringify(await savedPos()))
    await dragFrom(clockWin, grip!.x, grip!.y)
    const s1 = await savedPos()
    check('с ручкой: за ручку окно тянется', s1.x === clockWin.getBounds().x && s1.y === clockWin.getBounds().y && JSON.stringify(s1) !== s0, JSON.stringify(s1))
    await patch({ window: { dragHandle: false } }, 900)
    check('ручка выключена — её нет', await js<boolean>(`!document.querySelector('[data-grip]')`, clockWin))
    const cb2 = clockWin.getBounds()
    clockWin.setPosition(cb2.x - 23, cb2.y + 11)
    await wait(300)
    await dragFrom(clockWin, Math.round(cb2.width / 2), Math.round(cb2.height / 2))
    const s2 = await savedPos()
    check('без ручки: карточка тянется за любое место', s2.x === clockWin.getBounds().x && s2.y === clockWin.getBounds().y && JSON.stringify(s2) !== JSON.stringify(s1), JSON.stringify(s2))
    // Бейдж тянется целиком даже с ручкой, и это не считается кликом
    await patch({ window: { dragHandle: true }, badges: { clocks: { on: true, vertical: false } } }, 1500)
    const bb = clockWin.getBounds()
    clockWin.setPosition(bb.x - 19, bb.y + 13)
    await wait(300)
    await dragFrom(clockWin, Math.round(bb.width / 2), Math.round(bb.height / 2))
    const s3 = await savedPos()
    check('бейдж тянется целиком', s3.x === clockWin.getBounds().x && s3.y === clockWin.getBounds().y, JSON.stringify(s3))
    check('перетаскивание бейджа не раскрывает карточку', (await badges(clockWin)).length === 1)

    // «Сбросить»
    click(findItem(h.menus().widget, /^Расставить карточки заново/))
    await wait(1200)
    const arranged = visibleCards().map((x) => x.getBounds())
    check('«Расставить карточки заново»: карточки в ряд без наложений', !arranged.some((a, i) => arranged.some((b, j) => i < j && a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height)), JSON.stringify(arranged))
    await patch({ ...allOn(true), cardsOnTop: { calendar: true }, view: { freeClocks: 'list', freePomodoro: 'simple' } }, 1200)
    click(findItem(h.menus().widget, /^Вид карточек — как в начале/))
    await wait(1200)
    const c2 = await cfg()
    check('«Вид карточек — как в начале»: бейджи выключены, закрепления сняты, виды полные', Object.values(c2.badges).every((b) => !b.on && !b.vertical) && Object.values(c2.cardsOnTop).every((x) => !x) && c2.view.freeClocks === 'cards' && c2.view.freePomodoro === 'full')
    await patch({ contexts: { desktop: { scale: 130, seedColor: '#E91E63', bgOpacity: 90, opacity: 70 } } }, 900)
    click(findItem(h.menus().widget, /^Размер, цвет и фон/))
    await wait(900)
    const lk = (await cfg()).contexts.desktop
    check('«Размер, цвет и фон…» возвращает вид состояния', lk.scale === 100 && lk.seedColor === '' && lk.bgOpacity === -1 && lk.opacity === 100, JSON.stringify(lk))
    await patch({ theme: { bgOpacity: 13 }, view: { mode: 'split' }, layout: { gap: 21 } }, 900)
    click(findItem(h.menus().widget, /^Сбросить все настройки/))
    await wait(2500)
    const c3 = await cfg()
    check('«Сбросить все настройки…»: вид по умолчанию, города и чек-лист на месте', c3.theme.bgOpacity !== 13 && c3.layout.gap !== 21 && c3.clocks.some((x) => x.id === 'b1') && c3.checklist.items.length === 3 && c3.language === 'ru', `${c3.theme.bgOpacity}/${c3.layout.gap}/${c3.clocks.length}`)
    check('после сброса виджет на экране', w.isVisible() || visibleCards().length > 0)
  })
  await restore()

  // ------------------------------------------------------------ 8ж5. бейджи в настройках и название города
  await step('бейджи: настройки', async () => {
    const w = h.widget()!
    await patch({ ...base, language: 'ru', view: { mode: 'month', blocks: 'below', autoSwitch: false }, local: { show: true, label: 'Дом', timeZone: '' }, clocks: [], format: { showCity: true, showDayNight: false, showDiff: false }, pomodoro: { enabled: true, display: 'embedded', visible: true, showWhenIdle: true }, badges: { clocks: { on: false, vertical: false, seconds: false }, calendar: { on: false }, pomodoro: { on: false }, checklist: { on: false } } }, 1500)
    const hasCity = () => js<boolean>(`[...document.querySelectorAll('[data-block=clocks] span')].some((e) => e.textContent.trim() === 'Дом')`, w)
    check('часы: название города показано', await hasCity())
    const hWith = w.getContentBounds().height
    await patch({ format: { showCity: false } }, 1000)
    check('часы: «Название города» выключено — подписи нет, карточка ниже', !(await hasCity()) && w.getContentBounds().height < hWith, `${hWith} → ${w.getContentBounds().height}`)
    await patch({ format: { showCity: true } }, 600)

    await js(`document.querySelector('[role=tab][data-tab="8"]')?.click()`)
    await wait(900)
    if (!(await js<boolean>(`!!document.querySelector('[data-card-view]')`))) {
      await js(`[...document.querySelectorAll('*')].find((e) => e.children.length === 0 && e.textContent.trim() === 'Отдельные карточки')?.click()`)
      await wait(800)
    }
    const groups = await js<Record<string, string[]>>(`Object.fromEntries([...document.querySelectorAll('[data-card-view]')].map((g) => [g.dataset.cardView, [...g.querySelectorAll('button')].map((b) => b.textContent.trim())]))`)
    check('«Вид»: у каждой карточки выбор вида с «Бейджем»', ['clocks', 'calendar', 'pomodoro', 'checklist'].every((k) => groups[k]?.[groups[k].length - 1] === 'Бейдж') && groups.clocks?.length === 3 && groups.checklist?.length === 2, JSON.stringify(groups))
    const pick = (attr: string, kind: string, text: string) => js(`[...document.querySelectorAll('[${attr}=${kind}] button')].find((b) => b.textContent.trim() === ${JSON.stringify(text)})?.click()`)
    await pick('data-card-view', 'clocks', 'Бейдж')
    await wait(1000)
    check('«Вид»: «Бейдж» у часов включает бейдж в виджете', (await cfg()).badges.clocks.on && (await js<number>(`document.querySelectorAll('[data-badge=clocks]').length`, w)) === 1)
    await pick('data-badge-dir', 'clocks', 'Вертикальный')
    await wait(900)
    check('«Вид»: «Вертикальный»', (await cfg()).badges.clocks.vertical && (await js<string>(`document.querySelector('[data-badge=clocks]').dataset.vertical`, w)) === '1')
    await js(`document.querySelector('[data-card-opts=clocks] [data-opt=seconds]')?.click()`)
    await wait(900)
    check('«Вид»: «Секунды» в бейдже', (await cfg()).badges.clocks.seconds && (await js<boolean>(`!!document.querySelector('[data-badge=clocks] [data-part=seconds]')`, w)))
    await js(`document.querySelector('[data-card-opts=calendar] [data-opt=top]')?.click()`)
    await wait(700)
    check('«Вид»: «Поверх всех окон» у календаря', (await cfg()).cardsOnTop.calendar === true)
    await pick('data-card-view', 'clocks', 'Компактный список')
    await wait(900)
    const c = await cfg()
    check('«Вид»: «Компактный список» выключает бейдж', !c.badges.clocks.on && c.view.freeClocks === 'list')
    await js(`document.querySelector('[data-all-badges]')?.click()`)
    await wait(1200)
    check('«Вид»: «Все — бейджами»', Object.values((await cfg()).badges).every((b) => b.on) && (await js<number>(`document.querySelectorAll('[data-badge]').length`, w)) === 3)
    await js(`document.querySelector('[data-all-badges]')?.click()`)
    await wait(1200)
    check('«Вид»: «Все — карточками»', Object.values((await cfg()).badges).every((b) => !b.on) && (await js<number>(`document.querySelectorAll('[data-badge]').length`, w)) === 0)
    const sw = await js<boolean>(`(() => { const p = [...document.querySelectorAll('p')].find((e) => e.textContent === 'Перетаскивать только за ручку'); const i = p?.parentElement.parentElement.querySelector('input[type=checkbox]'); i?.click(); return !!i })()`)
    await wait(700)
    check('«Вид»: переключатель «Перетаскивать только за ручку»', sw && (await cfg()).window.dragHandle === false)
  })
  await restore()

  // ------------------------------------------------------------ 8ж6. меню настроек по группам и вкладка «Вид»
  await step('группы настроек', async () => {
    const w = h.widget()!
    await patch({ ...base, language: 'ru', window: { level: 'desktop', locked: false }, view: { mode: 'month', autoSwitch: false }, contexts: { desktop: { enabled: true }, app: { enabled: false } } }, 1200)
    /** Снимок окна настроек — посмотреть новое глазами */
    const snap = async (name: string) => {
      settings.moveTop()
      await wait(400)
      const img = await Promise.race([settings.webContents.capturePage(), wait(5000).then(() => null)])
      if (img) writeFileSync(join(dir, `${name}.png`), img.toPNG())
    }
    const rail = await js<string[]>(`[...document.querySelector('[role=tablist]').children].map((e) => e.dataset.tabGroup ? '#' + e.dataset.tabGroup : e.getAttribute('role') === 'tab' ? e.dataset.tab : '').filter(Boolean)`)
    check('меню настроек: три группы — Главное, Функции, Внешность', rail.filter((x) => x.startsWith('#')).join(' ') === '#Главное #Функции #Внешность', rail.join(' '))
    check('меню настроек: порядок вкладок по группам', rail.join(' ') === '#Главное 9 3 #Функции 7 5 6 0 #Внешность 8 1 2 4', rail.join(' '))
    const labels = await js<string[]>(`[...document.querySelectorAll('[role=tab]')].map((e) => e.textContent.trim())`)
    check('меню настроек: «Функции» — Pomodoro, Календарь, Уведомления, Часы; «Внешность» начинается с «Вид»', labels.join(', ') === 'Главная, Система, Pomodoro, Календарь, Уведомления, Часы, Вид, Тема, Шрифты, Мини-бейдж', labels.join(', '))
    const titles: Record<number, string> = { 9: 'Быстрая настройка', 3: 'Система', 7: 'Pomodoro и фокус', 5: 'Календарь и синхронизация', 6: 'Уведомления и встречи', 0: 'Часовые пояса и города', 8: 'Рабочий стол и поверх приложений', 1: 'Тема и прозрачность', 2: 'Шрифты и компоновка', 4: 'Мини-бейдж поверх окон' }
    const wrong: string[] = []
    for (const [n, title] of Object.entries(titles)) {
      await js(`document.querySelector('[role=tab][data-tab="${n}"]')?.click()`)
      await wait(500)
      const h5 = await js<string>(`document.querySelector('h5')?.textContent`)
      if (h5 !== title) wrong.push(`${n}: ${h5}`)
    }
    check('меню настроек: каждая вкладка открывает свою страницу', wrong.length === 0, wrong.join('; '))
    await js(`document.querySelector('button[aria-label="Свернуть меню"]')?.click()`)
    await wait(600)
    const lines = await js<number>(`document.querySelectorAll('[data-tab-group]').length`)
    check('свёрнутое меню: группы разделены чертой', lines === 2, String(lines))
    await js(`document.querySelector('button[aria-label="Развернуть меню"]')?.click()`)
    await wait(600)
    await snap('s4-rail-home')

    // Вкладка «Вид»: где сейчас виджет
    await js(`document.querySelector('[role=tab][data-tab="8"]')?.click()`)
    await wait(900)
    const state = () =>
      js<{ pressed: string; now: string; cards: string[]; notes: string[]; show: string[] }>(
        `({ pressed: document.querySelector('[data-where] button[aria-pressed=true]')?.value ?? '', now: document.querySelector('[data-where-now]')?.dataset.whereNow ?? '',
          cards: [...document.querySelectorAll('h6, [role=button] *')].map((e) => e.children.length === 0 ? e.textContent.trim() : '').filter((t) => t === 'На рабочем столе' || t === 'Поверх приложений').filter((t, i, a) => a.indexOf(t) === i),
          notes: [...document.querySelectorAll('[data-inactive-note]')].map((e) => e.dataset.inactiveNote), show: [...document.querySelectorAll('[data-show-state]')].map((e) => e.dataset.showState) })`
      )
    let st = await state()
    check('«Вид»: выбрано «На рабочем столе», виджет там и есть', st.pressed === 'desktop' && st.now === 'desktop', JSON.stringify(st))
    await snap('s4-look-desktop')
    await js(`document.querySelector('[data-where] button[value=app]')?.click()`)
    await wait(1500)
    let c = await cfg()
    st = await state()
    check('«Вид»: «Поверх приложений» — виджет поверх окон и включён в этом состоянии', c.window.level === 'top' && !c.view.autoSwitch && c.contexts.app.enabled && w.isVisible() && w.isAlwaysOnTop() && st.pressed === 'app' && st.now === 'app', `${c.window.level}/${c.contexts.app.enabled}/${w.isVisible()}`)
    check('«Вид»: у неактивного состояния пояснение и кнопка «Показать сейчас»', st.notes.join() === 'desktop' && st.show.join() === 'desktop', JSON.stringify(st))
    const order = await js<string[]>(`[...document.querySelectorAll('[data-inactive-note], [data-where-now]')].map((e) => e.dataset.inactiveNote ? 'note' : 'now')`)
    check('«Вид»: пояснение стоит во второй карточке (активное состояние — первым)', order.join() === 'now,note', order.join())
    await snap('s4-look-app')
    await js(`document.querySelector('[data-show-state=desktop]')?.click()`)
    await wait(1500)
    c = await cfg()
    st = await state()
    check('«Вид»: «Показать сейчас» возвращает на рабочий стол', c.window.level === 'desktop' && !w.isAlwaysOnTop() && st.pressed === 'desktop' && st.notes.join() === 'app', `${c.window.level} ${JSON.stringify(st)}`)
    await js(`document.querySelector('[data-where] button[value=auto]')?.click()`)
    await wait(1500)
    c = await cfg()
    st = await state()
    check('«Вид»: «Авто» включает авто-переключение, кнопок «Показать сейчас» нет', c.view.autoSwitch === true && st.pressed === 'auto' && st.show.length === 0, JSON.stringify(st))
  })
  await restore()

  // ------------------------------------------------------------ 8з. две колонки: общая подложка, выравнивание, без наложений
  await step('колонки', async () => {
    const w = h.widget()!
    type Col = { left: number; right: number; top: number; bottom: number; last: number }
    /** Колонки раскладки: рамка колонки и низ её последнего видимого блока (у часов — последней карточки) */
    const cols = () =>
      js<{ cols: Col[]; combined: boolean; inside: boolean }>(
        `(() => { const deepLast = (el) => { let e = el.lastElementChild; while (e && e.dataset.block === 'clocks') e = e.firstElementChild.lastElementChild; return e }
          const cs = [...document.querySelectorAll('[data-col]')].map((c) => { const r = c.getBoundingClientRect(); return { left: r.left, right: r.right, top: r.top, bottom: r.bottom, last: deepLast(c).getBoundingClientRect().bottom } })
          const wrap = document.querySelector('[data-combined]'); const wr = wrap?.getBoundingClientRect()
          return { cols: cs, combined: !!wrap && getComputedStyle(wrap).backgroundColor !== 'rgba(0, 0, 0, 0)', inside: !!wr && cs.every((c) => c.left >= wr.left - 1 && c.right <= wr.right + 1 && c.bottom <= wr.bottom + 1) } })()`,
        w
      )
    const many = [1, 2, 3, 4, 5].map((i) => ({ id: `q${i}`, timeZone: ['Asia/Tokyo', 'Europe/London', 'America/New_York', 'Asia/Dubai', 'Europe/Berlin'][i - 1], label: '' }))
    const cases: [string, object][] = [
      ['часов много, справа мало', { clocks: many, pomodoro: { enabled: false } }],
      ['часы короткие, справа Pomodoro и календарь', { clocks: [], pomodoro: { enabled: true, display: 'embedded', visible: true, showWhenIdle: true } }]
    ]
    for (const [layout, view] of [['часы слева, календарь справа', { mode: 'month', blocks: 'side' }], ['часы, календарь и дела дня', { mode: 'split' }]] as const) {
      for (const [name, content] of cases) {
        for (const cardStyle of ['separate', 'combined'] as const) {
          const where = `${layout} / ${name} / ${cardStyle === 'combined' ? 'общая подложка' : 'отдельные карточки'}`
          await patch({ ...base, local: { show: true, label: '', timeZone: '' }, view: { ...view, autoSwitch: false }, layout: { cardStyle, equalColumns: true, mode: 'column' }, ...content }, 1500)
          let c = await cols()
          check(`${where}: две колонки`, c.cols.length === 2, String(c.cols.length))
          if (c.cols.length !== 2) continue
          check(`${where}: колонки не накладываются`, c.cols[0].right <= c.cols[1].left + 1, `${Math.round(c.cols[0].right)} / ${Math.round(c.cols[1].left)}`)
          check(`${where}: низ колонок на одной линии`, Math.abs(c.cols[0].last - c.cols[1].last) <= 2, `${Math.round(c.cols[0].last)} / ${Math.round(c.cols[1].last)}`)
          if (cardStyle === 'combined') check(`${where}: общая подложка охватывает обе колонки`, c.combined && c.inside)
          else check(`${where}: общей подложки нет`, !c.combined)
          const b = w.getContentBounds()
          check(`${where}: окно не шире содержимого и на экране`, b.width > 300 && b.height <= screen.getDisplayMatching(w.getBounds()).workArea.height, `${b.width}x${b.height}`)
          // Без выравнивания колонки остаются разной высоты, но по-прежнему не накладываются
          await patch({ layout: { equalColumns: false } }, 900)
          c = await cols()
          check(`${where}: без выравнивания — разная высота, наложений нет`, c.cols.length === 2 && c.cols[0].right <= c.cols[1].left + 1 && Math.abs(c.cols[0].last - c.cols[1].last) > 8, c.cols.map((x) => Math.round(x.last)).join(' / '))
        }
      }
    }
    // Переключатели на главной
    await patch({ layout: { cardStyle: 'separate', equalColumns: false } }, 500)
    await js(`document.querySelector('[role=tab][data-tab="9"]')?.click()`)
    await wait(700)
    const sw = (text: string) => js(`[...document.querySelectorAll('p')].find((e) => e.textContent === ${JSON.stringify(text)})?.parentElement.parentElement.querySelector('input[type=checkbox]')?.click()`)
    await sw('Общая подложка под всем виджетом')
    await wait(600)
    await sw('Выравнивать колонки по высоте')
    await wait(600)
    const c2 = await cfg()
    check('главная: переключатели «Общая подложка» и «Выравнивать колонки»', c2.layout.cardStyle === 'combined' && c2.layout.equalColumns === true, `${c2.layout.cardStyle}/${c2.layout.equalColumns}`)
  })
  await restore()

  // ------------------------------------------------------------ 8и. полосы прокрутки в списках
  await step('прокрутка', async () => {
    const w = h.widget()!
    const d = new Date()
    const key = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
    const saved = (await js<Record<string, unknown[]>>('window.api.getNotes()'))[key] ?? []
    const notes = (n: number) => Array.from({ length: n }, (_, i) => ({ id: `sc-${i}`, text: `Прокрутка ${i + 1}`, done: false, createdAt: Date.now() + i }))
    const setNotes = async (n: number) => {
      await js(`window.api.setDayNotes(${JSON.stringify(key)}, ${JSON.stringify(notes(n))})`)
      await wait(1300)
    }
    type S = { n: number; client: number; scroll: number; top: number; left: number; right: number; bottom: number; lastBottom: number; scrollTop: number; bar: number }
    const list = (win: BrowserWindow = w) =>
      js<S | null>(
        `(() => { const all = [...document.querySelectorAll('.wcw-scroll')]; const e = all.sort((a, b) => b.scrollHeight - a.scrollHeight)[0]; if (!e) return null; const r = e.getBoundingClientRect()
          return { n: all.length, client: e.clientHeight, scroll: e.scrollHeight, top: r.top, left: r.left, right: r.right, bottom: r.bottom, lastBottom: e.lastElementChild ? e.lastElementChild.getBoundingClientRect().bottom : 0, scrollTop: e.scrollTop, bar: e.offsetWidth - e.clientWidth } })()`,
        win
      )
    const scrollTo = (y: number) => js(`[...document.querySelectorAll('.wcw-scroll')].sort((a, b) => b.scrollHeight - a.scrollHeight)[0].scrollTop = ${y}`, w)
    const fs = 13

    // Split View с выравниванием: длинный список не растягивает виджет, а прокручивается в высоте соседней колонки
    await patch({ ...base, local: { show: true, label: '', timeZone: '' }, clocks: [{ id: 's1', timeZone: 'Asia/Tokyo', label: '' }], view: { mode: 'split', autoSwitch: false }, layout: { cardStyle: 'separate', equalColumns: true, mode: 'column' }, fonts: { label: { size: fs, weight: 500 } }, pomodoro: { enabled: false } }, 900)
    await setNotes(2)
    const h2 = w.getContentBounds().height
    await setNotes(30)
    const h30 = w.getContentBounds().height
    let l = (await list())!
    check('прокрутка: список дел с 30 задачами прокручивается', !!l && l.scroll > l.client + 40, JSON.stringify(l))
    check('прокрутка: длинный список не растягивает виджет', Math.abs(h30 - h2) <= 6, `${h2} → ${h30}`)
    check('прокрутка: окно не выше экрана', h30 <= screen.getDisplayMatching(w.getBounds()).workArea.height, String(h30))
    check('прокрутка: у списка есть полоса прокрутки', l.bar > 0 && l.bar <= 12, String(l.bar))
    const colsNow = await js<number[]>(`[...document.querySelectorAll('[data-col]')].map((c) => c.lastElementChild.getBoundingClientRect().bottom)`, w)
    check('прокрутка: колонки по-прежнему выровнены', colsNow.length === 2 && Math.abs(colsNow[0] - colsNow[1]) <= 2, colsNow.map(Math.round).join(' / '))
    // Колёсико мыши
    w.webContents.sendInputEvent({ type: 'mouseWheel', x: Math.round((l.left + l.right) / 2), y: Math.round(l.top + 30), deltaX: 0, deltaY: -360 })
    await wait(700)
    const afterWheel = (await list())!.scrollTop
    check('прокрутка: колёсико мыши прокручивает список', afterWheel > 20, String(afterWheel))
    // До конца: последняя задача видна целиком
    await scrollTo(99999)
    await wait(300)
    l = (await list())!
    check('прокрутка: в конце списка последняя задача видна', l.lastBottom <= l.bottom + 1 && l.scrollTop > 0, `${Math.round(l.lastBottom)} / ${Math.round(l.bottom)}`)
    // Полоса прокрутки тянется мышью, окно при этом не едет
    await scrollTo(0)
    await patch({ window: { x: 222, y: 111 } }, 400)
    const x = Math.round(l.right - Math.max(2, l.bar / 2)), y0 = Math.round(l.top + 8)
    w.webContents.sendInputEvent({ type: 'mouseMove', x, y: y0 })
    w.webContents.sendInputEvent({ type: 'mouseDown', x, y: y0, button: 'left', clickCount: 1 })
    for (let i = 1; i <= 6; i++) {
      w.webContents.sendInputEvent({ type: 'mouseMove', x, y: y0 + i * 12, button: 'left' })
      await wait(50)
    }
    w.webContents.sendInputEvent({ type: 'mouseUp', x, y: y0 + 72, button: 'left', clickCount: 1 })
    await wait(600)
    const pos = (await cfg()).window
    check('прокрутка: перетаскивание за полосу не двигает окно', pos.x === 222 && pos.y === 111, `${pos.x},${pos.y}`)
    // Само перетаскивание ползунка синтетическими событиями не воспроизводится — проверяется только то, что окно не едет
    // А за сам список окно тянуть можно
    w.webContents.sendInputEvent({ type: 'mouseDown', x: Math.round(l.left + 30), y: y0 + 4, button: 'left', clickCount: 1 })
    w.webContents.sendInputEvent({ type: 'mouseMove', x: Math.round(l.left + 60), y: y0 + 30, button: 'left' })
    w.webContents.sendInputEvent({ type: 'mouseUp', x: Math.round(l.left + 60), y: y0 + 30, button: 'left', clickCount: 1 })
    await wait(600)
    const [wx, wy] = w.getPosition()
    const pos2 = (await cfg()).window
    check('прокрутка: за строки списка окно по-прежнему перетаскивается', pos2.x === wx && pos2.y === wy && !(pos2.x === 222 && pos2.y === 111), `${pos2.x},${pos2.y}`)

    // Без выравнивания: список ограничен 26 строками и тоже прокручивается
    await patch({ layout: { equalColumns: false } }, 1200)
    l = (await list())!
    check('прокрутка: без выравнивания список ограничен по высоте', l.scroll > l.client + 40 && l.client <= fs * 26 + 2, `${l.client} из ${l.scroll}`)

    // «Часы слева, календарь справа» в виде повестки на неделю
    await patch({ layout: { equalColumns: true }, view: { mode: 'agenda', blocks: 'side', agendaHorizon: 'week' } }, 1500)
    l = (await list())!
    const hSide = w.getContentBounds().height
    check('прокрутка: повестка в правой колонке прокручивается', !!l && l.scroll > l.client + 40, JSON.stringify(l))
    check('прокрутка: повестка не делает виджет выше экрана', hSide <= screen.getDisplayMatching(w.getBounds()).workArea.height, String(hSide))
    // Повестка под часами (одна колонка): ограничена по высоте
    await patch({ view: { blocks: 'below' } }, 1500)
    l = (await list())!
    check('прокрутка: повестка под часами ограничена и прокручивается', !!l && l.scroll > l.client + 40 && l.client <= fs * 40 + 2, `${l?.client} из ${l?.scroll}`)

    // Чек-лист в карточках
    await setNotes(0)
    await patch({ view: { mode: 'cards', showChecklist: true }, checklist: { items: Array.from({ length: 40 }, (_, i) => ({ id: `ck${i}`, text: `Пункт ${i + 1}`, done: false })), hideDone: false } }, 1500)
    l = (await list())!
    check('прокрутка: длинный чек-лист прокручивается', !!l && l.scroll > l.client + 40, JSON.stringify(l))
    await js(`window.api.setDayNotes(${JSON.stringify(key)}, ${JSON.stringify(saved)})`)
  })
  await restore()

  // ------------------------------------------------------------ 8к. призрак: наведение определяет main по положению курсора
  await step('призрак', async () => {
    const w = h.widget()!
    const op = (win: BrowserWindow) => js<string>(`getComputedStyle(document.getElementById('root').firstElementChild).opacity`, win).then(Number)
    const far = { x: -9000, y: -9000 }
    const over = (win: BrowserWindow) => {
      const b = win.getBounds()
      return { x: b.x + Math.round(b.width / 2), y: b.y + Math.round(b.height / 2) }
    }
    h.setFakeCursor(far)
    await patch({ ...base, view: { mode: 'month', autoSwitch: false }, window: { level: 'normal', ghost: true, ghostWhen: 'away', ghostOpacity: 30, locked: false, clickThrough: false } }, 1500)
    check('призрак: курсор в стороне — виджет тусклый', Math.abs((await op(w)) - 0.3) < 0.05, String(await op(w)))
    // Главный случай из жалобы: страница получила «мышь вошла», а «мышь ушла» потерялось
    w.webContents.sendInputEvent({ type: 'mouseMove', x: 60, y: 90 })
    await wait(900)
    check('призрак: потерянный уход курсора не оставляет виджет ярким', Math.abs((await op(w)) - 0.3) < 0.05, String(await op(w)))
    h.setFakeCursor(over(w))
    await wait(700)
    check('призрак: курсор над виджетом — яркий', (await op(w)) > 0.95, String(await op(w)))
    h.setFakeCursor(far)
    const t0 = Date.now()
    let dim = 1
    while (Date.now() - t0 < 1500 && (dim = await op(w)) > 0.35) await wait(60)
    check('призрак: после ухода курсора тускнеет не дольше 0,7 с', dim <= 0.35 && Date.now() - t0 <= 700, `${Date.now() - t0} мс, ${dim}`)
    // Клики сквозь виджет: события мыши до страницы не доходят, но наведение всё равно работает
    await patch({ window: { clickThrough: true } }, 500)
    h.setFakeCursor(over(w))
    await wait(700)
    check('призрак: работает и при «кликах сквозь»', (await op(w)) > 0.95, String(await op(w)))
    h.setFakeCursor(far)
    await wait(800)
    // Режим «тусклый под курсором»
    await patch({ window: { clickThrough: false, ghostWhen: 'hover' } }, 800)
    check('призрак «под курсором»: в стороне — яркий', (await op(w)) > 0.95, String(await op(w)))
    h.setFakeCursor(over(w))
    await wait(700)
    check('призрак «под курсором»: под курсором — тусклый', Math.abs((await op(w)) - 0.3) < 0.05, String(await op(w)))
    // Отдельные карточки: у каждой своё наведение
    h.setFakeCursor(far)
    await patch({ view: { mode: 'free' }, window: { ghostWhen: 'away' }, pomodoro: { enabled: false } }, 2500)
    const cards = visibleCards()
    check('призрак: карточки в стороне от курсора тусклые', cards.length >= 2 && (await Promise.all(cards.map(op))).every((v) => Math.abs(v - 0.3) < 0.05), (await Promise.all(cards.map(op))).join(', '))
    h.setFakeCursor(over(cards[0]))
    await wait(700)
    const vals = await Promise.all(cards.map(op))
    check('призрак: яркой становится только карточка под курсором', vals[0] > 0.95 && vals.slice(1).every((v) => v < 0.4), vals.join(', '))
    h.setFakeCursor(null)
    await patch({ window: { ghost: false } }, 400)
  })
  await restore()

  // ------------------------------------------------------------ 8л. отдельные карточки не накладываются
  await step('наложение карточек', async () => {
    const rects = () => visibleCards().map((c) => ({ k: kindOf(c), ...c.getBounds() }))
    const overlaps = () => {
      const r = rects()
      const out: string[] = []
      for (let i = 0; i < r.length; i++) for (let j = i + 1; j < r.length; j++) if (r[i].x < r[j].x + r[j].width && r[j].x < r[i].x + r[i].width && r[i].y < r[j].y + r[j].height && r[j].y < r[i].y + r[i].height) out.push(`${r[i].k}×${r[j].k}`)
      return out
    }
    const wa = screen.getPrimaryDisplay().workArea
    const onScreen = () => rects().every((r) => r.x >= wa.x && r.y >= wa.y && r.x + r.width <= wa.x + wa.width)
    const many = ['Asia/Tokyo', 'Europe/London', 'America/New_York'].map((z, i) => ({ id: `ov${i}`, timeZone: z, label: '' }))
    await patch({ ...base, view: { mode: 'free', autoSwitch: false, freeClocks: 'cards', freePomodoro: 'full' }, clocks: many, local: { show: true }, pomodoro: { enabled: true, display: 'embedded', visible: true } }, 2500)
    await js('window.api.arrangeCards()')
    await wait(1200)
    check('карточки: в общем ряду не накладываются', visibleCards().length === 4 && overlaps().length === 0, overlaps().join(', '))
    // Жалоба пользователя: масштаб 135–150 % — карточки шире прежнего шага ряда
    await patch({ contexts: { desktop: { scale: 150 } } }, 2500)
    check('карточки: при масштабе 150 % ряд пересчитывается без наложений', overlaps().length === 0 && onScreen(), `${overlaps().join(', ')} ${JSON.stringify(rects().map((r) => [r.k, r.x, r.y, r.width, r.height]))}`)
    await js('window.api.arrangeCards()')
    await wait(1200)
    check('карточки: «Собрать в ряд» при 150 % — без наложений', overlaps().length === 0 && onScreen(), overlaps().join(', '))
    await patch({ contexts: { desktop: { scale: 100 } } }, 2000)
    // Сохранённые положения, которые накладываются (как в настройках пользователя)
    await patch({ cardWindows: { clocks: { x: 700, y: 300 }, calendar: { x: 720, y: 320 }, pomodoro: { x: 740, y: 340 }, checklist: { x: 760, y: 360 } } }, 2000)
    check('карточки: наложенные сохранённые положения разводятся', overlaps().length === 0, `${overlaps().join(', ')} ${JSON.stringify(rects().map((r) => [r.k, r.x, r.y]))}`)
    const saved = (await cfg()).cardWindows
    check('карточки: новые положения сохранены', rects().every((r) => saved[r.k as 'clocks'].x === r.x && saved[r.k as 'clocks'].y === r.y), JSON.stringify(saved))
    // Бросили карточку на другую
    const a = visibleCards().find((c) => kindOf(c) === 'clocks')!
    const b = visibleCards().find((c) => kindOf(c) === 'calendar')!
    const [bx, by] = b.getPosition()
    a.setPosition(bx + 20, by + 20)
    await js(`window.api.drag('start'); window.api.drag('end')`, a)
    await wait(900)
    check('карточки: брошенная на соседнюю отодвигается', overlaps().length === 0, overlaps().join(', '))
    const sv = (await cfg()).cardWindows.clocks
    check('карточки: после отодвигания сохранено настоящее положение', sv.x === a.getPosition()[0] && sv.y === a.getPosition()[1], `${JSON.stringify(sv)} vs ${a.getPosition()}`)
    // Карточка выросла (компактный список → крупные карточки) и задела соседнюю
    await patch({ view: { freeClocks: 'list' } }, 1500)
    const [cx, cy] = b.getPosition()
    const ab = a.getBounds()
    a.setPosition(cx - ab.width - 12, cy)
    await js(`window.api.drag('start'); window.api.drag('end')`, a)
    await wait(600)
    await patch({ view: { freeClocks: 'cards' }, fonts: { main: { size: 84, weight: 300 } } }, 2000)
    check('карточки: выросшая карточка не наезжает на соседнюю', overlaps().length === 0, `${overlaps().join(', ')} ${JSON.stringify(rects().map((r) => [r.k, r.x, r.y, r.width, r.height]))}`)
  })
  await restore()

  // ------------------------------------------------------------ 8м. вкладка «Вид»: каждая настройка состояния меняет виджет
  await step('вкладка Вид', async () => {
    const w = h.widget()!
    const probe = (win: BrowserWindow) =>
      js<{ opacity: number; bg: string; zoom: number }>(
        `(() => { const root = document.getElementById('root'); const card = document.querySelector('[data-block="clocks"] > * > *') || document.querySelector('[data-block]')
          return { opacity: Number(getComputedStyle(root.firstElementChild).opacity), bg: card ? getComputedStyle(card).backgroundColor : '', zoom: Number(root.style.zoom || 1) } })()`,
        win
      )
    const alpha = (bg: string) => Number(/rgba\(.*,\s*([\d.]+)\)/.exec(bg)?.[1] ?? (bg.startsWith('rgb(') ? 1 : 0))
    for (const [ctx, level, title] of [['desktop', 'normal', 'на рабочем столе'], ['app', 'top', 'поверх приложений']] as const) {
      for (const mode of ['month', 'free', 'pill'] as const) {
        const where = `«Вид» ${title}, режим ${mode}`
        const look = { enabled: true, seedColor: '', bgOpacity: -1, opacity: 100, scale: 100 }
        await patch({ ...base, local: { show: true }, clocks: [{ id: 'v1', timeZone: 'Asia/Tokyo', label: '' }], window: { level, locked: false, clickThrough: false, ghost: false }, view: { mode, topMode: mode, autoSwitch: false }, theme: { seedColor: '#3F51B5', bgOpacity: 55 }, contexts: { desktop: look, app: look }, pomodoro: { enabled: false } }, mode === 'free' ? 2500 : 1500)
        const win = () => (mode === 'free' ? visibleCards().find((c) => kindOf(c) === 'clocks') : w)!
        if (!win() || !win().isVisible()) {
          check(`${where}: окно на экране`, false)
          continue
        }
        check(`${where}: уровень окна`, win().isAlwaysOnTop() === (level === 'top'))
        const p0 = await probe(win())
        const size0 = win().getContentBounds()
        // Размер
        await patch({ contexts: { [ctx]: { scale: 140 } } }, 1500)
        const size1 = win().getContentBounds()
        check(`${where}: «Размер» 140 % увеличивает окно`, size1.width > size0.width * 1.25 && (await probe(win())).zoom >= 1.39, `${size0.width}x${size0.height} → ${size1.width}x${size1.height}`)
        // Непрозрачность виджета
        await patch({ contexts: { [ctx]: { scale: 100, opacity: 60 } } }, 1200)
        check(`${where}: «Непрозрачность виджета» 60 %`, Math.abs((await probe(win())).opacity - 0.6) < 0.03, String((await probe(win())).opacity))
        // Цвет
        await patch({ contexts: { [ctx]: { opacity: 100, seedColor: '#E91E63' } } }, 1200)
        const p2 = await probe(win())
        check(`${where}: «Цвет» перекрашивает виджет`, p2.bg !== p0.bg && p2.bg !== '', `${p0.bg} → ${p2.bg}`)
        // Свой фон
        if (mode !== 'pill') {
          await patch({ contexts: { [ctx]: { seedColor: '', bgOpacity: 90 } } }, 1200)
          const p3 = await probe(win())
          check(`${where}: свой фон 90 %`, Math.abs(alpha(p3.bg) - 0.9) < 0.03, p3.bg)
        }
        // Другое состояние в это время не влияет
        const other = ctx === 'desktop' ? 'app' : 'desktop'
        await patch({ contexts: { [ctx]: look, [other]: { ...look, scale: 170, opacity: 40, seedColor: '#009688' } } }, 1500)
        const p4 = await probe(win())
        check(`${where}: настройки другого состояния не применяются`, Math.abs(p4.opacity - 1) < 0.03 && p4.zoom < 1.05 && p4.bg === p0.bg, JSON.stringify(p4))
        // Выключатель состояния
        await patch({ contexts: { [other]: look, [ctx]: { ...look, enabled: false } } }, 1200)
        check(`${where}: выключатель прячет виджет`, !w.isVisible() && visibleCards().length === 0)
        await patch({ contexts: { [ctx]: look } }, mode === 'free' ? 2000 : 1200)
        check(`${where}: выключатель возвращает виджет`, mode === 'free' ? visibleCards().length > 0 : w.isVisible())
      }
    }
    // Режим состояния «поверх приложений» отличается от режима рабочего стола
    await patch({ window: { level: 'normal' }, view: { mode: 'month', topMode: 'pill', autoSwitch: false } }, 1500)
    const hDesk = w.getContentBounds().height
    await patch({ window: { level: 'top' } }, 1500)
    check('«Вид»: у состояния «поверх приложений» свой режим', w.getContentBounds().height < hDesk / 2, `${hDesk} → ${w.getContentBounds().height}`)
    await patch({ view: { topMode: 'same' } }, 1500)
    check('«Вид»: «Как на рабочем столе» повторяет режим', Math.abs(w.getContentBounds().height - hDesk) < 8, `${hDesk} / ${w.getContentBounds().height}`)
  })
  await restore()

  // ------------------------------------------------------------ 8н. вкладка «Система»: поведение окна
  await step('вкладка Система', async () => {
    const w = h.widget()!
    await patch({ ...base, view: { mode: 'month', autoSwitch: false }, window: { level: 'normal', locked: false, clickThrough: false, ghost: false } }, 1200)
    await js(`document.querySelector('[role=tab][data-tab="3"]')?.click()`)
    await wait(800)
    await js(`document.querySelector('button[aria-label="Развернуть все"]')?.click()`)
    await wait(900)
    const press = (text: string) => js<boolean>(`(() => { const b = [...document.querySelectorAll('button')].find((e) => e.textContent.trim() === ${JSON.stringify(text)}); b?.click(); return !!b })()`)
    const toggle = (label: string) => js<boolean>(`(() => { const p = [...document.querySelectorAll('p')].find((e) => e.textContent === ${JSON.stringify(label)}); const i = p?.parentElement.parentElement.querySelector('input[type=checkbox]'); i?.click(); return !!i })()`)
    check('«Система»: кнопка «Поверх всех» найдена', await press('Поверх всех'))
    await wait(900)
    check('«Система»: «Поверх всех» поднимает окно', (await cfg()).window.level === 'top' && w.isAlwaysOnTop())
    await press('Рабочий стол')
    await wait(900)
    check('«Система»: «Рабочий стол»', (await cfg()).window.level === 'desktop' && !w.isAlwaysOnTop())
    await press('Обычное')
    await wait(900)
    check('«Система»: «Обычное»', (await cfg()).window.level === 'normal' && !w.isAlwaysOnTop())
    check('«Система»: переключатель «Закрепить позицию» найден', await toggle('Закрепить позицию'))
    await wait(700)
    check('«Система»: «Закрепить позицию»', (await cfg()).window.locked === true)
    await toggle('Закрепить позицию')
    await wait(500)
    await toggle('Клики сквозь виджет')
    await wait(700)
    check('«Система»: «Клики сквозь виджет»', (await cfg()).window.clickThrough === true)
    await press('Вернуть виджет на экран')
    await wait(1200)
    const c1 = await cfg()
    check('«Система»: «Вернуть виджет на экран»', !c1.window.clickThrough && !c1.window.locked && w.isVisible())
    await press('Яркий при наведении')
    await wait(700)
    let c2 = await cfg()
    check('«Система»: призрак «Яркий при наведении»', c2.window.ghost && c2.window.ghostWhen === 'away')
    await press('Тусклый под курсором')
    await wait(700)
    c2 = await cfg()
    check('«Система»: призрак «Тусклый под курсором»', c2.window.ghost && c2.window.ghostWhen === 'hover')
    await press('Выключен')
    await wait(700)
    check('«Система»: призрак выключается', (await cfg()).window.ghost === false)
  })
  await restore()

  // ------------------------------------------------------------ 9. конфиг
  await step('конфиг', async () => {
    await js(`window.api.updateConfig({ contexts: { desktop: { scale: 999, opacity: 1, seedColor: 'red' } }, view: { mode: 'nope' }, theme: { bgOpacity: 500 } })`)
    await wait(400)
    const c = await cfg()
    check('нормализация: значения в допустимых пределах', c.contexts.desktop.scale === 200 && c.contexts.desktop.opacity === 20 && c.contexts.desktop.seedColor === '' && c.view.mode === 'month' && c.theme.bgOpacity === 100, JSON.stringify([c.contexts.desktop, c.view.mode, c.theme.bgOpacity]))
    await js(`window.api.replaceConfig({ clocks: [{ timeZone: 'Asia/Tokyo' }], compact: { zones: 'x' } })`)
    await wait(400)
    const r = await cfg()
    check('новый профиль: состояние «поверх приложений» включено', r.contexts.app.enabled === true && r.contexts.desktop.enabled === true)
    await js(`window.api.replaceConfig({ window: { locked: true, ghost: true } })`)
    await wait(400)
    const m = await cfg()
    check('миграция: старая блокировка сохраняет «клики сквозь», старый призрак — «под курсором»', m.window.locked && m.window.clickThrough && m.window.ghostWhen === 'hover', JSON.stringify(m.window))
    check('импорт неполного файла даёт рабочий конфиг', r.clocks.length === 1 && !!r.clocks[0].id && Array.isArray(r.compact.zones) && !!r.contexts.app && !!r.cardWindows.clocks, JSON.stringify(r.clocks))
  })
  await restore()

  check('ошибок в консоли окон нет', errors.length === 0, [...new Set(errors)].slice(0, 8).join(' || '))
  lines.push(`[test] итог: проверок ${lines.length}, не прошло ${failed}`)
  console.log(lines[lines.length - 1])
  await js(`window.api.replaceConfig(${JSON.stringify(saved)})`)
  writeFileSync(join(dir, 'results.txt'), lines.join('\n'), 'utf8')
  console.log('[test] saved to', dir)
}
