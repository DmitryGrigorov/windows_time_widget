// Всплывающее окно трея: «Часы + Календарь» над значком, прячется при потере фокуса.
import { StrictMode, useEffect, useState } from 'react'
import { createRoot } from 'react-dom/client'
import Box from '@mui/material/Box'
import Button from '@mui/material/Button'
import Chip from '@mui/material/Chip'
import IconButton from '@mui/material/IconButton'
import Paper from '@mui/material/Paper'
import Typography from '@mui/material/Typography'
import AddRounded from '@mui/icons-material/AddRounded'
import CalendarMonthRounded from '@mui/icons-material/CalendarMonthRounded'
import NotificationsOffRounded from '@mui/icons-material/NotificationsOffRounded'
import SettingsRounded from '@mui/icons-material/SettingsRounded'
import type { AppConfig } from '@shared/config'
import { isDnd } from '@shared/config'
import { locale, tr } from '@shared/i18n'
import { dateKey, formatHm, isoWeek } from '../../../shared/events'
import '../lib/fonts'
import { useEvents, useToday } from '../lib/calendar'
import { compactVisibleZones, compactZoneName, resolveZone } from '../lib/compact'
import { PageShell, useAutoSize, usePageTheme } from '../lib/pageTheme'
import { formatTime } from '../lib/time'
import { fontStack } from '../lib/fonts'
import { useNow } from '../lib/useConfig'
import { DayPanel, MonthGrid } from '../widget/CalendarBlocks'
import { visuals } from '../widget/WorldClock'
import { PomodoroCard } from '../widget/Pomodoro'
import { PomodoroContext, usePomodoro } from '../lib/usePomodoro'

const MARGIN = 12

function Flyout({ cfg, dark }: { cfg: AppConfig; dark: boolean }) {
  const now = useNow()
  const today = useToday()
  const snap = useEvents()
  const pomo = usePomodoro()
  const [selected, setSelected] = useState(today)
  const [root, setRoot] = useState<HTMLDivElement | null>(null)
  const [gridKey, setGridKey] = useState(0)
  useAutoSize(root)

  // Каждое открытие — снова на сегодняшнем дне
  useEffect(
    () =>
      window.api.onFlyoutShown(() => {
        setSelected(new Date())
        setGridKey((k) => k + 1)
      }),
    []
  )
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && window.api.closeWindow()
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])

  // Внутри окна — сплошная поверхность Material 3 без прозрачности и тени текста
  const solid: AppConfig = { ...cfg, theme: { ...cfg.theme, bgOpacity: 100, textOpacity: 100, textShadow: 0, blur: 0 }, fonts: { ...cfg.fonts, label: { size: 13, weight: 500 } } }
  const v = visuals(solid, dark)
  const c = v.c
  const t = formatTime(now, resolveZone('local'), cfg.format.hour12, false)
  const date = new Intl.DateTimeFormat(locale(), { weekday: 'long', day: 'numeric', month: 'long', year: 'numeric' }).format(now)
  const zones = compactVisibleZones(cfg).filter((z) => z.timeZone !== 'local')
  const dnd = isDnd(cfg)

  return (
    <Box ref={setRoot} sx={{ p: `${MARGIN}px`, width: 380 + MARGIN * 2, fontFamily: fontStack(cfg.fonts.family) }}>
      <Paper
        sx={{
          borderRadius: 7,
          bgcolor: c.surfaceContainer,
          border: `1px solid ${c.outlineVariant}`,
          boxShadow: `0 8px 28px ${dark ? 'rgba(0,0,0,.55)' : 'rgba(0,0,0,.18)'}`,
          p: 2.25,
          display: 'flex',
          flexDirection: 'column',
          gap: 1.5,
          color: c.onSurface
        }}
      >
        <Box sx={{ display: 'flex', alignItems: 'flex-end', gap: 1.5 }}>
          <Typography sx={{ fontSize: 44, fontWeight: 300, lineHeight: 1, fontVariantNumeric: 'tabular-nums' }}>
            {t.hm}
            {t.period && <span style={{ fontSize: 16, marginLeft: 4 }}>{t.period}</span>}
          </Typography>
          <Box sx={{ pb: 0.5, minWidth: 0 }}>
            <Typography variant="body2" sx={{ fontWeight: 600, lineHeight: 1.2 }}>
              {date.charAt(0).toUpperCase() + date.slice(1)}
            </Typography>
            <Typography variant="caption" sx={{ color: c.onSurfaceVariant }}>
              {tr('Неделя {n}', { n: isoWeek(now) })}
            </Typography>
          </Box>
        </Box>

        {zones.length > 0 && (
          <Box sx={{ display: 'flex', flexWrap: 'wrap', gap: 0.75 }}>
            {zones.map((z) => {
              const zt = formatTime(now, resolveZone(z.timeZone), cfg.format.hour12, false)
              return (
                <Chip
                  key={z.id}
                  size="small"
                  label={`${compactZoneName(z)} ${zt.hm}${zt.period ? ' ' + zt.period : ''}`}
                  sx={{ bgcolor: c.secondaryContainer, color: c.onSecondaryContainer, fontVariantNumeric: 'tabular-nums' }}
                />
              )
            })}
          </Box>
        )}

        <Box sx={{ borderRadius: 4, bgcolor: c.surfaceContainerLow, p: 1.25 }}>
          <MonthGrid key={gridKey} cfg={solid} v={v} snap={snap} today={today} selected={selected} onSelect={setSelected} />
        </Box>

        {cfg.pomodoro.enabled && (
          <Box sx={{ borderRadius: 4, bgcolor: c.surfaceContainerLow, p: 1.5 }}>
            <PomodoroCard cfg={solid} c={c} state={pomo} now={now} snap={snap} width={322} update={(p) => void window.api.updateConfig(p)} />
          </Box>
        )}

        <PomodoroContext.Provider value={{ state: pomo, enabled: cfg.pomodoro.enabled }}>
          <DayPanel cfg={solid} v={v} snap={snap} date={selected} today={today} width={346} />
        </PomodoroContext.Provider>

        <Box sx={{ display: 'flex', alignItems: 'center', gap: 1, pt: 0.5, borderTop: `1px solid ${c.outlineVariant}` }}>
          <Button size="small" startIcon={<AddRounded />} onClick={() => window.api.openQuickAdd(dateKey(selected))}>
            {tr('Событие')}
          </Button>
          <Button size="small" startIcon={<CalendarMonthRounded />} onClick={() => window.api.openCalendar(dateKey(selected))}>
            {tr('Календарь')}
          </Button>
          <Box sx={{ flex: 1 }} />
          {dnd && (
            <Chip
              size="small"
              icon={<NotificationsOffRounded />}
              label={tr('до {t}', { t: formatHm(cfg.notifications.dndUntil, cfg.format.hour12) })}
              onDelete={() => window.api.setDnd('off')}
              title={tr('Не беспокоить')}
            />
          )}
          <IconButton size="small" onClick={() => window.api.openSettings()} title={tr('Настройки')}>
            <SettingsRounded fontSize="small" />
          </IconButton>
        </Box>
      </Paper>
    </Box>
  )
}

function App() {
  const { cfg, theme, dark } = usePageTheme()
  return <PageShell theme={theme} transparent>{cfg && <Flyout cfg={cfg} dark={dark} />}</PageShell>
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>
)
