import { StrictMode, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import Box from '@mui/material/Box'
import IconButton from '@mui/material/IconButton'
import SettingsRounded from '@mui/icons-material/SettingsRounded'
import LockRounded from '@mui/icons-material/LockRounded'
import CalendarMonthRounded from '@mui/icons-material/CalendarMonthRounded'
import ViewQuiltRounded from '@mui/icons-material/ViewQuiltRounded'
import { DetailView } from './DetailView'
import { pomodoroIconReps, trayIconReps } from './trayIcon'
import { PomodoroContext, usePomodoro } from '../lib/usePomodoro'
import { sound } from '../lib/audio'
import { displayMs, isBreakPhase, isFocusPhase, progressOf } from '../../../shared/pomodoro'
import { useEvents, useToday } from '../lib/calendar'
import '../lib/fonts'
import { resolveDark, useConfig, useNow, useSystemDark } from '../lib/useConfig'
import { applyColorScheme, m3Colors, hexToRgba } from '../lib/theme'
import { CompactClock } from './CompactClock'
import { ghostOpacity, useWindowDrag } from '../lib/useWindowDrag'
import LockOpenRounded from '@mui/icons-material/LockOpenRounded'
import { effectiveMode, isCompact, lookOf, nextMode, VIEW_MODES, withContextLook } from '@shared/config'
import { setLang, tr } from '@shared/i18n'
import { setMainZone } from '../lib/time'

// Окно полностью прозрачное: никакого фона у html/body
const style = document.createElement('style')
style.textContent = `
  html, body { margin: 0; padding: 0; background: transparent !important; overflow: hidden; user-select: none; }
  #root { display: inline-block; }
  * { box-sizing: border-box; }
`
document.head.appendChild(style)

/** Короткие названия режимов (ключи перевода); порядок как в VIEW_MODES */
const MODE_TITLES: Record<(typeof VIEW_MODES)[number], string> = {
  pill: 'Мини-бейдж',
  agenda: 'Часы + повестка',
  month: 'Часы + сетка месяца',
  split: 'Split View: часы, сетка и повестка',
  cards: 'Карточки: часы, календарь, Pomodoro, чек-лист',
  free: 'Отдельные карточки — двигать по рабочему столу'
}

/** Поля вокруг контента, чтобы тень цифр и скругления не обрезались краем окна */
const SAFE_MARGIN = 10

function WidgetApp() {
  const [rawCfg, update] = useConfig()
  // Цвет и подложка текущего состояния (рабочий стол / поверх приложений) поверх вкладки «Тема»
  const cfg = useMemo(() => (rawCfg ? withContextLook(rawCfg) : null), [rawCfg])
  const look = rawCfg ? lookOf(rawCfg) : null
  const zoom = (look?.scale ?? 100) / 100
  const lookOpacity = (look?.opacity ?? 100) / 100
  /** Дополнительное уменьшение, чтобы виджет помещался на экране (1 — не нужно) */
  const [fit, setFit] = useState(1)
  const fitRef = useRef(1)
  /** Сколько раз подряд меняли масштаб подгонки (защита от зацикливания) */
  const fitSteps = useRef(0)
  const dragHandlers = useWindowDrag(!!rawCfg?.window.locked)
  const systemDark = useSystemDark()
  const now = useNow()
  const rootRef = useRef<HTMLDivElement>(null)
  const [hover, setHover] = useState(false)
  const snap = useEvents()
  const pomo = usePomodoro()
  const cfgRef = useRef(cfg)
  cfgRef.current = cfg

  // Звук конца этапа (гонг/колокольчик) — по сигналу из main
  useEffect(() => window.api.onChime((kind) => sound.chime(kind, (cfgRef.current?.pomodoro.soundVolume ?? 60) / 100)), [])
  // Фоновый шум: только пока таймер идёт (и, по настройке, только в фазе фокуса)
  const pm = cfg?.pomodoro
  const ambientOn = !!pm && pm.enabled && pm.ambient !== 'off' && pomo.running && (!pm.ambientOnlyFocus || isFocusPhase(pomo.phase))
  useEffect(() => {
    if (!pm) return
    sound.setAmbient(ambientOn ? pm.ambient : 'off', pm.ambientVolume / 100)
  }, [ambientOn, pm?.ambient, pm?.ambientVolume])
  const today = useToday()

  // Значок трея с числом месяца: перерисовывается в полночь и при смене темы панели задач
  const [taskbarLight, setTaskbarLight] = useState<boolean | null>(null)
  useEffect(() => {
    const check = () => void window.api.getTaskbarLight().then(setTaskbarLight)
    check()
    const id = setInterval(check, 60_000)
    return () => clearInterval(id)
  }, [])
  // Пока идёт Pomodoro — кольцо прогресса и минуты (оранжевый — работа, бирюзовый — отдых), иначе число месяца
  const pomoActive = !!pm?.enabled && pomo.phase !== 'idle'
  const nowMs = now.getTime()
  const pomoMin = pomoActive ? (pomo.duration > 0 ? Math.ceil(displayMs(pomo, nowMs) / 60_000) : Math.floor(displayMs(pomo, nowMs) / 60_000)) : 0
  const pomoStep = pomoActive ? Math.round(progressOf(pomo, nowMs) * 48) : 0
  const pomoColor = isBreakPhase(pomo.phase) ? pm?.breakColor || '#26A69A' : pm?.workColor || '#FF7043'
  useEffect(() => {
    if (taskbarLight === null) return
    if (pomoActive) window.api.setTrayIcon(pomodoroIconReps(pomoStep / 48, pomoMin, pomoColor, taskbarLight, !pomo.running))
    else window.api.setTrayIcon(trayIconReps(today.getDate(), taskbarLight))
  }, [today.getDate(), taskbarLight, pomoActive, pomoMin, pomoStep, pomoColor, pomo.running])

  // Окно подгоняется под размер контента
  useLayoutEffect(() => {
    const el = rootRef.current
    if (!el) return
    const send = () => {
      const r = el.getBoundingClientRect()
      // Виджет не должен быть больше экрана: если при выбранном масштабе он выше или шире рабочей области,
      // уменьшаем его целиком (fit < 1). Размеры getBoundingClientRect уже учитывают CSS zoom.
      const cur = zoom * fitRef.current
      const need = Math.min(1, window.screen.availHeight / ((r.height / cur) * zoom), window.screen.availWidth / ((r.width / cur) * zoom))
      // Гистерезис: уменьшаем сразу, как только не помещается, а увеличиваем обратно только с запасом —
      // иначе из-за округлений размеров масштаб «дрожит» и React уходит в бесконечные перерисовки
      let next = fitRef.current
      if (need < fitRef.current - 0.005) next = Math.max(0.4, Math.floor(need * 100) / 100)
      // Снова помещается целиком — возвращаем полный размер (иначе после уменьшения до 0,97–0,99 виджет так и
      // оставался чуть меньше: «запас» в 0,04 при потолке 1 недостижим)
      else if (need >= 0.999 && fitRef.current < 1) next = 1
      else if (need > fitRef.current + 0.04) next = Math.floor(need * 100) / 100
      if (next !== fitRef.current && fitSteps.current < 12) {
        fitSteps.current++
        fitRef.current = next
        setFit(next)
        return // размер пересчитается после применения нового масштаба
      }
      fitSteps.current = 0
      window.api.resizeWidget(r.width, r.height)
    }
    const ro = new ResizeObserver(send)
    ro.observe(el)
    send()
    return () => ro.disconnect()
  }, [cfg !== null, cfg ? effectiveMode(cfg) : '', zoom, fit])

  // Масштаб состояния (и подгонка под экран): CSS zoom на #root (window.zoom общий у всех окон одного origin — не подходит)
  useLayoutEffect(() => {
    const root = document.getElementById('root')
    if (root) root.style.zoom = String(zoom * fit)
  }, [zoom, fit])

  // «Призрак»: main следит за курсором и сообщает точно, над окном он или нет — события мыши страницы
  // для этого ненадёжны (mouseleave теряется, когда курсор уходит быстро или окно пропускает клики)
  useEffect(() => window.api.onHover(setHover), [])

  const schemeDark = cfg ? resolveDark(cfg.theme.mode, systemDark) : systemDark
  useEffect(() => applyColorScheme(schemeDark, true), [schemeDark])

  if (!cfg) return null
  setLang(cfg.language)
  setMainZone(cfg.local.timeZone)
  const dark = resolveDark(cfg.theme.mode, systemDark)
  const locked = cfg.window.locked
  const c = m3Colors(cfg.theme.seedColor, dark)

  // Мини-часы: свой обработчик мыши и перетаскивание за ручку
  if (isCompact(cfg)) {
    return (
      // Со стеклом окно мини-бейджа — сама панель: без полей; подложка капсулы рисуется на всё окно
      // (Windows не даёт сделать окно ниже своего минимума — иначе под капсулой осталась бы пустая полоса стекла)
      <Box
        ref={rootRef}
        sx={{
          p: cfg.theme.backdrop ? 0 : `${SAFE_MARGIN}px`,
          display: 'inline-block',
          opacity: lookOpacity,
          ...(cfg.theme.backdrop && {
            '&::before': { content: '""', position: 'fixed', inset: 0, zIndex: -1, backgroundColor: hexToRgba(c.surfaceContainerHigh, cfg.compact.bgOpacity > 0 ? cfg.compact.bgOpacity / 100 : Math.max(cfg.theme.bgOpacity / 100, 0.72)) },
            '& > *': { backgroundColor: 'transparent', borderColor: 'transparent', boxShadow: 'none' }
          })
        }}
      >
        <CompactClock cfg={cfg} dark={dark} now={now} snap={snap} pomo={pomo} />
      </Box>
    )
  }

  return (
    <Box
      ref={rootRef}
      {...dragHandlers}
      onContextMenu={(e) => {
        // Блоки (часы, календарь, карточки) показывают своё меню и останавливают всплытие сами
        if (e.defaultPrevented || (e.target as HTMLElement | null)?.closest?.('input, textarea')) return
        e.preventDefault()
        window.api.showWidgetMenu()
      }}
      sx={{
        p: `${SAFE_MARGIN}px`,
        position: 'relative',
        opacity: ghostOpacity(cfg.window, hover) * lookOpacity,
        transition: 'opacity .25s ease',
        // Не закреплён — тянем окно за любую точку (вручную, см. useWindowDrag: так работает правая кнопка мыши)
        cursor: locked ? 'default' : 'move'
      }}
    >
      {/* Панель инструментов виджета: над содержимым, ничего не перекрывает */}
      {(
        <Box
          className="widget-tools"
          sx={{
            display: 'flex',
            justifyContent: 'flex-end',
            gap: 0.25,
            mb: 0.5,
            opacity: 0.5,
            transition: 'opacity .2s',
            '&:hover': { opacity: 1 }
          }}
        >
          <Box sx={{ display: 'flex', gap: 0.25, p: 0.25, borderRadius: 5, WebkitAppRegion: 'no-drag', bgcolor: hexToRgba(c.surfaceContainerHighest, 0.9) }}>
          <IconButton
            size="small"
            title={tr('Режим: {mode} → {next} ({key})', {
              mode: tr(MODE_TITLES[effectiveMode(cfg)]),
              next: tr(MODE_TITLES[nextMode(effectiveMode(cfg))]),
              key: cfg.hotkeys.cycleMode || '—'
            })}
            onClick={() => window.api.cycleMode()}
            sx={{ color: c.onSurfaceVariant }}
          >
            <ViewQuiltRounded sx={{ fontSize: 16 }} />
          </IconButton>
          <IconButton size="small" title={locked ? tr('Позиция закреплена — нажмите, чтобы снова перемещать') : tr('Закрепить позицию')} onClick={() => update({ window: { locked: !locked } })} sx={{ color: locked ? c.primary : c.onSurfaceVariant }}>
              {locked ? <LockRounded sx={{ fontSize: 16 }} /> : <LockOpenRounded sx={{ fontSize: 16 }} />}
            </IconButton>
          <IconButton size="small" title={tr('Календарь и заметки')} onClick={() => window.api.openCalendar()} sx={{ color: c.onSurfaceVariant }}>
            <CalendarMonthRounded sx={{ fontSize: 16 }} />
          </IconButton>
          <IconButton size="small" title={tr('Настройки')} onClick={() => window.api.openSettings()} sx={{ color: c.onSurfaceVariant }}>
              <SettingsRounded sx={{ fontSize: 16 }} />
            </IconButton>
          </Box>
        </Box>
      )}

      <PomodoroContext.Provider value={{ state: pomo, enabled: cfg.pomodoro.enabled }}>
        <DetailView cfg={cfg} dark={dark} now={now} today={today} snap={snap} pomo={pomo} />
      </PomodoroContext.Provider>
    </Box>
  )
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <WidgetApp />
  </StrictMode>
)
