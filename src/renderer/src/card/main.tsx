// Режим «Отдельные карточки»: одно окно — одна карточка (часы, календарь, Pomodoro или чек-лист).
// Карточку тянут мышью за любое место, кроме кнопок и полей; позицию запоминает main (cardWindows).
import { StrictMode, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import Box from '@mui/material/Box'
import { CARD_KINDS, lookOf, withContextLook, type AppConfig, type CardKind } from '@shared/config'
import { setLang, tr } from '@shared/i18n'
import { dateKey } from '../../../shared/events'
import '../lib/fonts'
import { fontStack } from '../lib/fonts'
import { sameDay, useEvents, useToday } from '../lib/calendar'
import { applyColorScheme } from '../lib/theme'
import { resolveDark, useConfig, useNow, useSystemDark } from '../lib/useConfig'
import { PomodoroContext, usePomodoro } from '../lib/usePomodoro'
import { AgendaList, MonthGrid, Panel } from '../widget/CalendarBlocks'
import { Card, Checklist, ClocksList, SimplePomodoro } from '../widget/Cards'
import { BadgeSlot } from '../widget/Badges'
import { SelectedDayList } from '../widget/DetailView'
import { PomodoroCard } from '../widget/Pomodoro'
import { visuals, WorldClock } from '../widget/WorldClock'
import { ghostOpacity, useWindowDrag } from '../lib/useWindowDrag'
import { setMainZone } from '../lib/time'

const style = document.createElement('style')
style.textContent = `
  html, body { margin: 0; padding: 0; background: transparent !important; overflow: hidden; user-select: none; }
  #root { display: inline-block; }
  * { box-sizing: border-box; }
`
document.head.appendChild(style)

const kindParam = new URLSearchParams(location.hash.slice(1)).get('kind') as CardKind | null
const KIND: CardKind = kindParam && CARD_KINDS.includes(kindParam) ? kindParam : 'clocks'

/** Поля вокруг карточки — для тени и скруглений */
const MARGIN = 10
/** Скругление углов окна, которое делает Windows 11 */
const GLASS_RADIUS = 8

function CardContent({ cfg, dark }: { cfg: AppConfig; dark: boolean }) {
  const now = useNow()
  const today = useToday()
  const snap = useEvents()
  const pomo = usePomodoro()
  const [selected, setSelected] = useState(today)
  useEffect(() => setSelected((s) => (sameDay(s, today) ? s : today)), [dateKey(today)])
  const v = visuals(cfg, dark)
  const fs = Math.max(10, cfg.fonts.label.size)
  const W = Math.round(Math.max(240, fs * 19))

  let body: ReactNode
  if (KIND === 'clocks' && cfg.view.freeClocks === 'list') {
    // Компактный список: город, смещение и время в одну строку
    body = (
      <Card kind="clocks" cfg={cfg} v={v} width={W}>
        <ClocksList cfg={cfg} v={v} now={now} />
      </Card>
    )
  } else if (KIND === 'pomodoro' && cfg.view.freePomodoro === 'simple') {
    body = (
      <Card kind="pomodoro" cfg={cfg} v={v} width={W}>
        <SimplePomodoro cfg={cfg} v={v} state={pomo} now={now} />
      </Card>
    )
  } else if (KIND === 'clocks') {
    body = (
      <Box
        data-block="clocks"
        onContextMenu={(e) => {
          e.preventDefault()
          window.api.showCardMenu('clocks')
        }}
      >
        <WorldClock cfg={cfg} dark={dark} now={now} />
      </Box>
    )
  } else if (KIND === 'calendar') {
    body = (
      <Panel cfg={cfg} v={v} framed menu="calendar">
        {cfg.view.cardsCalendar === 'agenda' ? (
          <AgendaList cfg={cfg} v={v} snap={snap} today={today} maxWidth={Math.max(260, fs * 24)} />
        ) : (
          <>
            <MonthGrid cfg={cfg} v={v} snap={snap} today={today} selected={selected} onSelect={setSelected} />
            <SelectedDayList cfg={cfg} snap={snap} date={selected} v={v} />
          </>
        )}
      </Panel>
    )
  } else if (KIND === 'pomodoro') {
    body = (
      <PomodoroContext.Provider value={{ state: pomo, enabled: cfg.pomodoro.enabled }}>
        <Panel cfg={cfg} v={v} framed menu="pomodoro">
          <PomodoroCard cfg={cfg} c={v.c} state={pomo} now={now} snap={snap} text={v.textColor} width={Math.max(260, fs * 22)} update={(p) => void window.api.updateConfig(p)} />
        </Panel>
      </PomodoroContext.Provider>
    )
  } else {
    body = (
      <Card kind="checklist" cfg={cfg} v={v} width={W}>
        <Checklist cfg={cfg} v={v} />
      </Card>
    )
  }
  return (
    <BadgeSlot kind={KIND} cfg={cfg} v={v} now={now} today={today} snap={snap} pomo={pomo}>
      {body}
    </BadgeSlot>
  )
}

function CardApp() {
  const [rawCfg] = useConfig()
  const systemDark = useSystemDark()
  // Со стеклом окно и есть панель: без полей, а скругление карточки — как у системных углов окна
  const cfg = useMemo(() => {
    const c = rawCfg ? withContextLook(rawCfg) : null
    return c && c.theme.backdrop ? { ...c, layout: { ...c.layout, radius: Math.min(c.layout.radius, GLASS_RADIUS) } } : c
  }, [rawCfg])
  const margin = cfg?.theme.backdrop ? 0 : MARGIN
  const look = rawCfg ? lookOf(rawCfg) : null
  const zoom = (look?.scale ?? 100) / 100
  const rootRef = useRef<HTMLDivElement>(null)
  // Тянуть за ручку сверху (по умолчанию) или за любое место карточки; бейдж тянется целиком
  const handleOnly = !!rawCfg?.window.dragHandle
  const dragHandlers = useWindowDrag(!!rawCfg?.window.locked, handleOnly)
  const [hover, setHover] = useState(false)
  // «Призрак»: main следит за курсором и сообщает точно, над окном он или нет — события мыши страницы
  // для этого ненадёжны (mouseleave теряется, когда курсор уходит быстро или окно пропускает клики)
  useEffect(() => window.api.onHover(setHover), [])

  const dark = cfg ? resolveDark(cfg.theme.mode, systemDark) : systemDark
  useEffect(() => applyColorScheme(dark, true), [dark])

  // Окно подгоняется под карточку
  useLayoutEffect(() => {
    const el = rootRef.current
    if (!el) return
    const send = () => {
      const r = el.getBoundingClientRect()
      window.api.resizeWidget(r.width, r.height)
    }
    const ro = new ResizeObserver(send)
    ro.observe(el)
    send()
    return () => ro.disconnect()
  }, [cfg !== null, zoom])

  useLayoutEffect(() => {
    const root = document.getElementById('root')
    if (root) root.style.zoom = String(zoom)
  }, [zoom])

  if (!cfg) return null
  setLang(cfg.language)
  setMainZone(cfg.local.timeZone)

  const glass = cfg.theme.backdrop
  const glassV = visuals(cfg, dark)

  return (
    <Box
      ref={rootRef}
      onContextMenu={(e) => {
        if (e.defaultPrevented || (e.target as HTMLElement | null)?.closest?.('input, textarea')) return
        e.preventDefault()
        window.api.showWidgetMenu()
      }}
      {...dragHandlers}
      sx={{
        position: 'relative',
        // Ручка видна слабо и проявляется при наведении; над бейджем её нет — он тянется сам
        '&:hover [data-grip]': { opacity: 1 },
        '&:has([data-badge]) [data-grip]': { display: 'none' },
        // Стекло: Windows не даёт сделать окно ниже своего минимума, и под маленьким бейджем оставалась бы пустая
        // полоса стекла — поэтому подложку бейджа рисуем на всё окно, а сам бейдж остаётся без своей
        ...(glass && {
          '&:has(> [data-badge])::before': { content: '""', position: 'fixed', inset: 0, zIndex: -1, backgroundColor: glassV.surface(glassV.c.surfaceContainer), backgroundImage: glassV.gloss },
          '& > [data-badge]': { backgroundColor: 'transparent', backgroundImage: 'none', borderColor: 'transparent' }
        }),
        p: `${margin}px`,
        display: 'inline-block',
        opacity: ((look?.opacity ?? 100) / 100) * ghostOpacity(cfg.window, hover),
        transition: 'opacity .25s ease',
        fontFamily: fontStack(cfg.fonts.family),
        cursor: cfg.window.locked || handleOnly ? 'default' : 'grab',
        '&:active': { cursor: cfg.window.locked || handleOnly ? 'default' : 'grabbing' }
      }}
    >
      {handleOnly && !cfg.window.locked && (
        <Box
          data-grip="1"
          data-drag-handle="1"
          title={tr('Перетащить карточку')}
          sx={{
            position: 'absolute',
            top: 0,
            left: '50%',
            transform: 'translateX(-50%)',
            width: 64,
            height: MARGIN + 8,
            display: 'grid',
            placeItems: 'center',
            cursor: 'grab',
            zIndex: 3,
            opacity: 0.4,
            transition: 'opacity .2s',
            '&:active': { cursor: 'grabbing' },
            '&::after': { content: '""', width: 36, height: 5, borderRadius: 3, bgcolor: dark ? 'rgba(255,255,255,.85)' : 'rgba(0,0,0,.6)', boxShadow: `0 0 0 1px ${dark ? 'rgba(0,0,0,.45)' : 'rgba(255,255,255,.6)'}` }
          }}
        />
      )}
      <CardContent cfg={cfg} dark={dark} />
    </Box>
  )
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <CardApp />
  </StrictMode>
)
