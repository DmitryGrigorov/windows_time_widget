// Мини-диалог «Быстрое событие / напоминание»
import { StrictMode, useEffect, useRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import Box from '@mui/material/Box'
import Button from '@mui/material/Button'
import Chip from '@mui/material/Chip'
import FormControlLabel from '@mui/material/FormControlLabel'
import Switch from '@mui/material/Switch'
import TextField from '@mui/material/TextField'
import Typography from '@mui/material/Typography'
import VideocamRounded from '@mui/icons-material/VideocamRounded'
import { TASK_REPEATS, type AppConfig, type Note, type TaskRepeat } from '@shared/config'
import MenuItem from '@mui/material/MenuItem'
import Select from '@mui/material/Select'
import ToggleButton from '@mui/material/ToggleButton'
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup'
import FlagRounded from '@mui/icons-material/FlagRounded'
import { parseTask } from '../../../shared/taskParse'
import { PRIORITY_LABELS, priorityColor, REPEAT_LABELS } from '../lib/tasksUi'
import { tr } from '@shared/i18n'
import { dateKey, findMeetingLink } from '../../../shared/events'
import '../lib/fonts'
import { useEvents } from '../lib/calendar'
import { PageShell, usePageTheme } from '../lib/pageTheme'

const pad = (n: number) => String(n).padStart(2, '0')

/** Ближайшие «круглые» полчаса: 14:07 → 14:30 */
function nextSlot(): string {
  const d = new Date()
  d.setMinutes(d.getMinutes() < 30 ? 30 : 60, 0, 0)
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`
}

function addMinutes(hm: string, min: number): string {
  const [h, m] = hm.split(':').map(Number)
  const t = (h * 60 + m + min + 1440) % 1440
  return `${pad(Math.floor(t / 60))}:${pad(t % 60)}`
}

function QuickAdd({ cfg }: { cfg: AppConfig }) {
  const snap = useEvents()
  const [date, setDate] = useState(() => new URLSearchParams(location.hash.slice(1)).get('date') ?? dateKey(new Date()))
  const [title, setTitle] = useState('')
  const [allDay, setAllDay] = useState(false)
  const [time, setTime] = useState(nextSlot)
  const [endTime, setEndTime] = useState(() => addMinutes(nextSlot(), 30))
  const [description, setDescription] = useState('')
  const [priority, setPriority] = useState<0 | 1 | 2 | 3>(0)
  const [repeat, setRepeat] = useState<TaskRepeat | ''>('')
  const [tags, setTags] = useState('')
  /** Если в названии написали «завтра 15:00 …» — разбираем фразу и раскладываем по полям */
  const applyParse = () => {
    const p = parseTask(title, new Date())
    if (!p.found.date && !p.found.time && !p.priority && !p.repeat && !p.tags.length) return
    setTitle(p.title)
    if (p.found.date) setDate(p.dateKey)
    if (p.time) {
      setAllDay(false)
      setTime(p.time)
      setEndTime(p.endTime ?? addMinutes(p.time, 30))
    }
    if (p.priority) setPriority(p.priority)
    if (p.repeat) setRepeat(p.repeat)
    if (p.tags.length) setTags(p.tags.map((x) => `#${x}`).join(' '))
  }
  const titleRef = useRef<HTMLInputElement>(null)
  useEffect(() => window.api.onGotoDate(setDate), [])
  useEffect(() => {
    document.title = tr('Быстрое событие / напоминание')
    titleRef.current?.focus()
  }, [])

  const link = cfg.notifications.detectLinks ? findMeetingLink(description, title) : null
  const leads = cfg.notifications.leads

  const save = () => {
    if (!title.trim()) return titleRef.current?.focus()
    const note: Note = {
      id: `n-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`,
      text: title.trim(),
      done: false,
      createdAt: Date.now(),
      ...(allDay ? {} : { time, endTime }),
      ...(description.trim() ? { description: description.trim() } : {}),
      ...(priority ? { priority } : {}),
      ...(repeat ? { repeat } : {}),
      ...(tags.trim() ? { tags: tags.split(/[\s,]+/).map((x) => x.replace(/^#/, '')).filter(Boolean) } : {})
    }
    void window.api.setDayNotes(date, [...(snap.notes[date] ?? []), note]).then(() => window.api.closeWindow())
  }

  return (
    <Box
      component="form"
      onSubmit={(e: React.FormEvent) => {
        e.preventDefault()
        save()
      }}
      onKeyDown={(e: React.KeyboardEvent) => e.key === 'Escape' && window.api.closeWindow()}
      sx={{ p: 3, display: 'flex', flexDirection: 'column', gap: 2, height: '100vh', bgcolor: 'background.default' }}
    >
      <Typography variant="h6" sx={{ fontWeight: 500 }}>
        {tr('Быстрое событие / напоминание')}
      </Typography>
      <TextField inputRef={titleRef} label={tr('Что запланировать')} placeholder={tr('завтра 15:00 Созвон !! #работа')} helperText={tr('Дату, время, приоритет и теги можно написать прямо в названии')} value={title} onChange={(e) => setTitle(e.target.value)} onBlur={applyParse} fullWidth />
      <Box sx={{ display: 'flex', gap: 1.5, alignItems: 'center' }}>
        <TextField type="date" label={tr('Дата')} value={date} onChange={(e) => setDate(e.target.value)} InputLabelProps={{ shrink: true }} sx={{ flex: 1.3 }} />
        {!allDay && (
          <>
            <TextField
              type="time"
              label={tr('Начало')}
              value={time}
              onChange={(e) => {
                setEndTime(addMinutes(e.target.value, 30))
                setTime(e.target.value)
              }}
              InputLabelProps={{ shrink: true }}
              sx={{ flex: 1 }}
            />
            <TextField type="time" label={tr('Конец')} value={endTime} onChange={(e) => setEndTime(e.target.value)} InputLabelProps={{ shrink: true }} sx={{ flex: 1 }} />
          </>
        )}
      </Box>
      <FormControlLabel control={<Switch checked={allDay} onChange={(_, v) => setAllDay(v)} />} label={tr('Задача на весь день (без времени)')} />
      <Box sx={{ display: 'flex', gap: 1.5, alignItems: 'center', flexWrap: 'wrap' }}>
        <ToggleButtonGroup exclusive size="small" value={priority} onChange={(_, v) => v !== null && setPriority(v)}>
          {[0, 1, 2, 3].map((p) => (
            <ToggleButton key={p} value={p} sx={{ px: 1.25 }} title={tr(PRIORITY_LABELS[p])}>
              {p ? <FlagRounded fontSize="small" sx={{ color: priorityColor(p, 'inherit') }} /> : tr('Без приоритета')}
            </ToggleButton>
          ))}
        </ToggleButtonGroup>
        <Select size="small" value={repeat} displayEmpty onChange={(e) => setRepeat(e.target.value as TaskRepeat | '')} sx={{ minWidth: 170 }}>
          <MenuItem value="">{tr('Не повторять')}</MenuItem>
          {TASK_REPEATS.map((r) => (
            <MenuItem key={r} value={r}>
              {tr(REPEAT_LABELS[r])}
            </MenuItem>
          ))}
        </Select>
        <TextField size="small" label={tr('Теги')} placeholder="#работа #дом" value={tags} onChange={(e) => setTags(e.target.value)} sx={{ flex: 1, minWidth: 140 }} />
      </Box>
      <TextField
        label={tr('Описание или ссылка на встречу')}
        placeholder="https://meet.google.com/…"
        value={description}
        onChange={(e) => setDescription(e.target.value)}
        multiline
        minRows={2}
        maxRows={4}
      />
      <Box sx={{ display: 'flex', gap: 1, flexWrap: 'wrap', minHeight: 24 }}>
        {link && <Chip size="small" color="primary" icon={<VideocamRounded />} label={tr('Кнопка «Подключиться»: {service}', { service: link.service })} />}
        {!allDay && cfg.notifications.enabled && leads.length > 0 && (
          <Chip size="small" variant="outlined" label={tr('Напомню за {list} мин', { list: leads.join(', ') })} />
        )}
      </Box>
      <Box sx={{ flex: 1 }} />
      <Box sx={{ display: 'flex', justifyContent: 'flex-end', gap: 1 }}>
        <Button onClick={() => window.api.closeWindow()}>{tr('Отмена')}</Button>
        <Button type="submit" variant="contained" disableElevation disabled={!title.trim()}>
          {tr('Добавить')}
        </Button>
      </Box>
    </Box>
  )
}

function App() {
  const { cfg, theme } = usePageTheme()
  return <PageShell theme={theme}>{cfg && <QuickAdd cfg={cfg} />}</PageShell>
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>
)
