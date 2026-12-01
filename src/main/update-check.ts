import { app, net } from 'electron'
import type { AppConfig, UpdateState } from '../shared/config'

/**
 * Проверка новой версии — только уведомление, ничего не скачивается и не устанавливается.
 * Раз в 6 часов (первый раз — через минуту после старта) спрашивает у GitHub последний опубликованный
 * релиз (`releases/latest`: черновики и pre-release не отдаются) и сравнивает его тег с версией приложения.
 * Обращение только к api.github.com, никаких данных о пользователе не отправляется.
 */
export const REPO_URL = 'https://github.com/DmitryGrigorov/windows_time_widget'
const API = 'https://api.github.com/repos/DmitryGrigorov/windows_time_widget/releases/latest'
const FIRST_DELAY = 60_000
const PERIOD = 6 * 3_600_000

/** «v1.10.0» → [1, 10, 0]; суффикс pre-release («-beta») отбрасывается */
const parse = (v: string) => v.trim().replace(/^v/i, '').split(/[-+]/)[0].split('.').map((p) => Number(p) || 0)

export function isNewer(latest: string, current: string): boolean {
  const a = parse(latest)
  const b = parse(current)
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    const d = (a[i] ?? 0) - (b[i] ?? 0)
    if (d !== 0) return d > 0
  }
  return false
}

/** Описание релиза (Markdown) → короткий текст без раздела загрузок и разметки */
function plainNotes(body: string): string {
  const out: string[] = []
  for (const raw of body.split(/\r?\n/)) {
    const line = raw.trim()
    if (/^#+\s*(downloads?|notes)\b/i.test(line)) break
    // Заголовки разделов («## Changed») в короткой карточке только мешают
    if (line.startsWith('#')) continue
    const text = line.replace(/\*\*|`/g, '').replace(/^[-*]\s+/, '• ')
    if (text) out.push(text)
  }
  const s = out.join('\n')
  return s.length > 500 ? `${s.slice(0, 500)}…` : s
}

export class UpdateChecker {
  state: UpdateState = { current: app.getVersion(), latest: '', newer: false, url: `${REPO_URL}/releases/latest`, notes: '', checking: false, checkedAt: 0, error: '', dismissed: false }
  private timer: NodeJS.Timeout | null = null
  private first: NodeJS.Timeout | null = null

  constructor(
    private getCfg: () => AppConfig,
    private onChange: (s: UpdateState) => void
  ) {
    // Только dev: WCW_FAKE_VERSION=1.0.0 — притвориться старой версией, чтобы увидеть уведомление
    if (!app.isPackaged && process.env.WCW_FAKE_VERSION) this.state.current = process.env.WCW_FAKE_VERSION
  }

  /** Предлагать ли обновление сейчас (новее, не пропущено, не отложено до следующего запуска) */
  offered(): boolean {
    const s = this.state
    return s.newer && !s.dismissed && s.latest !== this.getCfg().system.updates.skipped
  }

  start(): void {
    // В функциональном тесте (dev) проверку запускает сам тест — фоновая мешала бы проверкам окна напоминаний
    if (!app.isPackaged && process.env.WCW_TEST) return
    this.first = setTimeout(() => this.getCfg().system.updates.check && void this.check(), FIRST_DELAY)
    this.timer = setInterval(() => this.getCfg().system.updates.check && void this.check(), PERIOD)
  }

  stop(): void {
    if (this.first) clearTimeout(this.first)
    if (this.timer) clearInterval(this.timer)
  }

  private set(p: Partial<UpdateState>): void {
    this.state = { ...this.state, ...p }
    this.onChange(this.state)
  }

  /** «Позже»: скрыть до следующего запуска или до более новой версии */
  dismiss(): void {
    this.set({ dismissed: true })
  }

  /** Настройки изменились (например, сняли пропуск версии) — пересчитать показ */
  refresh(): void {
    this.onChange(this.state)
  }

  async check(): Promise<UpdateState> {
    if (this.state.checking) return this.state
    this.set({ checking: true })
    try {
      const res = await net.fetch(API, { signal: AbortSignal.timeout(20_000), headers: { Accept: 'application/vnd.github+json', 'User-Agent': 'world-clock-widget-update-check' } })
      if (res.status === 404) throw new Error('no published releases')
      if (!res.ok) throw new Error(`GitHub HTTP ${res.status}`)
      const j = (await res.json()) as { tag_name?: string; html_url?: string; body?: string }
      if (!j.tag_name) throw new Error('no tag_name')
      const latest = j.tag_name.replace(/^v/i, '')
      this.set({
        checking: false,
        checkedAt: Date.now(),
        error: '',
        latest,
        newer: isNewer(latest, this.state.current),
        url: typeof j.html_url === 'string' && j.html_url.startsWith('https://github.com/') ? j.html_url : `${REPO_URL}/releases/latest`,
        notes: plainNotes(j.body ?? ''),
        dismissed: latest === this.state.latest ? this.state.dismissed : false
      })
    } catch (err) {
      this.set({ checking: false, checkedAt: Date.now(), error: String((err as Error).message || err) })
    }
    return this.state
  }
}
