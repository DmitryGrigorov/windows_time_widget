import { app, net } from 'electron'
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import type { AppConfig, CalendarSource, ProductionCountry } from '../shared/config'
import type { EventsSnapshot, SourceStatus } from '../shared/events'
import { normalizeIcsUrl, parseIcs, type ExtEvent } from '../shared/ics'
import { classifyYear, productionUrl, validCodes, type DayInfo } from '../shared/production'
import { fetchCaldavEvents } from './caldav'

/**
 * Локальный кэш календарей: %APPDATA%\World Clock Widget\calendar-cache.json
 *  - sources: развёрнутые события каждой .ics-подписки + время и ошибка последней синхронизации
 *  - production: ответы isdayoff.ru по стране и году (обновляются раз в неделю)
 */
interface CacheFile {
  sources: Record<string, { url: string; lastSync: number; error: string; events: ExtEvent[] }>
  production: Record<string, { codes: string; fetchedAt: number }>
}

const WEEK = 7 * 86_400_000
const FETCH_TIMEOUT = 30_000

async function fetchText(url: string): Promise<string> {
  const res = await net.fetch(url, { signal: AbortSignal.timeout(FETCH_TIMEOUT), headers: { Accept: 'text/calendar, text/plain, */*' } })
  if (!res.ok) throw new Error(`HTTP ${res.status}`)
  return await res.text()
}

export class CalendarSync {
  readonly path = join(app.getPath('userData'), 'calendar-cache.json')
  private cache: CacheFile = { sources: {}, production: {} }
  private timer: NodeJS.Timeout | null = null
  private saveTimer: NodeJS.Timeout | null = null
  private syncing = new Set<string>()
  private prodErrors = new Map<string, string>()

  constructor(private onChange: () => void) {
    if (!existsSync(this.path)) return
    try {
      const raw = JSON.parse(readFileSync(this.path, 'utf8')) as Partial<CacheFile>
      this.cache = { sources: raw.sources ?? {}, production: raw.production ?? {} }
    } catch (err) {
      console.error('calendar-cache.json повреждён', err)
    }
  }

  /** Окно, в котором разворачиваются повторяющиеся события */
  private window(): [number, number] {
    const now = Date.now()
    return [now - 60 * 86_400_000, now + 400 * 86_400_000]
  }

  async syncSource(src: CalendarSource): Promise<void> {
    if (this.syncing.has(src.id)) return
    this.syncing.add(src.id)
    const prev = this.cache.sources[src.id]
    try {
      const [from, to] = this.window()
      let events: ExtEvent[]
      if (src.caldav) {
        events = await fetchCaldavEvents(src.url, src.caldav.user, src.caldav.secret, src.id, from, to)
      } else {
        const text = await fetchText(normalizeIcsUrl(src.url))
        if (!/BEGIN:VCALENDAR/i.test(text)) throw new Error('not an iCalendar (.ics) file')
        events = parseIcs(text, src.id, from, to)
      }
      this.cache.sources[src.id] = { url: src.url, lastSync: Date.now(), error: '', events }
    } catch (err) {
      // Оставляем последние успешно загруженные события, только помечаем ошибку
      this.cache.sources[src.id] = { url: src.url, lastSync: prev?.lastSync ?? 0, error: String((err as Error).message || err), events: prev?.url === src.url ? prev.events : [] }
    } finally {
      this.syncing.delete(src.id)
      this.scheduleSave()
      this.onChange()
    }
  }

  async syncProduction(country: ProductionCountry, force = false): Promise<void> {
    const y = new Date().getFullYear()
    await Promise.all(
      [y, y + 1].map(async (year) => {
        const key = `${country}-${year}`
        const hit = this.cache.production[key]
        if (hit && !force && Date.now() - hit.fetchedAt < WEEK) return
        try {
          const body = (await fetchText(productionUrl(country, year))).trim()
          if (!validCodes(body, year)) throw new Error(`unexpected response: ${body.slice(0, 20)}`)
          this.cache.production[key] = { codes: body, fetchedAt: Date.now() }
          this.prodErrors.delete(key)
        } catch (err) {
          this.prodErrors.set(key, String((err as Error).message || err))
        }
      })
    )
    this.scheduleSave()
    this.onChange()
  }

  async syncAll(cfg: AppConfig, force = false): Promise<void> {
    const jobs: Promise<void>[] = cfg.calendar.sources.filter((s) => s.enabled && s.url).map((s) => this.syncSource(s))
    if (cfg.calendar.production.enabled) jobs.push(this.syncProduction(cfg.calendar.production.country, force))
    await Promise.all(jobs)
  }

  /** Периодическая синхронизация; вызывать при изменении настроек календаря */
  schedule(cfg: AppConfig): void {
    if (this.timer) clearInterval(this.timer)
    this.timer = setInterval(() => void this.syncAll(cfg), cfg.calendar.syncMinutes * 60_000)
  }

  /** Убрать из кэша удалённые подписки и подписки со сменившимся адресом */
  prune(cfg: AppConfig): string[] {
    const changed: string[] = []
    for (const id of Object.keys(this.cache.sources)) {
      const src = cfg.calendar.sources.find((s) => s.id === id)
      if (!src) delete this.cache.sources[id]
      else if (src.url !== this.cache.sources[id].url) changed.push(id)
    }
    for (const s of cfg.calendar.sources) if (!this.cache.sources[s.id]) changed.push(s.id)
    this.scheduleSave()
    return changed
  }

  snapshot(cfg: AppConfig, notes: EventsSnapshot['notes']): EventsSnapshot {
    const enabled = new Set(cfg.calendar.sources.filter((s) => s.enabled).map((s) => s.id))
    const external: ExtEvent[] = []
    const sources: SourceStatus[] = []
    for (const s of cfg.calendar.sources) {
      const c = this.cache.sources[s.id]
      sources.push({ id: s.id, lastSync: c?.lastSync ?? 0, error: c?.error ?? '', count: c?.events.length ?? 0 })
      if (c && enabled.has(s.id)) external.push(...c.events)
    }
    const days: Record<string, DayInfo> = {}
    const production: EventsSnapshot['production'] = []
    const p = cfg.calendar.production
    if (p.enabled) {
      const y = new Date().getFullYear()
      for (const year of [y - 1, y, y + 1]) {
        const key = `${p.country}-${year}`
        const codes = this.cache.production[key]?.codes ?? null
        Object.assign(days, classifyYear(year, p.country, codes, p.showShortened))
        if (year >= y) production.push({ year, ok: !!codes, error: this.prodErrors.get(key) ?? '' })
      }
    }
    return { notes, external, days, sources, production }
  }

  private scheduleSave(): void {
    if (this.saveTimer) clearTimeout(this.saveTimer)
    this.saveTimer = setTimeout(() => this.flush(), 500)
  }

  flush(): void {
    if (this.saveTimer) clearTimeout(this.saveTimer)
    this.saveTimer = null
    try {
      mkdirSync(dirname(this.path), { recursive: true })
      writeFileSync(`${this.path}.tmp`, JSON.stringify(this.cache), 'utf8')
      renameSync(`${this.path}.tmp`, this.path)
    } catch (err) {
      console.error('Не удалось сохранить calendar-cache.json', err)
    }
  }

  stop(): void {
    if (this.timer) clearInterval(this.timer)
    this.flush()
  }
}
