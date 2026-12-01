import { screen, type BrowserWindow } from 'electron'
import type { AppConfig } from '../shared/config'

let fake: { x: number; y: number } | null = null
/** Только для тестов: подменить положение курсора (null — настоящий) */
export function setFakeCursor(p: { x: number; y: number } | null): void {
  fake = p
}

/** Последнее известное «курсор над окном» — нужно стеклу: тусклый «Призрак» должен быть по-настоящему прозрачным */
const inside = new WeakMap<BrowserWindow, boolean>()

/** Окно сейчас в тусклом состоянии «Призрака» (тогда системное размытие с него снимается) */
export function ghostDimmed(win: BrowserWindow, cfg: AppConfig): boolean {
  if (!cfg.window.ghost) return false
  const over = inside.get(win) ?? false
  return cfg.window.ghostWhen === 'away' ? !over : over
}

/**
 * Слежение за наведением для режима «Призрак». Страница сама узнаёт об уходе курсора ненадёжно: событие mouseleave
 * теряется, когда курсор уходит быстро, окно пропускает клики или лежит под другим окном, — и виджет «залипал» ярким.
 * Окна своим событиям мыши для этого не верят вовсе: единственный источник — сообщения отсюда.
 * Поэтому, пока «Призрак» включён, main раз в 120 мс сверяет положение курсора с рамками окон и шлёт окну
 * `widget:hover` при каждом изменении. Когда «Призрак» выключен, таймера нет вовсе.
 */
export class HoverWatcher {
  private timer: NodeJS.Timeout | null = null
  private state = new WeakMap<BrowserWindow, boolean>()
  private ticks = 0

  constructor(
    private windows: () => (BrowserWindow | null)[],
    /** Наведение изменилось — main пересчитывает стекло окна */
    private onChange?: (win: BrowserWindow) => void
  ) {}

  sync(cfg: AppConfig): void {
    if (cfg.window.ghost && !this.timer) {
      // Начинаем с чистого листа: первое же измерение уйдёт во все окна
      this.state = new WeakMap()
      this.timer = setInterval(() => this.tick(), 120)
    }
    else if (!cfg.window.ghost && this.timer) {
      clearInterval(this.timer)
      this.timer = null
    }
  }

  private tick(): void {
    const c = fake ?? screen.getCursorScreenPoint()
    // Раз в ~1,2 с состояние отправляется повторно, даже если не менялось: окно могло перезагрузиться и забыть его
    const resend = ++this.ticks % 10 === 0
    for (const w of this.windows()) {
      if (!w || w.isDestroyed() || !w.isVisible()) continue
      const b = w.getBounds()
      const over = c.x >= b.x && c.x < b.x + b.width && c.y >= b.y && c.y < b.y + b.height
      const changed = this.state.get(w) !== over
      if (!changed && !resend) continue
      this.state.set(w, over)
      inside.set(w, over)
      w.webContents.send('widget:hover', over)
      if (changed) this.onChange?.(w)
    }
  }

  stop(): void {
    if (this.timer) clearInterval(this.timer)
    this.timer = null
  }
}
