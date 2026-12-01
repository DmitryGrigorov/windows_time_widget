// Режимы 2–4: «Часы + повестка», «Часы + сетка месяца», «Split View».
import { useEffect, useState, type ReactNode } from 'react'
import Box from '@mui/material/Box'
import ScheduleRounded from '@mui/icons-material/ScheduleRounded'
import CalendarMonthRounded from '@mui/icons-material/CalendarMonthRounded'
import { effectiveMode, type AppConfig, type CardKind } from '@shared/config'
import { tr } from '@shared/i18n'
import { dateKey, isPast, itemsForDay, orderByNow, type EventsSnapshot } from '../../../shared/events'
import { sameDay, useMinute } from '../lib/calendar'
import { hexToRgba } from '../lib/theme'
import { AgendaList, AgendaRow, DayPanel, MonthGrid, Panel } from './CalendarBlocks'
import { visuals, WorldClock } from './WorldClock'
import { PomodoroCard } from './Pomodoro'
import { CardsRow } from './Cards'
import { BadgeSlot } from './Badges'
import type { PomodoroState } from '../../../shared/pomodoro'

interface Props {
  cfg: AppConfig
  dark: boolean
  now: Date
  today: Date
  snap: EventsSnapshot
  pomo: PomodoroState
}

/** Компактный список дел выбранного дня под сеткой (режим 3) */
export function SelectedDayList({ cfg, snap, date, v }: { cfg: AppConfig; snap: EventsSnapshot; date: Date; v: ReturnType<typeof visuals> }) {
  const nowMs = useMinute()
  const isToday = sameDay(date, new Date(nowMs))
  const items = isToday ? orderByNow(itemsForDay(snap, cfg, dateKey(date)), nowMs) : itemsForDay(snap, cfg, dateKey(date))
  const fs = Math.max(10, cfg.fonts.label.size)
  return (
    <Box sx={{ mt: 0.75, pt: 0.75, borderTop: `1px solid ${hexToRgba(v.c.outlineVariant, 0.6)}`, maxWidth: fs * 22 }}>
      {items.length === 0 ? (
        <Box sx={{ fontSize: fs * 0.9, color: v.textColor(v.c.onSurfaceVariant) }}>{tr('Свободный день')}</Box>
      ) : (
        items.slice(0, 5).map((it) => <AgendaRow key={it.id} it={it} cfg={cfg} v={v} snap={snap} dense past={isToday && isPast(it, nowMs)} />)
      )}
      {items.length > 5 && (
        <Box component="button" onClick={() => window.api.openCalendar(dateKey(date))} sx={{ all: 'unset', cursor: 'pointer', fontSize: fs * 0.85, color: v.textColor(v.c.primary) }}>
          {tr('…ещё {n}', { n: items.length - 5 })}
        </Box>
      )}
    </Box>
  )
}

export function DetailView({ cfg, dark, now, today, snap, pomo }: Props) {
  const v = visuals(cfg, dark)
  const mode = effectiveMode(cfg)
  const framed = cfg.layout.cardStyle !== 'combined'
  const [selected, setSelected] = useState(today)
  const [tab, setTab] = useState<'clock' | 'calendar'>('clock')
  // Новый день — выделение переходит на сегодня
  useEffect(() => setSelected((s) => (sameDay(s, today) ? s : today)), [dateKey(today)])

  const gap = `${cfg.layout.gap}px`
  const equal = cfg.layout.equalColumns
  /** Колонка двухколоночной раскладки: при выравнивании последний блок растягивается до низа соседней колонки */
  /** Панель со списком в выровненной колонке: список растягивается внутри неё и прокручивается */
  const fillStyle = { display: 'flex', flexDirection: 'column' } as const
  const fillSide = equal && cfg.view.blocks === 'side' && cfg.view.showClocks
  const colSx = { display: 'flex', flexDirection: 'column', gap, minWidth: 0, ...(equal && { '& > :last-child': { flexGrow: 1 } }) } as const
  const showClocks = cfg.view.showClocks
  const showCal = cfg.view.showCalendar
  // «Общая» подложка: одна карточка под всем содержимым (часы, Pomodoro, календарь), у блоков своей нет
  const combined = !framed
  /** Блок или его бейдж (вид «Бейдж» включается у каждого блока отдельно и работает во всех раскладках) */
  const slot = (kind: CardKind, node: ReactNode) => (
    <BadgeSlot key={kind} kind={kind} cfg={cfg} v={v} now={now} today={today} snap={snap} pomo={pomo}>
      {node}
    </BadgeSlot>
  )
  const clocks = showClocks ? slot('clocks',
    <Box
      data-block="clocks"
      onContextMenu={(e) => {
        e.preventDefault()
        window.api.showCardMenu('clocks')
      }}
      // Если часы — последний блок короткой колонки, растягивается последняя карточка часов (при расположении колонкой)
      sx={equal ? { display: 'flex', flexDirection: 'column', '& > *': { flexGrow: 1 }, ...(cfg.layout.mode === 'column' && { '& > * > :last-child': { flexGrow: 1 } }) } : undefined}
    >
      <WorldClock cfg={cfg} dark={dark} now={now} bare={combined} />
    </Box>
  ) : null
  const grid = <MonthGrid cfg={cfg} v={v} snap={snap} today={today} selected={selected} onSelect={setSelected} />
  // Встроенный Pomodoro: карточка в общем хабе (в режиме «Отдельное окно» — в своём окне)
  const pm = cfg.pomodoro
  const showFocus = pm.enabled && pm.display === 'embedded' && pm.visible && (pomo.phase !== 'idle' || pm.showWhenIdle)
  const focus = showFocus ? slot('pomodoro',
    <Panel cfg={cfg} v={v} framed={framed} menu="pomodoro">
      <PomodoroCard cfg={cfg} c={v.c} state={pomo} now={now} snap={snap} text={v.textColor} width={Math.max(260, cfg.fonts.label.size * 22)} update={(p) => void window.api.updateConfig(p)} />
    </Panel>
  ) : null

  const wrap = (content: ReactNode) =>
    combined ? (
      <Box
        data-combined="1"
        sx={{
          p: `${cfg.layout.padding}px`,
          borderRadius: `${cfg.layout.radius}px`,
          bgcolor: v.surface(v.c.surfaceContainer),
          backgroundImage: v.gloss,
          border: v.border,
          backdropFilter: v.backdrop
        }}
      >
        {content}
      </Box>
    ) : (
      content
    )

  // Режим 5: ряд карточек
  if (mode === 'cards') return wrap(<CardsRow cfg={cfg} v={v} now={now} today={today} snap={snap} pomo={pomo} selected={selected} onSelect={setSelected} />)

  // Режим 4: слева часы и сетка, справа Pomodoro и повестка выбранного дня
  if (mode === 'split') {
    const gridPanel = <Panel key="g" cfg={cfg} v={v} framed={framed} menu="calendar">{grid}</Panel>
    // Календарь бейджем: один бейдж слева; раскрытый — сетка и дела дня друг под другом
    const calBadge = cfg.badges.calendar.on
    const left = [
      clocks,
      !showCal ? null : calBadge ? slot('calendar', <>{gridPanel}<Panel key="d" cfg={cfg} v={v} framed={framed} menu="calendar"><DayPanel cfg={cfg} v={v} snap={snap} date={selected} today={today} /></Panel></>) : gridPanel
    ].filter(Boolean)
    const right = [focus, showCal && !calBadge ? <Panel key="d" cfg={cfg} v={v} framed={framed} menu="calendar" style={equal ? fillStyle : undefined}><DayPanel cfg={cfg} v={v} snap={snap} date={selected} today={today} fill={equal} /></Panel> : null].filter(Boolean)
    return wrap(
      <Box sx={{ display: 'flex', gap, alignItems: equal ? 'stretch' : 'flex-start' }}>
        {left.length > 0 && <Box data-col="left" sx={colSx}>{left}</Box>}
        {right.length > 0 && <Box data-col="right" sx={colSx}>{right}</Box>}
        {left.length === 0 && right.length === 0 && <Box sx={{ p: 2, color: v.textColor(v.c.onSurfaceVariant), fontSize: 14 }}>{tr('Все блоки скрыты — включите их в настройках')}</Box>}
      </Box>
    )
  }

  const block: ReactNode = !showCal ? null : slot('calendar', mode === 'agenda' ? (
    <Panel cfg={cfg} v={v} framed={framed} menu="calendar" style={fillSide ? fillStyle : undefined}>
      <AgendaList cfg={cfg} v={v} snap={snap} today={today} maxWidth={Math.max(260, cfg.fonts.label.size * 24)} fill={fillSide} />
    </Panel>
  ) : (
    <Panel cfg={cfg} v={v} framed={framed} menu="calendar">
      {grid}
      <SelectedDayList cfg={cfg} snap={snap} date={selected} v={v} />
    </Panel>
  ))

  if (cfg.view.blocks === 'tabs' && clocks && block) {
    const fs = Math.max(10, cfg.fonts.label.size)
    const tabBtn = (id: 'clock' | 'calendar', icon: ReactNode, label: string) => (
      <Box
        component="button"
        onClick={() => setTab(id)}
        sx={{
          all: 'unset',
          cursor: 'pointer',
          display: 'flex',
          alignItems: 'center',
          gap: 0.5,
          px: 1.25,
          py: 0.4,
          borderRadius: 999,
          fontSize: fs,
          fontWeight: 600,
          bgcolor: tab === id ? v.c.secondaryContainer : 'transparent',
          color: tab === id ? v.c.onSecondaryContainer : v.textColor(v.c.onSurfaceVariant)
        }}
      >
        {icon}
        {label}
      </Box>
    )
    return wrap(
      <Box sx={{ display: 'flex', flexDirection: 'column', gap, alignItems: 'flex-start' }}>
        <Box sx={{ WebkitAppRegion: 'no-drag', display: 'flex', gap: 0.5, p: 0.4, borderRadius: 999, bgcolor: hexToRgba(v.c.surfaceContainerHigh, Math.max(0.6, cfg.theme.bgOpacity / 100)), border: v.border }}>
          {tabBtn('clock', <ScheduleRounded sx={{ fontSize: fs + 4 }} />, tr('Часы'))}
          {tabBtn('calendar', <CalendarMonthRounded sx={{ fontSize: fs + 4 }} />, mode === 'agenda' ? tr('Повестка') : tr('Календарь'))}
        </Box>
        {focus}
        {tab === 'clock' ? clocks : block}
      </Box>
    )
  }

  const side = cfg.view.blocks === 'side' && clocks && (focus || block)
  return wrap(
    <Box sx={{ display: 'flex', flexDirection: side ? 'row' : 'column', gap, alignItems: side && !equal ? 'flex-start' : 'stretch' }}>
      {side ? (
        <>
          <Box data-col="left" sx={colSx}>{clocks}</Box>
          <Box data-col="right" sx={colSx}>
            {focus}
            {block}
          </Box>
        </>
      ) : (
        <>
          {clocks}
          {focus}
          {block}
        </>
      )}
      {!clocks && !focus && !block && <Box sx={{ p: 2, color: v.textColor(v.c.onSurfaceVariant), fontSize: 14 }}>{tr('Все блоки скрыты — включите их в настройках')}</Box>}
    </Box>
  )
}
