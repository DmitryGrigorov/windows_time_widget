// Главная страница настроек: быстрая настройка виджета крупными плитками (значок над подписью) —
// раскладка, блоки, где показывать, оформление — и переходы во все остальные разделы.
import { useContext, useState, type ReactNode } from 'react'
import { HintsContext, SwitchRow } from '../ui'
import Button from '@mui/material/Button'
import CenterFocusStrongRounded from '@mui/icons-material/CenterFocusStrongRounded'
import RestartAltRounded from '@mui/icons-material/RestartAltRounded'
import Box from '@mui/material/Box'
import Paper from '@mui/material/Paper'
import Slider from '@mui/material/Slider'
import Typography from '@mui/material/Typography'
import { useTheme } from '@mui/material/styles'
import ScheduleRounded from '@mui/icons-material/ScheduleRounded'
import CalendarMonthRounded from '@mui/icons-material/CalendarMonthRounded'
import TimerRounded from '@mui/icons-material/TimerRounded'
import ChecklistRounded from '@mui/icons-material/ChecklistRounded'
import WallpaperRounded from '@mui/icons-material/WallpaperRounded'
import WebAssetRounded from '@mui/icons-material/WebAssetRounded'
import FlipToFrontRounded from '@mui/icons-material/FlipToFrontRounded'
import AutoModeRounded from '@mui/icons-material/AutoModeRounded'
import LightModeRounded from '@mui/icons-material/LightModeRounded'
import DarkModeRounded from '@mui/icons-material/DarkModeRounded'
import SettingsBrightnessRounded from '@mui/icons-material/SettingsBrightnessRounded'
import CheckRounded from '@mui/icons-material/CheckRounded'
import { currentContext, effectiveMode, lookPatch, modePatch, PALETTE_PRESETS, type AppConfig, type ConfigPatch, type ViewMode } from '@shared/config'
import { tr } from '@shared/i18n'
import { CLOCK_STYLES, clockStyleActive, clockStylePatch } from '@shared/clockStyles'
import { fontStack } from '../../lib/fonts'
import { hexToRgba } from '../../lib/theme'
import { AboutFooter } from './Updates'

type Rect = { x: number; y: number; w: number; h: number; k: 'clock' | 'cal' | 'list' | 'other' }

interface Preset {
  id: string
  label: string
  mode: ViewMode
  blocks?: 'below' | 'side'
  rects: Rect[]
}

/** Раскладки: схема в координатах 0–100 */
const PRESETS: Preset[] = [
  { id: 'below', label: 'Часы сверху, календарь снизу', mode: 'month', blocks: 'below', rects: [{ x: 28, y: 6, w: 44, h: 36, k: 'clock' }, { x: 28, y: 48, w: 44, h: 46, k: 'cal' }] },
  { id: 'side', label: 'Часы слева, календарь справа', mode: 'month', blocks: 'side', rects: [{ x: 8, y: 18, w: 38, h: 64, k: 'clock' }, { x: 52, y: 18, w: 40, h: 64, k: 'cal' }] },
  { id: 'agenda', label: 'Часы и список дел', mode: 'agenda', blocks: 'below', rects: [{ x: 28, y: 6, w: 44, h: 36, k: 'clock' }, { x: 28, y: 48, w: 44, h: 46, k: 'list' }] },
  { id: 'split', label: 'Часы, календарь и дела дня', mode: 'split', rects: [{ x: 8, y: 8, w: 38, h: 34, k: 'clock' }, { x: 8, y: 48, w: 38, h: 44, k: 'cal' }, { x: 52, y: 8, w: 40, h: 84, k: 'list' }] },
  { id: 'cards', label: 'Карточки в ряд', mode: 'cards', rects: [{ x: 4, y: 26, w: 20, h: 48, k: 'clock' }, { x: 28, y: 26, w: 20, h: 48, k: 'cal' }, { x: 52, y: 26, w: 20, h: 48, k: 'other' }, { x: 76, y: 26, w: 20, h: 48, k: 'list' }] },
  { id: 'free', label: 'Отдельные карточки — двигать мышью', mode: 'free', rects: [{ x: 6, y: 8, w: 30, h: 34, k: 'clock' }, { x: 60, y: 14, w: 34, h: 44, k: 'cal' }, { x: 22, y: 58, w: 28, h: 34, k: 'other' }] },
  { id: 'pill', label: 'Мини-бейдж в углу', mode: 'pill', rects: [{ x: 44, y: 10, w: 50, h: 16, k: 'clock' }] }
]

function Block({ title, hint, children }: { title: string; hint?: string; children: ReactNode }) {
  const t = useTheme()
  const hints = useContext(HintsContext)
  return (
    <Paper title={!hints ? hint : undefined} sx={{ p: 2.5, borderRadius: 6, bgcolor: t.m3.surfaceContainerLow, border: `1px solid ${t.m3.outlineVariant}` }}>
      <Typography variant="subtitle1" sx={{ fontWeight: 600, color: t.m3.onSurface }}>
        {title}
      </Typography>
      {hints && hint && (
        <Typography variant="body2" sx={{ color: t.m3.onSurfaceVariant }}>
          {hint}
        </Typography>
      )}
      <Box sx={{ mt: 1.5 }}>{children}</Box>
    </Paper>
  )
}

/** Плитка-выбор: значок (или схема) сверху, подпись снизу */
function Tile({ selected, onClick, label, hint, children, footer, minWidth = 104 }: { selected?: boolean; onClick: () => void; label: string; hint?: string; children: ReactNode; footer?: ReactNode; minWidth?: number }) {
  const t = useTheme()
  return (
    <Box
      component="button"
      onClick={onClick}
      aria-pressed={selected}
      title={hint}
      sx={{
        all: 'unset',
        boxSizing: 'border-box',
        cursor: 'pointer',
        position: 'relative',
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'center',
        gap: 0.75,
        minWidth,
        flex: `1 1 ${minWidth}px`,
        px: 1,
        py: 1.25,
        borderRadius: 4,
        textAlign: 'center',
        border: `1.5px solid ${selected ? t.m3.primary : t.m3.outlineVariant}`,
        bgcolor: selected ? t.m3.secondaryContainer : 'transparent',
        color: selected ? t.m3.onSecondaryContainer : t.m3.onSurfaceVariant,
        transition: 'background-color .15s, border-color .15s, transform .1s',
        '&:hover': { bgcolor: selected ? t.m3.secondaryContainer : t.m3.surfaceContainerHigh },
        '&:active': { transform: 'scale(.98)' },
        '&:focus-visible': { outline: `2px solid ${t.m3.primary}`, outlineOffset: 2 }
      }}
    >
      {selected && <CheckRounded sx={{ position: 'absolute', top: 6, right: 6, fontSize: 16, color: t.m3.primary }} />}
      {children}
      <Typography sx={{ fontSize: 12.5, fontWeight: selected ? 700 : 500, lineHeight: 1.25, color: selected ? t.m3.onSecondaryContainer : t.m3.onSurface }}>{label}</Typography>
      {footer}
    </Box>
  )
}

function Scheme({ rects }: { rects: Rect[] }) {
  const t = useTheme()
  const color = { clock: t.m3.primary, cal: t.m3.tertiary, list: t.m3.secondary, other: t.m3.outline }
  return (
    <Box sx={{ position: 'relative', width: 92, height: 58, borderRadius: 2, bgcolor: t.m3.surfaceContainerHighest, overflow: 'hidden' }}>
      {rects.map((r, i) =>
        r.k === 'list' ? (
          <Box key={i} sx={{ position: 'absolute', left: `${r.x}%`, top: `${r.y}%`, width: `${r.w}%`, height: `${r.h}%`, display: 'flex', flexDirection: 'column', justifyContent: 'space-evenly' }}>
            {[100, 80, 90].map((w, j) => (
              <Box key={j} sx={{ height: 3, width: `${w}%`, borderRadius: 2, bgcolor: color.list }} />
            ))}
          </Box>
        ) : (
          <Box key={i} sx={{ position: 'absolute', left: `${r.x}%`, top: `${r.y}%`, width: `${r.w}%`, height: `${r.h}%`, borderRadius: r.h < 20 ? 99 : '3px', bgcolor: color[r.k], opacity: r.k === 'cal' ? 0.85 : 1 }} />
        )
      )}
    </Box>
  )
}

// Сетка, а не flex-wrap: плитки одинаковой ширины и в неполной последней строке
const tiles = { display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(132px, 1fr))', gap: 1 } as const

export function HomeTab({ cfg, update, tabs, onGoto, onResetAll }: { cfg: AppConfig; update: (p: ConfigPatch) => void; tabs: { index: number; label: string; hint: string; icon: ReactNode }[]; onGoto: (tab: number) => void; onResetAll: () => void }) {
  const t = useTheme()
  const [confirmReset, setConfirmReset] = useState(false)
  const widgetShown = cfg.contexts[currentContext(cfg)].enabled
  const mode = effectiveMode(cfg)
  const activePreset = PRESETS.find((p) => p.mode === mode && (p.mode !== 'month' || p.blocks === (cfg.view.blocks === 'side' ? 'side' : 'below')))?.id
  const applyPreset = (p: Preset) => update({ view: { ...modePatch(cfg, p.mode).view, ...(p.blocks ? { blocks: p.blocks } : {}) } })

  const pomoOn = cfg.pomodoro.enabled && cfg.pomodoro.visible
  const cardsMode = mode === 'cards' || mode === 'free'
  const where = cfg.view.autoSwitch ? 'auto' : cfg.window.level
  // Выбранное место сразу включается — иначе виджет пропал бы, если это состояние было выключено
  const setWhere = (v: 'desktop' | 'normal' | 'top' | 'auto') =>
    update(
      v === 'auto'
        ? { view: { autoSwitch: true }, contexts: { desktop: { enabled: true }, app: { enabled: true } } }
        : { view: { autoSwitch: false }, window: { level: v }, contexts: { [v === 'top' ? 'app' : 'desktop']: { enabled: true } } }
    )
  const ctx = currentContext(cfg)
  const look = cfg.contexts[ctx]
  const big = { fontSize: 28 }

  return (
    <>
      {/* Спасательная строка: виджет пропал или настройки запутались */}
      <Box sx={{ display: 'flex', gap: 1, flexWrap: 'wrap', alignItems: 'center' }}>
        <Button variant="contained" disableElevation startIcon={<CenterFocusStrongRounded />} onClick={() => window.api.resetPosition()} title={tr('Показывает виджет, возвращает его в центр экрана, снимает закрепление и «клики сквозь»')}>
          {tr('Вернуть виджет на экран')}
        </Button>
        {confirmReset ? (
          <>
            <Button color="error" variant="outlined" startIcon={<RestartAltRounded />} onClick={() => { setConfirmReset(false); onResetAll() }}>
              {tr('Да, сбросить все настройки')}
            </Button>
            <Button onClick={() => setConfirmReset(false)}>{tr('Отмена')}</Button>
          </>
        ) : (
          <Button variant="outlined" startIcon={<RestartAltRounded />} onClick={() => setConfirmReset(true)} title={tr('Вернуть настройки по умолчанию. Задачи, календари и города сохранятся')}>
            {tr('Сбросить настройки')}
          </Button>
        )}
        {!widgetShown && (
          <Typography variant="body2" sx={{ color: t.m3.error }}>
            {tr('Сейчас виджет скрыт в этом состоянии — нажмите «Вернуть виджет на экран»')}
          </Typography>
        )}
      </Box>

      <Block title={tr('Раскладка')} hint={tr('Как расположить часы и календарь. Применяется сразу')}>
        <Box sx={tiles}>
          {PRESETS.map((p) => (
            <Tile key={p.id} label={tr(p.label)} selected={activePreset === p.id} onClick={() => applyPreset(p)} minWidth={128}>
              <Scheme rects={p.rects} />
            </Tile>
          ))}
        </Box>
        {/* Для раскладок в две колонки */}
        <Box sx={{ mt: 1.5, display: 'flex', flexDirection: 'column', gap: 0.5 }}>
          <SwitchRow
            label={tr('Общая подложка под всем виджетом')}
            hint={tr('Одна карточка под часами, календарём и Pomodoro вместо отдельной у каждого блока')}
            checked={cfg.layout.cardStyle === 'combined'}
            onChange={(v) => update({ layout: { cardStyle: v ? 'combined' : 'separate' } })}
          />
          <SwitchRow
            label={tr('Выравнивать колонки по высоте')}
            hint={tr('В раскладках в две колонки короткая колонка дотягивается до низа длинной, без «ступеньки»')}
            checked={cfg.layout.equalColumns}
            onChange={(v) => update({ layout: { equalColumns: v } })}
          />
        </Box>
      </Block>

      <Block title={tr('Все настройки')}>
        <Box sx={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(150px, 1fr))', gap: 1 }}>
          {tabs.map((tab) => (
            <Tile key={tab.index} label={tab.label} onClick={() => onGoto(tab.index)} minWidth={0} footer={<Typography sx={{ fontSize: 11.5, lineHeight: 1.25, color: t.m3.onSurfaceVariant }}>{tab.hint}</Typography>}>
              <Box sx={{ color: t.m3.primary, display: 'grid', '& svg': { fontSize: 26 } }}>{tab.icon}</Box>
            </Tile>
          ))}
        </Box>
      </Block>

      <Block title={tr('Стиль часов')} hint={tr('Готовые наборы шрифта, размера, фона и деталей — дальше можно подправить на вкладках «Шрифты» и «Тема»')}>
        <Box sx={tiles}>
          {CLOCK_STYLES.map((st) => (
            <Tile key={st.id} label={tr(st.label)} selected={clockStyleActive(cfg, st)} onClick={() => update(clockStylePatch(st))}>
              <Box
                sx={{
                  height: 54,
                  minWidth: 96,
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  whiteSpace: 'nowrap',
                  px: 1.25,
                  borderRadius: 2.5,
                  bgcolor: st.bg === 0 ? 'transparent' : hexToRgba(t.m3.onSurface, 0.04 + (st.bg / 100) * 0.1),
                  border: st.bg === 0 ? `1px dashed ${t.m3.outlineVariant}` : '1px solid transparent',
                  color: t.m3.onSurface,
                  fontFamily: fontStack(st.family),
                  fontVariantNumeric: 'tabular-nums',
                  fontWeight: st.main[1],
                  fontSize: st.preview,
                  lineHeight: 1
                }}
              >
                {/* Одна строка, секунды мельче и по базовой линии — как на самом виджете */}
                <Box component="span" sx={{ display: 'inline-flex', alignItems: 'baseline' }}>
                  12:45
                  {st.seconds && <Box component="span" sx={{ fontSize: '0.5em', opacity: 0.75, ml: '0.12em' }}>:07</Box>}
                </Box>
              </Box>
            </Tile>
          ))}
        </Box>
      </Block>

      <Block title={tr('Что показывать')}>
        <Box sx={tiles}>
          <Tile label={tr('Часы')} selected={cfg.view.showClocks} onClick={() => update({ view: { showClocks: !cfg.view.showClocks } })}>
            <ScheduleRounded sx={big} />
          </Tile>
          <Tile label={tr('Календарь')} selected={cfg.view.showCalendar} onClick={() => update({ view: { showCalendar: !cfg.view.showCalendar } })}>
            <CalendarMonthRounded sx={big} />
          </Tile>
          <Tile label="Pomodoro" selected={pomoOn} onClick={() => update({ pomodoro: pomoOn ? { visible: false } : { enabled: true, visible: true } })}>
            <TimerRounded sx={big} />
          </Tile>
          <Tile
            label={tr('Чек-лист')}
            hint={cardsMode ? undefined : tr('Чек-лист есть в раскладках с карточками')}
            selected={cfg.view.showChecklist && cardsMode}
            onClick={() => update({ view: { showChecklist: cardsMode ? !cfg.view.showChecklist : true, ...(cardsMode ? {} : modePatch(cfg, 'cards').view) } })}
          >
            <ChecklistRounded sx={big} />
          </Tile>
        </Box>
      </Block>

      <Block title={tr('Где показывать')}>
        <Box sx={tiles}>
          <Tile label={tr('На рабочем столе')} hint={tr('Под окнами программ')} selected={where === 'desktop'} onClick={() => setWhere('desktop')}>
            <WallpaperRounded sx={big} />
          </Tile>
          <Tile label={tr('Обычное окно')} selected={where === 'normal'} onClick={() => setWhere('normal')}>
            <WebAssetRounded sx={big} />
          </Tile>
          <Tile label={tr('Поверх всех окон')} selected={where === 'top'} onClick={() => setWhere('top')}>
            <FlipToFrontRounded sx={big} />
          </Tile>
          <Tile label={tr('Авто')} hint={tr('Пока активен рабочий стол — первый вид на своём уровне окна; как только активно приложение — второй, поверх окон')} selected={where === 'auto'} onClick={() => setWhere('auto')}>
            <AutoModeRounded sx={big} />
          </Tile>
        </Box>
      </Block>

      <Block title={tr('Оформление')}>
        <Box sx={tiles}>
          <Tile label={tr('Светлая')} selected={cfg.theme.mode === 'light'} onClick={() => update({ theme: { mode: 'light' } })}>
            <LightModeRounded sx={big} />
          </Tile>
          <Tile label={tr('Тёмная')} selected={cfg.theme.mode === 'dark'} onClick={() => update({ theme: { mode: 'dark' } })}>
            <DarkModeRounded sx={big} />
          </Tile>
          <Tile label={tr('Системная')} selected={cfg.theme.mode === 'system'} onClick={() => update({ theme: { mode: 'system' } })}>
            <SettingsBrightnessRounded sx={big} />
          </Tile>
        </Box>
        <Box sx={{ display: 'flex', alignItems: 'center', gap: 1.25, mt: 2, flexWrap: 'wrap' }}>
          <Typography sx={{ minWidth: 120, color: t.m3.onSurface }}>{tr('Цвет')}</Typography>
          {PALETTE_PRESETS.map((p) => {
            const sel = cfg.theme.seedColor.toLowerCase() === p.color.toLowerCase()
            return (
              <Box
                key={p.color}
                component="button"
                title={p.name}
                aria-pressed={sel}
                onClick={() => update({ theme: { seedColor: p.color } })}
                sx={{ all: 'unset', cursor: 'pointer', width: 32, height: 32, borderRadius: sel ? 2.5 : '50%', bgcolor: p.color, boxShadow: sel ? `0 0 0 3px ${t.m3.onSurface}` : 'inset 0 0 0 1px rgba(0,0,0,.25)', transition: 'border-radius .2s', '&:focus-visible': { outline: `2px solid ${t.m3.primary}`, outlineOffset: 3 } }}
              />
            )
          })}
        </Box>
        {[
          { label: tr('Размер'), value: look.scale, min: 50, max: 200, step: 5, set: (v: number) => update(lookPatch(ctx, { scale: v })) },
          { label: tr('Непрозрачность фона карточек'), value: cfg.theme.bgOpacity, min: 0, max: 100, step: 1, set: (v: number) => update({ theme: { bgOpacity: v } }) }
        ].map((s) => (
          <Box key={s.label} sx={{ display: 'flex', alignItems: 'center', gap: 2, mt: 1 }}>
            <Typography sx={{ minWidth: 120, flexShrink: 0, color: t.m3.onSurface }}>{s.label}</Typography>
            <Slider value={s.value} min={s.min} max={s.max} step={s.step} onChange={(_, v) => s.set(v as number)} sx={{ flex: 1 }} />
            <Typography variant="body2" sx={{ width: 52, textAlign: 'right', color: t.m3.primary, fontWeight: 600, fontVariantNumeric: 'tabular-nums' }}>
              {s.value} %
            </Typography>
          </Box>
        ))}
      </Block>

      <AboutFooter cfg={cfg} />
    </>
  )
}
