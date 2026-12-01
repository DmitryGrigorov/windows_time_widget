// Блоки календаря для виджета и всплывающего окна трея: сетка месяца, повестка, панель дня.
// Оформление берётся из Visuals виджета (прозрачность, стекло, тень текста).
import { useState, type CSSProperties, type ReactNode } from 'react'
import Box from '@mui/material/Box'
import ChevronLeftRounded from '@mui/icons-material/ChevronLeftRounded'
import ChevronRightRounded from '@mui/icons-material/ChevronRightRounded'
import CheckBoxOutlineBlankRounded from '@mui/icons-material/CheckBoxOutlineBlankRounded'
import CheckBoxRounded from '@mui/icons-material/CheckBoxRounded'
import VideocamRounded from '@mui/icons-material/VideocamRounded'
import AddRounded from '@mui/icons-material/AddRounded'
import type { AppConfig, CardKind } from '@shared/config'
import { locale, tr } from '@shared/i18n'
import { agendaDays, dateKey, dayDots, horizonDays, itemsForDay, timeRange, type AgendaItem, type EventsSnapshot } from '../../../shared/events'
import { isoWeek, longDate, monthMatrix, monthTitle, quickAddNote, relativeDays, sameDay, useMinute, weekdayNames } from '../lib/calendar'
import { isPast, orderByNow } from '../../../shared/events'
import { hexToRgba } from '../lib/theme'
import { fontStack } from '../lib/fonts'
import { FocusButton } from './Pomodoro'
import FlagRounded from '@mui/icons-material/FlagRounded'
import RepeatRounded from '@mui/icons-material/RepeatRounded'
import { moveItem, toggleItemDone } from '../lib/calendar'
import { priorityColor, REPEAT_LABELS } from '../lib/tasksUi'
import { parseKey, overdueItems } from '../../../shared/events'
import { parseTask } from '../../../shared/taskParse'
import type { Visuals } from './WorldClock'

const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1)

/** Цвета выходных/событий: свои из настроек или из темы */
export function calendarColors(cfg: AppConfig, v: Visuals) {
  return {
    weekend: cfg.calendar.weekendColor || v.c.tertiary,
    event: cfg.calendar.eventColor || v.c.primary
  }
}

/** Карточка-подложка в стиле виджета */
export function Panel({ cfg, v, framed, children, style, menu }: { cfg: AppConfig; v: Visuals; framed: boolean; children: ReactNode; style?: CSSProperties; menu?: CardKind }) {
  return (
    <Box
      data-block={menu}
      onContextMenu={
        menu &&
        ((e: React.MouseEvent) => {
          if ((e.target as HTMLElement | null)?.closest?.('input, textarea')) return
          e.preventDefault()
          window.api.showCardMenu(menu)
        })
      }
      sx={{
        WebkitAppRegion: 'no-drag',
        px: framed ? `${cfg.layout.padding}px` : 0.5,
        py: framed ? `${Math.round(cfg.layout.padding * 0.75)}px` : 0.5,
        borderRadius: `${cfg.layout.radius}px`,
        bgcolor: framed ? v.surface(v.c.surfaceContainer) : 'transparent',
        backgroundImage: framed ? v.gloss : 'none',
        boxShadow: framed ? v.rim : 'none',
        border: framed ? v.border : 'none',
        backdropFilter: framed ? v.backdrop : 'none',
        color: v.textColor(v.c.onSurface),
        textShadow: v.textShadow,
        fontFamily: fontStack(cfg.fonts.family),
        minWidth: 0,
        ...style
      }}
    >
      {children}
    </Box>
  )
}

/**
 * Прокручиваемый список внутри виджета: тонкая полоса в цветах темы. Класс wcw-scroll нужен
 * перетаскиванию окна (за полосу прокрутки окно не тянется) и тестам.
 */
export const scrollProps = (v: Visuals) => ({
  className: 'wcw-scroll',
  sx: {
    overflowY: 'auto',
    overscrollBehavior: 'contain',
    scrollbarWidth: 'thin',
    scrollbarColor: `${hexToRgba(v.c.onSurfaceVariant, 0.45)} transparent`,
    pr: 0.5
  }
} as const)

const iconBtn = (v: Visuals) => ({
  all: 'unset' as const,
  cursor: 'pointer',
  display: 'grid',
  placeItems: 'center',
  width: 26,
  height: 26,
  borderRadius: '50%',
  color: v.textColor(v.c.onSurfaceVariant),
  transition: 'background-color .15s',
  '&:hover': { bgcolor: hexToRgba(v.c.onSurface, 0.1) },
  '&:focus-visible': { outline: `2px solid ${v.c.primary}`, outlineOffset: 1 }
})

// ---------------------------------------------------------------- сетка месяца
export function MonthGrid({
  cfg,
  v,
  snap,
  today,
  selected,
  onSelect
}: {
  cfg: AppConfig
  v: Visuals
  snap: EventsSnapshot
  today: Date
  selected: Date
  onSelect: (d: Date) => void
}) {
  const { c } = v
  const colors = calendarColors(cfg, v)
  const [view, setView] = useState(() => ({ y: selected.getFullYear(), m: selected.getMonth() }))
  const ws = cfg.calendar.weekStart
  const weeks = monthMatrix(view.y, view.m, ws).filter((w) => cfg.calendar.showAdjacent || w.some((d) => d.getMonth() === view.m))
  const names = weekdayNames(ws).map((n) => n.slice(0, 2))
  const fs = Math.max(10, cfg.fonts.label.size)
  const cell = Math.round(fs * 2.25)
  const showWeeks = cfg.calendar.showWeekNumbers
  const shift = (delta: number) =>
    setView((p) => {
      const d = new Date(p.y, p.m + delta, 1)
      return { y: d.getFullYear(), m: d.getMonth() }
    })
  const isCurrentMonth = view.y === today.getFullYear() && view.m === today.getMonth()

  return (
    <Box>
      <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.5, mb: 0.5 }}>
        <Box
          component="button"
          onClick={() => window.api.openCalendar(dateKey(selected))}
          title={tr('Открыть календарь и заметки')}
          sx={{ all: 'unset', cursor: 'pointer', flex: 1, fontSize: fs + 1, fontWeight: 600, color: v.textColor(c.onSurface), '&:hover': { color: v.textColor(c.primary) } }}
        >
          {monthTitle(view.y, view.m)}
        </Box>
        {!isCurrentMonth && (
          <Box
            component="button"
            onClick={() => {
              setView({ y: today.getFullYear(), m: today.getMonth() })
              onSelect(today)
            }}
            sx={{ all: 'unset', cursor: 'pointer', fontSize: fs - 1, px: 1, py: 0.25, borderRadius: 2, color: v.textColor(c.primary), border: `1px solid ${hexToRgba(c.primary, 0.5)}` }}
          >
            {tr('Сегодня')}
          </Box>
        )}
        <Box component="button" sx={iconBtn(v)} onClick={() => shift(-1)} title={tr('Предыдущий месяц (PageUp)')}>
          <ChevronLeftRounded sx={{ fontSize: fs + 6 }} />
        </Box>
        <Box component="button" sx={iconBtn(v)} onClick={() => shift(1)} title={tr('Следующий месяц (PageDown)')}>
          <ChevronRightRounded sx={{ fontSize: fs + 6 }} />
        </Box>
      </Box>
      <Box sx={{ display: 'grid', gridTemplateColumns: `${showWeeks ? `${Math.round(fs * 1.6)}px ` : ''}repeat(7, ${cell}px)`, rowGap: 0.25, columnGap: 0.25 }}>
        {showWeeks && <Box />}
        {names.map((n, i) => {
          const dow = (i + ws) % 7
          return (
            <Box key={n} sx={{ textAlign: 'center', fontSize: fs * 0.8, fontWeight: 600, color: v.textColor(cfg.calendar.highlightWeekends && (dow === 0 || dow === 6) ? colors.weekend : c.onSurfaceVariant), opacity: 0.85 }}>
              {n}
            </Box>
          )
        })}
        {weeks.map((week) => [
          showWeeks && (
            <Box key={`w${dateKey(week[0])}`} title={tr('Неделя {n}', { n: isoWeek(week[ws === 1 ? 0 : 1]) })} sx={{ display: 'grid', placeItems: 'center', fontSize: fs * 0.75, color: v.textColor(c.onSurfaceVariant), opacity: 0.75, fontVariantNumeric: 'tabular-nums' }}>
              {isoWeek(week[ws === 1 ? 0 : 1])}
            </Box>
          ),
          ...week.map((d) => {
            const key = dateKey(d)
            const inMonth = d.getMonth() === view.m
            const isToday = sameDay(d, today)
            const isSel = sameDay(d, selected)
            const info = snap.days[key]
            const off = info?.kind === 'holiday' || info?.kind === 'dayoff'
            const weekend = (d.getDay() === 0 || d.getDay() === 6) && info?.kind !== 'workday'
            const red = cfg.calendar.highlightWeekends && (off || weekend)
            const dots = dayDots(snap, cfg, key)
            const title = [cap(longDate(d)), info ? tr(info.name) : '', dots.length ? tr('Событий: {n}', { n: itemsForDay(snap, cfg, key).length }) : ''].filter(Boolean).join(' · ')
            return (
              <Box
                key={key}
                component="button"
                onClick={() => onSelect(d)}
                onDoubleClick={() => window.api.openCalendar(key)}
                title={title}
                sx={{
                  all: 'unset',
                  cursor: 'pointer',
                  height: cell,
                  display: 'flex',
                  flexDirection: 'column',
                  alignItems: 'center',
                  justifyContent: 'center',
                  gap: '2px',
                  borderRadius: `${Math.round(cell * 0.35)}px`,
                  visibility: inMonth || cfg.calendar.showAdjacent ? 'visible' : 'hidden',
                  opacity: inMonth ? 1 : 0.5,
                  outline: isSel && !isToday ? `1.5px solid ${v.textColor(c.primary)}` : 'none',
                  outlineOffset: -1.5,
                  transition: 'background-color .15s',
                  '&:hover': { bgcolor: hexToRgba(c.onSurface, 0.08) },
                  '&:focus-visible': { outline: `2px solid ${c.primary}`, outlineOffset: -2 }
                }}
              >
                {/* Сегодня — акцентная капсула primary */}
                <Box
                  sx={{
                    minWidth: Math.round(cell * 0.92),
                    height: Math.round(cell * 0.6),
                    borderRadius: 999,
                    display: 'grid',
                    placeItems: 'center',
                    fontSize: fs,
                    fontVariantNumeric: 'tabular-nums',
                    fontWeight: isToday ? 700 : off ? 600 : 400,
                    bgcolor: isToday ? c.primary : 'transparent',
                    color: isToday ? c.onPrimary : v.textColor(red ? colors.weekend : c.onSurface),
                    textShadow: isToday ? 'none' : undefined,
                    textDecoration: info?.kind === 'short' ? 'underline dotted' : 'none',
                    textUnderlineOffset: 3
                  }}
                >
                  {d.getDate()}
                </Box>
                <Box sx={{ display: 'flex', gap: '2px', height: 4 }}>
                  {dots.map((col, i) => (
                    <Box key={i} sx={{ width: 4, height: 4, borderRadius: '50%', bgcolor: col }} />
                  ))}
                </Box>
              </Box>
            )
          })
        ])}
      </Box>
    </Box>
  )
}

// ---------------------------------------------------------------- пункт повестки
export function AgendaRow({ it, cfg, v, snap, dense = false, past = false }: { it: AgendaItem; cfg: AppConfig; v: Visuals; snap: EventsSnapshot; dense?: boolean; past?: boolean }) {
  const { c } = v
  const fs = Math.max(10, cfg.fonts.label.size)
  const canCheck = it.kind === 'local'
  const open = () => it.kind === 'local' && it.noteId && window.api.openCalendar(it.baseDateKey ?? it.dateKey, it.noteId)
  return (
    // Название — на всю ширину строки (кнопки не сжимают его в столбик), действия — второй строкой рядом
    // со временем. Второстепенные «На сегодня» / «Фокус» в плотной повестке видны при наведении (прогрессивное раскрытие)
    <Box
      data-past={past ? '1' : undefined}
      sx={{
        display: 'flex',
        alignItems: 'flex-start',
        gap: 0.75,
        py: dense ? 0.25 : 0.5,
        px: 0.5,
        mx: -0.5,
        borderRadius: 2,
        // Закончившееся событие — приглушённо (при наведении читается нормально)
        opacity: past ? 0.5 : 1,
        transition: 'background-color .15s, opacity .2s',
        '&:hover': { bgcolor: hexToRgba(c.onSurface, 0.06), ...(past && { opacity: 0.9 }) },
        '& .row-secondary': dense ? { opacity: 0, transition: 'opacity .15s' } : {},
        '&:hover .row-secondary, &:focus-within .row-secondary': { opacity: 1 }
      }}
    >
      {canCheck ? (
        <Box
          component="button"
          onClick={() => toggleItemDone(snap, it, !it.done)}
          title={it.done ? tr('Отметить невыполненной') : tr('Отметить выполненной')}
          aria-label={it.done ? tr('Отметить невыполненной') : tr('Отметить выполненной')}
          aria-pressed={it.done}
          sx={{
            all: 'unset',
            cursor: 'pointer',
            display: 'grid',
            placeItems: 'center',
            // Зона клика не меньше 24×24 (WCAG 2.2 Target Size), значок — прежнего размера
            minWidth: 24,
            minHeight: 24,
            m: '-3px -3px -3px -4px',
            borderRadius: 1.5,
            color: v.textColor(it.color),
            opacity: it.done ? 0.6 : 1,
            '&:hover': { bgcolor: hexToRgba(it.color, 0.16) },
            '&:focus-visible': { outline: `2px solid ${c.primary}`, outlineOffset: 1 }
          }}
        >
          {it.done ? <CheckBoxRounded sx={{ fontSize: fs + 5 }} /> : <CheckBoxOutlineBlankRounded sx={{ fontSize: fs + 5 }} />}
        </Box>
      ) : (
        <Box sx={{ width: 4, alignSelf: 'stretch', minHeight: fs + 4, borderRadius: 2, bgcolor: it.color, mx: '5px' }} />
      )}
      <Box sx={{ flex: 1, minWidth: 0 }}>
        <Box
          onClick={open}
          title={it.kind === 'local' ? tr('Нажмите, чтобы изменить') : it.title}
          sx={{
            fontSize: fs,
            fontWeight: 500,
            lineHeight: 1.3,
            cursor: it.kind === 'local' ? 'pointer' : 'default',
            textDecoration: it.done ? 'line-through' : 'none',
            opacity: it.done ? 0.55 : 1,
            overflow: 'hidden',
            textOverflow: 'ellipsis',
            whiteSpace: dense ? 'nowrap' : 'normal',
            overflowWrap: 'anywhere'
          }}
        >
          {it.priority && <FlagRounded sx={{ fontSize: fs, color: priorityColor(it.priority, c.primary), mr: 0.4, verticalAlign: '-0.15em' }} />}
          {it.title}
        </Box>
        <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.75, flexWrap: 'wrap', rowGap: 0.25, mt: 0.15 }}>
          <Box
            sx={{
              flex: '1 1 auto',
              minWidth: 0,
              fontSize: fs * 0.85,
              color: v.textColor(it.overdue ? c.error : c.onSurfaceVariant),
              opacity: it.done ? 0.55 : 1,
              fontVariantNumeric: 'tabular-nums',
              display: 'flex',
              alignItems: 'center',
              gap: 0.5,
              flexWrap: 'wrap'
            }}
          >
            {it.overdue ? tr('просрочено · {d}', { d: new Intl.DateTimeFormat(locale(), { day: 'numeric', month: 'short' }).format(parseKey(it.dateKey)) }) : timeRange(it, cfg.format.hour12)}
            {it.kind === 'external' ? ` · ${it.sourceName}` : ''}
            {it.repeat && <RepeatRounded sx={{ fontSize: fs * 0.95 }} titleAccess={tr(REPEAT_LABELS[it.repeat])} />}
            {(it.tags ?? []).slice(0, 3).map((tag) => (
              <Box key={tag} component="span" sx={{ color: v.textColor(c.tertiary), fontWeight: 600 }}>
                #{tag}
              </Box>
            ))}
          </Box>
          {(it.overdue || (it.joinUrl && !it.done) || !it.done) && (
            <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.5, flexShrink: 0, ml: 'auto' }}>
              {it.overdue && (
                <Box
                  component="button"
                  className="row-secondary"
                  onClick={() => moveItem(snap, it, dateKey(new Date()))}
                  title={tr('Перенести на сегодня')}
                  sx={{
                    all: 'unset',
                    cursor: 'pointer',
                    px: 0.75,
                    py: 0.2,
                    borderRadius: 999,
                    fontSize: fs * 0.8,
                    fontWeight: 600,
                    color: c.primary,
                    border: `1px solid ${hexToRgba(c.primary, 0.5)}`,
                    textShadow: 'none',
                    '&:hover': { bgcolor: hexToRgba(c.primary, 0.12) },
                    '&:focus-visible': { outline: `2px solid ${c.primary}`, outlineOffset: 1 }
                  }}
                >
                  {tr('На сегодня')}
                </Box>
              )}
              <Box className="row-secondary" sx={{ display: 'flex' }}>
                <FocusButton it={it} c={c} fs={fs} />
              </Box>
              {it.joinUrl && !it.done && (
                <Box
                  component="button"
                  onClick={() => window.api.openExternal(it.joinUrl)}
                  title={tr('Подключиться ({service})', { service: it.joinService })}
                  sx={{
                    all: 'unset',
                    cursor: 'pointer',
                    display: 'flex',
                    alignItems: 'center',
                    gap: 0.5,
                    px: 1,
                    py: 0.25,
                    borderRadius: 999,
                    fontSize: fs * 0.85,
                    fontWeight: 600,
                    bgcolor: c.primary,
                    color: c.onPrimary,
                    textShadow: 'none',
                    transition: 'filter .15s',
                    '&:hover': { filter: 'brightness(1.08)' },
                    '&:focus-visible': { outline: `2px solid ${c.onSurface}`, outlineOffset: 1 }
                  }}
                >
                  <VideocamRounded sx={{ fontSize: fs + 2 }} />
                  {tr('Подключиться')}
                </Box>
              )}
            </Box>
          )}
        </Box>
      </Box>
    </Box>
  )
}

/** Заголовок дня: «Сегодня · пт, 27 нояб.» + праздник */
function DayHeader({ cfg, v, snap, d, today }: { cfg: AppConfig; v: Visuals; snap: EventsSnapshot; d: Date; today: Date }) {
  const fs = Math.max(10, cfg.fonts.label.size)
  const info = snap.days[dateKey(d)]
  const short = new Intl.DateTimeFormat(locale(), { weekday: 'short', day: 'numeric', month: 'short' }).format(d)
  return (
    <Box sx={{ display: 'flex', alignItems: 'baseline', gap: 0.75, mt: 0.5 }}>
      <Box sx={{ fontSize: fs * 0.85, fontWeight: 700, textTransform: 'uppercase', letterSpacing: 0.6, color: v.textColor(v.c.primary) }}>{cap(relativeDays(d, today))}</Box>
      <Box sx={{ fontSize: fs * 0.85, color: v.textColor(v.c.onSurfaceVariant) }}>{short}</Box>
      {info && (
        <Box sx={{ fontSize: fs * 0.8, color: v.textColor(calendarColors(cfg, v).weekend), overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>· {tr(info.name)}</Box>
      )}
    </Box>
  )
}

// ---------------------------------------------------------------- повестка на несколько дней
export function AgendaList({ cfg, v, snap, today, maxWidth = 340, fill = false }: { cfg: AppConfig; v: Visuals; snap: EventsSnapshot; today: Date; maxWidth?: number; fill?: boolean }) {
  const days = agendaDays(snap, cfg, today, horizonDays(cfg.view.agendaHorizon))
  const fs = Math.max(10, cfg.fonts.label.size)
  const empty = days.every((d) => d.items.length === 0)
  const rows = days.reduce((n, d) => n + 1 + Math.max(1, d.items.length), 0)
  const nowMs = useMinute()
  const todayKey = dateKey(today)
  const sc = scrollProps(v)
  return (
    // fill — колонка выравнивается по соседней: список занимает её высоту и прокручивается; иначе ограничен по высоте
    <Box sx={{ width: maxWidth, maxWidth, ...(fill && { flex: 1, minHeight: 0, display: 'flex', flexDirection: 'column' }) }}>
      <Box sx={{ display: 'flex', alignItems: 'center', mb: 0.25 }}>
        <Box sx={{ flex: 1, fontSize: fs + 1, fontWeight: 600 }}>{tr('Повестка')}</Box>
        <Box component="button" sx={iconBtn(v)} onClick={() => window.api.openQuickAdd(dateKey(today))} title={tr('Быстрое событие / напоминание…')}>
          <AddRounded sx={{ fontSize: fs + 6 }} />
        </Box>
      </Box>
      <Box className={sc.className} sx={{ ...sc.sx, ...(fill ? { flex: `1 1 ${Math.round(Math.min(rows * fs * 2.7, fs * 16))}px`, minHeight: fs * 6 } : { maxHeight: Math.round(fs * 40) }) }}>
      {days.map(({ key, items: dayItems }) => {
        // В «Сегодня» сверху — невыполненные задачи из прошлых дней
        // …а закончившиеся события уходят вниз (orderByNow) и рисуются приглушённо
        const items = key === todayKey ? [...overdueItems(snap, cfg, key), ...orderByNow(dayItems, nowMs)] : dayItems
        return (
        <Box key={key}>
          <DayHeader cfg={cfg} v={v} snap={snap} d={new Date(+key.slice(0, 4), +key.slice(5, 7) - 1, +key.slice(8, 10))} today={today} />
          {items.length === 0 ? (
            <Box sx={{ fontSize: fs * 0.9, color: v.textColor(v.c.onSurfaceVariant), py: 0.5 }}>{empty ? tr('Ничего не запланировано') : tr('Свободный день')}</Box>
          ) : (
            items.map((it) => <AgendaRow key={it.id} it={it} cfg={cfg} v={v} snap={snap} dense past={key === todayKey && !it.overdue && isPast(it, nowMs)} />)
          )}
        </Box>
        )
      })}
      </Box>
    </Box>
  )
}

// ---------------------------------------------------------------- панель выбранного дня
export function DayPanel({ cfg, v, snap, date, today, width = 300, fill = false }: { cfg: AppConfig; v: Visuals; snap: EventsSnapshot; date: Date; today: Date; width?: number; fill?: boolean }) {
  const key = dateKey(date)
  const nowMs = useMinute()
  const isToday = key === dateKey(today)
  // Сегодня: закончившиеся события — вниз и приглушённо
  const items = isToday ? orderByNow(itemsForDay(snap, cfg, key), nowMs) : itemsForDay(snap, cfg, key)
  const [text, setText] = useState('')
  const fs = Math.max(10, cfg.fonts.label.size)
  const info = snap.days[key]
  const add = () => {
    quickAddNote(snap, key, text)
    setText('')
  }
  const overdue = key === dateKey(today) ? overdueItems(snap, cfg, key) : []
  const preview = (() => {
    if (!text.trim()) return ''
    const p = parseTask(text, new Date())
    const parts = [`«${p.title || '—'}»`]
    if (p.found.date && p.dateKey !== key) parts.push(`📅 ${new Intl.DateTimeFormat(locale(), { weekday: 'short', day: 'numeric', month: 'short' }).format(parseKey(p.dateKey))}`)
    parts.push(p.time ? `🕒 ${p.time}${p.endTime ? `–${p.endTime}` : ''}` : tr('весь день'))
    if (p.priority) parts.push('⚑'.repeat(p.priority))
    if (p.repeat) parts.push(`↻ ${tr(REPEAT_LABELS[p.repeat])}`)
    for (const tag of p.tags) parts.push(`#${tag}`)
    return parts.join(' · ')
  })()
  return (
    <Box sx={{ width, display: 'flex', flexDirection: 'column', gap: 0.75, ...(fill && { flex: 1, minHeight: 0 }) }}>
      <Box>
        <Box sx={{ fontSize: fs * 0.85, fontWeight: 700, textTransform: 'uppercase', letterSpacing: 0.6, color: v.textColor(v.c.primary) }}>{cap(relativeDays(date, today))}</Box>
        <Box sx={{ fontSize: fs + 3, fontWeight: 600, lineHeight: 1.25 }}>{cap(longDate(date))}</Box>
        {info && <Box sx={{ fontSize: fs * 0.9, color: v.textColor(calendarColors(cfg, v).weekend) }}>{tr(info.name)}</Box>}
      </Box>
      {/* Быстрое добавление в один клик: «15:30 Созвон» — событие со временем, иначе задача */}
      <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.5, px: 1, borderRadius: 999, bgcolor: hexToRgba(v.c.surfaceContainerHighest, 0.7), border: `1px solid ${hexToRgba(v.c.outlineVariant, 0.8)}` }}>
        <Box
          component="input"
          value={text}
          onChange={(e: React.ChangeEvent<HTMLInputElement>) => setText(e.target.value)}
          onKeyDown={(e: React.KeyboardEvent) => e.key === 'Enter' && add()}
          placeholder={tr('Новая задача: «завтра 15:00 Созвон !! #работа»')}
          sx={{ all: 'unset', flex: 1, minWidth: 0, py: 0.75, fontSize: fs, color: v.c.onSurface, textShadow: 'none', '&::placeholder': { color: v.c.onSurfaceVariant, opacity: 0.8 } }}
        />
        <Box component="button" sx={iconBtn(v)} onClick={add} title={tr('Добавить')}>
          <AddRounded sx={{ fontSize: fs + 6 }} />
        </Box>
      </Box>
      {/* Как фраза будет понята: дата, время, приоритет, повтор, теги */}
      {preview && <Box sx={{ fontSize: fs * 0.82, color: v.textColor(v.c.primary), px: 1, mt: -0.25 }}>{preview}</Box>}
      {/* fill: список занимает высоту соседней колонки и прокручивается внутри; иначе — не выше 26 строк */}
      <Box className="wcw-scroll" sx={{ ...scrollProps(v).sx, display: 'flex', flexDirection: 'column', ...(fill ? { flex: `1 1 ${Math.round(Math.min((items.length + overdue.length) * fs * 3.4, fs * 14))}px`, minHeight: fs * 5 } : { maxHeight: Math.round(fs * 26) }) }}>
        {overdue.map((it) => (
          <AgendaRow key={it.id} it={it} cfg={cfg} v={v} snap={snap} />
        ))}
        {items.length === 0 && overdue.length === 0 && <Box sx={{ fontSize: fs * 0.9, color: v.textColor(v.c.onSurfaceVariant), py: 1 }}>{tr('Заметок на этот день нет')}</Box>}
        {items.map((it) => (
          <AgendaRow key={it.id} it={it} cfg={cfg} v={v} snap={snap} past={isToday && isPast(it, nowMs)} />
        ))}
      </Box>
    </Box>
  )
}
