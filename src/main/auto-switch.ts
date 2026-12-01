import { screen, type Rectangle } from 'electron'
import type { AppConfig } from '../shared/config'
import { getForeground } from './win32'

/** Окна оболочки Windows, на которые не реагируем (панель задач, «Пуск», Alt+Tab, всплывающие меню трея) */
const SHELL_CLASSES = new Set([
  'Shell_TrayWnd',
  'Shell_SecondaryTrayWnd',
  'NotifyIconOverflowWindow',
  'TopLevelWindowForOverflowXamlIsland',
  'XamlExplorerHostIslandWindow',
  'Windows.UI.Core.CoreWindow',
  'MultitaskingViewFrame',
  'ForegroundStaging',
  'TaskListThumbnailWnd',
  'Xaml_WindowedPopupClass',
  '#32768'
])
const DESKTOP_CLASSES = new Set(['Progman', 'WorkerW'])

/**
 * Авто-переключение: пока активен рабочий стол — подробный режим; как только активно приложение —
 * мини-бейдж поверх окон. Опрос активного окна раз в 400 мс, смена — после двух одинаковых замеров.
 */
export class AutoSwitcher {
  private timer: NodeJS.Timeout | null = null
  private candidate: 'desktop' | 'app' | null = null
  /** Последние границы большого виджета — для режима «только если приложение перекрывает виджет» */
  fullBounds: Rectangle | null = null

  constructor(
    private getCfg: () => AppConfig,
    private setState: (s: 'desktop' | 'app') => void
  ) {}

  sync(cfg: AppConfig): void {
    if (cfg.view.autoSwitch && !this.timer) this.timer = setInterval(() => this.tick(), 400)
    if (!cfg.view.autoSwitch && this.timer) {
      clearInterval(this.timer)
      this.timer = null
    }
  }

  private classify(cfg: AppConfig): 'desktop' | 'app' | null {
    const f = getForeground()
    if (!f) return null
    if (f.pid === process.pid || SHELL_CLASSES.has(f.className)) return null
    if (DESKTOP_CLASSES.has(f.className)) return 'desktop'
    if (cfg.view.autoTrigger === 'covered' && this.fullBounds) {
      // GetWindowRect отдаёт физические пиксели — переводим границы виджета в них же
      const b = screen.dipToScreenRect(null, this.fullBounds)
      const r = f.rect
      const overlap = r.x < b.x + b.width && r.x + r.width > b.x && r.y < b.y + b.height && r.y + r.height > b.y
      return overlap ? 'app' : 'desktop'
    }
    return 'app'
  }

  private tick(): void {
    const cfg = this.getCfg()
    const next = this.classify(cfg)
    if (!next) return
    if (next === cfg.view.autoState) {
      this.candidate = null
      return
    }
    if (this.candidate === next) {
      this.candidate = null
      this.setState(next)
    } else this.candidate = next
  }

  stop(): void {
    if (this.timer) clearInterval(this.timer)
  }
}
