import { useEffect, useState } from 'react'
import type { Note, NotesData } from '@shared/config'
import { EMPTY_SNAPSHOT, type AgendaItem, type EventsSnapshot } from '../../../shared/events'
import { parseTask, type ParsedTask } from '../../../shared/taskParse'
import { locale } from '../../../shared/i18n'

/** Ключ даты в локальном времени: «2026-11-27» */
export function dateKey(d: Date): string {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
}

export function parseKey(key: string): Date {
  const [y, m, d] = key.split('-').map(Number)
  return new Date(y, (m || 1) - 1, d || 1)
}

export function sameDay(a: Date, b: Date): boolean {
  return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate()
}

/** Номер недели по ISO 8601 (неделя с понедельника, первая неделя содержит 4 января) */
export function isoWeek(d: Date): number {
  const t = new Date(Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()))
  const day = t.getUTCDay() || 7
  t.setUTCDate(t.getUTCDate() + 4 - day)
  const yearStart = new Date(Date.UTC(t.getUTCFullYear(), 0, 1))
  return Math.ceil(((t.getTime() - yearStart.getTime()) / 86_400_000 + 1) / 7)
}

export function dayOfYear(d: Date): number {
  return Math.round((Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) - Date.UTC(d.getFullYear(), 0, 1)) / 86_400_000) + 1
}

export function daysInYear(y: number): number {
  return (y % 4 === 0 && y % 100 !== 0) || y % 400 === 0 ? 366 : 365
}

export const isWeekend = (d: Date) => d.getDay() === 0 || d.getDay() === 6

/** Сетка месяца: 6 недель по 7 дней, начиная с weekStart (1 — понедельник) */
export function monthMatrix(year: number, month: number, weekStart: 0 | 1): Date[][] {
  const first = new Date(year, month, 1)
  const shift = (first.getDay() - weekStart + 7) % 7
  const start = new Date(year, month, 1 - shift)
  return Array.from({ length: 6 }, (_, w) => Array.from({ length: 7 }, (_, i) => new Date(start.getFullYear(), start.getMonth(), start.getDate() + w * 7 + i)))
}

/** Короткие имена дней недели в нужном порядке: «Пн», «Вт», … */
export function weekdayNames(weekStart: 0 | 1, style: 'short' | 'long' = 'short'): string[] {
  const f = new Intl.DateTimeFormat(locale(), { weekday: style })
  // 2023-01-01 — воскресенье
  return Array.from({ length: 7 }, (_, i) => {
    const s = f.format(new Date(2023, 0, 1 + ((i + weekStart) % 7)))
    return s.charAt(0).toUpperCase() + s.slice(1)
  })
}

export function monthTitle(year: number, month: number): string {
  const s = new Intl.DateTimeFormat(locale(), { month: 'long' }).format(new Date(year, month, 1))
  return `${s.charAt(0).toUpperCase() + s.slice(1)} ${year}`
}

/** «пятница, 27 ноября 2026 г.» */
export function longDate(d: Date): string {
  return new Intl.DateTimeFormat(locale(), { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' }).format(d)
}

/** «через 3 дня», «завтра», «вчера», «5 дней назад» */
export function relativeDays(d: Date, today = new Date()): string {
  const diff = Math.round((Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) - Date.UTC(today.getFullYear(), today.getMonth(), today.getDate())) / 86_400_000)
  return new Intl.RelativeTimeFormat(locale(), { numeric: 'auto' }).format(diff, 'day')
}

/** Подписка на заметки из main-процесса */
export function useNotes(): NotesData {
  const [notes, setNotes] = useState<NotesData>({})
  useEffect(() => {
    let alive = true
    void window.api.getNotes().then((n) => alive && setNotes(n))
    const off = window.api.onNotes(setNotes)
    return () => {
      alive = false
      off()
    }
  }, [])
  return notes
}

/** Сегодняшняя дата, обновляется в полночь */
/** Текущее время с точностью до минуты (мс): чтобы закончившиеся события сами уходили вниз списка */
export function useMinute(): number {
  const [minute, setMinute] = useState(() => Math.floor(Date.now() / 60_000) * 60_000)
  useEffect(() => {
    const id = setInterval(() => {
      const m = Math.floor(Date.now() / 60_000) * 60_000
      setMinute((prev) => (prev === m ? prev : m))
    }, 5_000)
    return () => clearInterval(id)
  }, [])
  return minute
}

export function useToday(): Date {
  const [today, setToday] = useState(() => new Date())
  useEffect(() => {
    const id = setInterval(() => {
      const n = new Date()
      setToday((t) => (sameDay(t, n) ? t : n))
    }, 30_000)
    return () => clearInterval(id)
  }, [])
  return today
}

/** Повестка из main: локальные задачи + внешние календари + производственный календарь */
export function useEvents(): EventsSnapshot {
  const [snap, setSnap] = useState<EventsSnapshot>(EMPTY_SNAPSHOT)
  useEffect(() => {
    let alive = true
    void window.api.getEvents().then((s) => alive && setSnap(s))
    const off = window.api.onEvents(setSnap)
    return () => {
      alive = false
      off()
    }
  }, [])
  return snap
}

/** Переключить «выполнено» у локальной задачи */
// ---------------------------------------------------------------- операции с задачами (repeat-aware)
export const newNoteId = () => `n-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`

/** Задача-источник для пункта повестки (у повторов хранится под датой начала серии) */
export function findNote(snap: EventsSnapshot, it: AgendaItem): { base: string; note: Note } | null {
  const base = it.baseDateKey ?? it.dateKey
  const note = (snap.notes[base] ?? []).find((n) => n.id === it.noteId)
  return note ? { base, note } : null
}

/** Отметить выполненной: у разовых — флаг done, у повторяющихся — только этот день */
export function toggleItemDone(snap: EventsSnapshot, it: AgendaItem, done: boolean): void {
  const f = findNote(snap, it)
  if (!f) return
  const { base, note } = f
  const next: Note = note.repeat
    ? { ...note, doneOn: done ? [...new Set([...(note.doneOn ?? []), it.dateKey])] : (note.doneOn ?? []).filter((d) => d !== it.dateKey) }
    : { ...note, done }
  void window.api.setDayNotes(base, (snap.notes[base] ?? []).map((n) => (n.id === note.id ? next : n)))
}

/** @deprecated — оставлено для совместимости: отметка по дате и id */
export function toggleNoteDone(snap: EventsSnapshot, key: string, noteId: string, done: boolean): void {
  const list = snap.notes[key] ?? []
  void window.api.setDayNotes(key, list.map((n) => (n.id === noteId ? { ...n, done } : n)))
}

/** Сохранить задачу; если сменилась дата — перенести между днями */
export async function saveNote(snap: EventsSnapshot, oldKey: string | null, note: Note, newKey: string): Promise<void> {
  if (oldKey && oldKey !== newKey) {
    await window.api.setDayNotes(oldKey, (snap.notes[oldKey] ?? []).filter((n) => n.id !== note.id))
    const target = (await window.api.getEvents()).notes[newKey] ?? []
    await window.api.setDayNotes(newKey, [...target.filter((n) => n.id !== note.id), note])
    return
  }
  const list = snap.notes[newKey] ?? []
  const exists = list.some((n) => n.id === note.id)
  await window.api.setDayNotes(newKey, exists ? list.map((n) => (n.id === note.id ? note : n)) : [...list, note])
}

export function deleteItem(snap: EventsSnapshot, it: AgendaItem): void {
  const f = findNote(snap, it)
  if (f) void window.api.setDayNotes(f.base, (snap.notes[f.base] ?? []).filter((n) => n.id !== f.note.id))
}

/** Перенести разовую задачу на другой день (просроченную — на сегодня, «на завтра» и т.п.) */
export function moveItem(snap: EventsSnapshot, it: AgendaItem, newKey: string): void {
  const f = findNote(snap, it)
  if (f && !f.note.repeat) void saveNote(snap, f.base, f.note, newKey)
}

export function duplicateItem(snap: EventsSnapshot, it: AgendaItem): void {
  const f = findNote(snap, it)
  if (!f) return
  const copy: Note = { ...f.note, id: newNoteId(), createdAt: Date.now(), done: false, doneOn: undefined }
  void window.api.setDayNotes(f.base, [...(snap.notes[f.base] ?? []), copy])
}

/** Задача из разобранной фразы; дата — из фразы, иначе defaultKey (выбранный день) */
export function noteFromParsed(p: ParsedTask): Note {
  return {
    id: newNoteId(),
    text: p.title || '—',
    done: false,
    createdAt: Date.now(),
    ...(p.time ? { time: p.time } : {}),
    ...(p.endTime ? { endTime: p.endTime } : {}),
    ...(p.priority ? { priority: p.priority } : {}),
    ...(p.tags.length ? { tags: p.tags } : {}),
    ...(p.repeat ? { repeat: p.repeat } : {})
  }
}

/**
 * Быстрое добавление на естественном языке: «Созвон 20:30», «завтра в 15:00 отчёт», «пт 10-11 планёрка !! #работа».
 * Возвращает дату, в которую задача попала.
 */
export function quickAddNote(snap: EventsSnapshot, key: string, raw: string): string | null {
  const text = raw.trim()
  if (!text) return null
  const p = parseTask(text, new Date())
  const target = p.found.date ? p.dateKey : key
  void window.api.setDayNotes(target, [...(snap.notes[target] ?? []), noteFromParsed(p)])
  return target
}
