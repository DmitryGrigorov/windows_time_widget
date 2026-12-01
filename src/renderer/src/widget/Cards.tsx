// Режим «Карточки»: ряд одинаковых карточек как у виджетов Firefox — часы списком, календарь,
// простой Pomodoro (кольцо, −/+, Фокус/Перерыв) и чек-лист. У каждой карточки меню ⋯ с её настройками.
import { useRef, useState, type ReactNode } from 'react'
import Box from '@mui/material/Box'
import CircularProgress from '@mui/material/CircularProgress'
import MoreHorizRounded from '@mui/icons-material/MoreHorizRounded'
import AddRounded from '@mui/icons-material/AddRounded'
import RemoveRounded from '@mui/icons-material/RemoveRounded'
import PlayArrowRounded from '@mui/icons-material/PlayArrowRounded'
import PauseRounded from '@mui/icons-material/PauseRounded'
import CloseRounded from '@mui/icons-material/CloseRounded'
import CheckRounded from '@mui/icons-material/CheckRounded'
import ChecklistRounded from '@mui/icons-material/ChecklistRounded'
import { activeProfile, type AppConfig, type CardKind, type ChecklistItem } from '@shared/config'
import { tr } from '@shared/i18n'
import type { EventsSnapshot } from '../../../shared/events'
import { displayMs, formatClock, isBreakPhase, progressOf, type PomodoroState } from '../../../shared/pomodoro'
import { hexToRgba } from '../lib/theme'
import { dayRelation, dayRelationLabel, formatTime, offsetMinutes } from '../lib/time'
import { AgendaList, MonthGrid, Panel, scrollProps } from './CalendarBlocks'
import { phaseColor } from './Pomodoro'
import { clockModels, type Visuals } from './WorldClock'
import { BadgeSlot } from './Badges'

const CARD_TITLES: Record<CardKind, string> = {
  clocks: 'Часы',
  calendar: 'Календарь',
  pomodoro: 'Pomodoro',
  checklist: 'Чек-лист'
}

const plainBtn = { all: 'unset' as const, cursor: 'pointer', display: 'grid', placeItems: 'center', textShadow: 'none' }

/** Карточка с заголовком и кнопкой ⋯ (правый клик по карточке открывает то же меню) */
export function Card({ kind, cfg, v, width, title = true, children }: { kind: CardKind; cfg: AppConfig; v: Visuals; width?: number; title?: boolean; children: ReactNode }) {
  const fs = Math.max(10, cfg.fonts.label.size)
  return (
    <Panel cfg={cfg} v={v} framed={cfg.layout.cardStyle !== 'combined'} style={{ position: 'relative', display: 'flex', flexDirection: 'column', minWidth: width }}>
      <Box
        data-block={kind}
        onContextMenu={(e) => {
          e.preventDefault()
          window.api.showCardMenu(kind)
        }}
        sx={{ display: 'flex', flexDirection: 'column', flex: 1, '&:hover .card-more': { opacity: 1 } }}
      >
        <Box sx={{ display: 'flex', alignItems: 'center', minHeight: fs * 1.9, mb: 0.5 }}>
          <Box sx={{ flex: 1, fontSize: fs, fontWeight: 600, color: v.textColor(v.c.onSurfaceVariant), letterSpacing: 0.2 }}>{title ? tr(CARD_TITLES[kind]) : null}</Box>
          <Box
            component="button"
            className="card-more"
            title={tr('Настроить карточку')}
            onClick={() => window.api.showCardMenu(kind)}
            sx={{
              ...plainBtn,
              width: fs * 2,
              height: fs * 2,
              borderRadius: '50%',
              opacity: 0.45,
              transition: 'opacity .2s',
              color: v.textColor(v.c.onSurfaceVariant),
              '&:hover': { bgcolor: hexToRgba(v.c.onSurface, 0.1) }
            }}
          >
            <MoreHorizRounded sx={{ fontSize: fs + 6 }} />
          </Box>
        </Box>
        {children}
      </Box>
    </Panel>
  )
}

// ---------------------------------------------------------------- часы списком
/** «UTC+3», «UTC−5», «UTC+5:30» */
function shortOffset(min: number): string {
  const a = Math.abs(min)
  return `UTC${min >= 0 ? '+' : '−'}${Math.floor(a / 60)}${a % 60 ? ':' + String(a % 60).padStart(2, '0') : ''}`
}

export function ClocksList({ cfg, v, now }: { cfg: AppConfig; v: Visuals; now: Date }) {
  const models = clockModels(cfg)
  const fs = Math.max(10, cfg.fonts.label.size)
  const big = Math.max(fs + 6, Math.round(cfg.fonts.secondary.size * 0.8))
  if (!models.length) {
    return (
      <Box component="button" onClick={() => window.api.showCardMenu('clocks')} sx={{ ...plainBtn, py: 2, fontSize: fs, color: v.textColor(v.c.primary) }}>
        {tr('Добавить город')}
      </Box>
    )
  }
  return (
    <Box sx={{ display: 'flex', flexDirection: 'column' }}>
      {models.map((m, i) => {
        const t = formatTime(now, m.timeZone, cfg.format.hour12, false)
        const rel = dayRelation(now, m.timeZone)
        return (
          <Box
            key={m.key}
            sx={{
              display: 'flex',
              alignItems: 'center',
              gap: 2,
              py: 1,
              borderTop: i ? `1px solid ${hexToRgba(v.c.outlineVariant, 0.6)}` : 'none'
            }}
          >
            <Box sx={{ flex: 1, minWidth: 0 }}>
              <Box sx={{ fontSize: fs + 1, fontWeight: 500, whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' }}>{m.name}</Box>
              <Box sx={{ fontSize: fs - 1, color: v.textColor(v.c.onSurfaceVariant), whiteSpace: 'nowrap' }}>
                {shortOffset(offsetMinutes(now, m.timeZone))}
                {rel !== 0 ? ` · ${dayRelationLabel(rel)}` : ''}
              </Box>
            </Box>
            <Box sx={{ fontSize: big, fontWeight: 600, fontVariantNumeric: 'tabular-nums', whiteSpace: 'nowrap' }}>
              {t.hm}
              {t.period && <Box component="span" sx={{ fontSize: '0.6em', ml: 0.5 }}>{t.period}</Box>}
            </Box>
          </Box>
        )
      })}
    </Box>
  )
}

// ---------------------------------------------------------------- простой Pomodoro
export function SimplePomodoro({ cfg, v, state: s, now }: { cfg: AppConfig; v: Visuals; state: PomodoroState; now: Date }) {
  const { c } = v
  const fs = Math.max(10, cfg.fonts.label.size)
  const profile = activeProfile(cfg)
  const idle = s.phase === 'idle'
  const onBreak = isBreakPhase(s.phase)
  const color = phaseColor(cfg, c, s)
  const ms = idle ? profile.work * 60_000 : displayMs(s, now.getTime())
  const pct = idle ? 0 : progressOf(s, now.getTime()) * 100
  const ring = Math.round(fs * 8.5)
  const cmd = window.api.pomodoro
  const seg = (active: boolean, label: string, onClick: () => void) => (
    <Box
      component="button"
      onClick={onClick}
      sx={{
        ...plainBtn,
        px: 1.75,
        py: 0.6,
        borderRadius: 999,
        fontSize: fs,
        fontWeight: 600,
        bgcolor: active ? c.primaryContainer : 'transparent',
        color: active ? c.onPrimaryContainer : v.textColor(c.onSurface),
        '&:hover': { bgcolor: active ? c.primaryContainer : hexToRgba(c.onSurface, 0.08) }
      }}
    >
      {label}
    </Box>
  )
  const step = (dir: 'plus' | 'minus', icon: ReactNode) => (
    <Box component="button" onClick={() => cmd(dir)} title={dir === 'plus' ? tr('Больше') : tr('Меньше')} sx={{ ...plainBtn, width: fs * 2.2, height: fs * 2.2, borderRadius: '50%', color: v.textColor(c.onSurface), '&:hover': { bgcolor: hexToRgba(c.onSurface, 0.1) } }}>
      {icon}
    </Box>
  )
  return (
    <Box sx={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 1.25, flex: 1, justifyContent: 'center' }}>
      <Box sx={{ position: 'relative', width: ring, height: ring }}>
        <CircularProgress variant="determinate" value={100} size={ring} thickness={4} sx={{ position: 'absolute', color: hexToRgba(color, 0.22) }} />
        <CircularProgress variant="determinate" value={pct} size={ring} thickness={4} sx={{ position: 'absolute', color, '& circle': { strokeLinecap: 'round' } }} />
        <Box
          component="button"
          onClick={() => cmd('toggle')}
          title={s.running ? tr('Пауза') : tr('Старт')}
          sx={{ ...plainBtn, position: 'absolute', inset: '22%', borderRadius: '50%', bgcolor: hexToRgba(color, s.running ? 0.18 : 0.9), color: s.running ? color : c.onPrimary, transition: 'transform .1s', '&:hover': { transform: 'scale(1.05)' }, '&:active': { transform: 'scale(.95)' } }}
        >
          {s.running ? <PauseRounded sx={{ fontSize: ring * 0.3 }} /> : <PlayArrowRounded sx={{ fontSize: ring * 0.32 }} />}
        </Box>
      </Box>
      <Box sx={{ display: 'flex', alignItems: 'center', gap: 1.5 }}>
        {!profile.flow && step('minus', <RemoveRounded sx={{ fontSize: fs + 6 }} />)}
        <Box sx={{ fontSize: Math.round(fs * 1.9), fontWeight: 500, fontVariantNumeric: 'tabular-nums', minWidth: fs * 5, textAlign: 'center' }}>{formatClock(ms)}</Box>
        {!profile.flow && step('plus', <AddRounded sx={{ fontSize: fs + 6 }} />)}
      </Box>
      <Box sx={{ display: 'flex', gap: 0.5, p: 0.4, borderRadius: 999, border: `1px solid ${hexToRgba(c.outline, 0.6)}` }}>
        {seg(!onBreak, tr('Фокус'), () => cmd('focus'))}
        {seg(onBreak, tr('Перерыв'), () => cmd('break'))}
      </Box>
    </Box>
  )
}

// ---------------------------------------------------------------- чек-лист
export function Checklist({ cfg, v }: { cfg: AppConfig; v: Visuals }) {
  const { c } = v
  const fs = Math.max(10, cfg.fonts.label.size)
  const [adding, setAdding] = useState(false)
  const [text, setText] = useState('')
  const inputRef = useRef<HTMLInputElement>(null)
  const items = cfg.checklist.items
  const shown = cfg.checklist.hideDone ? items.filter((x) => !x.done) : items
  const save = (next: ChecklistItem[]) => void window.api.updateConfig({ checklist: { items: next } })
  const add = () => {
    const t = text.trim()
    if (t) save([...items, { id: `ck-${Date.now().toString(36)}`, text: t, done: false }])
    setText('')
  }
  return (
    <Box sx={{ display: 'flex', flexDirection: 'column', gap: 0.75, flex: 1 }}>
      {adding ? (
        <Box
          component="input"
          ref={inputRef}
          autoFocus
          value={text}
          placeholder={tr('Новый пункт — Enter')}
          onChange={(e: React.ChangeEvent<HTMLInputElement>) => setText(e.target.value)}
          onKeyDown={(e: React.KeyboardEvent) => {
            if (e.key === 'Enter') add()
            if (e.key === 'Escape') {
              setText('')
              setAdding(false)
            }
          }}
          onBlur={() => {
            add()
            setAdding(false)
          }}
          sx={{
            all: 'unset',
            px: 1.25,
            py: 0.75,
            borderRadius: 2,
            fontSize: fs + 1,
            color: v.textColor(c.onSurface),
            bgcolor: hexToRgba(c.surfaceContainerHighest, 0.7),
            border: `1px solid ${c.primary}`,
            textShadow: 'none'
          }}
        />
      ) : (
        <Box
          component="button"
          onClick={() => setAdding(true)}
          sx={{ ...plainBtn, display: 'flex', alignItems: 'center', gap: 0.5, alignSelf: 'flex-start', px: 1.5, py: 0.6, borderRadius: 999, fontSize: fs, fontWeight: 600, bgcolor: c.primaryContainer, color: c.onPrimaryContainer, '&:hover': { filter: 'brightness(1.08)' } }}
        >
          <AddRounded sx={{ fontSize: fs + 4 }} />
          {tr('Добавить пункт')}
        </Box>
      )}
      {shown.length === 0 ? (
        <Box sx={{ flex: 1, display: 'grid', placeItems: 'center', minHeight: fs * 6, color: hexToRgba(c.onSurfaceVariant, 0.45) }}>
          <ChecklistRounded sx={{ fontSize: fs * 4 }} />
        </Box>
      ) : (
        <Box className="wcw-scroll" sx={{ ...scrollProps(v).sx, display: 'flex', flexDirection: 'column', maxHeight: fs * 17 }}>
          {shown.map((it) => (
            <Box key={it.id} sx={{ display: 'flex', alignItems: 'center', gap: 1, py: 0.5, '&:hover .ck-del': { opacity: 1 } }}>
              <Box
                component="button"
                onClick={() => save(items.map((x) => (x.id === it.id ? { ...x, done: !x.done } : x)))}
                sx={{ ...plainBtn, width: fs + 5, height: fs + 5, flexShrink: 0, borderRadius: 1, border: `2px solid ${it.done ? c.primary : c.outline}`, bgcolor: it.done ? c.primary : 'transparent', color: c.onPrimary }}
              >
                {it.done && <CheckRounded sx={{ fontSize: fs + 2 }} />}
              </Box>
              <Box sx={{ flex: 1, minWidth: 0, fontSize: fs + 1, overflowWrap: 'anywhere', textDecoration: it.done ? 'line-through' : 'none', opacity: it.done ? 0.55 : 1 }}>{it.text}</Box>
              <Box component="button" className="ck-del" title={tr('Удалить')} onClick={() => save(items.filter((x) => x.id !== it.id))} sx={{ ...plainBtn, opacity: 0, width: fs + 8, height: fs + 8, borderRadius: '50%', color: v.textColor(c.onSurfaceVariant), '&:hover': { bgcolor: hexToRgba(c.onSurface, 0.1) } }}>
                <CloseRounded sx={{ fontSize: fs + 2 }} />
              </Box>
            </Box>
          ))}
        </Box>
      )}
    </Box>
  )
}

// ---------------------------------------------------------------- ряд карточек
export function CardsRow({ cfg, v, now, today, snap, pomo, selected, onSelect }: { cfg: AppConfig; v: Visuals; now: Date; today: Date; snap: EventsSnapshot; pomo: PomodoroState; selected: Date; onSelect: (d: Date) => void }) {
  const fs = Math.max(10, cfg.fonts.label.size)
  const W = Math.round(Math.max(240, fs * 19))
  const pm = cfg.pomodoro
  const cards: ReactNode[] = []
  // Карточка или её бейдж (вид «Бейдж» включается у каждой карточки отдельно)
  const slot = (kind: CardKind, node: ReactNode) => (
    <BadgeSlot key={kind} kind={kind} cfg={cfg} v={v} now={now} today={today} snap={snap} pomo={pomo}>
      {node}
    </BadgeSlot>
  )
  if (cfg.view.showClocks) cards.push(slot('clocks', <Card kind="clocks" cfg={cfg} v={v} width={W}><ClocksList cfg={cfg} v={v} now={now} /></Card>))
  if (cfg.view.showCalendar)
    cards.push(
      slot(
        'calendar',
        <Card kind="calendar" cfg={cfg} v={v} width={W}>
          {cfg.view.cardsCalendar === 'agenda' ? (
            <AgendaList cfg={cfg} v={v} snap={snap} today={today} maxWidth={W} />
          ) : (
            <MonthGrid cfg={cfg} v={v} snap={snap} today={today} selected={selected} onSelect={onSelect} />
          )}
        </Card>
      )
    )
  if (pm.enabled && pm.display === 'embedded' && pm.visible) cards.push(slot('pomodoro', <Card kind="pomodoro" cfg={cfg} v={v} width={W}><SimplePomodoro cfg={cfg} v={v} state={pomo} now={now} /></Card>))
  if (cfg.view.showChecklist) cards.push(slot('checklist', <Card kind="checklist" cfg={cfg} v={v} width={W}><Checklist cfg={cfg} v={v} /></Card>))
  if (!cards.length) return <Box sx={{ p: 2, color: v.textColor(v.c.onSurfaceVariant), fontSize: 14 }}>{tr('Все блоки скрыты — включите их в настройках')}</Box>
  return <Box sx={{ display: 'flex', gap: `${cfg.layout.gap}px`, alignItems: 'stretch' }}>{cards}</Box>
}
