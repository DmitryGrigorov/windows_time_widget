import { useEffect, useRef, useState } from 'react'
import Box from '@mui/material/Box'
import DragIndicatorRounded from '@mui/icons-material/DragIndicatorRounded'
import LightModeRounded from '@mui/icons-material/LightModeRounded'
import DarkModeRounded from '@mui/icons-material/DarkModeRounded'
import type { AppConfig } from '@shared/config'
import { compactVisibleZones, compactZoneName, cycleZone, resolveZone } from '../lib/compact'
import { fontStack } from '../lib/fonts'
import { hexToRgba, m3Colors } from '../lib/theme'
import { dayRelation, formatTime, isDaytime } from '../lib/time'
import { locale, tr } from '@shared/i18n'
import { countdown, nextEvent, type EventsSnapshot } from '../../../shared/events'
import EventRounded from '@mui/icons-material/EventRounded'
import { phaseColor, pomodoroBadgeText } from './Pomodoro'
import { isDnd } from '@shared/config'
import { dateKey, formatHm, isoWeek, itemsForDay } from '../../../shared/events'
import TaskAltRounded from '@mui/icons-material/TaskAltRounded'
import NotificationsOffRounded from '@mui/icons-material/NotificationsOffRounded'
import PauseRounded from '@mui/icons-material/PauseRounded'
import PlayArrowRounded from '@mui/icons-material/PlayArrowRounded'
import SkipNextRounded from '@mui/icons-material/SkipNextRounded'
import type { PomodoroState } from '../../../shared/pomodoro'

/**
 * Мини-часы поверх окон: аккуратная полоска избранных поясов.
 * Клики по цифрам проходят в приложение под ними, при наведении часы почти исчезают.
 * Ручка слева: тянуть — двигать, колёсико — сменить рабочую зону,
 * правый клик — меню выбора зоны, двойной клик — настройки.
 * preview — режим превью в окне настроек: без перетаскивания и IPC.
 */
export function CompactClock({ cfg, dark, now, snap, pomo, preview = false }: { cfg: AppConfig; dark: boolean; now: Date; snap?: EventsSnapshot; pomo?: PomodoroState; preview?: boolean }) {
  const c = m3Colors(cfg.theme.seedColor, dark)
  const cm = cfg.compact
  const locked = cfg.window.locked
  const items = compactVisibleZones(cfg).map((z) => ({ key: z.id, timeZone: resolveZone(z.timeZone), name: compactZoneName(z) }))
  const single = cfg.compact.display === 'single'
  const canCycle = single && cfg.compact.zones.length > 1
  const row = cm.orientation === 'row'
  const fs = cm.fontSize

  const [overBody, setOverBody] = useState(false)
  const [overGrip, setOverGrip] = useState(false)
  const [dragging, setDragging] = useState(false)
  const [overControls, setOverControls] = useState(false)
  const raf = useRef(0)

  // Окно ловит мышь только над ручкой и кнопками таймера, иначе клики уходят сквозь
  useEffect(() => {
    if (!preview) window.api.setInteractive((!locked && (overGrip || dragging)) || overControls)
  }, [overGrip, dragging, overControls, locked, preview])

  // Курсор ушёл за пределы окна — mouseleave от forward-событий приходит не всегда
  useEffect(() => {
    if (!overBody) return
    const out = () => {
      setOverBody(false)
      setOverGrip(false)
    }
    document.addEventListener('mouseleave', out)
    window.addEventListener('blur', out)
    return () => {
      document.removeEventListener('mouseleave', out)
      window.removeEventListener('blur', out)
    }
  }, [overBody])

  const faded = !preview && cm.fadeOnHover && overBody && !overGrip && !dragging && !overControls
  const bgAlpha = cm.bgOpacity > 0 ? cm.bgOpacity / 100 : Math.max(cfg.theme.bgOpacity / 100, 0.72)
  const pomoOn = !!pomo && cfg.pomodoro.enabled && cm.showPomodoro
  const pomoActive = pomoOn && pomo!.phase !== 'idle'
  const todayKey = dateKey(now)
  const openTasks = snap && cm.showTasks ? itemsForDay(snap, cfg, todayKey).filter((i) => !i.done).length : 0
  const holiday = snap && cm.showHoliday ? snap.days[todayKey] : undefined
  const dndOn = cm.showDnd && isDnd(cfg, now.getTime())
  const gripAction = () => {
    if (preview) return
    if (cm.gripAction === 'flyout') window.api.toggleFlyout()
    else if (cm.gripAction === 'calendar') window.api.openCalendar()
    else window.api.openSettings()
  }
  const ctrlBtn = {
    all: 'unset' as const,
    cursor: 'pointer',
    display: 'grid',
    placeItems: 'center',
    width: fs * 1.35,
    height: fs * 1.35,
    borderRadius: '50%',
    color: c.onSurfaceVariant,
    textShadow: 'none',
    '&:hover': { bgcolor: hexToRgba(c.onSurface, 0.12), color: c.onSurface }
  }
  const s = cfg.theme.textShadow / 100
  const textShadow = s > 0 ? `0 1px ${(1 + 2 * s).toFixed(1)}px rgba(${dark ? '0,0,0' : '255,255,255'}, ${(0.3 + 0.5 * s).toFixed(2)})` : 'none'

  return (
    <Box
      data-block="pill"
      onMouseEnter={() => setOverBody(true)}
      onMouseLeave={() => setOverBody(false)}
      // Правая кнопка в любом месте капсулы (доходит сюда, когда «клики сквозь мини-бейдж» выключены)
      onContextMenu={(e) => {
        e.preventDefault()
        if (!preview) window.api.showCompactMenu()
      }}
      sx={{
        display: 'inline-flex',
        alignItems: row ? 'center' : 'stretch',
        gap: 0.5,
        pl: locked ? 1.5 : 0.25,
        pr: 1.5,
        py: row ? 0.5 : 1,
        borderRadius: cfg.theme.backdrop ? '8px' : row ? '999px' : '16px',
        bgcolor: hexToRgba(c.surfaceContainerHigh, bgAlpha),
        border: `1px solid ${hexToRgba(c.outlineVariant, 0.6)}`,
        backdropFilter: cfg.theme.blur > 0 ? `blur(${cfg.theme.blur}px) saturate(1.4)` : 'none',
        boxShadow: `0 2px 8px ${hexToRgba(c.shadow, 0.22)}`,
        color: hexToRgba(c.onSurface, cfg.theme.textOpacity / 100),
        textShadow,
        fontFamily: fontStack(cfg.fonts.family),
        opacity: faded ? cm.fadeOpacity / 100 : 1,
        transition: 'opacity .2s ease',
        userSelect: 'none',
        whiteSpace: 'nowrap'
      }}
    >
      {!locked && (
        <Box
          title={canCycle ? tr('Тяните — подвинуть · колёсико — сменить зону · правый клик — выбрать зону · двойной клик — настройки') : tr('Тяните — подвинуть · правый клик — выбрать зону · двойной клик — настройки')}
          onMouseEnter={() => setOverGrip(true)}
          onMouseLeave={() => !dragging && setOverGrip(false)}
          onDoubleClick={gripAction}
          onWheel={(e) => {
            if (!canCycle) return
            window.api.updateConfig({ compact: { activeId: cycleZone(cfg, e.deltaY > 0 ? 1 : -1) } })
          }}
          onPointerDown={(e) => {
            if (e.button !== 0 || preview) return
            e.currentTarget.setPointerCapture(e.pointerId)
            setDragging(true)
            window.api.drag('start')
          }}
          onPointerMove={() => {
            if (!dragging || raf.current) return
            raf.current = requestAnimationFrame(() => {
              raf.current = 0
              window.api.drag('move')
            })
          }}
          onPointerUp={(e) => {
            if (!dragging) return
            e.currentTarget.releasePointerCapture(e.pointerId)
            setDragging(false)
            window.api.drag('end')
          }}
          sx={{
            display: 'grid',
            placeItems: 'center',
            alignSelf: 'stretch',
            px: 0.25,
            borderRadius: cfg.theme.backdrop ? '6px 4px 4px 6px' : row ? '999px 4px 4px 999px' : '12px',
            cursor: dragging ? 'grabbing' : 'grab',
            color: c.onSurfaceVariant,
            opacity: overGrip || dragging ? 1 : 0.55,
            bgcolor: overGrip || dragging ? hexToRgba(c.secondaryContainer, 0.9) : 'transparent',
            transition: 'background-color .15s, opacity .15s'
          }}
        >
          <DragIndicatorRounded sx={{ fontSize: Math.max(14, fs * 0.9) }} />
        </Box>
      )}

      <Box sx={{ display: 'flex', flexDirection: row ? 'row' : 'column', alignItems: row ? 'center' : 'stretch', gap: row ? 1.25 : 0.25 }}>
        {items.map((it, i) => {
          const t = formatTime(now, it.timeZone, cfg.format.hour12, cm.showSeconds)
          const rel = dayRelation(now, it.timeZone)
          return (
            <Box key={it.key} sx={{ display: 'flex', alignItems: 'center', gap: 0.75, justifyContent: 'space-between' }}>
              {row && i > 0 && <Box sx={{ width: '1px', alignSelf: 'stretch', my: 0.5, mr: 0.5, bgcolor: hexToRgba(c.outlineVariant, 0.8) }} />}
              <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.5 }}>
                {cfg.format.showDayNight &&
                  (isDaytime(now, it.timeZone) ? (
                    <LightModeRounded sx={{ fontSize: fs * 0.6, color: '#FFB300' }} />
                  ) : (
                    <DarkModeRounded sx={{ fontSize: fs * 0.6, color: dark ? c.tertiary : c.primary }} />
                  ))}
                <Box component="span" sx={{ fontSize: Math.max(10, fs * 0.58), fontWeight: 500, color: hexToRgba(c.onSurfaceVariant, cfg.theme.textOpacity / 100), maxWidth: 140, overflow: 'hidden', textOverflow: 'ellipsis' }}>
                  {it.name}
                </Box>
              </Box>
              <Box component="span" sx={{ fontSize: fs, fontWeight: cfg.fonts.secondary.weight, fontVariantNumeric: 'tabular-nums', lineHeight: 1.2 }}>
                {t.hm}
                {t.seconds !== null && <span style={{ fontSize: '0.6em', opacity: 0.7 }}>:{t.seconds}</span>}
                {t.period && <span style={{ fontSize: '0.55em', marginLeft: 2, opacity: 0.8 }}>{t.period}</span>}
                {rel !== 0 && (
                  <Box component="sup" title={rel > 0 ? tr('Завтра') : tr('Вчера')} sx={{ fontSize: '0.5em', ml: 0.25, color: c.tertiary, fontWeight: 700 }}>
                    {rel > 0 ? `+${rel}` : rel}
                  </Box>
                )}
              </Box>
            </Box>
          )
        })}
        {/* «• Пт, 27 ноя • Созвон через 15 мин» */}
        {cm.showDate && (
          <PillSegment row={row} c={c} cfg={cfg}>
            {(() => {
              const s = new Intl.DateTimeFormat(locale(), { weekday: 'short', day: 'numeric', month: 'short' }).format(now)
              return s.charAt(0).toUpperCase() + s.slice(1)
            })()}
          </PillSegment>
        )}
        {cm.showWeek && <PillSegment row={row} c={c} cfg={cfg}>{tr('нед. {n}', { n: isoWeek(now) })}</PillSegment>}
        {holiday && (
          <PillSegment row={row} c={c} cfg={cfg}>
            <Box component="span" sx={{ color: cfg.calendar.weekendColor || c.tertiary, fontWeight: 600 }}>
              {tr(holiday.name)}
            </Box>
          </PillSegment>
        )}
        {cm.showTasks && openTasks > 0 && (
          <PillSegment row={row} c={c} cfg={cfg} title={tr('Незавершённых дел на сегодня: {n}', { n: openTasks })}>
            <TaskAltRounded sx={{ fontSize: fs * 0.62, mr: 0.4, verticalAlign: '-0.12em' }} />
            {tr('дел: {n}', { n: openTasks })}
          </PillSegment>
        )}
        {dndOn && (
          <PillSegment row={row} c={c} cfg={cfg} title={tr('Не беспокоить')}>
            <NotificationsOffRounded sx={{ fontSize: fs * 0.62, mr: 0.4, verticalAlign: '-0.12em' }} />
            {tr('до {t}', { t: formatHm(cfg.notifications.dndUntil, cfg.format.hour12) })}
          </PillSegment>
        )}
        {pomoOn && (pomoActive || cm.pomodoroControls) && (
          <PillSegment row={row} c={c} cfg={cfg}>
            {pomoActive && (
              <Box component="span" sx={{ color: phaseColor(cfg, c, pomo!), fontWeight: 700 }}>
                {pomodoroBadgeText(cfg, pomo!, now.getTime())}
              </Box>
            )}
            {cm.pomodoroControls && !preview && (
              <Box
                component="span"
                onMouseEnter={() => setOverControls(true)}
                onMouseLeave={() => setOverControls(false)}
                sx={{ display: 'inline-flex', gap: 0.25, ml: pomoActive ? 0.5 : 0, verticalAlign: 'middle' }}
              >
                <Box component="button" sx={ctrlBtn} onClick={() => window.api.pomodoro('toggle')} title={pomo!.running ? tr('Пауза') : tr('Старт фокуса')}>
                  {pomo!.running ? <PauseRounded sx={{ fontSize: fs * 0.8 }} /> : pomoActive ? <PlayArrowRounded sx={{ fontSize: fs * 0.8 }} /> : <Box component="span" sx={{ fontSize: fs * 0.7 }}>🍅</Box>}
                </Box>
                {pomoActive && (
                  <Box component="button" sx={ctrlBtn} onClick={() => window.api.pomodoro('skip')} title={tr('Пропустить этап')}>
                    <SkipNextRounded sx={{ fontSize: fs * 0.8 }} />
                  </Box>
                )}
              </Box>
            )}
          </PillSegment>
        )}
        {cm.showNextEvent && snap && !pomoActive && (() => {
          const ev = nextEvent(snap, cfg, now.getTime())
          if (!ev) return null
          const title = ev.title.length > 28 ? `${ev.title.slice(0, 27)}…` : ev.title
          return (
            <PillSegment row={row} c={c} cfg={cfg} title={`${ev.title} · ${countdown(ev, now.getTime(), cfg.format.hour12)}`}>
              <EventRounded sx={{ fontSize: fs * 0.62, color: ev.color, mr: 0.4, verticalAlign: '-0.12em' }} />
              {title} <Box component="span" sx={{ color: c.primary, fontWeight: 700 }}>{countdown(ev, now.getTime(), cfg.format.hour12)}</Box>
            </PillSegment>
          )
        })()}
      </Box>
    </Box>
  )
}

/** Дополнительный сегмент капсулы (дата, ближайшее событие) с разделителем */
function PillSegment({ row, c, cfg, title, children }: { row: boolean; c: ReturnType<typeof m3Colors>; cfg: AppConfig; title?: string; children: React.ReactNode }) {
  const fs = cfg.compact.fontSize
  return (
    <Box title={title} sx={{ display: 'flex', alignItems: 'center', gap: 0.75, whiteSpace: 'nowrap' }}>
      {row && <Box sx={{ width: '1px', alignSelf: 'stretch', my: 0.5, mr: 0.5, bgcolor: hexToRgba(c.outlineVariant, 0.8) }} />}
      <Box component="span" sx={{ fontSize: Math.max(10, fs * 0.62), fontWeight: 500, color: hexToRgba(c.onSurfaceVariant, cfg.theme.textOpacity / 100) }}>
        {children}
      </Box>
    </Box>
  )
}
