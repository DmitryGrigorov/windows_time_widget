import { app, BrowserWindow, screen } from 'electron'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import type { AppConfig, CardKind } from '../shared/config'
import { CLOCK_STYLES, clockStylePatch } from '../shared/clockStyles'
import type { CaptureHooks } from './debug-capture'

/**
 * Только для разработки: WCW_MATRIX=<папка> npx electron-vite preview — перекрёстная проверка состояний виджета:
 * каждый стиль часов × каждая раскладка × каждое сочетание «Что показывать» (≈780 состояний, ~8 минут).
 * В каждом состоянии проверяется: на экране ровно нужные блоки; окно подогнано под содержимое; ничего не
 * вылезает за правый край окна; окно помещается в рабочую область экрана; нет ошибок в консоли.
 * Итог — matrix.txt (сводка по видам нарушений и примеры) и строки [matrix] в консоли.
 */
type Layout = { id: string; view: Record<string, unknown> }
const LAYOUTS: Layout[] = [
  { id: 'часы сверху, календарь снизу', view: { mode: 'month', blocks: 'below' } },
  { id: 'часы слева, календарь справа', view: { mode: 'month', blocks: 'side' } },
  { id: 'часы и список дел', view: { mode: 'agenda', blocks: 'below' } },
  { id: 'часы, календарь и дела дня', view: { mode: 'split' } },
  { id: 'карточки в ряд', view: { mode: 'cards' } },
  { id: 'отдельные карточки', view: { mode: 'free' } }
]
const KINDS: CardKind[] = ['clocks', 'calendar', 'pomodoro', 'checklist']

interface Probe {
  blocks: string[]
  over: string[]
  /** Размер содержимого в пикселях окна (getBoundingClientRect уже учитывает CSS zoom) */
  w: number
  h: number
  zoom?: number
  /** Колонки двухколоночных раскладок: края и низ последнего блока */
  cols?: { left: number; right: number; last: number }[]
  empty: boolean
}
const PROBE = `(() => { const root = document.getElementById('root'); const z = Number(root.style.zoom || 1); const box = root.firstElementChild; if (!box) return { blocks: [], over: [], w: 0, h: 0, empty: false }
  const rr = box.getBoundingClientRect()
  const blocks = [...new Set([...document.querySelectorAll('[data-block]')].map((e) => e.dataset.block))]
  const over = [...box.querySelectorAll('*')].filter((e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.right > rr.right + 1 }).slice(0, 3).map((e) => (e.dataset.block || e.tagName) + ':' + (e.textContent || '').slice(0, 24))
  const deepLast = (el) => { let e = el.lastElementChild; while (e && e.dataset.block === 'clocks' && e.firstElementChild && e.firstElementChild.lastElementChild) e = e.firstElementChild.lastElementChild; return e }
  const cols = [...document.querySelectorAll('[data-col]')].map((c) => { const r = c.getBoundingClientRect(); const l = deepLast(c); return { left: r.left, right: r.right, last: l ? l.getBoundingClientRect().bottom : r.bottom } })
  return { blocks, over, cols, w: rr.width, h: rr.height, zoom: z, empty: /Все блоки скрыты|All blocks are hidden/.test(box.innerText) } })()`

export async function debugMatrix(h: CaptureHooks): Promise<void> {
  const dir = process.env.WCW_MATRIX
  if (!dir || app.isPackaged) return
  mkdirSync(dir, { recursive: true })
  const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))
  const errors: string[] = []
  const watch = (w: BrowserWindow) =>
    w.webContents.on('console-message', (_e, level, message) => {
      if (level >= 3) errors.push(message.slice(0, 200))
    })
  BrowserWindow.getAllWindows().forEach(watch)
  app.on('browser-window-created', (_e, w) => watch(w))

  await wait(2500)
  const settings = h.openSettings()
  await wait(2500)
  const js = <T>(code: string, win: BrowserWindow = settings): Promise<T> => win.webContents.executeJavaScript(code)
  const saved = await js<AppConfig>('window.api.getConfig()')
  // Матрица проверяет раскладку и читает подложку с карточек — идёт без стекла
  await js(`window.api.updateConfig({ theme: { backdrop: false } })`)
  await new Promise((r) => setTimeout(r, 700))
  const patch = (p: object) => js(`window.api.updateConfig(${JSON.stringify(p)})`)
  /** Ждём, пока размеры окон перестанут меняться (подгонка под контент идёт через IPC) */
  const settle = async () => {
    let prev = ''
    for (let i = 0; i < 12; i++) {
      await wait(i === 0 ? 260 : 110)
      const cur = JSON.stringify([h.widget()?.isVisible(), h.widget()?.getBounds(), h.cardWindows().map((c) => [c.isVisible(), c.getBounds()])])
      if (cur === prev) return
      prev = cur
    }
  }
  const kindOf = (w: BrowserWindow) => new URL(w.webContents.getURL()).hash.replace('#kind=', '')

  const fails = new Map<string, string[]>()
  let states = 0
  const fail = (kind: string, where: string, detail = '') => {
    const list = fails.get(kind) ?? []
    list.push(detail ? `${where} — ${detail}` : where)
    fails.set(kind, list)
  }
  /** Окно: подогнано под содержимое, ничего не торчит справа, помещается на экране */
  const checkWindow = async (win: BrowserWindow, where: string): Promise<Probe> => {
    const p = await js<Probe>(PROBE, win)
    const b = win.getContentBounds()
    if (Math.abs(b.width - Math.ceil(p.w)) > 3 || Math.abs(b.height - Math.ceil(p.h)) > 3) fail('окно не подогнано под содержимое', where, `окно ${b.width}x${b.height}, содержимое ${Math.ceil(p.w)}x${Math.ceil(p.h)}`)
    if (p.over.length) fail('содержимое вылезает за правый край', where, p.over.join(' | '))
    const wa = screen.getDisplayMatching(win.getBounds()).workArea
    if (b.height > wa.height) fail('окно выше экрана', where, `${b.height} px при высоте экрана ${wa.height}`)
    if (b.width > wa.width) fail('окно шире экрана', where, `${b.width} px при ширине экрана ${wa.width}`)
    if (b.width < 60 || b.height < 30) fail('окно схлопнулось', where, `${b.width}x${b.height}`)
    if (p.cols && p.cols.length === 2) {
      if (p.cols[0].right > p.cols[1].left + 1) fail('колонки накладываются', where, `${Math.round(p.cols[0].right)} > ${Math.round(p.cols[1].left)}`)
      if (Math.abs(p.cols[0].last - p.cols[1].last) > 2) fail('колонки не выровнены по низу', where, `${Math.round(p.cols[0].last)} / ${Math.round(p.cols[1].last)}`)
    }
    return p
  }

  await patch({
    language: 'ru',
    window: { level: 'normal', locked: false, clickThrough: false, ghost: false },
    contexts: { desktop: { enabled: true, scale: 100, opacity: 100, seedColor: '', bgOpacity: -1 }, app: { enabled: true } },
    layout: { cardStyle: 'separate', equalColumns: true, mode: 'column' },
    local: { show: true, label: '', timeZone: '' },
    clocks: [{ id: 'm1', timeZone: 'Asia/Tokyo', label: '' }, { id: 'm2', timeZone: 'America/New_York', label: '' }],
    checklist: { items: [{ id: 'k1', text: 'Купить молоко', done: false }, { id: 'k2', text: 'Позвонить', done: true }], hideDone: false }
  })
  await wait(800)

  const t0 = Date.now()
  for (const st of CLOCK_STYLES) {
    await patch(clockStylePatch(st))
    // Мини-бейдж: от «Что показывать» не зависит — по одному состоянию на стиль
    await patch({ view: { mode: 'pill', autoSwitch: false } })
    await settle()
    states++
    {
      const where = `[${st.label}] мини-бейдж`
      const w = h.widget()!
      if (!w.isVisible()) fail('виджет не виден', where)
      else {
        const p = await checkWindow(w, where)
        if (p.blocks.join() !== 'pill') fail('не те блоки на экране', where, p.blocks.join(',') || 'пусто')
      }
    }
    for (const lay of LAYOUTS) {
      for (let mask = 0; mask < 16; mask++) {
        const show = { clocks: !!(mask & 1), calendar: !!(mask & 2), pomodoro: !!(mask & 4), checklist: !!(mask & 8) }
        await patch({
          view: { ...lay.view, autoSwitch: false, showClocks: show.clocks, showCalendar: show.calendar, showChecklist: show.checklist, cardsCalendar: 'month', freeClocks: 'cards', freePomodoro: 'full' },
          pomodoro: show.pomodoro ? { enabled: true, display: 'embedded', visible: true, showWhenIdle: true } : { enabled: true, display: 'embedded', visible: false }
        })
        await settle()
        states++
        const mode = String(lay.view.mode)
        const cardsMode = mode === 'cards' || mode === 'free'
        // Чек-лист есть только в раскладках с карточками
        const expected = KINDS.filter((k) => show[k] && (k !== 'checklist' || cardsMode))
        const where = `[${st.label}] ${lay.id}: ${KINDS.filter((k) => show[k]).join('+') || 'ничего'}`
        const w = h.widget()!
        const cards = h.cardWindows().filter((c) => c.isVisible())
        if (mode === 'free' && expected.length) {
          if (w.isVisible()) fail('в режиме отдельных карточек виден основной виджет', where)
          const got = cards.map(kindOf).sort().join(',')
          if (got !== [...expected].sort().join(',')) fail('не те окна карточек', where, `ждали ${[...expected].sort().join(',')}, есть ${got || 'ничего'}`)
          for (const c of cards) {
            const p = await checkWindow(c, `${where} → окно ${kindOf(c)}`)
            if (!p.blocks.includes(kindOf(c))) fail('в окне карточки нет её содержимого', `${where} → окно ${kindOf(c)}`, p.blocks.join(',') || 'пусто')
          }
          continue
        }
        if (cards.length) fail('лишние окна карточек', where, cards.map(kindOf).join(','))
        if (!w.isVisible()) {
          fail('виджет не виден', where)
          continue
        }
        const p = await checkWindow(w, where)
        const got = KINDS.filter((k) => p.blocks.includes(k))
        if (got.join() !== expected.join()) fail('не те блоки на экране', where, `ждали ${expected.join(',') || 'ничего'}, есть ${got.join(',') || 'ничего'}`)
        if (!expected.length && !p.empty) fail('нет подсказки «Все блоки скрыты»', where)
      }
    }
    console.log(`[matrix] стиль «${st.label}» готов: состояний ${states}, нарушений ${[...fails.values()].reduce((n, l) => n + l.length, 0)}, ${Math.round((Date.now() - t0) / 1000)} с`)
  }
  await js(`window.api.replaceConfig(${JSON.stringify(saved)})`)

  const lines = [`[matrix] состояний проверено: ${states}`]
  const uniqErrors = [...new Set(errors)]
  if (uniqErrors.length) fails.set('ошибки в консоли', uniqErrors)
  if (!fails.size) lines.push('[matrix] нарушений нет')
  for (const [kind, list] of fails) {
    lines.push(`[matrix] FAIL ${kind}: ${list.length}`)
    for (const x of list.slice(0, 12)) lines.push(`    ${x}`)
    if (list.length > 12) lines.push(`    … и ещё ${list.length - 12}`)
  }
  for (const l of lines) console.log(l)
  writeFileSync(join(dir, 'matrix.txt'), lines.join('\n'), 'utf8')
  // Полный список — отдельным файлом
  writeFileSync(join(dir, 'matrix-full.txt'), [...fails].map(([k, l]) => `== ${k} (${l.length})\n${l.join('\n')}`).join('\n\n'), 'utf8')
  console.log('[matrix] saved to', dir)
}
