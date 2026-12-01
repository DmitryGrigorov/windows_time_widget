import { BrowserWindow, screen } from 'electron'
import type { AppConfig } from '../shared/config'

/**
 * Отдельное плавающее окно Pomodoro (режим «Отдельный виджет»): без рамки, прозрачное,
 * своя позиция, масштаб и прозрачность, по желанию — поверх всех окон и click-through
 * (мышь ловят только кнопки и ручка — см. IPC widget:interactive).
 */
export class PomoWindow {
  win: BrowserWindow | null = null
  private moveTimer: NodeJS.Timeout | null = null

  constructor(
    private preload: string,
    private icon: string,
    private loadPage: (win: BrowserWindow, page: 'pomo') => void,
    private savePos: (x: number, y: number) => void
  ) {}

  /** Нужно ли окно при текущих настройках */
  static wanted(cfg: AppConfig): boolean {
    return cfg.pomodoro.enabled && cfg.pomodoro.display === 'detached' && cfg.pomodoro.visible
  }

  sync(cfg: AppConfig): void {
    if (!PomoWindow.wanted(cfg)) {
      if (this.win && !this.win.isDestroyed()) this.win.hide()
      return
    }
    if (!this.win || this.win.isDestroyed()) this.create(cfg)
    this.apply(cfg)
    if (!this.win!.isVisible()) this.win!.showInactive()
  }

  private create(cfg: AppConfig): void {
    const w = cfg.pomodoro.window
    const wa = screen.getPrimaryDisplay().workArea
    const onScreen = w.x !== undefined && w.y !== undefined && screen.getAllDisplays().some(({ workArea: a }) => w.x! >= a.x - 50 && w.y! >= a.y - 50 && w.x! < a.x + a.width - 40 && w.y! < a.y + a.height - 40)
    const win = new BrowserWindow({
      x: onScreen ? w.x : wa.x + wa.width - 360,
      y: onScreen ? w.y : wa.y + wa.height - 260,
      width: 320,
      height: 180,
      show: false,
      frame: false,
      transparent: true,
      backgroundColor: '#00000000',
      hasShadow: false,
      resizable: false,
      maximizable: false,
      minimizable: false,
      fullscreenable: false,
      skipTaskbar: true,
      title: 'Pomodoro',
      icon: this.icon,
      webPreferences: { preload: this.preload, sandbox: true, backgroundThrottling: false }
    })
    win.on('moved', () => {
      if (this.moveTimer) clearTimeout(this.moveTimer)
      this.moveTimer = setTimeout(() => {
        if (!win.isDestroyed()) {
          const [x, y] = win.getPosition()
          this.savePos(x, y)
        }
      }, 300)
    })
    win.on('closed', () => (this.win = null))
    this.win = win
    this.loadPage(win, 'pomo')
  }

  private apply(cfg: AppConfig): void {
    const win = this.win
    if (!win) return
    const w = cfg.pomodoro.window
    win.setAlwaysOnTop(w.alwaysOnTop, 'screen-saver')
    win.setOpacity(w.opacity / 100)
    win.setIgnoreMouseEvents(w.clickThrough, { forward: true })
  }

  /** Click-through: курсор над кнопками — окно ловит мышь */
  setInteractive(cfg: AppConfig, interactive: boolean): void {
    if (!this.win || !cfg.pomodoro.window.clickThrough) return
    this.win.setIgnoreMouseEvents(!interactive, { forward: true })
  }

  resize(w: number, h: number): void {
    const win = this.win
    if (!win) return
    const width = Math.max(80, Math.min(1200, Math.ceil(w)))
    const height = Math.max(40, Math.min(1200, Math.ceil(h)))
    const [cw, ch] = win.getContentSize()
    if (cw === width && ch === height) return
    win.setResizable(true)
    win.setContentSize(width, height)
    win.setResizable(false)
    // не даём уехать за край экрана
    const b = win.getBounds()
    const wa = screen.getDisplayMatching(b).workArea
    const x = Math.max(wa.x, Math.min(b.x, wa.x + wa.width - b.width))
    const y = Math.max(wa.y, Math.min(b.y, wa.y + wa.height - b.height))
    if (x !== b.x || y !== b.y) win.setPosition(x, y)
  }

  destroy(): void {
    if (this.win && !this.win.isDestroyed()) this.win.destroy()
  }
}
