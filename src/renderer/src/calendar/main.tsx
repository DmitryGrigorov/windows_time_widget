import { StrictMode, useEffect, useMemo, useState } from 'react'
import { createRoot } from 'react-dom/client'
import Box from '@mui/material/Box'
import Button from '@mui/material/Button'
import CssBaseline from '@mui/material/CssBaseline'
import IconButton from '@mui/material/IconButton'
import Paper from '@mui/material/Paper'
import Typography from '@mui/material/Typography'
import { ThemeProvider, useTheme } from '@mui/material/styles'
import ChevronLeftRounded from '@mui/icons-material/ChevronLeftRounded'
import ChevronRightRounded from '@mui/icons-material/ChevronRightRounded'
import EventNoteRounded from '@mui/icons-material/EventNoteRounded'
import TodayRounded from '@mui/icons-material/TodayRounded'
import type { AppConfig } from '@shared/config'
import { agendaDays, dayDots, isPast, itemsForDay, orderByNow, overdueItems, timeRange, type AgendaItem, type EventsSnapshot } from '../../../shared/events'
import { TaskQuickInput, TaskRow, useTaskEditor } from '../lib/tasksUi'
import { moveItem, useMinute } from '../lib/calendar'
import EditNoteRounded from '@mui/icons-material/EditNoteRounded'
import VideocamRounded from '@mui/icons-material/VideocamRounded'
import '../lib/fonts'
import {
  dateKey,
  dayOfYear,
  daysInYear,
  isoWeek,
  isWeekend,
  longDate,
  monthMatrix,
  monthTitle,
  parseKey,
  relativeDays,
  sameDay,
  useEvents,
  useToday,
  weekdayNames
} from '../lib/calendar'
import { hexToRgba, applyColorScheme, buildMuiTheme } from '../lib/theme'
import { resolveDark, useConfig, useSystemDark } from '../lib/useConfig'
import { locale, setLang, tr } from '@shared/i18n'
import { setMainZone } from '../lib/time'

const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1)

// ---------------------------------------------------------------- month grid
function MonthGrid({
  year,
  month,
  selected,
  today,
  snap,
  cfg,
  onSelect
}: {
  year: number
  month: number
  selected: Date
  today: Date
  snap: EventsSnapshot
  cfg: AppConfig
  onSelect: (d: Date) => void
}) {
  const t = useTheme()
  const c = t.m3
  const { weekStart, showWeekNumbers } = cfg.calendar
  const weeks = monthMatrix(year, month, weekStart)
  const names = weekdayNames(weekStart)
  const cols = showWeekNumbers ? '40px repeat(7, 1fr)' : 'repeat(7, 1fr)'

  return (
    <Box sx={{ display: 'grid', gridTemplateColumns: cols, gridAutoRows: 'minmax(0, 1fr)', gap: 0.5, flex: 1, minHeight: 0 }}>
      {showWeekNumbers && <Box />}
      {names.map((n, i) => {
        const dow = (i + weekStart) % 7
        return (
          <Typography
            key={n}
            variant="caption"
            sx={{ textAlign: 'center', fontWeight: 600, py: 0.5, alignSelf: 'end', color: dow === 0 || dow === 6 ? c.tertiary : c.onSurfaceVariant }}
          >
            {n}
          </Typography>
        )
      })}
      {weeks.map((week) => [
        showWeekNumbers && (
          <Typography key={`w${dateKey(week[0])}`} variant="caption" sx={{ display: 'grid', placeItems: 'center', color: c.outline, fontVariantNumeric: 'tabular-nums' }}>
            {isoWeek(week[weekStart === 1 ? 0 : 1])}
          </Typography>
        ),
        ...week.map((d) => {
          const key = dateKey(d)
          const list = itemsForDay(snap, cfg, key)
          const dots = dayDots(snap, cfg, key)
          const info = snap.days[key]
          const off = info?.kind === 'holiday' || info?.kind === 'dayoff'
          const red = cfg.calendar.highlightWeekends && (off || (isWeekend(d) && info?.kind !== 'workday'))
          const inMonth = d.getMonth() === month
          const isToday = sameDay(d, today)
          const isSel = sameDay(d, selected)
          return (
            <Box
              key={key}
              component="button"
              onClick={() => onSelect(d)}
              title={`${cap(longDate(d))}${info ? ` · ${tr(info.name)}` : ''}${list.length ? tr(' · заметок: {n}', { n: list.length }) : ''}`}
              sx={{
                all: 'unset',
                boxSizing: 'border-box',
                cursor: 'pointer',
                display: 'flex',
                flexDirection: 'column',
                alignItems: 'center',
                justifyContent: 'center',
                gap: 0.5,
                minHeight: 44,
                borderRadius: 4,
                bgcolor: isSel ? c.secondaryContainer : 'transparent',
                outline: isSel ? `2px solid ${c.secondary}` : 'none',
                outlineOffset: -2,
                opacity: inMonth ? 1 : cfg.calendar.showAdjacent ? 0.38 : 0,
                pointerEvents: inMonth || cfg.calendar.showAdjacent ? 'auto' : 'none',
                transition: 'background-color .15s',
                '&:hover': { bgcolor: isSel ? c.secondaryContainer : c.surfaceContainerHigh },
                '&:focus-visible': { outline: `2px solid ${c.primary}` }
              }}
            >
              <Box
                sx={{
                  width: 34,
                  height: 34,
                  borderRadius: '50%',
                  display: 'grid',
                  placeItems: 'center',
                  fontSize: 15,
                  fontWeight: isToday ? 700 : 500,
                  fontVariantNumeric: 'tabular-nums',
                  bgcolor: isToday ? c.primary : 'transparent',
                  color: isToday ? c.onPrimary : red ? cfg.calendar.weekendColor || c.tertiary : isSel ? c.onSecondaryContainer : c.onSurface,
                  textDecoration: info?.kind === 'short' ? 'underline dotted' : 'none',
                  textUnderlineOffset: 3
                }}
              >
                {d.getDate()}
              </Box>
              <Box sx={{ display: 'flex', gap: 0.375, height: 6 }}>
                {dots.map((col, i) => (
                  <Box key={i} sx={{ width: 6, height: 6, borderRadius: '50%', bgcolor: col }} />
                ))}
              </Box>
            </Box>
          )
        })
      ])}
    </Box>
  )
}

// ---------------------------------------------------------------- notes

/** Событие внешнего календаря (только просмотр) */
function ExternalItem({ it, hour12 }: { it: AgendaItem; hour12: boolean }) {
  const t = useTheme()
  return (
    <Box sx={{ display: 'flex', alignItems: 'flex-start', gap: 1, p: 1, borderRadius: 3, bgcolor: t.m3.surfaceContainer }}>
      <Box sx={{ width: 4, alignSelf: 'stretch', borderRadius: 2, bgcolor: it.color, ml: 0.5 }} />
      <Box sx={{ flex: 1, minWidth: 0 }}>
        <Typography sx={{ fontWeight: 500, wordBreak: 'break-word' }}>{it.title}</Typography>
        <Typography variant="caption" sx={{ color: t.m3.onSurfaceVariant }}>
          {timeRange(it, hour12)} · {it.sourceName}
          {it.location && !it.joinUrl ? ` · ${it.location}` : ''}
        </Typography>
      </Box>
      {it.joinUrl && (
        <Button size="small" variant="contained" disableElevation startIcon={<VideocamRounded />} onClick={() => window.api.openExternal(it.joinUrl)} title={it.joinService}>
          {tr('Подключиться')}
        </Button>
      )}
    </Box>
  )
}

function NotesPanel({ date, snap, cfg, today, onSelect, editRequest }: { date: Date; snap: EventsSnapshot; cfg: AppConfig; today: Date; onSelect: (d: Date) => void; editRequest: { key: string; id: string } | null }) {
  const t = useTheme()
  const key = dateKey(date)
  const nowMs = useMinute()
  const isToday = key === dateKey(today)
  const items = isToday ? orderByNow(itemsForDay(snap, cfg, key), nowMs) : itemsForDay(snap, cfg, key)
  const info = snap.days[key]
  const editor = useTaskEditor(snap)
  const overdue = isToday ? overdueItems(snap, cfg, key) : []
  // Открыть редактор по запросу извне (клик по задаче в виджете или flyout)
  useEffect(() => {
    if (editRequest && editRequest.key === key) editor.openById(editRequest.key, editRequest.id)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [editRequest, snap.notes])

  // Ближайшие 30 дней с делами (не считая выбранного дня)
  const upcoming = useMemo(
    () =>
      agendaDays(snap, cfg, today, 31)
        // повторяющиеся задачи сюда не попадают — иначе ежедневные заполнят весь список
        .filter((d) => d.key !== key && d.items.some((i) => !i.done && !i.repeat))
        .slice(0, 4),
    [snap, cfg, today, key]
  )

  return (
    <Paper sx={{ width: 420, flexShrink: 0, p: 2.5, borderRadius: 6, bgcolor: t.m3.surfaceContainerLow, border: `1px solid ${t.m3.outlineVariant}`, display: 'flex', flexDirection: 'column', gap: 1.5, minHeight: 0 }}>
      <Box>
        <Typography variant="overline" sx={{ color: t.m3.primary, fontWeight: 700, letterSpacing: 1 }}>
          {cap(relativeDays(date, today))}
        </Typography>
        <Typography variant="h6" sx={{ fontWeight: 500, lineHeight: 1.25 }}>
          {cap(longDate(date))}
        </Typography>
        {info && (
          <Typography variant="body2" sx={{ color: cfg.calendar.weekendColor || t.m3.tertiary, fontWeight: 500 }}>
            {tr(info.name)}
          </Typography>
        )}
      </Box>

      <TaskQuickInput snap={snap} dayKey={key} />

      <Box sx={{ display: 'flex', flexDirection: 'column', gap: 0.75, overflowY: 'auto', minHeight: 240, flex: 1 }}>
        {overdue.length > 0 && (
          <>
            <Box sx={{ display: 'flex', alignItems: 'center', gap: 1 }}>
              <Typography variant="subtitle2" sx={{ fontWeight: 600, color: t.m3.error, flex: 1 }}>
                {tr('Просрочено: {n}', { n: overdue.length })}
              </Typography>
              <Button size="small" onClick={() => overdue.forEach((it) => moveItem(snap, it, key))}>
                {tr('Всё на сегодня')}
              </Button>
            </Box>
            {overdue.map((it) => (
              <TaskRow key={it.id} it={it} snap={snap} hour12={cfg.format.hour12} onEdit={editor.open} />
            ))}
            <Box sx={{ borderTop: `1px solid ${t.m3.outlineVariant}`, my: 0.5 }} />
          </>
        )}
        {items.length === 0 && overdue.length === 0 && (
          <Box sx={{ textAlign: 'center', color: t.m3.onSurfaceVariant, py: 3 }}>
            <EventNoteRounded sx={{ fontSize: 36, opacity: 0.5 }} />
            <Typography variant="body2">{tr('Заметок на этот день нет')}</Typography>
          </Box>
        )}
        {items.map((it) => (
          // Сегодня закончившиеся события стоят внизу и приглушены
          <Box key={it.id} data-past={isToday && isPast(it, nowMs) ? '1' : undefined} sx={{ opacity: isToday && isPast(it, nowMs) ? 0.5 : 1, transition: 'opacity .2s', '&:hover': { opacity: 1 } }}>
            {it.kind === 'local' ? <TaskRow it={it} snap={snap} hour12={cfg.format.hour12} onEdit={editor.open} /> : <ExternalItem it={it} hour12={cfg.format.hour12} />}
          </Box>
        ))}
        <Button size="small" startIcon={<EditNoteRounded />} onClick={() => editor.openNew(key)} sx={{ alignSelf: 'flex-start' }}>
          {tr('Подробная задача…')}
        </Button>
      </Box>
      {editor.element}

      {upcoming.length > 0 && (
        <Box>
          <Typography variant="subtitle2" sx={{ fontWeight: 600, mb: 0.75 }}>
            {tr('Ближайшие заметки')}
          </Typography>
          <Box sx={{ display: 'flex', flexDirection: 'column', gap: 0.5 }}>
            {upcoming.map(({ key: k, items: dayItems }) => {
              const d = parseKey(k)
              const open = dayItems.filter((n) => !n.done && !n.repeat)
              return (
                <Box
                  key={k}
                  component="button"
                  onClick={() => onSelect(d)}
                  sx={{
                    all: 'unset',
                    cursor: 'pointer',
                    display: 'flex',
                    gap: 1.5,
                    alignItems: 'baseline',
                    p: 0.75,
                    borderRadius: 2,
                    '&:hover': { bgcolor: t.m3.surfaceContainerHigh }
                  }}
                >
                  <Typography variant="body2" sx={{ width: 92, flexShrink: 0, color: t.m3.primary, fontWeight: 600 }}>
                    {new Intl.DateTimeFormat(locale(), { day: 'numeric', month: 'short', weekday: 'short' }).format(d)}
                  </Typography>
                  <Typography variant="body2" noWrap sx={{ color: t.m3.onSurfaceVariant }}>
                    {open[0].title}
                    {open.length > 1 ? tr(' · ещё {n}', { n: open.length - 1 }) : ''}
                  </Typography>
                </Box>
              )
            })}
          </Box>
        </Box>
      )}
    </Paper>
  )
}

// ---------------------------------------------------------------- app
function CalendarApp() {
  const [cfg] = useConfig()
  const systemDark = useSystemDark()
  const snap = useEvents()
  const notes = snap.notes
  const today = useToday()
  const [selected, setSelected] = useState(() => {
    const k = new URLSearchParams(location.hash.slice(1)).get('date')
    return k ? parseKey(k) : new Date()
  })
  const [view, setView] = useState(() => ({ y: selected.getFullYear(), m: selected.getMonth() }))

  const select = (d: Date) => {
    setSelected(d)
    setView({ y: d.getFullYear(), m: d.getMonth() })
  }
  // Запрос на редактирование задачи: из hash (#date=…&edit=id) или событием из main
  const [editRequest, setEditRequest] = useState<{ key: string; id: string } | null>(() => {
    const p = new URLSearchParams(location.hash.slice(1))
    const d = p.get('date')
    const e = p.get('edit')
    return d && e ? { key: d, id: e } : null
  })
  useEffect(
    () =>
      window.api.onGotoDate((k, editId) => {
        select(parseKey(k))
        if (editId) setEditRequest({ key: k, id: editId })
      }),
    []
  )

  const shiftMonth = (delta: number) => setView((v) => {
    const d = new Date(v.y, v.m + delta, 1)
    return { y: d.getFullYear(), m: d.getMonth() }
  })

  // Клавиатура: стрелки — дни, PageUp/PageDown — месяцы, Home — сегодня
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement | null)?.closest?.('input, textarea, [role=dialog]')) return
      const step: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 }
      if (e.key in step) {
        e.preventDefault()
        select(new Date(selected.getFullYear(), selected.getMonth(), selected.getDate() + step[e.key]))
      } else if (e.key === 'PageUp' || e.key === 'PageDown') {
        e.preventDefault()
        select(new Date(selected.getFullYear(), selected.getMonth() + (e.key === 'PageUp' ? -1 : 1), Math.min(selected.getDate(), 28)))
      } else if (e.key === 'Home') {
        select(new Date())
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [selected])

  if (cfg) setLang(cfg.language)
  if (cfg) setMainZone(cfg.local.timeZone)
  useEffect(() => {
    document.title = tr('Календарь — Мировое время')
  })
  const dark = cfg ? resolveDark(cfg.theme.mode, systemDark) : systemDark
  const seed = cfg?.theme.seedColor ?? '#3F51B5'
  const theme = useMemo(() => buildMuiTheme(seed, dark), [seed, dark])
  useEffect(() => applyColorScheme(dark), [dark])
  const c = theme.m3

  const doy = dayOfYear(selected)
  const total = daysInYear(selected.getFullYear())
  const monthNotes = Object.entries(notes).filter(([k]) => k.startsWith(`${view.y}-${String(view.m + 1).padStart(2, '0')}`)).reduce((s, [, l]) => s + l.length, 0)

  return (
    <ThemeProvider theme={theme}>
      <CssBaseline />
      {cfg && (
        <Box sx={{ height: '100vh', display: 'flex', gap: 2, p: 2, bgcolor: c.surface, color: c.onSurface }}>
          <Paper sx={{ flex: 1, minWidth: 0, p: 2.5, borderRadius: 6, bgcolor: c.surfaceContainerLow, border: `1px solid ${c.outlineVariant}`, display: 'flex', flexDirection: 'column', gap: 1.5 }}>
            <Box sx={{ display: 'flex', alignItems: 'center', gap: 1 }}>
              <Box sx={{ flex: 1 }}>
                <Typography variant="h5" sx={{ fontWeight: 500 }}>
                  {monthTitle(view.y, view.m)}
                </Typography>
                <Typography variant="body2" sx={{ color: c.onSurfaceVariant }}>
                  {monthNotes ? tr('Заметок в этом месяце: {n}', { n: monthNotes }) : tr('Нажмите на день, чтобы посмотреть или добавить заметки')}
                </Typography>
              </Box>
              <Button variant="outlined" startIcon={<TodayRounded />} onClick={() => select(new Date())}>
                {tr('Сегодня')}
              </Button>
              <IconButton onClick={() => shiftMonth(-1)} title={tr('Предыдущий месяц (PageUp)')}>
                <ChevronLeftRounded />
              </IconButton>
              <IconButton onClick={() => shiftMonth(1)} title={tr('Следующий месяц (PageDown)')}>
                <ChevronRightRounded />
              </IconButton>
            </Box>

            <MonthGrid year={view.y} month={view.m} selected={selected} today={today} snap={snap} cfg={cfg} onSelect={select} />

            <Box sx={{ display: 'flex', gap: 1, flexWrap: 'wrap' }}>
              {[
                cap(new Intl.DateTimeFormat(locale(), { weekday: 'long' }).format(selected)),
                tr('Неделя {n}', { n: isoWeek(selected) }),
                tr('День {n} из {total}', { n: doy, total }),
                tr('До конца года: {n}', { n: total - doy })
              ].map((s) => (
                <Box key={s} sx={{ px: 1.5, py: 0.5, borderRadius: 2, bgcolor: hexToRgba(c.secondaryContainer, 0.7), color: c.onSecondaryContainer, fontSize: 13, fontWeight: 500 }}>
                  {s}
                </Box>
              ))}
            </Box>
          </Paper>

          <NotesPanel date={selected} snap={snap} cfg={cfg} today={today} onSelect={select} editRequest={editRequest} />
        </Box>
      )}
    </ThemeProvider>
  )
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <CalendarApp />
  </StrictMode>
)
