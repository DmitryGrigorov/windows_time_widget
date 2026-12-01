import { BrowserWindow, screen, type Rectangle } from 'electron'

type Page = 'flyout' | 'quick' | 'notify'

/**
 * Небольшие служебные окна:
 *  - flyout  — «Часы + Календарь» над значком в трее, прячется при потере фокуса
 *  - quick   — мини-диалог «Быстрое событие»
 *  - notify  — стопка карточек-напоминаний в правом нижнем углу
 */
export class Popups {
  flyout: BrowserWindow | null = null
  quick: BrowserWindow | null = null
  notify: BrowserWindow | null = null
  private flyoutHiddenAt = 0
  private trayBounds: Rectangle | null = null

  constructor(
    private preload: string,
    private icon: string,
    private loadPage: (win: BrowserWindow, page: Page, hash?: string) => void,
    private bg: () => string
  ) {}

  // ---------------------------------------------------------------- flyout
  private createFlyout(): BrowserWindow {
    const win = new BrowserWindow({
      width: 380,
      height: 600,
      show: false,
      frame: false,
      transparent: true,
      backgroundColor: '#00000000',
      resizable: false,
      maximizable: false,
      minimizable: false,
      fullscreenable: false,
      skipTaskbar: true,
      alwaysOnTop: true,
      hasShadow: false,
      title: 'World Clock',
      icon: this.icon,
      webPreferences: { preload: this.preload, sandbox: true }
    })
    win.on('blur', () => {
      if (!win.isDestroyed() && win.isVisible()) {
        win.hide()
        this.flyoutHiddenAt = Date.now()
      }
    })
    win.on('closed', () => (this.flyout = null))
    this.loadPage(win, 'flyout')
    return win
  }

  /** Окно ставится над значком трея, вплотную к панели задач (где бы она ни была) */
  private positionFlyout(): void {
    const win = this.flyout
    if (!win) return
    const [w, h] = win.getSize()
    const anchor = this.trayBounds ?? { x: screen.getCursorScreenPoint().x, y: screen.getCursorScreenPoint().y, width: 1, height: 1 }
    const display = screen.getDisplayMatching(anchor)
    const wa = display.workArea
    const b = display.bounds
    const gap = 10
    let x = Math.round(anchor.x + anchor.width / 2 - w / 2)
    let y: number
    if (wa.y > b.y) y = wa.y + gap // панель сверху
    else if (wa.x > b.x) {
      x = wa.x + gap // панель слева
      y = anchor.y + anchor.height / 2 - h / 2
    } else if (wa.width < b.width && wa.x === b.x) {
      x = wa.x + wa.width - w - gap // панель справа
      y = anchor.y + anchor.height / 2 - h / 2
    } else y = wa.y + wa.height - h - gap // панель снизу (обычный случай)
    x = Math.max(wa.x + gap, Math.min(x, wa.x + wa.width - w - gap))
    y = Math.max(wa.y + gap, Math.min(Math.round(y), wa.y + wa.height - h - gap))
    win.setPosition(x, y)
  }

  toggleFlyout(trayBounds?: Rectangle): void {
    // Клик по значку сначала снимает фокус с окна (оно прячется), затем приходит click — не открываем заново
    if (Date.now() - this.flyoutHiddenAt < 300) return
    if (!this.flyout || this.flyout.isDestroyed()) this.flyout = this.createFlyout()
    const win = this.flyout
    if (win.isVisible()) {
      win.hide()
      return
    }
    if (trayBounds && trayBounds.width > 0) this.trayBounds = trayBounds
    this.positionFlyout()
    win.webContents.send('flyout:shown')
    win.show()
    win.focus()
  }

  // ---------------------------------------------------------------- быстрое событие
  openQuickAdd(date?: string): void {
    if (this.quick && !this.quick.isDestroyed()) {
      this.quick.show()
      this.quick.focus()
      if (date) this.quick.webContents.send('calendar:goto', date)
      return
    }
    const win = new BrowserWindow({
      width: 520,
      height: 680,
      show: false,
      resizable: false,
      maximizable: false,
      minimizable: false,
      alwaysOnTop: true,
      autoHideMenuBar: true,
      title: 'World Clock',
      icon: this.icon,
      backgroundColor: this.bg(),
      webPreferences: { preload: this.preload, sandbox: true }
    })
    win.removeMenu()
    win.once('ready-to-show', () => win.show())
    win.on('closed', () => (this.quick = null))
    this.quick = win
    this.loadPage(win, 'quick', date ? `date=${date}` : '')
  }

  // ---------------------------------------------------------------- уведомления
  ensureNotify(): BrowserWindow {
    if (this.notify && !this.notify.isDestroyed()) return this.notify
    const win = new BrowserWindow({
      width: 380,
      height: 160,
      show: false,
      frame: false,
      transparent: true,
      backgroundColor: '#00000000',
      resizable: false,
      maximizable: false,
      minimizable: false,
      fullscreenable: false,
      skipTaskbar: true,
      focusable: false,
      hasShadow: false,
      title: 'World Clock',
      webPreferences: { preload: this.preload, sandbox: true, backgroundThrottling: false }
    })
    win.setAlwaysOnTop(true, 'screen-saver')
    win.on('closed', () => (this.notify = null))
    this.loadPage(win, 'notify')
    this.notify = win
    return win
  }

  private positionNotify(): void {
    const win = this.notify
    if (!win) return
    const [w, h] = win.getSize()
    const wa = screen.getPrimaryDisplay().workArea
    win.setPosition(wa.x + wa.width - w - 12, wa.y + wa.height - h - 12)
  }

  /** Окно сообщает размер содержимого; flyout и уведомления держатся у края экрана */
  resize(win: BrowserWindow, w: number, h: number): void {
    const width = Math.max(120, Math.min(1200, Math.ceil(w)))
    const height = Math.max(40, Math.min(1400, Math.ceil(h)))
    const [cw, ch] = win.getContentSize()
    if (cw === width && ch === height) return
    win.setResizable(true)
    win.setContentSize(width, height)
    win.setResizable(false)
    if (win === this.flyout) this.positionFlyout()
    if (win === this.notify) this.positionNotify()
  }

  showNotify(hasCards: boolean): void {
    const win = this.ensureNotify()
    if (!hasCards) {
      win.hide()
      return
    }
    const show = () => {
      this.positionNotify()
      if (!win.isVisible()) win.showInactive()
    }
    if (win.webContents.isLoading()) win.webContents.once('did-finish-load', show)
    else show()
  }

  isOwnWindow(win: BrowserWindow | null): boolean {
    return !!win && (win === this.flyout || win === this.quick || win === this.notify)
  }

  destroyAll(): void {
    for (const w of [this.flyout, this.quick, this.notify]) if (w && !w.isDestroyed()) w.destroy()
  }
}

