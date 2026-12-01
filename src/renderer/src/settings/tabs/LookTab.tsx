// Вкладка «Рабочий стол и поверх окон»: виджет на рабочем столе и «внешний» виджет поверх приложений
// настраиваются раздельно — включить/выключить, режим, цвет, размер, подложка и прозрачность.
import Box from '@mui/material/Box'
import Button from '@mui/material/Button'
import Chip from '@mui/material/Chip'
import MenuItem from '@mui/material/MenuItem'
import Select from '@mui/material/Select'
import Switch from '@mui/material/Switch'
import Typography from '@mui/material/Typography'
import { useTheme } from '@mui/material/styles'
import SwapHorizRoundedSec from '@mui/icons-material/SwapHorizRounded'
import DesktopWindowsRounded from '@mui/icons-material/DesktopWindowsRounded'
import FlipToFrontRounded from '@mui/icons-material/FlipToFrontRounded'
import ColorizeRounded from '@mui/icons-material/ColorizeRounded'
import {
  currentContext,
  lookPatch,
  PALETTE_PRESETS,
  VIEW_MODES,
  CARD_KINDS,
  WIDGET_CONTEXTS,
  type CardKind,
  type AppConfig,
  type ConfigPatch,
  type ContextLook,
  type ViewMode,
  type WidgetContext
} from '@shared/config'
import { tr } from '@shared/i18n'
import { m3Colors } from '../../lib/theme'
import { Row, Section, SliderRow, SwitchRow } from '../ui'
import type { ReactNode } from 'react'
import ToggleButton from '@mui/material/ToggleButton'
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup'
import DashboardCustomizeRounded from '@mui/icons-material/DashboardCustomizeRounded'
import ScheduleRounded from '@mui/icons-material/ScheduleRounded'
import CalendarMonthRounded from '@mui/icons-material/CalendarMonthRounded'
import TimerRounded from '@mui/icons-material/TimerRounded'
import ChecklistRounded from '@mui/icons-material/ChecklistRounded'
import { effectiveMode, modePatch } from '@shared/config'

/** Подписи режимов — те же ключи перевода, что в меню трея */
const MODE_NAMES: Record<ViewMode, string> = {
  pill: 'Мини-бейдж',
  agenda: 'Часы + повестка',
  month: 'Часы + сетка месяца',
  split: 'Split View: часы, сетка и повестка',
  cards: 'Карточки: часы, календарь, Pomodoro, чек-лист',
  free: 'Отдельные карточки — двигать по рабочему столу'
}

function ColorDot({ color, selected, title, onClick }: { color: string; selected: boolean; title: string; onClick: () => void }) {
  const t = useTheme()
  return (
    <Box
      component="button"
      title={title}
      onClick={onClick}
      sx={{
        width: 30,
        height: 30,
        p: 0,
        borderRadius: selected ? 2 : '50%',
        bgcolor: color,
        border: `3px solid ${selected ? t.m3.onSurface : 'transparent'}`,
        boxShadow: 'inset 0 0 0 1px rgba(0,0,0,.2)',
        cursor: 'pointer',
        transition: 'border-radius .2s',
        outline: 'none'
      }}
    />
  )
}

function ContextCard({ cfg, ctx, update }: { cfg: AppConfig; ctx: WidgetContext; update: (p: ConfigPatch) => void }) {
  const t = useTheme()
  const look = cfg.contexts[ctx]
  const set = (l: Partial<ContextLook>) => update(lookPatch(ctx, l))
  const active = currentContext(cfg) === ctx
  const auto = cfg.view.autoSwitch
  const seed = look.seedColor || cfg.theme.seedColor
  const preview = m3Colors(seed, t.palette.mode === 'dark')
  const isPreset = PALETTE_PRESETS.some((p) => p.color.toLowerCase() === look.seedColor.toLowerCase())

  // Режим этого состояния: на рабочем столе — view.mode; поверх приложений — appMode (авто) или topMode
  const modeValue: ViewMode | 'same' = ctx === 'desktop' ? cfg.view.mode : auto ? cfg.view.appMode : cfg.view.topMode
  const setMode = (v: ViewMode | 'same') =>
    update(ctx === 'desktop' ? { view: { mode: v as ViewMode } } : auto ? { view: { appMode: v as ViewMode } } : { view: { topMode: v } })

  const title = ctx === 'desktop' ? tr('На рабочем столе') : tr('Поверх приложений')
  const when =
    ctx === 'desktop'
      ? auto
        ? tr('Пока активен рабочий стол')
        : tr('Уровни окна «Обычное окно» и «На уровне рабочего стола»')
      : auto
        ? tr('Пока активно любое приложение')
        : tr('Уровень окна «Поверх всех окон»')

  return (
    <Section
      icon={ctx === 'desktop' ? <DesktopWindowsRounded /> : <FlipToFrontRounded />}
      defaultOpen
      title={title}
      subtitle={when}
      action={
        <Box sx={{ display: 'flex', alignItems: 'center', gap: 1 }}>
          {active && <Chip size="small" color="primary" label={tr('Сейчас')} />}
          <Switch checked={look.enabled} onChange={(_, v) => set({ enabled: v })} title={tr('Показывать виджет')} />
        </Box>
      }
    >
      {!look.enabled ? (
        <Typography variant="body2" sx={{ color: t.m3.onSurfaceVariant }}>
          {tr('Виджет в этом состоянии скрыт. Вернуть — переключателем справа или пунктом «Показать виджет» в трее.')}
        </Typography>
      ) : (
        <>
          {!active && (
            // Настройки неактивного состояния сейчас ничего не меняют на экране — говорим об этом прямо
            <Box data-inactive-note={ctx} sx={{ display: 'flex', alignItems: 'center', flexWrap: 'wrap', gap: 1, px: 1.5, py: 1, borderRadius: 3, bgcolor: t.m3.surfaceContainerHigh, color: t.m3.onSurfaceVariant }}>
              <Typography variant="body2" sx={{ flex: '1 1 200px', minWidth: 0 }}>
                {ctx === 'app'
                  ? tr('Сейчас виджет на рабочем столе — эти настройки начнут действовать, когда он окажется поверх приложений.')
                  : tr('Сейчас виджет поверх приложений — эти настройки начнут действовать, когда он вернётся на рабочий стол.')}
              </Typography>
              {!auto && (
                <Button size="small" variant="outlined" data-show-state={ctx} onClick={() => update(wherePatch(cfg, ctx))}>
                  {tr('Показать сейчас')}
                </Button>
              )}
            </Box>
          )}
          <Row label={tr('Режим')}>
            <Select size="small" value={modeValue} onChange={(e) => setMode(e.target.value as ViewMode | 'same')} sx={{ minWidth: 0, width: 260, maxWidth: '100%' }}>
              {ctx === 'app' && !auto && <MenuItem value="same">{tr('Как на рабочем столе')}</MenuItem>}
              {VIEW_MODES.map((m) => (
                <MenuItem key={m} value={m}>
                  {tr(MODE_NAMES[m])}
                </MenuItem>
              ))}
            </Select>
          </Row>

          <Box>
            <Box sx={{ display: 'flex', alignItems: 'baseline', justifyContent: 'space-between', mb: 0.75 }}>
              <Typography variant="body1" sx={{ color: t.m3.onSurface }}>
                {tr('Цвет')}
              </Typography>
              <Typography variant="body2" sx={{ color: t.m3.onSurfaceVariant, fontFamily: look.seedColor ? 'Roboto Mono' : undefined }}>
                {look.seedColor ? look.seedColor.toUpperCase() : tr('Из темы')}
              </Typography>
            </Box>
            <Box sx={{ display: 'flex', gap: 0.75, alignItems: 'center', flexWrap: 'wrap' }}>
              <Button size="small" variant={look.seedColor ? 'text' : 'outlined'} onClick={() => set({ seedColor: '' })} sx={{ minWidth: 0, px: 1.25, mr: 0.25 }}>
                {tr('Из темы')}
              </Button>
              {PALETTE_PRESETS.map((p) => (
                <ColorDot key={p.color} color={p.color} title={p.name} selected={look.seedColor.toLowerCase() === p.color.toLowerCase()} onClick={() => set({ seedColor: p.color })} />
              ))}
              <Box
                component="label"
                title={tr('Свой цвет')}
                sx={{
                  position: 'relative',
                  width: 30,
                  height: 30,
                  borderRadius: look.seedColor && !isPreset ? 2 : '50%',
                  display: 'grid',
                  placeItems: 'center',
                  cursor: 'pointer',
                  bgcolor: look.seedColor && !isPreset ? look.seedColor : 'transparent',
                  border: `3px solid ${look.seedColor && !isPreset ? t.m3.onSurface : t.m3.outline}`
                }}
              >
                <ColorizeRounded sx={{ fontSize: 16, color: look.seedColor && !isPreset ? preview.onPrimary : t.m3.onSurfaceVariant }} />
                <input type="color" value={seed} onChange={(e) => set({ seedColor: e.target.value })} style={{ position: 'absolute', inset: 0, opacity: 0, width: '100%', height: '100%', cursor: 'pointer' }} />
              </Box>
            </Box>
          </Box>

          <SliderRow label={tr('Размер')} value={look.scale} min={50} max={200} step={5} unit=" %" onChange={(v) => set({ scale: v })} />
          <SliderRow label={tr('Непрозрачность виджета')} hint={tr('Весь виджет: цифры, текст и фон')} value={look.opacity} min={20} max={100} unit=" %" onChange={(v) => set({ opacity: v })} />
          <SwitchRow label={tr('Фон из вкладки «Тема»')} hint={tr('Выключите, чтобы задать свою непрозрачность подложки для этого состояния')} checked={look.bgOpacity < 0} onChange={(v) => set({ bgOpacity: v ? -1 : cfg.theme.bgOpacity })} />
          {look.bgOpacity >= 0 && <SliderRow label={tr('Непрозрачность фона карточек')} hint={tr('0 % — фона нет совсем')} value={look.bgOpacity} min={0} max={100} unit=" %" onChange={(v) => set({ bgOpacity: v })} />}
          <Box>
            <Button size="small" onClick={() => set({ seedColor: '', bgOpacity: -1, opacity: 100, scale: 100 })}>
              {tr('Сбросить вид')}
            </Button>
          </Box>
        </>
      )}
    </Section>
  )
}

/** Что можно включить в бейдже каждой карточки: поле настроек и подпись (ключ перевода) */
const BADGE_OPTIONS: Record<CardKind, [string, string][]> = {
  clocks: [
    ['seconds', 'Секунды'],
    ['city', 'Название города']
  ],
  calendar: [
    ['weekday', 'День недели'],
    ['month', 'Месяц'],
    ['year', 'Год'],
    ['dot', 'Точка «есть дела сегодня»']
  ],
  pomodoro: [],
  checklist: []
}

/** Карточки и бейджи: какие блоки показывать и в каком виде — полном, компактном или бейджем */
function FreeCardsSection({ cfg, update }: { cfg: AppConfig; update: (p: ConfigPatch) => void }) {
  const t = useTheme()
  const active = effectiveMode(cfg) === 'free'
  const pomoOn = cfg.pomodoro.enabled && cfg.pomodoro.display === 'embedded' && cfg.pomodoro.visible
  const badgePatch = (kind: CardKind, p: Record<string, boolean>) => ({ badges: { [kind]: p } }) as ConfigPatch
  /** Вид карточки: варианты полного вида (у каждой свои) + «Бейдж» */
  const variant = <T extends string>(kind: CardKind, value: T, options: [T, string][], view: (v: T) => ConfigPatch['view']) => (
    <ToggleButtonGroup
      exclusive
      size="small"
      data-card-view={kind}
      value={cfg.badges[kind].on ? 'badge' : value}
      onChange={(_, v: T | 'badge' | null) => v && update(v === 'badge' ? badgePatch(kind, { on: true }) : { ...badgePatch(kind, { on: false }), view: view(v) })}
    >
      {[...options, ['badge', tr('Бейдж')] as [string, string]].map(([v, label]) => (
        <ToggleButton key={v} value={v} sx={{ px: 1.5 }}>
          {label}
        </ToggleButton>
      ))}
    </ToggleButtonGroup>
  )
  const chip = (key: string, label: string, on: boolean, onClick: () => void) => (
    <Chip key={key} data-opt={key} data-on={on ? '1' : '0'} size="small" clickable label={label} color={on ? 'primary' : 'default'} variant={on ? 'filled' : 'outlined'} onClick={onClick} />
  )
  const row = (kind: CardKind, icon: ReactNode, label: string, on: boolean, toggle: (v: boolean) => void, control: ReactNode) => {
    const b = cfg.badges[kind] as AppConfig['badges'][CardKind] & Record<string, boolean>
    return (
      <Box key={kind} data-card-row={kind} sx={{ opacity: on ? 1 : 0.6 }}>
        <Box sx={{ display: 'flex', alignItems: 'center', flexWrap: 'wrap', columnGap: 1.5, rowGap: 0.75, minHeight: 44 }}>
          <Box sx={{ color: t.m3.onSurfaceVariant, display: 'grid' }}>{icon}</Box>
          <Typography sx={{ flex: '1 1 120px', minWidth: 0 }}>{label}</Typography>
          {on && control}
          <Switch checked={on} onChange={(_, v) => toggle(v)} title={tr('Показывать карточку')} />
        </Box>
        {on && (
          <Box data-card-opts={kind} sx={{ display: 'flex', alignItems: 'center', flexWrap: 'wrap', gap: 0.75, pl: 4.5, pb: 1 }}>
            {b.on && (
              <ToggleButtonGroup exclusive size="small" data-badge-dir={kind} value={b.vertical ? 'v' : 'h'} onChange={(_, v: 'h' | 'v' | null) => v && update(badgePatch(kind, { vertical: v === 'v' }))}>
                <ToggleButton value="h" sx={{ px: 1.25, py: 0.25 }}>
                  {tr('Горизонтальный')}
                </ToggleButton>
                <ToggleButton value="v" sx={{ px: 1.25, py: 0.25 }}>
                  {tr('Вертикальный')}
                </ToggleButton>
              </ToggleButtonGroup>
            )}
            {b.on && BADGE_OPTIONS[kind].map(([key, text]) => chip(key, tr(text), b[key], () => update(badgePatch(kind, { [key]: !b[key] }))))}
            {chip('top', tr('Поверх всех окон'), cfg.cardsOnTop[kind], () => update({ cardsOnTop: { [kind]: !cfg.cardsOnTop[kind] } } as ConfigPatch))}
          </Box>
        )}
      </Box>
    )
  }
  const allBadges = CARD_KINDS.every((k) => cfg.badges[k].on)
  const setAll = (on: boolean) => update({ badges: Object.fromEntries(CARD_KINDS.map((k) => [k, { on }])) } as ConfigPatch)
  return (
    <Section
      icon={<DashboardCustomizeRounded />}
      defaultOpen
      title={tr('Отдельные карточки')}
      subtitle={tr('Вид каждой карточки: полная, компактная или бейдж — самый маленький вид, по клику раскрывается в карточку. Работает во всех раскладках. «Поверх всех окон» у карточки действует в режиме «Отдельные карточки»')}
      action={
        <Box sx={{ display: 'flex', gap: 1, flexWrap: 'wrap' }}>
          <Button size="small" variant="outlined" data-all-badges="1" onClick={() => setAll(!allBadges)}>
            {allBadges ? tr('Все — карточками') : tr('Все — бейджами')}
          </Button>
          {active ? (
            <Button size="small" variant="outlined" onClick={() => window.api.arrangeCards()}>
              {tr('Собрать в ряд')}
            </Button>
          ) : (
            <Button size="small" variant="contained" disableElevation onClick={() => update(modePatch(cfg, 'free'))}>
              {tr('Включить этот режим')}
            </Button>
          )}
        </Box>
      }
    >
      {row('clocks', <ScheduleRounded />, tr('Часы'), cfg.view.showClocks, (v) => update({ view: { showClocks: v } }), variant('clocks', cfg.view.freeClocks, [['cards', tr('Крупные карточки')], ['list', tr('Компактный список')]], (v) => ({ freeClocks: v })))}
      {row('calendar', <CalendarMonthRounded />, tr('Календарь'), cfg.view.showCalendar, (v) => update({ view: { showCalendar: v } }), variant('calendar', cfg.view.cardsCalendar, [['month', tr('Сетка месяца')], ['agenda', tr('Повестка')]], (v) => ({ cardsCalendar: v })))}
      {row('pomodoro', <TimerRounded />, 'Pomodoro', pomoOn, (v) => update({ pomodoro: v ? { enabled: true, display: 'embedded', visible: true } : { visible: false } }), variant('pomodoro', cfg.view.freePomodoro, [['full', tr('Полная карточка')], ['simple', tr('Простое кольцо')]], (v) => ({ freePomodoro: v })))}
      {row('checklist', <ChecklistRounded />, tr('Чек-лист'), cfg.view.showChecklist, (v) => update({ view: { showChecklist: v } }), variant('checklist', 'full', [['full', tr('Полная')]], () => ({})))}
      <SwitchRow
        label={tr('Перетаскивать только за ручку')}
        hint={tr('У каждой отдельной карточки сверху есть ручка. Выключите, чтобы тянуть карточку за любое место, кроме кнопок')}
        checked={cfg.window.dragHandle}
        onChange={(v) => update({ window: { dragHandle: v } })}
      />
    </Section>
  )
}

/** Где живёт виджет: на рабочем столе, поверх приложений или переключается сам */
type Where = WidgetContext | 'auto'
const whereOf = (cfg: AppConfig): Where => (cfg.view.autoSwitch ? 'auto' : cfg.window.level === 'top' ? 'app' : 'desktop')
/** Переключить виджет в состояние (и включить его там, если было скрыто) */
function wherePatch(cfg: AppConfig, where: Where): ConfigPatch {
  if (where === 'auto') return { view: { autoSwitch: true } }
  if (where === 'app') return { view: { autoSwitch: false }, window: { level: 'top' }, ...lookPatch('app', { enabled: true }) }
  return { view: { autoSwitch: false }, window: { level: cfg.window.level === 'top' ? 'desktop' : cfg.window.level }, ...lookPatch('desktop', { enabled: true }) }
}

export function LookTab({ cfg, update }: { cfg: AppConfig; update: (p: ConfigPatch) => void }) {
  const t = useTheme()
  const where = whereOf(cfg)
  const now = currentContext(cfg)
  return (
    <>
      <Section
        icon={<SwapHorizRoundedSec />}
        defaultOpen
        title={tr('Где сейчас виджет')}
        subtitle={tr('У виджета два состояния — на рабочем столе и поверх приложений; у каждого свой режим, цвет и размер. Здесь выбирается, какое из них на экране. Те же настройки есть в меню правой кнопки мыши по виджету.')}
      >
        <ToggleButtonGroup exclusive fullWidth data-where="1" value={where} onChange={(_, v: Where | null) => v && update(wherePatch(cfg, v))} sx={{ flexWrap: 'wrap' }}>
          <ToggleButton value="desktop" sx={{ gap: 1, textTransform: 'none', flex: '1 1 150px' }}>
            <DesktopWindowsRounded fontSize="small" />
            {tr('На рабочем столе')}
          </ToggleButton>
          <ToggleButton value="app" sx={{ gap: 1, textTransform: 'none', flex: '1 1 150px' }}>
            <FlipToFrontRounded fontSize="small" />
            {tr('Поверх приложений')}
          </ToggleButton>
          <ToggleButton value="auto" title={tr('Пока активен рабочий стол — первый вид на своём уровне окна; как только активно приложение — второй, поверх окон')} sx={{ gap: 1, textTransform: 'none', flex: '1 1 150px' }}>
            <SwapHorizRoundedSec fontSize="small" />
            {tr('Авто')}
          </ToggleButton>
        </ToggleButtonGroup>
        <Box data-where-now={now} sx={{ display: 'flex', gap: 1, alignItems: 'center', color: t.m3.onSurfaceVariant }}>
          {currentContext(cfg) === 'desktop' ? <DesktopWindowsRounded fontSize="small" /> : <FlipToFrontRounded fontSize="small" />}
          <Typography variant="body2">
            {currentContext(cfg) === 'desktop' ? tr('Сейчас виджет на рабочем столе') : tr('Сейчас виджет поверх приложений')}
          </Typography>
        </Box>
      </Section>
      <Box sx={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(min(100%, 360px), 1fr))', gap: 2, alignItems: 'start' }}>
        {/* Состояние, которое сейчас на экране, — первым */}
        {[...WIDGET_CONTEXTS].sort((a, b) => Number(b === now) - Number(a === now)).map((ctx) => (
          <ContextCard key={ctx} cfg={cfg} ctx={ctx} update={update} />
        ))}
      </Box>
      <FreeCardsSection cfg={cfg} update={update} />
    </>
  )
}
