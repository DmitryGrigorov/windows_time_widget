import { BrowserWindow, screen, type Rectangle } from 'electron'
import { CARD_KINDS, effectiveLevel, type AppConfig, type CardKind } from '../shared/config'
import { cardVisible } from './card-menu'
import { sendToBottom, setGlass } from './win32'
import { ghostDimmed } from './hover'

/** Зазор между карточками, px */
const GAP = 10

const intersects = (a: Rectangle, b: Rectangle, gap = 0) => a.x < b.x + b.width + gap && b.x < a.x + a.width + gap && a.y < b.y + b.height + gap && b.y < a.y + a.height + gap

/**
 * Режим «Отдельные карточки»: часы, календарь, Pomodoro и чек-лист — каждый в своём прозрачном окне
 * без рамки. Окно подгоняется под карточку (IPC widget:resize), перетаскивается вручную (widget:drag),
 * позиция хранится в `cardWindows[kind]`. Уровень окна и «клики сквозь» — как у основного виджета.
 *
 * Карточки не накладываются друг на друга:
 *  - пока карточку не двигали, она стоит в общем ряду (справа налево от правого верхнего угла), и ряд
 *    пересчитывается по настоящим размерам окон — масштаб 150 % или длинный список ряд не ломают;
 *  - карточка, которую бросили на другую или которая выросла и задела соседнюю, отодвигается на ближайшее
 *    свободное место (`resolve`), новое положение сохраняется.
 */
export class CardWindows {
  private wins = new Map<CardKind, BrowserWindow>()
  /** Карточки с собственным положением (сохранённым или заданным перетаскиванием) — в общий ряд не входят */
  private placed = new Set<CardKind>()
  /** Бейджи, раскрытые в карточку: рамка бейджа до раскрытия (в неё окно вернётся; ряд считается по ней) */
  private expanded = new Map<CardKind, Rectangle>()
  /** Последний применённый конфиг и нужно ли показывать (для ready-to-show новых окон) */
  private lastCfg: AppConfig | null = null
  private shouldShow = false

  constructor(
    private preload: string,
    private icon: string,
    private loadPage: (win: BrowserWindow, kind: CardKind) => void,
    /** Карточку пришлось отодвинуть — сохранить новое положение в конфиг */
    private onMoved: (positions: Partial<Record<CardKind, { x: number; y: number }>>) => void
  ) {}

  /** Окно этой карточки (или null, если отправитель — не окно карточки) */
  kindOf(win: BrowserWindow | null): CardKind | null {
    if (!win) return null
    for (const [k, w] of this.wins) if (w === win) return k
    return null
  }

  anyVisible(): boolean {
    return [...this.wins.values()].some((w) => !w.isDestroyed() && w.isVisible())
  }

  all(): BrowserWindow[] {
    return [...this.wins.values()].filter((w) => !w.isDestroyed())
  }

  private visible(): [CardKind, BrowserWindow][] {
    return [...this.wins].filter(([, w]) => !w.isDestroyed() && (w.isVisible() || this.shouldShow))
  }

  /** show — режим «Отдельные карточки» активен и виджет не спрятан; иначе все окна карточек скрыты */
  sync(cfg: AppConfig, show: boolean): void {
    this.remember(cfg, show)
    let movedBySettings = false
    CARD_KINDS.forEach((kind) => {
      const want = show && cardVisible(cfg, kind)
      let win = this.wins.get(kind)
      if (!want) {
        if (win && !win.isDestroyed() && win.isVisible()) win.hide()
        return
      }
      if (!win || win.isDestroyed()) win = this.create(cfg, kind)
      else {
        // Положение поменяли в настройках (импорт, «Собрать в ряд» с другого окна) — применяем
        const s = cfg.cardWindows[kind]
        const [x, y] = win.getPosition()
        if (s.x !== undefined && s.y !== undefined && (s.x !== x || s.y !== y)) {
          win.setPosition(s.x, s.y)
          this.placed.add(kind)
          movedBySettings = true
        }
      }
      this.apply(cfg, win)
      if (!win.isVisible() && win.webContents.getURL()) {
        win.showInactive()
        if (this.atBottom(cfg, kind)) sendToBottom(win)
      }
    })
    if (show) {
      this.flow()
      if (movedBySettings) this.resolveAll()
    }
  }

  /** Вернуть все окна карточек в общий ряд; возвращает положения для сохранения в конфиг */
  resetPositions(): Record<CardKind, { x: number; y: number }> {
    this.placed.clear()
    this.flow()
    const out = {} as Record<CardKind, { x: number; y: number }>
    CARD_KINDS.forEach((kind, i) => {
      const win = this.wins.get(kind)
      if (win && !win.isDestroyed()) {
        const [x, y] = win.getPosition()
        out[kind] = { x, y }
      } else out[kind] = this.fallbackPosition(i)
    })
    return out
  }

  /** Карточка поверх всех окон: так стоит весь виджет или закреплена именно она (`cardsOnTop`) */
  private onTop(cfg: AppConfig, kind: CardKind): boolean {
    return effectiveLevel(cfg) === 'top' || cfg.cardsOnTop[kind]
  }

  /** Карточка лежит на уровне рабочего стола (раскрытый бейдж и закреплённая поверх окон — нет) */
  private atBottom(cfg: AppConfig, kind: CardKind): boolean {
    return effectiveLevel(cfg) === 'desktop' && !cfg.cardsOnTop[kind] && !this.expanded.has(kind)
  }

  /** Уровень окна и «клики сквозь» — как у основного виджета; отдельную карточку можно закрепить поверх окон */
  apply(cfg: AppConfig, only?: BrowserWindow): void {
    for (const [kind, win] of this.wins) {
      if (win.isDestroyed() || (only && win !== only)) continue
      win.setAlwaysOnTop(this.onTop(cfg, kind), 'screen-saver')
      if (this.atBottom(cfg, kind)) sendToBottom(win)
      win.setIgnoreMouseEvents(cfg.window.clickThrough, { forward: true })
      setGlass(win, cfg.theme.backdrop && !ghostDimmed(win, cfg))
    }
  }

  /**
   * Бейдж раскрыли в карточку (или свернули обратно). Раскрытая карточка временная: она лежит поверх соседних,
   * никого не отодвигает и своего места не меняет, а после сворачивания окно возвращается туда, где стоял бейдж.
   */
  setExpanded(win: BrowserWindow, on: boolean): void {
    const kind = this.kindOf(win)
    if (!kind) return
    if (on) {
      if (!this.expanded.has(kind)) this.expanded.set(kind, win.getBounds())
      win.moveTop()
      return
    }
    const origin = this.expanded.get(kind)
    if (!origin) return
    this.expanded.delete(kind)
    win.setPosition(origin.x, origin.y)
    if (this.lastCfg && this.atBottom(this.lastCfg, kind)) sendToBottom(win)
  }

  /** Рамка карточки для расстановки: у раскрытого бейджа — рамка самого бейджа */
  private frame(kind: CardKind | null, win: BrowserWindow): Rectangle {
    return (kind && this.expanded.get(kind)) || win.getBounds()
  }

  /** Место для окна, которое ещё не создано (размер неизвестен) */
  private fallbackPosition(i: number): { x: number; y: number } {
    const wa = screen.getPrimaryDisplay().workArea
    return { x: Math.max(wa.x, wa.x + wa.width - (i + 1) * 380), y: wa.y + 24 }
  }

  /**
   * Общий ряд: карточки без собственного положения — справа налево от правого верхнего угла, по настоящей
   * ширине окон; не помещается в строку — следующая строка ниже.
   */
  private flow(): void {
    const wa = screen.getPrimaryDisplay().workArea
    const fixed = this.visible().filter(([k]) => this.placed.has(k)).map(([k, w]) => this.frame(k, w))
    let right = wa.x + wa.width - 16
    let top = wa.y + 24
    let rowHeight = 0
    for (const kind of CARD_KINDS) {
      const win = this.wins.get(kind)
      if (!win || win.isDestroyed() || this.placed.has(kind) || !(win.isVisible() || this.shouldShow)) continue
      const open = this.expanded.has(kind)
      const { width, height } = this.frame(kind, win)
      const place = (): Rectangle => ({ x: right - width, y: top, width, height })
      let r = place()
      for (let guard = 0; guard < 40; guard++) {
        if (r.x < wa.x) {
          // строка кончилась — следующая
          right = wa.x + wa.width - 16
          top += rowHeight + GAP
          rowHeight = 0
          r = place()
          if (r.x < wa.x) break
        }
        const hit = fixed.find((f) => intersects(r, f, GAP))
        if (!hit) break
        right = hit.x - GAP
        r = place()
      }
      const [x, y] = win.getPosition()
      // Раскрытый бейдж не двигаем: его место в ряду занято рамкой бейджа
      if (!open && (x !== r.x || y !== r.y)) win.setPosition(Math.max(wa.x, r.x), r.y)
      right = r.x - GAP
      rowHeight = Math.max(rowHeight, height)
    }
  }

  /**
   * Отодвинуть окно на ближайшее свободное место, если оно задевает другие карточки.
   * Возвращает true, если окно пришлось сдвинуть.
   */
  private resolve(win: BrowserWindow): boolean {
    const others = this.all().filter((w) => w !== win && w.isVisible())
    const start = win.getBounds()
    let r = { ...start }
    const wa = screen.getDisplayMatching(start).workArea
    const inside = (c: Rectangle) => c.x >= wa.x && c.y >= wa.y && c.x + c.width <= wa.x + wa.width && c.y + c.height <= wa.y + wa.height
    for (let i = 0; i < 12; i++) {
      const hit = others.map((w) => this.frame(this.kindOf(w), w)).find((b) => intersects(r, b, GAP - 1))
      if (!hit) break
      const candidates: Rectangle[] = [
        { ...r, x: hit.x - r.width - GAP },
        { ...r, x: hit.x + hit.width + GAP },
        { ...r, y: hit.y - r.height - GAP },
        { ...r, y: hit.y + hit.height + GAP }
      ]
      const dist = (c: Rectangle) => Math.abs(c.x - r.x) + Math.abs(c.y - r.y)
      const onScreen = candidates.filter(inside)
      // На экране места нет ни в одну сторону — берём ближайшее, даже если часть окна уйдёт за край
      r = (onScreen.length ? onScreen : candidates).sort((a, b) => dist(a) - dist(b))[0]
    }
    if (r.x === start.x && r.y === start.y) return false
    win.setPosition(r.x, r.y)
    return true
  }

  /** Развести все карточки с собственным положением (после смены положений в настройках) */
  private resolveAll(): void {
    const moved: Partial<Record<CardKind, { x: number; y: number }>> = {}
    for (const [kind, win] of this.visible()) {
      if (win.isVisible() && this.resolve(win)) {
        const [x, y] = win.getPosition()
        moved[kind] = { x, y }
      }
    }
    if (Object.keys(moved).length) this.onMoved(moved)
  }

  /** Перетаскивание закончено: у карточки теперь собственное положение; если бросили на другую — отодвигаем */
  settle(win: BrowserWindow): { x: number; y: number } {
    const kind = this.kindOf(win)
    if (kind) this.placed.add(kind)
    this.resolve(win)
    const [x, y] = win.getPosition()
    return { x, y }
  }

  private create(cfg: AppConfig, kind: CardKind): BrowserWindow {
    const saved = cfg.cardWindows[kind]
    const onScreen =
      saved.x !== undefined &&
      saved.y !== undefined &&
      screen.getAllDisplays().some(({ workArea: a }) => saved.x! >= a.x - 50 && saved.y! >= a.y - 50 && saved.x! < a.x + a.width - 40 && saved.y! < a.y + a.height - 40)
    if (onScreen) this.placed.add(kind)
    else this.placed.delete(kind)
    const pos = onScreen ? { x: saved.x!, y: saved.y! } : this.fallbackPosition(CARD_KINDS.indexOf(kind))
    const win = new BrowserWindow({
      ...pos,
      width: 300,
      height: 200,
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
      title: 'World Clock Widget',
      icon: this.icon,
      webPreferences: { preload: this.preload, sandbox: true, backgroundThrottling: false }
    })
    // Первый показ — когда страница отрисовалась (иначе мелькает пустое окно 300×200)
    win.once('ready-to-show', () => {
      if (win.isDestroyed() || !this.shouldShow) return
      win.showInactive()
      if (this.atBottom(this.lastCfg ?? cfg, kind)) sendToBottom(win)
    })
    // «Рабочий стол»: после клика по карточке снова уходим вниз
    win.on('focus', () => {
      if (this.lastCfg && this.atBottom(this.lastCfg, kind)) setTimeout(() => !win.isDestroyed() && this.lastCfg && this.atBottom(this.lastCfg, kind) && sendToBottom(win), 50)
    })
    win.on('closed', () => {
      this.wins.delete(kind)
      this.placed.delete(kind)
      this.expanded.delete(kind)
    })
    this.wins.set(kind, win)
    this.loadPage(win, kind)
    return win
  }

  remember(cfg: AppConfig, show: boolean): void {
    this.lastCfg = cfg
    this.shouldShow = show
  }

  resize(win: BrowserWindow, w: number, h: number): void {
    const width = Math.max(60, Math.min(2400, Math.ceil(w)))
    const height = Math.max(40, Math.min(2400, Math.ceil(h)))
    const [cw, ch] = win.getContentSize()
    if (cw === width && ch === height) return
    win.setResizable(true)
    win.setContentSize(width, height)
    win.setResizable(false)
    const kind = this.kindOf(win)
    if (kind && this.expanded.has(kind)) {
      // Раскрытый бейдж: окно только удерживается на экране; соседей не двигает и место не запоминает
      const b = win.getBounds()
      const wa = screen.getDisplayMatching(b).workArea
      const x = Math.max(wa.x, Math.min(b.x, wa.x + wa.width - b.width))
      const y = Math.max(wa.y, Math.min(b.y, wa.y + wa.height - b.height))
      if (x !== b.x || y !== b.y) win.setPosition(x, y)
      return
    }
    if (kind && !this.placed.has(kind)) {
      // Карточка стоит в общем ряду — пересчитываем ряд по новым размерам
      this.flow()
      return
    }
    const b = win.getBounds()
    const wa = screen.getDisplayMatching(b).workArea
    const x = Math.max(wa.x, Math.min(b.x, wa.x + wa.width - b.width))
    const y = Math.max(wa.y, Math.min(b.y, wa.y + wa.height - b.height))
    if (x !== b.x || y !== b.y) win.setPosition(x, y)
    // Карточка выросла и задела соседнюю — отодвигаем её и запоминаем новое место
    const pushed = this.resolve(win)
    if (kind && (pushed || x !== b.x || y !== b.y)) {
      const [nx, ny] = win.getPosition()
      this.onMoved({ [kind]: { x: nx, y: ny } })
    }
    // Ряд несдвинутых карточек обходит карточки с собственным положением
    this.flow()
  }

  destroy(): void {
    for (const w of this.all()) w.destroy()
    this.wins.clear()
  }
}
