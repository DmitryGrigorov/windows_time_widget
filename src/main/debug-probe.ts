import { app, type BrowserWindow } from 'electron'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import type { AppConfig } from '../shared/config'
import { CLOCK_STYLES, clockStylePatch } from '../shared/clockStyles'
import type { CaptureHooks } from './debug-capture'

/**
 * Только для разработки: WCW_PROBE=<папка> npx electron-vite preview — разовые исследования ошибок.
 * WCW_PROBE_CONFIG=<config.json> — начать с чужих настроек (например, копии настроек пользователя), без позиций окон.
 * Сейчас: мини-бейдж и обычные часы в каждом стиле часов (снимок + замер, как отрисовано время).
 */
export async function debugProbe(h: CaptureHooks): Promise<void> {
  const dir = process.env.WCW_PROBE
  if (!dir || app.isPackaged) return
  mkdirSync(dir, { recursive: true })
  const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))
  await wait(2500)
  const settings = h.openSettings()
  await wait(2500)
  const js = <T>(code: string, win: BrowserWindow = settings): Promise<T> => win.webContents.executeJavaScript(code)
  const original = await js<AppConfig>('window.api.getConfig()')
  const lines: string[] = []
  const log = (s: string) => {
    lines.push(s)
    console.log('[probe]', s)
  }
  const shot = async (win: BrowserWindow | null | undefined, name: string) => {
    if (!win || win.isDestroyed() || !win.isVisible()) return log(`нет окна для снимка ${name}`)
    await wait(250)
    const img = await Promise.race([win.webContents.capturePage(), wait(4000).then(() => null)])
    if (img) writeFileSync(join(dir, `${name}.png`), img.toPNG())
  }

  const src = process.env.WCW_PROBE_CONFIG
  if (src && existsSync(src)) {
    const user = JSON.parse(readFileSync(src, 'utf8')) as AppConfig
    // Позиции окон чужого компьютера не переносим
    const { x: _x, y: _y, compactX: _cx, compactY: _cy, ...win } = user.window
    await js(`window.api.replaceConfig(${JSON.stringify({ ...user, window: win, cardWindows: undefined, system: { autostart: false } })})`)
    await wait(1200)
    log(`настройки взяты из ${src}`)
  }
  const base = await js<AppConfig>('window.api.getConfig()')

  /** Как отрисовано время в окне: каждая строка времени — текст, размер шрифта, высота блока, число строк */
  const times = (win: BrowserWindow) =>
    js<{ text: string; font: number; h: number; lines: number; w: number }[]>(
      `[...document.querySelectorAll('span, div')].filter((e) => /^\\d{1,2}:\\d{2}/.test(e.textContent.trim()) && e.children.length <= 4 && ![...e.children].some((c) => /^\\d{1,2}:\\d{2}/.test(c.textContent.trim())))
        .map((e) => { const cs = getComputedStyle(e); const r = e.getBoundingClientRect(); const f = parseFloat(cs.fontSize); const lh = parseFloat(cs.lineHeight) || f * 1.2
          return { text: e.textContent.trim().slice(0, 14), font: f, h: Math.round(r.height), lines: Math.round(r.height / lh), w: Math.round(r.width) } })`,
      win
    )

  for (const mode of process.env.WCW_PROBE_PRESETS ? [] : (['pill', 'month'] as const)) {
    for (const orientation of mode === 'pill' ? (['column', 'row'] as const) : (['-'] as const)) {
      for (let i = 0; i < CLOCK_STYLES.length; i++) {
        const st = CLOCK_STYLES[i]
        await js(`window.api.updateConfig(${JSON.stringify({ ...clockStylePatch(st), window: { level: 'normal' }, view: { mode, autoSwitch: false }, ...(mode === 'pill' ? { compact: { orientation } } : {}) })})`)
        await wait(1100)
        const w = h.widget()
        if (!w || !w.isVisible()) {
          log(`${mode}/${orientation} «${st.label}»: окно не видно`)
          continue
        }
        const b = w.getContentBounds()
        const t = await times(w)
        log(`${mode}/${orientation} «${st.label}»: окно ${b.width}x${b.height}; время: ${t.map((x) => `"${x.text}" ${x.font}px, блок ${x.w}x${x.h}, строк ${x.lines}`).join(' | ') || 'НЕ НАЙДЕНО'}`)
        await shot(w, `${mode}-${orientation}-${i}-${st.id}`)
      }
    }
  }
  // Перебор пресетов прозрачности («Только цифры / Стекло / Сплошной») — пользователь сообщает о зависании
  if (process.env.WCW_PROBE_PRESETS) {
    const errors: string[] = []
    const { BrowserWindow: BW } = await import('electron')
    for (const w of BW.getAllWindows()) w.webContents.on('console-message', (_e, level, message) => level >= 3 && errors.push(message.slice(0, 160)))
    const ping = async (win: BrowserWindow, name: string) => {
      const t0 = Date.now()
      const ok = await Promise.race([js<number>('1', win).then(() => true), wait(3000).then(() => false)])
      return `${name} ${ok ? Date.now() - t0 + ' мс' : 'НЕ ОТВЕЧАЕТ'}`
    }
    await js(`document.querySelector('[role=tab][data-tab="1"]')?.click()`)
    await wait(900)
    await js(`document.querySelector('button[aria-label="Развернуть все"]')?.click()`)
    await wait(900)
    for (const mode of ['month', 'free', 'pill', 'detached'] as const) {
      await js(`window.api.updateConfig(${JSON.stringify({ window: { level: 'normal' }, view: { mode: mode === 'detached' ? 'free' : mode, autoSwitch: false }, pomodoro: { enabled: true, display: mode === 'detached' ? 'detached' : 'embedded', visible: true } })})`)
      await wait(2000)
      errors.length = 0
      const t0 = Date.now()
      for (let i = 0; i < 45; i++) {
        const label = ['Лёгкое стекло', 'Стекло', 'Сплошной'][i % 3]
        await Promise.race([js(`[...document.querySelectorAll('button')].find((b) => b.textContent.trim() === ${JSON.stringify(label)})?.click()`), wait(3000)])
        await wait(i % 5 === 0 ? 20 : 120)
      }
      const took = Date.now() - t0
      await wait(1500)
      const pings = [await ping(settings, 'настройки'), ...(h.widget()?.isVisible() ? [await ping(h.widget()!, 'виджет')] : []), ...(h.pomoWindow()?.isVisible() ? [await ping(h.pomoWindow()!, 'окно Pomodoro')] : []), ...(await Promise.all(h.cardWindows().filter((c) => c.isVisible()).map((c, i) => ping(c, `карточка${i}`))))]
      const c = await js<AppConfig>('window.api.getConfig()')
      log(`пресеты в режиме ${mode}: 45 переключений за ${took} мс; ${pings.join(', ')}; итог bg=${c.theme.bgOpacity} blur=${c.theme.blur}; ошибок консоли ${errors.length}${errors.length ? ': ' + [...new Set(errors)].slice(0, 3).join(' || ') : ''}`)
    }
  }
  await js(`window.api.replaceConfig(${JSON.stringify(base)})`)
  await wait(500)
  await js(`window.api.replaceConfig(${JSON.stringify(original)})`)
  writeFileSync(join(dir, 'probe.txt'), lines.join('\n'), 'utf8')
  console.log('[probe] saved to', dir)
}
