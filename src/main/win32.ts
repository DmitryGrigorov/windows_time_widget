import type { BrowserWindow } from 'electron'

/**
 * Небольшая прослойка над user32.dll через koffi (FFI без компиляции).
 * Нужна для режима «На уровне рабочего стола»: Electron умеет поднимать окно
 * наверх, но не умеет опускать его под все остальные окна.
 */
type SetWindowPosFn = (hwnd: bigint, after: bigint, x: number, y: number, cx: number, cy: number, flags: number) => boolean

let setWindowPos: SetWindowPosFn | null = null
let loadFailed = false

function load(): SetWindowPosFn | null {
  if (setWindowPos || loadFailed) return setWindowPos
  try {
    // eslint-disable-next-line @typescript-eslint/no-require-imports
    const koffi = require('koffi')
    const user32 = koffi.load('user32.dll')
    setWindowPos = user32.func(
      'bool __stdcall SetWindowPos(intptr_t hWnd, intptr_t hWndInsertAfter, int X, int Y, int cx, int cy, uint32_t uFlags)'
    )
  } catch (err) {
    loadFailed = true
    console.warn('koffi недоступен — режим рабочего стола работает как «Обычное окно»', err)
  }
  return setWindowPos
}

const HWND_BOTTOM = 1n
const SWP_NOSIZE = 0x0001
const SWP_NOMOVE = 0x0002
const SWP_NOACTIVATE = 0x0010
const SWP_NOOWNERZORDER = 0x0200

function hwndOf(win: BrowserWindow): bigint {
  const buf = win.getNativeWindowHandle()
  return buf.length >= 8 ? buf.readBigUInt64LE(0) : BigInt(buf.readUInt32LE(0))
}

/** Опускает окно в самый низ Z-порядка, сразу над обоями и иконками рабочего стола */
export function sendToBottom(win: BrowserWindow): void {
  if (process.platform !== 'win32' || win.isDestroyed()) return
  const fn = load()
  fn?.(hwndOf(win), HWND_BOTTOM, 0, 0, 0, 0, SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOOWNERZORDER)
}

// ---------------------------------------------------------------- активное окно (для авто-переключения режимов)
type FgFns = {
  GetForegroundWindow: () => number | bigint
  GetClassNameW: (h: number | bigint, buf: Buffer, n: number) => number
  GetWindowRect: (h: number | bigint, rect: Buffer) => boolean
  GetWindowThreadProcessId: (h: number | bigint, pid: Buffer) => number
}
let fg: FgFns | null = null
let fgFailed = false

function loadFg(): FgFns | null {
  if (fg || fgFailed) return fg
  try {
    // eslint-disable-next-line @typescript-eslint/no-require-imports
    const koffi = require('koffi')
    const u = koffi.load('user32.dll')
    fg = {
      GetForegroundWindow: u.func('intptr_t __stdcall GetForegroundWindow()'),
      GetClassNameW: u.func('int __stdcall GetClassNameW(intptr_t hWnd, _Out_ uint8_t *buf, int n)'),
      GetWindowRect: u.func('bool __stdcall GetWindowRect(intptr_t hWnd, _Out_ uint8_t *rect)'),
      GetWindowThreadProcessId: u.func('uint32_t __stdcall GetWindowThreadProcessId(intptr_t hWnd, _Out_ uint8_t *pid)')
    }
  } catch (err) {
    fgFailed = true
    console.warn('koffi недоступен — авто-переключение режимов не работает', err)
  }
  return fg
}

export interface ForegroundInfo {
  className: string
  pid: number
  rect: { x: number; y: number; width: number; height: number }
}

/** Класс, процесс и прямоугольник (в физических пикселях) активного окна Windows */
export function getForeground(): ForegroundInfo | null {
  if (process.platform !== 'win32') return null
  const f = loadFg()
  if (!f) return null
  const h = f.GetForegroundWindow()
  if (!h) return null
  const name = Buffer.alloc(512)
  const n = f.GetClassNameW(h, name, 256)
  const r = Buffer.alloc(16)
  f.GetWindowRect(h, r)
  const pid = Buffer.alloc(4)
  f.GetWindowThreadProcessId(h, pid)
  const [l, t, rr, b] = [0, 4, 8, 12].map((o) => r.readInt32LE(o))
  return { className: name.toString('utf16le', 0, n * 2), pid: pid.readUInt32LE(0), rect: { x: l, y: t, width: rr - l, height: b - t } }
}

// ---------------------------------------------------------------- «стекло»: размытие того, что за окном
type GlassFns = { swca: (hwnd: bigint, data: unknown) => boolean; dwm: (hwnd: bigint, attr: number, value: number[], size: number) => number }
let glassFns: GlassFns | null = null
let glassFailed = false
const glassState = new WeakMap<BrowserWindow, boolean>()

function loadGlass(): GlassFns | null {
  if (glassFns || glassFailed) return glassFns
  try {
    // eslint-disable-next-line @typescript-eslint/no-require-imports
    const koffi = require('koffi')
    const user32 = koffi.load('user32.dll')
    const dwmapi = koffi.load('dwmapi.dll')
    koffi.struct('WCW_ACCENT_POLICY', { AccentState: 'int', AccentFlags: 'int', GradientColor: 'uint32', AnimationId: 'int' })
    koffi.struct('WCW_WINCOMPATTRDATA', { Attrib: 'int', pvData: 'WCW_ACCENT_POLICY *', cbData: 'size_t' })
    glassFns = {
      swca: user32.func('bool __stdcall SetWindowCompositionAttribute(intptr_t hwnd, WCW_WINCOMPATTRDATA *data)'),
      dwm: dwmapi.func('int __stdcall DwmSetWindowAttribute(intptr_t hwnd, uint32_t attr, int *value, uint32_t size)')
    }
  } catch (err) {
    glassFailed = true
    console.warn('системное размытие недоступно', err)
  }
  return glassFns
}

const WCA_ACCENT_POLICY = 19
const ACCENT_DISABLED = 0
const ACCENT_ENABLE_BLURBEHIND = 3
const DWMWA_WINDOW_CORNER_PREFERENCE = 33
const DWMWCP_DEFAULT = 0
const DWMWCP_ROUND = 2

/**
 * «Стекло»: Windows размывает то, что находится за окном (обои, другие окна). Проверено опытом (debug-glass.ts):
 * размытие занимает всё окно целиком — обрезать его по форме карточек нельзя (ни SetWindowRgn, ни win.setShape),
 * а углы скругляет только сама система (Windows 11, около 8 px). Поэтому со стеклом окно — это и есть панель.
 * `setBackgroundMaterial('acrylic')` из Electron на прозрачном окне даёт сплошную серую заливку и не годится.
 */
export function setGlass(win: BrowserWindow, on: boolean): void {
  if (process.platform !== 'win32' || win.isDestroyed() || (glassState.get(win) ?? false) === on) return
  const fn = loadGlass()
  if (!fn) return
  try {
    const hwnd = hwndOf(win)
    fn.swca(hwnd, { Attrib: WCA_ACCENT_POLICY, pvData: { AccentState: on ? ACCENT_ENABLE_BLURBEHIND : ACCENT_DISABLED, AccentFlags: 0, GradientColor: 0, AnimationId: 0 }, cbData: 16 })
    // Windows 10 этого атрибута не знает — вызов просто вернёт ошибку, углы останутся прямыми
    fn.dwm(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, [on ? DWMWCP_ROUND : DWMWCP_DEFAULT], 4)
    glassState.set(win, on)
  } catch (err) {
    console.warn('системное размытие: ошибка', err)
  }
}

/** Включено ли у окна системное размытие (для тестов) */
export const hasGlass = (win: BrowserWindow): boolean => glassState.get(win) ?? false
