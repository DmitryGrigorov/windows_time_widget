// UI Pomodoro: карточка таймера (хаб, flyout, отдельное окно), капсула (Focus Pill) и кнопка «▶ Фокус» для строк повестки.
import { useState } from 'react'
import Box from '@mui/material/Box'
import CircularProgress from '@mui/material/CircularProgress'
import Slider from '@mui/material/Slider'
import PauseRounded from '@mui/icons-material/PauseRounded'
import PlayArrowRounded from '@mui/icons-material/PlayArrowRounded'
import SkipNextRounded from '@mui/icons-material/SkipNextRounded'
import StopRounded from '@mui/icons-material/StopRounded'
import ReplayRounded from '@mui/icons-material/ReplayRounded'
import GraphicEqRounded from '@mui/icons-material/GraphicEqRounded'
import TimerRounded from '@mui/icons-material/TimerRounded'
import { activeProfile, type AppConfig } from '@shared/config'
import { tr } from '@shared/i18n'
import { dateKey, itemsForDay, type AgendaItem, type EventsSnapshot } from '../../../shared/events'
import {
  displayMs,
  formatClock,
  isBreakPhase,
  parseTaskInput,
  PHASE_LABELS,
  progressOf,
  type PomoTask,
  type PomodoroState
} from '../../../shared/pomodoro'
import { hexToRgba, type M3Colors } from '../lib/theme'
import { usePomodoroContext } from '../lib/usePomodoro'

export const AMBIENT_KINDS: { id: AppConfig['pomodoro']['ambient']; label: string }[] = [
  { id: 'off', label: 'Тишина' },
  { id: 'white', label: 'Белый шум' },
  { id: 'pink', label: 'Розовый шум' },
  { id: 'brown', label: 'Коричневый шум' },
  { id: 'rain', label: 'Дождь' },
  { id: 'tick', label: 'Тиканье часов' }
]

/** Цвет фазы: Primary для работы, Tertiary для отдыха (или свои из настроек) */
export function phaseColor(cfg: AppConfig, c: M3Colors, s: PomodoroState): string {
  if (isBreakPhase(s.phase)) return cfg.pomodoro.breakColor || c.tertiary
  return cfg.pomodoro.workColor || c.primary
}

/** «Сессия 2/4» */
export function sessionLabel(cfg: AppConfig, s: PomodoroState): string {
  const p = activeProfile(cfg)
  if (p.flow) return s.phase === 'flowBreak' ? tr(PHASE_LABELS.flowBreak) : tr('Flowtime')
  const n = s.phase === 'work' ? s.completedInSet + 1 : Math.max(1, s.completedInSet)
  return tr('Сессия {n}/{total}', { n: ((n - 1) % p.cycles) + 1, total: p.cycles })
}

export const taskFromItem = (it: AgendaItem): PomoTask => ({
  title: it.title,
  tag: '',
  ...(it.noteId ? { noteId: it.noteId, dateKey: it.dateKey } : {})
})

const btn = (c: M3Colors, filled = false, size = 34) => ({
  all: 'unset' as const,
  cursor: 'pointer',
  width: size,
  height: size,
  display: 'grid',
  placeItems: 'center',
  borderRadius: '50%',
  flexShrink: 0,
  bgcolor: filled ? c.primary : 'transparent',
  color: filled ? c.onPrimary : c.onSurfaceVariant,
  textShadow: 'none',
  transition: 'background-color .15s, transform .1s',
  '&:hover': { bgcolor: filled ? c.primary : hexToRgba(c.onSurface, 0.1), transform: filled ? 'scale(1.05)' : 'none' },
  '&:active': { transform: 'scale(.95)' }
})

interface CardProps {
  cfg: AppConfig
  c: M3Colors
  state: PomodoroState
  now: Date
  snap?: EventsSnapshot
  /** Цвет основного текста (с учётом прозрачности темы виджета) */
  text?: (hex: string) => string
  width?: number
  update: (patch: Parameters<typeof window.api.updateConfig>[0]) => void
}

/** Карточка таймера: круговой прогресс, цифры, задача, кнопки, фоновый шум */
export function PomodoroCard({ cfg, c, state: s, now, snap, text = (h) => h, width = 300, update }: CardProps) {
  const [input, setInput] = useState('')
  const [noiseOpen, setNoiseOpen] = useState(false)
  const idle = s.phase === 'idle'
  const color = phaseColor(cfg, c, s)
  const ms = idle ? activeProfile(cfg).work * 60_000 : displayMs(s, now.getTime())
  const pct = idle ? 0 : progressOf(s, now.getTime()) * 100
  const fs = Math.max(11, cfg.fonts.label.size)
  const ring = Math.round(fs * 6)
  const todayTasks = snap ? itemsForDay(snap, cfg, dateKey(now)).filter((i) => !i.done).slice(0, 3) : []
  const start = (task?: PomoTask | null) => {
    window.api.pomodoro('start', task === undefined ? (input.trim() ? parseTaskInput(input) : s.task) : task)
    setInput('')
  }

  return (
    <Box sx={{ width, display: 'flex', flexDirection: 'column', gap: 1 }}>
      <Box sx={{ display: 'flex', alignItems: 'center', gap: 1.5 }}>
        <Box sx={{ position: 'relative', width: ring, height: ring, flexShrink: 0 }}>
          <CircularProgress variant="determinate" value={100} size={ring} thickness={3} sx={{ position: 'absolute', color: hexToRgba(color, 0.18) }} />
          <CircularProgress
            variant="determinate"
            value={activeProfile(cfg).flow && s.phase === 'flow' ? pct : pct}
            size={ring}
            thickness={3}
            sx={{ position: 'absolute', color, '& .MuiCircularProgress-circle': { strokeLinecap: 'round', transition: 'stroke-dashoffset .9s linear' } }}
          />
          <Box sx={{ position: 'absolute', inset: 0, display: 'grid', placeItems: 'center' }}>
            <Box sx={{ fontSize: fs * 1.55, fontWeight: 500, fontVariantNumeric: 'tabular-nums', color: text(c.onSurface), letterSpacing: -0.5 }}>
              {formatClock(ms)}
            </Box>
          </Box>
        </Box>
        <Box sx={{ flex: 1, minWidth: 0 }}>
          <Box sx={{ fontSize: fs * 0.8, fontWeight: 700, textTransform: 'uppercase', letterSpacing: 0.7, color: text(color) }}>
            🍅 {tr(PHASE_LABELS[s.phase])}
            {!s.running && !idle ? ` · ${tr(s.pausedReason === 'lock' ? 'пауза (экран заблокирован)' : s.pausedReason === 'afk' ? 'пауза (вас нет)' : 'пауза')}` : ''}
          </Box>
          <Box sx={{ fontSize: fs * 1.05, fontWeight: 600, color: text(c.onSurface), overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }} title={s.task?.title}>
            {s.task?.title || (idle ? tr('Над чем работаем?') : tr('Без задачи'))}
          </Box>
          <Box sx={{ display: 'flex', gap: 0.75, alignItems: 'center', fontSize: fs * 0.82, color: text(c.onSurfaceVariant) }}>
            {s.task?.tag && <Box sx={{ px: 0.75, borderRadius: 1, bgcolor: hexToRgba(color, 0.18), color: text(color), fontWeight: 600 }}>#{s.task.tag}</Box>}
            <span>{idle ? tr(activeProfile(cfg).name) : sessionLabel(cfg, s)}</span>
          </Box>
        </Box>
      </Box>

      {idle && (
        <Box sx={{ display: 'flex', flexDirection: 'column', gap: 0.75 }}>
          <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.5, pl: 1.25, pr: 0.5, borderRadius: 999, bgcolor: hexToRgba(c.surfaceContainerHighest, 0.75), border: `1px solid ${hexToRgba(c.outlineVariant, 0.8)}` }}>
            <Box
              component="input"
              value={input}
              onChange={(e: React.ChangeEvent<HTMLInputElement>) => setInput(e.target.value)}
              onKeyDown={(e: React.KeyboardEvent) => e.key === 'Enter' && start()}
              placeholder={tr('Задача #тег, Enter — старт')}
              sx={{ all: 'unset', flex: 1, minWidth: 0, py: 0.75, fontSize: fs, color: c.onSurface, '&::placeholder': { color: c.onSurfaceVariant, opacity: 0.8 } }}
            />
          </Box>
          {todayTasks.length > 0 && (
            <Box sx={{ display: 'flex', gap: 0.5, flexWrap: 'wrap' }}>
              {todayTasks.map((it) => (
                <Box
                  key={it.id}
                  component="button"
                  onClick={() => start(taskFromItem(it))}
                  title={tr('Начать фокус на задаче')}
                  sx={{ all: 'unset', cursor: 'pointer', maxWidth: 140, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap', px: 1, py: 0.25, borderRadius: 999, fontSize: fs * 0.82, border: `1px solid ${hexToRgba(c.outline, 0.6)}`, color: text(c.onSurfaceVariant), '&:hover': { bgcolor: hexToRgba(color, 0.15) } }}
                >
                  ▶ {it.title}
                </Box>
              ))}
            </Box>
          )}
        </Box>
      )}

      <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.5 }}>
        <Box component="button" sx={btn(c, true, 40)} onClick={() => (idle ? start() : window.api.pomodoro('toggle'))} title={idle ? tr('Старт') : s.running ? tr('Пауза') : tr('Продолжить')}>
          {s.running ? <PauseRounded /> : <PlayArrowRounded />}
        </Box>
        {s.phase === 'flow' && (
          <Box component="button" sx={btn(c)} onClick={() => window.api.pomodoro('stopFlow')} title={tr('Завершить поток и отдохнуть')}>
            <StopRounded fontSize="small" />
          </Box>
        )}
        <Box component="button" sx={{ ...btn(c), opacity: idle ? 0.4 : 1 }} onClick={() => !idle && window.api.pomodoro('skip')} title={tr('Пропустить этап')}>
          <SkipNextRounded fontSize="small" />
        </Box>
        <Box component="button" sx={{ ...btn(c), opacity: idle ? 0.4 : 1 }} onClick={() => !idle && window.api.pomodoro('reset')} title={tr('Сбросить')}>
          <ReplayRounded fontSize="small" />
        </Box>
        <Box sx={{ flex: 1 }} />
        <Box
          component="button"
          sx={{ ...btn(c), color: cfg.pomodoro.ambient !== 'off' ? color : c.onSurfaceVariant }}
          onClick={() => setNoiseOpen((o) => !o)}
          title={tr('Фоновый звук: {k}', { k: tr(AMBIENT_KINDS.find((a) => a.id === cfg.pomodoro.ambient)?.label ?? '') })}
        >
          <GraphicEqRounded fontSize="small" />
        </Box>
      </Box>

      {noiseOpen && (
        <Box sx={{ display: 'flex', flexDirection: 'column', gap: 0.5, p: 1, borderRadius: 3, bgcolor: hexToRgba(c.surfaceContainerHighest, 0.6) }}>
          <Box sx={{ display: 'flex', gap: 0.5, flexWrap: 'wrap' }}>
            {AMBIENT_KINDS.map((a) => (
              <Box
                key={a.id}
                component="button"
                onClick={() => update({ pomodoro: { ambient: a.id } })}
                sx={{
                  all: 'unset',
                  cursor: 'pointer',
                  px: 1,
                  py: 0.25,
                  borderRadius: 999,
                  fontSize: fs * 0.8,
                  bgcolor: cfg.pomodoro.ambient === a.id ? c.secondaryContainer : 'transparent',
                  color: cfg.pomodoro.ambient === a.id ? c.onSecondaryContainer : c.onSurfaceVariant,
                  border: `1px solid ${hexToRgba(c.outline, 0.4)}`
                }}
              >
                {tr(a.label)}
              </Box>
            ))}
          </Box>
          <Box sx={{ px: 1 }}>
            <Slider size="small" value={cfg.pomodoro.ambientVolume} min={0} max={100} onChange={(_, v) => update({ pomodoro: { ambientVolume: v as number } })} sx={{ color }} />
          </Box>
        </Box>
      )}
    </Box>
  )
}

/** Компактная капсула: кольцо прогресса, цифры, задача, Play/Pause и Skip */
export function PomodoroPill({ cfg, c, state: s, now, text = (h) => h }: Omit<CardProps, 'update' | 'snap' | 'width'>) {
  const idle = s.phase === 'idle'
  const color = phaseColor(cfg, c, s)
  const fs = Math.max(12, cfg.compact.fontSize)
  const ms = idle ? activeProfile(cfg).work * 60_000 : displayMs(s, now.getTime())
  return (
    <Box sx={{ display: 'flex', alignItems: 'center', gap: 1 }}>
      <Box sx={{ position: 'relative', width: fs * 1.5, height: fs * 1.5, flexShrink: 0 }}>
        <CircularProgress variant="determinate" value={100} size={fs * 1.5} thickness={5} sx={{ position: 'absolute', color: hexToRgba(color, 0.2) }} />
        <CircularProgress variant="determinate" value={progressOf(s, now.getTime()) * 100} size={fs * 1.5} thickness={5} sx={{ position: 'absolute', color }} />
      </Box>
      <Box sx={{ fontSize: fs, fontWeight: 500, fontVariantNumeric: 'tabular-nums', color: text(c.onSurface) }}>{formatClock(ms)}</Box>
      <Box sx={{ fontSize: fs * 0.62, color: text(c.onSurfaceVariant), maxWidth: 160, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }} title={s.task?.title}>
        {s.task?.title || tr(PHASE_LABELS[s.phase])}
      </Box>
      <Box component="button" sx={btn(c, true, fs * 1.6)} onClick={() => window.api.pomodoro('toggle')} title={s.running ? tr('Пауза') : tr('Старт')}>
        {s.running ? <PauseRounded sx={{ fontSize: fs }} /> : <PlayArrowRounded sx={{ fontSize: fs }} />}
      </Box>
      <Box component="button" sx={{ ...btn(c, false, fs * 1.6), opacity: idle ? 0.4 : 1 }} onClick={() => !idle && window.api.pomodoro('skip')} title={tr('Пропустить этап')}>
        <SkipNextRounded sx={{ fontSize: fs }} />
      </Box>
    </Box>
  )
}

/** «🍅 24:15 • Код-ревью • Сессия 2/4» — сегмент мини-бейджа вместо ближайшего события */
export function pomodoroBadgeText(cfg: AppConfig, s: PomodoroState, now: number): string {
  const parts = [`🍅 ${formatClock(displayMs(s, now))}${s.running ? '' : ' ⏸'}`]
  if (s.task?.title) parts.push(s.task.title.length > 24 ? `${s.task.title.slice(0, 23)}…` : s.task.title)
  parts.push(isBreakPhase(s.phase) ? tr(PHASE_LABELS[s.phase]) : sessionLabel(cfg, s))
  return parts.join(' • ')
}

/** Кнопка «▶ Фокус» в строке повестки: один клик — таймер привязан к задаче */
export function FocusButton({ it, c, fs }: { it: AgendaItem; c: M3Colors; fs: number }) {
  const ctx = usePomodoroContext()
  if (!ctx?.enabled || it.done) return null
  const s = ctx.state
  const active = s.phase !== 'idle' && s.task?.title === it.title && (!it.noteId || s.task?.noteId === it.noteId)
  return (
    <Box
      component="button"
      onClick={() => window.api.pomodoro(active ? 'toggle' : 'start', active ? undefined : taskFromItem(it))}
      title={active ? (s.running ? tr('Пауза') : tr('Продолжить')) : tr('Начать фокус на задаче')}
      sx={{
        all: 'unset',
        cursor: 'pointer',
        display: 'flex',
        alignItems: 'center',
        gap: 0.25,
        px: 0.75,
        py: 0.2,
        borderRadius: 999,
        fontSize: fs * 0.8,
        fontWeight: 600,
        flexShrink: 0,
        textShadow: 'none',
        color: active ? c.onPrimary : c.primary,
        bgcolor: active ? c.primary : 'transparent',
        border: `1px solid ${hexToRgba(c.primary, 0.55)}`,
        opacity: active ? 1 : 0.85,
        '&:hover': { opacity: 1, bgcolor: active ? c.primary : hexToRgba(c.primary, 0.12) }
      }}
    >
      {active ? (s.running ? <PauseRounded sx={{ fontSize: fs }} /> : <PlayArrowRounded sx={{ fontSize: fs }} />) : <TimerRounded sx={{ fontSize: fs }} />}
      {active ? formatClock(displayMs(s)) : tr('Фокус')}
    </Box>
  )
}
