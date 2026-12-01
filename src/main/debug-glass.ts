import { app, BrowserWindow, desktopCapturer, screen } from 'electron'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import type { CaptureHooks } from './debug-capture'

/**
 * Только для разработки: WCW_GLASS=<папка> npx electron-vite preview — опыт «настоящее стекло».
 * Поверх собственной непрозрачной подложки с мелким рисунком открываются пробные окна с разными способами
 * размыть то, что ЗА окном, затем делается снимок экрана (только область подложки) — glass.png и glass.txt.
 * capturePage тут не годится: системный материал рисует не Chromium, а оконный менеджер.
 */
export async function debugGlass(h: CaptureHooks): Promise<void> {
  const dir = process.env.WCW_GLASS
  if (!dir || app.isPackaged) return
  mkdirSync(dir, { recursive: true })
  const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))
  const log: string[] = []
  const say = (s: string) => {
    log.push(s)
    console.log('[glass]', s)
  }
  await wait(3000)
  if (process.env.WCW_GLASS_ONLY === 'widget') return glassWidget(h, dir, say, log)
  // Остальные окна приложения мешали бы снимку
  for (const w of BrowserWindow.getAllWindows()) w.hide()

  const disp = screen.getPrimaryDisplay()
  const sf = disp.scaleFactor
  const W = 250
  const H = 170
  const only = process.env.WCW_GLASS_ONLY?.split(',')
  type Variant = { name: string; opts: Electron.BrowserWindowConstructorOptions; after?: (w: BrowserWindow) => void; card?: string }
  const hwndOf = (win: BrowserWindow) => {
    const buf = win.getNativeWindowHandle()
    return buf.length >= 8 ? buf.readBigUInt64LE(0) : BigInt(buf.readUInt32LE(0))
  }
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  let k: any = null
  try {
    // eslint-disable-next-line @typescript-eslint/no-require-imports
    const koffi = require('koffi')
    const user32 = koffi.load('user32.dll')
    const gdi32 = koffi.load('gdi32.dll')
    koffi.struct('ACCENT_POLICY', { AccentState: 'int', AccentFlags: 'int', GradientColor: 'uint32', AnimationId: 'int' })
    koffi.struct('WINCOMPATTRDATA', { Attrib: 'int', pvData: 'ACCENT_POLICY *', cbData: 'size_t' })
    k = {
      swca: user32.func('bool __stdcall SetWindowCompositionAttribute(intptr_t hwnd, WINCOMPATTRDATA *data)'),
      rgn: gdi32.func('intptr_t __stdcall CreateRoundRectRgn(int x1, int y1, int x2, int y2, int w, int h)'),
      setRgn: user32.func('int __stdcall SetWindowRgn(intptr_t hwnd, intptr_t rgn, bool redraw)')
    }
  } catch (err) {
    say(`koffi: ${String(err)}`)
  }
  const accent = (state: number, color: number) => (w: BrowserWindow) => {
    try {
      const ok = k.swca(hwndOf(w), { Attrib: 19, pvData: { AccentState: state, AccentFlags: 0, GradientColor: color, AnimationId: 0 }, cbData: 16 })
      say(`accent ${state}: ${ok}`)
    } catch (err) {
      say(`accent ${state} failed: ${String(err)}`)
    }
  }
  /** Обрезать окно по скруглённой карточке (поля 10 px, радиус 20 px) */
  const clip = (w: BrowserWindow) => {
    try {
      const p = (n: number) => Math.round(n * sf)
      const r = k.setRgn(hwndOf(w), k.rgn(p(10), p(10), p(W - 10) + 1, p(H - 10) + 1, p(40), p(40)), true)
      say(`SetWindowRgn: ${r}`)
    } catch (err) {
      say(`SetWindowRgn failed: ${String(err)}`)
    }
  }
  /** Скруглённый прямоугольник построчно — форма окна для win.setShape */
  const rounded = (x: number, y: number, w: number, h: number, r: number): Electron.Rectangle[] => {
    const out: Electron.Rectangle[] = []
    for (let i = 0; i < r; i++) {
      const inset = Math.round(r - Math.sqrt(r * r - (r - i - 0.5) ** 2))
      out.push({ x: x + inset, y: y + i, width: w - 2 * inset, height: 1 }, { x: x + inset, y: y + h - 1 - i, width: w - 2 * inset, height: 1 })
    }
    out.push({ x, y: y + r, width: w, height: h - 2 * r })
    return out
  }
  const shape = (w: BrowserWindow) => w.setShape(rounded(10, 10, W - 20, H - 20, 20))
  const shape2 = (w: BrowserWindow) => w.setShape([...rounded(10, 10, W - 20, 70, 20), ...rounded(10, 90, W - 20, 70, 20)])
  const corner = (w: BrowserWindow) => {
    try {
      // eslint-disable-next-line @typescript-eslint/no-require-imports
      const koffi = require('koffi')
      const dwm = koffi.load('dwmapi.dll').func('int __stdcall DwmSetWindowAttribute(intptr_t hwnd, uint32_t attr, int *value, uint32_t size)')
      say(`DwmSetWindowAttribute corner: ${dwm(hwndOf(w), 33, [2], 4)}`)
    } catch (err) {
      say(`corner failed: ${String(err)}`)
    }
  }
  const T: Electron.BrowserWindowConstructorOptions = { transparent: true, backgroundColor: '#00000000' }
  const O: Electron.BrowserWindowConstructorOptions = { transparent: false, backgroundColor: '#00000000' }
  const all: Variant[] = [
    { name: '1 прозрачное, как сейчас', opts: T },
    { name: '2 прозрачное + acrylic', opts: T, after: (w) => w.setBackgroundMaterial('acrylic') },
    { name: '3 непрозр. + acrylic', opts: { ...O, backgroundMaterial: 'acrylic' } },
    { name: '4 непрозр. + mica', opts: { ...O, backgroundMaterial: 'mica' } },
    { name: '5 непрозр. + tabbed', opts: { ...O, backgroundMaterial: 'tabbed' } },
    { name: '6 прозр. + accent blur', opts: T, after: accent(3, 0) },
    { name: '7 прозр. + accent acrylic', opts: T, after: accent(4, 0x01000000) },
    { name: '8 accent acrylic + обрезка', opts: T, after: (w) => (accent(4, 0x01000000)(w), clip(w)) },
    { name: '9 accent blur + обрезка', opts: T, after: (w) => (accent(3, 0)(w), clip(w)) },
    { name: '11 accent blur + setShape', opts: T, after: (w) => (accent(3, 0)(w), shape(w)) },
    { name: '12 accent acrylic + setShape', opts: T, after: (w) => (accent(4, 0x01000000)(w), shape(w)) },
    { name: '13 непрозр. acrylic + setShape', opts: { ...O, backgroundMaterial: 'acrylic', roundedCorners: false }, after: shape },
    { name: '14 accent blur + углы DWM', opts: T, after: (w) => (accent(3, 0)(w), corner(w)) },
    { name: '15 accent blur, две карточки', opts: T, after: (w) => (accent(3, 0)(w), shape2(w)), card: 'two' },
    { name: '10 acrylic без углов + обрезка', opts: { ...O, backgroundMaterial: 'acrylic', roundedCorners: false }, after: clip }
  ]
  const variants = all.filter((v) => !only || only.includes(v.name.split(' ')[0]))

  const cols = 5
  const rows = Math.ceil(variants.length / cols)
  const area = { x: disp.workArea.x + 40, y: disp.workArea.y + 40, width: cols * (W + 20) + 20, height: rows * (H + 20) + 20 }
  // Подложка с мелким чётким рисунком: по ней видно, размыто ли то, что за окном
  const back = new BrowserWindow({ ...area, frame: false, show: false, skipTaskbar: true, alwaysOnTop: true, focusable: false, backgroundColor: '#ffffff' })
  const pattern = `<body style="margin:0;background:repeating-linear-gradient(45deg,#fff 0 6px,#111 6px 8px),#fff;font:700 15px/17px Consolas;color:#c00;overflow:hidden">${'СТЕКЛО glass 0123456789 '.repeat(400)}</body>`
  await back.loadURL(`data:text/html;charset=utf-8,${encodeURIComponent(pattern)}`)
  back.showInactive()
  back.setAlwaysOnTop(true, 'floating')

  const wins: BrowserWindow[] = []
  for (let i = 0; i < variants.length; i++) {
    const v = variants[i]
    const x = area.x + 20 + (i % cols) * (W + 20)
    const y = area.y + 20 + Math.floor(i / cols) * (H + 20)
    let w: BrowserWindow
    try {
      w = new BrowserWindow({ x, y, width: W, height: H, frame: false, show: false, skipTaskbar: true, resizable: false, hasShadow: false, focusable: false, alwaysOnTop: true, ...v.opts })
    } catch (err) {
      say(`${v.name}: окно не создано — ${String(err)}`)
      continue
    }
    const two = `<html style="background:transparent"><body style="margin:0;background:transparent;overflow:hidden;font:600 12px Segoe UI;color:#fff">${[10, 90].map((top) => `<div style="position:absolute;left:10px;right:10px;top:${top}px;height:70px;border-radius:20px;background:rgba(57,67,121,.35);border:1px solid rgba(255,255,255,.35);padding:8px 12px;box-sizing:border-box;text-shadow:0 1px 3px #000">${v.name}</div>`).join('')}</body></html>`
    const one = `<html style="background:transparent"><body style="margin:0;background:transparent;overflow:hidden;font:600 13px Segoe UI;color:#fff">
      <div style="position:absolute;inset:10px;border-radius:20px;background:rgba(57,67,121,.35);border:1px solid rgba(255,255,255,.35);padding:10px;box-sizing:border-box;text-shadow:0 1px 3px #000">${v.name}<div style="font-size:34px;font-weight:300">16:11</div></div></body></html>`
    await w.loadURL(`data:text/html;charset=utf-8,${encodeURIComponent(v.card === 'two' ? two : one)}`)
    w.showInactive()
    w.setAlwaysOnTop(true, 'screen-saver')
    try {
      v.after?.(w)
    } catch (err) {
      say(`${v.name}: ${String(err)}`)
    }
    wins.push(w)
    say(`${v.name}: окно ${JSON.stringify(w.getBounds())}`)
  }
  await wait(2500)
  const size = { width: Math.round(disp.size.width * sf), height: Math.round(disp.size.height * sf) }
  const sources = await desktopCapturer.getSources({ types: ['screen'], thumbnailSize: size })
  const src = sources.find((s) => s.display_id === String(disp.id)) ?? sources[0]
  const shot = src.thumbnail.crop({ x: Math.round((area.x - disp.bounds.x) * sf), y: Math.round((area.y - disp.bounds.y) * sf), width: Math.round(area.width * sf), height: Math.round(area.height * sf) })
  writeFileSync(join(dir, 'glass.png'), shot.toPNG())
  say(`снимок ${shot.getSize().width}x${shot.getSize().height}, масштаб экрана ${sf}`)
  writeFileSync(join(dir, 'glass.txt'), log.join('\n'), 'utf8')
  for (const w of [...wins, back]) w.destroy()
  console.log('[glass] saved')
}

/**
 * Настоящий виджет и отдельные карточки со «стеклом» над узорной подложкой: снимок экрана widget.png / cards.png.
 * Работает на dev-копии настроек.
 */
async function glassWidget(h: CaptureHooks, dir: string, say: (s: string) => void, log: string[]): Promise<void> {
  const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))
  const disp = screen.getPrimaryDisplay()
  const sf = disp.scaleFactor
  const area = { x: disp.workArea.x + 40, y: disp.workArea.y + 40, width: 1000, height: 640 }
  const back = new BrowserWindow({ ...area, frame: false, show: false, skipTaskbar: true, alwaysOnTop: true, focusable: false, backgroundColor: '#ffffff' })
  const pattern = `<body style="margin:0;background:linear-gradient(120deg,#1e3c72,#2a9d8f 45%,#e9c46a 70%,#e76f51);font:700 22px/26px Consolas;color:rgba(255,255,255,.9);overflow:hidden">${'СТЕКЛО glass 0123456789 ◆ '.repeat(300)}</body>`
  await back.loadURL(`data:text/html;charset=utf-8,${encodeURIComponent(pattern)}`)
  back.showInactive()
  back.setAlwaysOnTop(true, 'floating')
  const w = h.widget()!
  const js = (code: string) => w.webContents.executeJavaScript(code)
  const original = await js('window.api.getConfig()')
  const shot = async (name: string) => {
    const size = { width: Math.round(disp.size.width * sf), height: Math.round(disp.size.height * sf) }
    const sources = await desktopCapturer.getSources({ types: ['screen'], thumbnailSize: size })
    const src = sources.find((s) => s.display_id === String(disp.id)) ?? sources[0]
    const img = src.thumbnail.crop({ x: Math.round((area.x - disp.bounds.x) * sf), y: Math.round((area.y - disp.bounds.y) * sf), width: Math.round(area.width * sf), height: Math.round(area.height * sf) })
    writeFileSync(join(dir, `${name}.png`), img.toPNG())
  }
  const base = { window: { level: 'top', locked: false, ghost: false, x: area.x + 30, y: area.y + 20 }, contexts: { app: { enabled: true, scale: 100, opacity: 100, bgOpacity: -1, seedColor: '' } }, theme: { backdrop: true, bgOpacity: 30, blur: 16, textShadow: 25, mode: 'dark' }, pomodoro: { enabled: true, display: 'embedded', visible: true, showWhenIdle: true } }
  await js(`window.api.updateConfig(${JSON.stringify({ ...base, view: { mode: 'month', topMode: 'same', blocks: 'side', autoSwitch: false } })})`)
  await wait(1500)
  w.setPosition(area.x + 30, area.y + 20)
  await wait(1200)
  say(`виджет: стекло ${h.hasGlass(w)}, окно ${JSON.stringify(w.getBounds())}`)
  await shot('widget')
  // Отдельные карточки и бейджи: каждое окно — своя стеклянная панель
  const pos = { clocks: { x: area.x + 30, y: area.y + 30 }, calendar: { x: area.x + 330, y: area.y + 30 }, pomodoro: { x: area.x + 660, y: area.y + 30 }, checklist: { x: area.x + 660, y: area.y + 330 } }
  await js(`window.api.updateConfig(${JSON.stringify({ view: { mode: 'free', topMode: 'same' }, cardWindows: pos, badges: { pomodoro: { on: true, vertical: true }, checklist: { on: true } } })})`)
  await wait(3500)
  for (const c of h.cardWindows()) say(`карточка: стекло ${h.hasGlass(c)}, окно ${JSON.stringify(c.getBounds())}`)
  await shot('cards')
  await js(`window.api.replaceConfig(${JSON.stringify(original)})`)
  await wait(800)
  writeFileSync(join(dir, 'glass.txt'), log.join('\n'), 'utf8')
  back.destroy()
  console.log('[glass] saved')
}
