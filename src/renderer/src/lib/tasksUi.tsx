// UI задач на MUI: поле быстрого ввода с подсказкой разбора, редактор задачи, строка задачи с действиями.
import { useEffect, useMemo, useState } from 'react'
import Autocomplete from '@mui/material/Autocomplete'
import Box from '@mui/material/Box'
import Button from '@mui/material/Button'
import Checkbox from '@mui/material/Checkbox'
import Chip from '@mui/material/Chip'
import Dialog from '@mui/material/Dialog'
import DialogActions from '@mui/material/DialogActions'
import DialogContent from '@mui/material/DialogContent'
import DialogTitle from '@mui/material/DialogTitle'
import FormControlLabel from '@mui/material/FormControlLabel'
import IconButton from '@mui/material/IconButton'
import Menu from '@mui/material/Menu'
import MenuItem from '@mui/material/MenuItem'
import Select from '@mui/material/Select'
import Switch from '@mui/material/Switch'
import TextField from '@mui/material/TextField'
import ToggleButton from '@mui/material/ToggleButton'
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup'
import Typography from '@mui/material/Typography'
import { useTheme } from '@mui/material/styles'
import AddRounded from '@mui/icons-material/AddRounded'
import ContentCopyRounded from '@mui/icons-material/ContentCopyRounded'
import DeleteOutlineRounded from '@mui/icons-material/DeleteOutlineRounded'
import EditRounded from '@mui/icons-material/EditRounded'
import EventRounded from '@mui/icons-material/EventRounded'
import FlagRounded from '@mui/icons-material/FlagRounded'
import MoreVertRounded from '@mui/icons-material/MoreVertRounded'
import RepeatRounded from '@mui/icons-material/RepeatRounded'
import ScheduleRounded from '@mui/icons-material/ScheduleRounded'
import TodayRounded from '@mui/icons-material/TodayRounded'
import VideocamRounded from '@mui/icons-material/VideocamRounded'
import WarningAmberRounded from '@mui/icons-material/WarningAmberRounded'
import { TASK_REPEATS, type Note, type TaskRepeat } from '@shared/config'
import { locale, tr } from '@shared/i18n'
import { dateKey, findMeetingLink, parseKey, timeRange, type AgendaItem, type EventsSnapshot } from '../../../shared/events'
import { parseTask } from '../../../shared/taskParse'
import { deleteItem, duplicateItem, findNote, moveItem, newNoteId, noteFromParsed, saveNote, toggleItemDone } from './calendar'

export const REPEAT_LABELS: Record<TaskRepeat, string> = {
  daily: 'Каждый день',
  weekdays: 'По будням',
  weekly: 'Каждую неделю',
  monthly: 'Каждый месяц',
  yearly: 'Каждый год'
}
export const PRIORITY_LABELS = ['Без приоритета', 'Низкий', 'Средний', 'Высокий']
export const priorityColor = (p: number | undefined, fallback: string) => (p === 3 ? '#E5484D' : p === 2 ? '#F5A524' : p === 1 ? '#3E9EFF' : fallback)

const shortDate = (key: string) => new Intl.DateTimeFormat(locale(), { weekday: 'short', day: 'numeric', month: 'short' }).format(parseKey(key))
const plusDays = (n: number) => {
  const d = new Date()
  d.setDate(d.getDate() + n)
  return dateKey(d)
}

/** Все теги из планировщика — для подсказок */
export function useAllTags(snap: EventsSnapshot): string[] {
  return useMemo(() => [...new Set(Object.values(snap.notes).flatMap((l) => l.flatMap((n) => n.tags ?? [])))].sort(), [snap.notes])
}

// ---------------------------------------------------------------- быстрый ввод
/** Поле «Новая задача» с живым разбором: под полем — чипы «Завтра · 15:00–16:00 · !! · #работа» */
export function TaskQuickInput({ snap, dayKey, compact = false }: { snap: EventsSnapshot; dayKey: string; compact?: boolean }) {
  const t = useTheme()
  const [text, setText] = useState('')
  const parsed = text.trim() ? parseTask(text, new Date()) : null
  const add = () => {
    if (!parsed) return
    const target = parsed.found.date ? parsed.dateKey : dayKey
    void window.api.setDayNotes(target, [...(snap.notes[target] ?? []), noteFromParsed(parsed)])
    setText('')
  }
  const chips: string[] = []
  if (parsed) {
    if (parsed.found.date && parsed.dateKey !== dayKey) chips.push(`📅 ${shortDate(parsed.dateKey)}`)
    if (parsed.time) chips.push(`🕒 ${parsed.time}${parsed.endTime ? `–${parsed.endTime}` : ''}`)
    if (parsed.priority) chips.push(`⚑ ${tr(PRIORITY_LABELS[parsed.priority])}`)
    if (parsed.repeat) chips.push(`↻ ${tr(REPEAT_LABELS[parsed.repeat])}`)
    for (const tag of parsed.tags) chips.push(`#${tag}`)
  }
  return (
    <Box>
      <Box sx={{ display: 'flex', gap: 1 }}>
        <TextField
          fullWidth
          size="small"
          placeholder={tr('Новая задача: «завтра 15:00 Созвон !! #работа»')}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => e.key === 'Enter' && add()}
        />
        <IconButton
          onClick={add}
          disabled={!parsed}
          title={tr('Добавить')}
          sx={{ bgcolor: t.m3.primaryContainer, color: t.m3.onPrimaryContainer, '&:hover': { bgcolor: t.m3.primaryContainer } }}
        >
          <AddRounded />
        </IconButton>
      </Box>
      {parsed && (
        <Box sx={{ display: 'flex', gap: 0.5, flexWrap: 'wrap', mt: 0.75, minHeight: 24 }}>
          <Typography variant="caption" sx={{ color: t.m3.onSurfaceVariant, alignSelf: 'center', mr: 0.5 }}>
            {parsed.title ? `«${parsed.title}»` : '—'}
          </Typography>
          {chips.length === 0 && !compact && (
            <Typography variant="caption" sx={{ color: t.m3.onSurfaceVariant, alignSelf: 'center' }}>
              {tr('без времени — задача на весь день')}
            </Typography>
          )}
          {chips.map((c) => (
            <Chip key={c} size="small" label={c} sx={{ height: 22, bgcolor: t.m3.secondaryContainer, color: t.m3.onSecondaryContainer }} />
          ))}
        </Box>
      )}
    </Box>
  )
}

// ---------------------------------------------------------------- редактор
interface EditorState {
  baseKey: string | null
  note: Note
  dateKey: string
}

/** Редактор задачи: открыть для пункта повестки (или новой задачи на дату) */
export function useTaskEditor(snap: EventsSnapshot) {
  const [state, setState] = useState<EditorState | null>(null)
  const open = (it: AgendaItem) => {
    const f = findNote(snap, it)
    if (f) setState({ baseKey: f.base, note: { ...f.note }, dateKey: f.base })
  }
  const openById = (key: string, id: string) => {
    const note = (snap.notes[key] ?? []).find((n) => n.id === id)
    if (note) setState({ baseKey: key, note: { ...note }, dateKey: key })
  }
  const openNew = (key: string) => setState({ baseKey: null, note: { id: newNoteId(), text: '', done: false, createdAt: Date.now() }, dateKey: key })
  const element = state ? <TaskEditor snap={snap} initial={state} onClose={() => setState(null)} /> : null
  return { open, openById, openNew, element }
}

function TaskEditor({ snap, initial, onClose }: { snap: EventsSnapshot; initial: EditorState; onClose: () => void }) {
  const t = useTheme()
  const allTags = useAllTags(snap)
  const [note, setNote] = useState<Note>(initial.note)
  const [day, setDay] = useState(initial.dateKey)
  const [allDay, setAllDay] = useState(!initial.note.time)
  const isNew = initial.baseKey === null
  const set = (p: Partial<Note>) => setNote((n) => ({ ...n, ...p }))
  const link = findMeetingLink(note.description ?? '', note.text)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && onClose()
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [onClose])

  const save = () => {
    if (!note.text.trim()) return
    const clean: Note = { ...note, text: note.text.trim() }
    if (allDay) {
      delete clean.time
      delete clean.endTime
    } else if (!clean.time) clean.time = '09:00'
    if (!clean.tags?.length) delete clean.tags
    if (!clean.priority) delete clean.priority
    if (!clean.repeat) {
      delete clean.repeat
      delete clean.doneOn
    }
    if (!clean.description?.trim()) delete clean.description
    void saveNote(snap, initial.baseKey, clean, day).then(onClose)
  }

  return (
    <Dialog open onClose={onClose} fullWidth maxWidth="sm" PaperProps={{ sx: { borderRadius: 7, bgcolor: t.m3.surfaceContainerHigh } }}>
      <DialogTitle sx={{ pb: 1 }}>{isNew ? tr('Новая задача') : tr('Задача')}</DialogTitle>
      <DialogContent sx={{ display: 'flex', flexDirection: 'column', gap: 2, pt: '8px !important' }}>
        <TextField autoFocus label={tr('Название')} value={note.text} onChange={(e) => set({ text: e.target.value })} onKeyDown={(e) => e.key === 'Enter' && save()} fullWidth />

        <Box sx={{ display: 'flex', gap: 1.5, alignItems: 'center', flexWrap: 'wrap' }}>
          <TextField type="date" label={note.repeat ? tr('Начало серии') : tr('Дата')} value={day} onChange={(e) => e.target.value && setDay(e.target.value)} InputLabelProps={{ shrink: true }} sx={{ width: 170 }} />
          <Box sx={{ display: 'flex', gap: 0.5 }}>
            {[
              [tr('Сегодня'), plusDays(0)],
              [tr('Завтра'), plusDays(1)],
              [tr('+неделя'), plusDays(7)]
            ].map(([l, k]) => (
              <Chip key={l} size="small" label={l} onClick={() => setDay(k)} color={day === k ? 'primary' : 'default'} variant={day === k ? 'filled' : 'outlined'} />
            ))}
          </Box>
        </Box>

        <Box sx={{ display: 'flex', gap: 1.5, alignItems: 'center', flexWrap: 'wrap' }}>
          <FormControlLabel control={<Switch checked={allDay} onChange={(_, v) => setAllDay(v)} />} label={tr('Весь день')} />
          {!allDay && (
            <>
              <TextField type="time" label={tr('Начало')} value={note.time ?? '09:00'} onChange={(e) => set({ time: e.target.value })} InputLabelProps={{ shrink: true }} sx={{ width: 130 }} />
              <TextField type="time" label={tr('Конец')} value={note.endTime ?? ''} onChange={(e) => set({ endTime: e.target.value || undefined })} InputLabelProps={{ shrink: true }} sx={{ width: 130 }} />
            </>
          )}
        </Box>

        <Box>
          <Typography variant="body2" sx={{ color: t.m3.onSurfaceVariant, mb: 0.75 }}>
            {tr('Приоритет')}
          </Typography>
          <ToggleButtonGroup exclusive size="small" value={note.priority ?? 0} onChange={(_, v) => v !== null && set({ priority: v || undefined })}>
            {[0, 1, 2, 3].map((p) => (
              <ToggleButton key={p} value={p} sx={{ gap: 0.5, px: 1.5 }}>
                {p > 0 && <FlagRounded fontSize="small" sx={{ color: priorityColor(p, 'inherit') }} />}
                {tr(PRIORITY_LABELS[p])}
              </ToggleButton>
            ))}
          </ToggleButtonGroup>
        </Box>

        <Box sx={{ display: 'flex', gap: 1.5, flexWrap: 'wrap' }}>
          <Select size="small" value={note.repeat ?? ''} displayEmpty onChange={(e) => set({ repeat: (e.target.value || undefined) as TaskRepeat | undefined })} sx={{ minWidth: 200 }} startAdornment={<RepeatRounded fontSize="small" sx={{ mr: 1, color: t.m3.onSurfaceVariant }} />}>
            <MenuItem value="">{tr('Не повторять')}</MenuItem>
            {TASK_REPEATS.map((r) => (
              <MenuItem key={r} value={r}>
                {tr(REPEAT_LABELS[r])}
              </MenuItem>
            ))}
          </Select>
          <Autocomplete
            multiple
            freeSolo
            size="small"
            options={allTags}
            value={note.tags ?? []}
            onChange={(_, v) => set({ tags: (v as string[]).map((x) => x.replace(/^#/, '').trim()).filter(Boolean) })}
            renderTags={(value, getTagProps) => value.map((v, i) => <Chip size="small" label={`#${v}`} {...getTagProps({ index: i })} key={v} />)}
            renderInput={(params) => <TextField {...params} label={tr('Теги')} placeholder={tr('Enter — добавить')} />}
            sx={{ flex: 1, minWidth: 200 }}
          />
        </Box>

        <TextField label={tr('Описание или ссылка на встречу')} value={note.description ?? ''} onChange={(e) => set({ description: e.target.value })} multiline minRows={2} maxRows={6} />
        {link && <Chip icon={<VideocamRounded />} color="primary" label={tr('Кнопка «Подключиться»: {service}', { service: link.service })} sx={{ alignSelf: 'flex-start' }} />}
      </DialogContent>
      <DialogActions sx={{ px: 3, pb: 2 }}>
        {!isNew && (
          <Button
            color="error"
            startIcon={<DeleteOutlineRounded />}
            onClick={() => {
              void window.api.setDayNotes(initial.baseKey!, (snap.notes[initial.baseKey!] ?? []).filter((n) => n.id !== note.id)).then(onClose)
            }}
          >
            {note.repeat ? tr('Удалить серию') : tr('Удалить')}
          </Button>
        )}
        <Box sx={{ flex: 1 }} />
        <Button onClick={onClose}>{tr('Отмена')}</Button>
        <Button variant="contained" disableElevation onClick={save} disabled={!note.text.trim()}>
          {tr('Сохранить')}
        </Button>
      </DialogActions>
    </Dialog>
  )
}

// ---------------------------------------------------------------- строка задачи
/** Строка задачи: галочка, название (клик — редактор), время/приоритет/теги/повтор, меню действий */
export function TaskRow({ it, snap, hour12, onEdit }: { it: AgendaItem; snap: EventsSnapshot; hour12: boolean; onEdit: (it: AgendaItem) => void }) {
  const t = useTheme()
  const [anchor, setAnchor] = useState<HTMLElement | null>(null)
  const today = dateKey(new Date())
  const close = () => setAnchor(null)
  const timeText = it.allDay ? tr('Весь день') : timeRange(it, hour12)
  return (
    <Box
      sx={{
        display: 'flex',
        alignItems: 'flex-start',
        gap: 0.5,
        p: 0.5,
        pr: 0,
        borderRadius: 3,
        bgcolor: t.m3.surfaceContainer,
        borderLeft: it.priority ? `3px solid ${priorityColor(it.priority, 'transparent')}` : '3px solid transparent',
        '&:hover .task-actions': { opacity: 1 }
      }}
    >
      <Checkbox size="small" checked={it.done} onChange={(_, done) => toggleItemDone(snap, it, done)} sx={{ p: 0.75 }} />
      <Box sx={{ flex: 1, minWidth: 0, py: 0.5, cursor: 'pointer' }} onClick={() => onEdit(it)} title={tr('Нажмите, чтобы изменить')}>
        <Typography sx={{ fontWeight: 500, wordBreak: 'break-word', textDecoration: it.done ? 'line-through' : 'none', color: it.done ? t.m3.onSurfaceVariant : t.m3.onSurface, lineHeight: 1.3 }}>
          {it.title}
        </Typography>
        <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.75, flexWrap: 'wrap', mt: 0.25 }}>
          {it.overdue && (
            <Typography variant="caption" sx={{ color: t.m3.error, display: 'flex', alignItems: 'center', gap: 0.25, fontWeight: 600 }}>
              <WarningAmberRounded sx={{ fontSize: 14 }} />
              {tr('просрочено · {d}', { d: shortDate(it.dateKey) })}
            </Typography>
          )}
          <Typography variant="caption" sx={{ color: it.allDay ? t.m3.onSurfaceVariant : t.m3.primary, fontWeight: it.allDay ? 400 : 600, display: 'flex', alignItems: 'center', gap: 0.25, fontVariantNumeric: 'tabular-nums' }}>
            {!it.allDay && <ScheduleRounded sx={{ fontSize: 14 }} />}
            {timeText}
          </Typography>
          {it.repeat && (
            <Typography variant="caption" sx={{ color: t.m3.onSurfaceVariant, display: 'flex', alignItems: 'center', gap: 0.25 }}>
              <RepeatRounded sx={{ fontSize: 14 }} />
              {tr(REPEAT_LABELS[it.repeat])}
            </Typography>
          )}
          {it.priority && <FlagRounded sx={{ fontSize: 14, color: priorityColor(it.priority, 'inherit') }} titleAccess={tr(PRIORITY_LABELS[it.priority])} />}
          {(it.tags ?? []).map((tag) => (
            <Box key={tag} component="span" sx={{ px: 0.75, borderRadius: 1, fontSize: 11, fontWeight: 600, bgcolor: t.m3.secondaryContainer, color: t.m3.onSecondaryContainer }}>
              #{tag}
            </Box>
          ))}
        </Box>
      </Box>
      {it.joinUrl && !it.done && (
        <IconButton size="small" onClick={() => window.api.openExternal(it.joinUrl)} title={tr('Подключиться ({service})', { service: it.joinService })} sx={{ color: t.m3.primary, mt: 0.25 }}>
          <VideocamRounded fontSize="small" />
        </IconButton>
      )}
      {it.overdue && (
        <Button size="small" onClick={() => moveItem(snap, it, today)} sx={{ mt: 0.25, minWidth: 0 }} title={tr('Перенести на сегодня')}>
          {tr('На сегодня')}
        </Button>
      )}
      <IconButton className="task-actions" size="small" onClick={(e) => setAnchor(e.currentTarget)} sx={{ opacity: 0.5, mt: 0.25 }} title={tr('Действия')}>
        <MoreVertRounded fontSize="small" />
      </IconButton>
      <Menu anchorEl={anchor} open={!!anchor} onClose={close}>
        <MenuItem onClick={() => (close(), onEdit(it))}>
          <EditRounded fontSize="small" sx={{ mr: 1.5 }} />
          {tr('Изменить…')}
        </MenuItem>
        {!it.repeat && it.dateKey !== today && (
          <MenuItem onClick={() => (close(), moveItem(snap, it, today))}>
            <TodayRounded fontSize="small" sx={{ mr: 1.5 }} />
            {tr('Перенести на сегодня')}
          </MenuItem>
        )}
        {!it.repeat && (
          <MenuItem onClick={() => (close(), moveItem(snap, it, plusDays(1)))}>
            <EventRounded fontSize="small" sx={{ mr: 1.5 }} />
            {tr('Перенести на завтра')}
          </MenuItem>
        )}
        {!it.repeat && (
          <MenuItem onClick={() => (close(), moveItem(snap, it, (() => { const d = parseKey(it.dateKey); d.setDate(d.getDate() + 7); return dateKey(d) })()))}>
            <EventRounded fontSize="small" sx={{ mr: 1.5 }} />
            {tr('Перенести на неделю вперёд')}
          </MenuItem>
        )}
        <MenuItem onClick={() => (close(), duplicateItem(snap, it))}>
          <ContentCopyRounded fontSize="small" sx={{ mr: 1.5 }} />
          {tr('Дублировать')}
        </MenuItem>
        <MenuItem onClick={() => (close(), deleteItem(snap, it))} sx={{ color: t.m3.error }}>
          <DeleteOutlineRounded fontSize="small" sx={{ mr: 1.5 }} />
          {it.repeat ? tr('Удалить серию') : tr('Удалить')}
        </MenuItem>
      </Menu>
    </Box>
  )
}
