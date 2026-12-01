// Бейджи карточек: самый компактный вид каждого блока — время, дата, Pomodoro, чек-лист.
// Горизонтальный (в строку) и вертикальный (столбиком, как на фитнес-браслете). Клик раскрывает карточку целиком.
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import Box from '@mui/material/Box'
import CircularProgress from '@mui/material/CircularProgress'
import CheckRounded from '@mui/icons-material/CheckRounded'
import CloseFullscreenRounded from '@mui/icons-material/CloseFullscreenRounded'
import { activeProfile, type AppConfig, type CardKind } from '@shared/config'
import { locale, tr } from '@shared/i18n'
import { dateKey, itemsForDay, type EventsSnapshot } from '../../../shared/events'
import { displayMs, formatClock, progressOf, type PomodoroState } from '../../../shared/pomodoro'
import { fontStack } from '../lib/fonts'
import { hexToRgba } from '../lib/theme'
import { formatTime, mainZone } from '../lib/time'
import { draggedRecently } from '../lib/useWindowDrag'
import { phaseColor } from './Pomodoro'
import { clockModels, type Visuals } from './WorldClock'

const BADGE_TITLES: Record<CardKind, string> = {
  clocks: 'Часы',
  calendar: 'Календарь',
  pomodoro: 'Pomodoro',
  checklist: 'Чек-лист'
}

/** Через сколько после ухода курсора раскрытая карточка сама сворачивается обратно в бейдж */
const AUTO_COLLAPSE_MS = 6000

interface BadgeProps {
  cfg: AppConfig
  v: Visuals
  now: Date
  today: Date
  snap: EventsSnapshot
  pomo: PomodoroState
}

/** Размеры текста бейджа: мелкий — как подписи виджета, крупный — как дополнительные часы */
function sizes(cfg: AppConfig) {
  const fs = Math.max(10, cfg.fonts.label.size)
  return { fs, big: Math.round(Math.max(fs * 1.7, cfg.fonts.secondary.size * 0.9)) }
}

/** Оболочка бейджа: подложка в стиле виджета; за бейдж целиком можно тянуть окно, клик — раскрыть карточку */
function Shell({ kind, cfg, v, vertical, onOpen, children }: { kind: CardKind; cfg: AppConfig; v: Visuals; vertical: boolean; onOpen: () => void; children: ReactNode }) {
  const { fs } = sizes(cfg)
  return (
    <Box
      data-badge={kind}
      data-block={kind}
      data-vertical={vertical ? '1' : '0'}
      data-drag-handle="1"
      title={`${tr(BADGE_TITLES[kind])} — ${tr('нажмите, чтобы раскрыть')}`}
      onClick={() => {
        // Отпускание после перетаскивания — не клик
        if (!draggedRecently()) onOpen()
      }}
      onContextMenu={(e) => {
        e.preventDefault()
        window.api.showCardMenu(kind)
      }}
      sx={{
        position: 'relative',
        display: 'inline-flex',
        flexDirection: vertical ? 'column' : 'row',
        alignItems: vertical ? 'center' : 'baseline',
        justifyContent: 'center',
        gap: vertical ? 0.25 : 0.75,
        alignSelf: 'flex-start',
        // В выровненных колонках последний блок растягивается — бейдж остаётся своего размера
        flex: '0 0 auto !important',
        px: `${Math.round(cfg.layout.padding * (vertical ? 0.7 : 0.9))}px`,
        py: `${Math.round(cfg.layout.padding * (vertical ? 0.6 : 0.4))}px`,
        minWidth: vertical ? fs * 3.6 : 0,
        borderRadius: `${Math.min(cfg.layout.radius, vertical ? 18 : 999)}px`,
        bgcolor: v.surface(v.c.surfaceContainer),
        backgroundImage: v.gloss,
        boxShadow: v.rim,
        border: v.border,
        backdropFilter: v.backdrop,
        color: v.textColor(v.c.onSurface),
        textShadow: v.textShadow,
        fontFamily: fontStack(cfg.fonts.family),
        fontVariantNumeric: 'tabular-nums',
        whiteSpace: 'nowrap',
        lineHeight: 1.05,
        cursor: 'pointer',
        userSelect: 'none',
        transition: 'transform .12s',
        '&:hover': { transform: 'scale(1.03)' }
      }}
    >
      {children}
    </Box>
  )
}

function ClockBadge({ cfg, v, now, onOpen }: BadgeProps & { onOpen: () => void }) {
  const b = cfg.badges.clocks
  const { fs, big } = sizes(cfg)
  const m = clockModels(cfg)[0] ?? { timeZone: mainZone(), name: '' }
  const t = formatTime(now, m.timeZone, cfg.format.hour12, b.seconds)
  const [hh, mm] = t.hm.split(':')
  const muted = v.textColor(v.c.onSurfaceVariant)
  const small = { fontSize: fs, fontWeight: 500, color: muted } as const
  const digits = { fontSize: big, fontWeight: cfg.fonts.secondary.weight } as const
  return (
    <Shell kind="clocks" cfg={cfg} v={v} vertical={b.vertical} onOpen={onOpen}>
      {b.vertical ? (
        <>
          <Box data-part="hours" sx={{ ...digits, fontSize: Math.round(big * 1.15), lineHeight: 0.95 }}>{hh}</Box>
          <Box data-part="minutes" sx={{ ...digits, fontSize: Math.round(big * 1.15), lineHeight: 0.95, color: v.textColor(v.c.primary) }}>{mm}</Box>
          {t.seconds !== null && <Box data-part="seconds" sx={small}>{t.seconds}</Box>}
          {t.period && <Box sx={small}>{t.period}</Box>}
          {b.city && m.name && <Box data-part="city" sx={{ ...small, maxWidth: fs * 6, overflow: 'hidden', textOverflow: 'ellipsis' }}>{m.name}</Box>}
        </>
      ) : (
        <>
          <Box data-part="time" sx={digits}>
            {t.hm}
            {t.seconds !== null && <Box component="span" data-part="seconds" sx={{ fontSize: '0.55em', opacity: 0.75, ml: '0.1em' }}>:{t.seconds}</Box>}
            {t.period && <Box component="span" sx={{ fontSize: '0.45em', ml: '0.3em', opacity: 0.85 }}>{t.period}</Box>}
          </Box>
          {b.city && m.name && <Box data-part="city" sx={small}>{m.name}</Box>}
        </>
      )}
    </Shell>
  )
}

function CalendarBadge({ cfg, v, today, snap, onOpen }: BadgeProps & { onOpen: () => void }) {
  const b = cfg.badges.calendar
  const { fs, big } = sizes(cfg)
  const part = (o: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(locale(), o).format(today).replace('.', '')
  const weekday = part({ weekday: 'short' })
  const month = part({ month: 'short' })
  const key = dateKey(today)
  const special = snap.days[key]
  const busy = b.dot && itemsForDay(snap, cfg, key).some((it) => !it.done)
  const accent = v.textColor(special || today.getDay() === 0 || today.getDay() === 6 ? cfg.calendar.weekendColor || v.c.tertiary : v.c.primary)
  const muted = v.textColor(v.c.onSurfaceVariant)
  const small = { fontSize: fs, fontWeight: 500, color: muted } as const
  const dot = busy ? <Box data-part="dot" sx={{ width: 6, height: 6, borderRadius: '50%', bgcolor: cfg.calendar.eventColor || v.c.primary, ...(b.vertical ? { position: 'absolute', top: 7, right: 7 } : { alignSelf: 'center' }) }} /> : null
  return (
    <Shell kind="calendar" cfg={cfg} v={v} vertical={b.vertical} onOpen={onOpen}>
      {b.weekday && <Box data-part="weekday" sx={{ fontSize: fs, fontWeight: 700, color: accent, textTransform: 'uppercase', letterSpacing: 0.6 }}>{weekday}</Box>}
      <Box data-part="day" sx={{ fontSize: b.vertical ? Math.round(big * 1.25) : big, fontWeight: 600, lineHeight: 1 }}>{today.getDate()}</Box>
      {b.month && <Box data-part="month" sx={small}>{month}</Box>}
      {b.year && <Box data-part="year" sx={small}>{today.getFullYear()}</Box>}
      {dot}
    </Shell>
  )
}

function PomodoroBadge({ cfg, v, now, pomo: s, onOpen }: BadgeProps & { onOpen: () => void }) {
  const b = cfg.badges.pomodoro
  const { fs, big } = sizes(cfg)
  const idle = s.phase === 'idle'
  const color = phaseColor(cfg, v.c, s)
  const ms = idle ? activeProfile(cfg).work * 60_000 : displayMs(s, now.getTime())
  const pct = idle ? 0 : progressOf(s, now.getTime()) * 100
  const ring = Math.round(b.vertical ? big * 1.5 : big * 0.95)
  return (
    <Shell kind="pomodoro" cfg={cfg} v={v} vertical={b.vertical} onOpen={onOpen}>
      <Box data-part="ring" sx={{ position: 'relative', width: ring, height: ring, alignSelf: 'center', flexShrink: 0 }}>
        <CircularProgress variant="determinate" value={100} size={ring} thickness={5} sx={{ position: 'absolute', color: hexToRgba(color, 0.25) }} />
        <CircularProgress variant="determinate" value={pct} size={ring} thickness={5} sx={{ position: 'absolute', color, '& circle': { strokeLinecap: 'round' } }} />
      </Box>
      <Box data-part="time" sx={{ fontSize: b.vertical ? fs + 3 : Math.round(big * 0.8), fontWeight: 600, alignSelf: 'center' }}>{formatClock(ms)}</Box>
    </Shell>
  )
}

function ChecklistBadge({ cfg, v, onOpen }: BadgeProps & { onOpen: () => void }) {
  const b = cfg.badges.checklist
  const { fs, big } = sizes(cfg)
  const total = cfg.checklist.items.length
  const done = cfg.checklist.items.filter((x) => x.done).length
  const muted = v.textColor(v.c.onSurfaceVariant)
  return (
    <Shell kind="checklist" cfg={cfg} v={v} vertical={b.vertical} onOpen={onOpen}>
      {b.vertical ? (
        <>
          <CheckRounded sx={{ fontSize: fs + 6, color: v.textColor(v.c.primary) }} />
          <Box data-part="done" sx={{ fontSize: Math.round(big * 1.15), fontWeight: 600, lineHeight: 1 }}>{done}</Box>
          <Box data-part="total" sx={{ fontSize: fs, fontWeight: 500, color: muted }}>{tr('из {n}', { n: total })}</Box>
        </>
      ) : (
        <>
          <CheckRounded sx={{ fontSize: Math.round(big * 0.8), alignSelf: 'center', color: v.textColor(v.c.primary) }} />
          <Box data-part="done" sx={{ fontSize: Math.round(big * 0.8), fontWeight: 600 }}>
            {done}
            <Box component="span" data-part="total" sx={{ fontSize: '0.7em', fontWeight: 500, color: muted }}> / {total}</Box>
          </Box>
        </>
      )}
    </Shell>
  )
}

/**
 * Место блока в виджете: если для него включён вид «Бейдж», вместо карточки рисуется бейдж. Клик по бейджу
 * раскрывает карточку на месте; свернуть — кнопкой в углу, либо она свернётся сама, когда курсор уйдёт.
 */
export function BadgeSlot({ kind, children, ...p }: BadgeProps & { kind: CardKind; children: ReactNode }) {
  const { cfg, v } = p
  const on = cfg.badges[kind].on
  const [open, setOpen] = useState(false)
  const timer = useRef(0)
  const sent = useRef(false)
  useEffect(() => {
    if (!on) setOpen(false)
  }, [on])
  // Окну отдельной карточки main должен узнать о раскрытии раньше, чем придёт новый размер: раскрытая карточка
  // временно лежит поверх соседних и после сворачивания возвращается на своё место
  useLayoutEffect(() => {
    const expanded = on && open
    if (expanded !== sent.current) {
      sent.current = expanded
      window.api.cardExpanded(expanded)
    }
  }, [on, open])
  useEffect(() => () => clearTimeout(timer.current), [])

  if (!on) return <>{children}</>
  if (!open) {
    const props = { ...p, onOpen: () => setOpen(true) }
    return kind === 'clocks' ? <ClockBadge {...props} /> : kind === 'calendar' ? <CalendarBadge {...props} /> : kind === 'pomodoro' ? <PomodoroBadge {...props} /> : <ChecklistBadge {...props} />
  }
  const fs = Math.max(10, cfg.fonts.label.size)
  return (
    <Box
      data-badge-open={kind}
      onMouseEnter={() => clearTimeout(timer.current)}
      onMouseLeave={() => {
        clearTimeout(timer.current)
        timer.current = window.setTimeout(() => {
          // Пока в карточке что-то печатают, не сворачиваем
          if (!(document.activeElement as HTMLElement | null)?.matches?.('input, textarea')) setOpen(false)
        }, AUTO_COLLAPSE_MS)
      }}
      sx={{ position: 'relative', display: 'flex', flexDirection: 'column', gap: `${cfg.layout.gap}px`, minWidth: 0 }}
    >
      {children}
      <Box
        component="button"
        data-badge-collapse={kind}
        title={tr('Свернуть в бейдж')}
        onClick={() => setOpen(false)}
        sx={{
          all: 'unset',
          position: 'absolute',
          top: -6,
          left: -6,
          width: fs + 10,
          height: fs + 10,
          borderRadius: '50%',
          display: 'grid',
          placeItems: 'center',
          cursor: 'pointer',
          bgcolor: v.c.secondaryContainer,
          color: v.c.onSecondaryContainer,
          border: `1px solid ${hexToRgba(v.c.outline, 0.5)}`,
          boxShadow: '0 1px 4px rgba(0,0,0,.3)',
          textShadow: 'none',
          '&:hover': { filter: 'brightness(1.1)' }
        }}
      >
        <CloseFullscreenRounded sx={{ fontSize: fs + 2 }} />
      </Box>
    </Box>
  )
}
