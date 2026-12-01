import { app } from 'electron'
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { TASK_REPEATS, type Note, type NotesData, type TaskRepeat } from '../shared/config'

const DATE_KEY = /^\d{4}-\d{2}-\d{2}$/

/** Заметки календаря живут отдельно от настроек: %APPDATA%\World Clock Widget\notes.json */
export class NotesStore {
  readonly path = join(app.getPath('userData'), 'notes.json')
  private data: NotesData = {}
  private timer: NodeJS.Timeout | null = null

  constructor() {
    if (!existsSync(this.path)) return
    try {
      const raw = JSON.parse(readFileSync(this.path, 'utf8'))
      if (raw && typeof raw === 'object') {
        for (const [k, v] of Object.entries(raw)) if (DATE_KEY.test(k) && Array.isArray(v)) this.data[k] = v.map(clean).filter(Boolean) as Note[]
      }
    } catch (err) {
      console.error('notes.json повреждён', err)
    }
  }

  get(): NotesData {
    return this.data
  }

  /** Добавить несколько записей (импорт .ics) */
  addMany(items: { date: string; note: Note }[]): NotesData {
    const next = { ...this.data }
    for (const { date, note } of items) {
      if (!DATE_KEY.test(date)) continue
      const n = clean(note)
      if (n) next[date] = [...(next[date] ?? []), n]
    }
    this.data = next
    if (this.timer) clearTimeout(this.timer)
    this.timer = setTimeout(() => this.flush(), 250)
    return this.data
  }

  setDay(date: string, notes: Note[]): NotesData {
    if (!DATE_KEY.test(date) || !Array.isArray(notes)) return this.data
    const list = notes.map(clean).filter(Boolean) as Note[]
    const next = { ...this.data }
    if (list.length) next[date] = list
    else delete next[date]
    this.data = next
    if (this.timer) clearTimeout(this.timer)
    this.timer = setTimeout(() => this.flush(), 250)
    return this.data
  }

  flush(): void {
    if (this.timer) clearTimeout(this.timer)
    this.timer = null
    try {
      mkdirSync(dirname(this.path), { recursive: true })
      writeFileSync(`${this.path}.tmp`, JSON.stringify(this.data, null, 2), 'utf8')
      renameSync(`${this.path}.tmp`, this.path)
    } catch (err) {
      console.error('Не удалось сохранить notes.json', err)
    }
  }
}

function clean(n: unknown): Note | null {
  if (!n || typeof n !== 'object') return null
  const o = n as Record<string, unknown>
  if (typeof o.text !== 'string') return null
  return {
    id: typeof o.id === 'string' && o.id ? o.id : `n-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
    text: o.text.slice(0, 5000),
    done: o.done === true,
    createdAt: typeof o.createdAt === 'number' ? o.createdAt : Date.now(),
    ...(typeof o.time === 'string' && /^\d{1,2}:\d{2}$/.test(o.time) ? { time: o.time } : {}),
    ...(typeof o.endTime === 'string' && /^\d{1,2}:\d{2}$/.test(o.endTime) ? { endTime: o.endTime } : {}),
    ...(typeof o.description === 'string' && o.description ? { description: o.description.slice(0, 20000) } : {}),
    ...(o.priority === 1 || o.priority === 2 || o.priority === 3 ? { priority: o.priority } : {}),
    ...(Array.isArray(o.tags) && o.tags.length ? { tags: o.tags.filter((t): t is string => typeof t === 'string' && !!t.trim()).slice(0, 12) } : {}),
    ...(typeof o.repeat === 'string' && (TASK_REPEATS as string[]).includes(o.repeat) ? { repeat: o.repeat as TaskRepeat } : {}),
    ...(Array.isArray(o.doneOn) && o.doneOn.length ? { doneOn: o.doneOn.filter((d): d is string => typeof d === 'string' && DATE_KEY.test(d)) } : {})
  }
}
