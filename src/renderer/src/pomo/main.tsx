// Отдельное плавающее окно Pomodoro (Detached Mode): капсула или карточка, своя позиция/масштаб/прозрачность.
// В режиме click-through клики проходят сквозь окно, кроме кнопок управления и ручки перетаскивания.
import { StrictMode, useEffect, useRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import Box from '@mui/material/Box'
import DragIndicatorRounded from '@mui/icons-material/DragIndicatorRounded'
import CloseRounded from '@mui/icons-material/CloseRounded'
import type { AppConfig } from '@shared/config'
import { tr } from '@shared/i18n'
import '../lib/fonts'
import { fontStack } from '../lib/fonts'
import { useEvents } from '../lib/calendar'
import { PageShell, useAutoSize, usePageTheme } from '../lib/pageTheme'
import { hexToRgba } from '../lib/theme'
import { useNow } from '../lib/useConfig'
import { PomodoroContext, usePomodoro } from '../lib/usePomodoro'
import { PomodoroCard, PomodoroPill } from '../widget/Pomodoro'
import { visuals } from '../widget/WorldClock'

const MARGIN = 8

function PomoWidget({ cfg, dark }: { cfg: AppConfig; dark: boolean }) {
  const now = useNow()
  const state = usePomodoro()
  const snap = useEvents()
  const [root, setRoot] = useState<HTMLDivElement | null>(null)
  const [dragging, setDragging] = useState(false)
  const raf = useRef(0)
  const interactive = useRef(false)
  useAutoSize(root)

  const v = visuals(cfg, dark)
  const c = v.c
  const w = cfg.pomodoro.window
  const pill = w.style === 'pill'

  // Click-through: окно ловит мышь только над кнопками, полями ввода и ручкой
  useEffect(() => {
    if (!w.clickThrough) return
    const onMove = (e: MouseEvent) => {
      const hit = !!(e.target as HTMLElement | null)?.closest('button, input, .pomo-hit, .MuiSlider-root')
      if (hit !== interactive.current || dragging) {
        interactive.current = hit || dragging
        window.api.setInteractive(interactive.current)
      }
    }
    const onLeave = () => {
      if (dragging) return
      interactive.current = false
      window.api.setInteractive(false)
    }
    document.addEventListener('mousemove', onMove)
    document.addEventListener('mouseleave', onLeave)
    return () => {
      document.removeEventListener('mousemove', onMove)
      document.removeEventListener('mouseleave', onLeave)
    }
  }, [w.clickThrough, dragging])

  const grip = (
    <Box
      className="pomo-hit"
      title={tr('Тяните, чтобы подвинуть')}
      onPointerDown={(e) => {
        if (e.button !== 0) return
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
      sx={{ display: 'grid', placeItems: 'center', alignSelf: 'stretch', cursor: dragging ? 'grabbing' : 'grab', color: c.onSurfaceVariant, opacity: 0.6, '&:hover': { opacity: 1 } }}
    >
      <DragIndicatorRounded fontSize="small" />
    </Box>
  )

  return (
    <Box ref={setRoot} sx={{ p: `${MARGIN}px`, display: 'inline-block', fontFamily: fontStack(cfg.fonts.family) }}>
      <Box
        sx={{
          // Масштаб окна-виджета (CSS zoom масштабирует и раскладку, окно подстраивается)
          zoom: w.scale,
          display: 'flex',
          alignItems: pill ? 'center' : 'flex-start',
          gap: 1,
          px: pill ? 1 : 1.5,
          py: pill ? 0.75 : 1.5,
          pl: 0.5,
          borderRadius: pill ? '999px' : `${cfg.layout.radius}px`,
          bgcolor: hexToRgba(c.surfaceContainerHigh, Math.max(cfg.theme.bgOpacity / 100, 0.75)),
          border: `1px solid ${hexToRgba(c.outlineVariant, 0.6)}`,
          backdropFilter: cfg.theme.blur > 0 ? `blur(${cfg.theme.blur}px) saturate(1.4)` : 'none',
          boxShadow: `0 4px 14px ${hexToRgba(c.shadow, 0.25)}`,
          color: c.onSurface
        }}
      >
        {grip}
        <PomodoroContext.Provider value={{ state, enabled: true }}>
          {pill ? (
            <PomodoroPill cfg={cfg} c={c} state={state} now={now} />
          ) : (
            <PomodoroCard cfg={cfg} c={c} state={state} now={now} snap={snap} width={280} update={(p) => void window.api.updateConfig(p)} />
          )}
        </PomodoroContext.Provider>
        {!pill && (
          <Box
            component="button"
            title={tr('Скрыть мини-таймер')}
            onClick={() => void window.api.updateConfig({ pomodoro: { visible: false } })}
            sx={{ all: 'unset', cursor: 'pointer', color: c.onSurfaceVariant, opacity: 0.6, '&:hover': { opacity: 1 } }}
          >
            <CloseRounded fontSize="small" />
          </Box>
        )}
      </Box>
    </Box>
  )
}

function App() {
  const { cfg, theme, dark } = usePageTheme()
  return <PageShell theme={theme} transparent>{cfg && <PomoWidget cfg={cfg} dark={dark} />}</PageShell>
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>
)
