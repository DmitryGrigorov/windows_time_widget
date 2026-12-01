import { memo, type CSSProperties } from 'react'
import Box from '@mui/material/Box'
import Chip from '@mui/material/Chip'
import LightModeRounded from '@mui/icons-material/LightModeRounded'
import DarkModeRounded from '@mui/icons-material/DarkModeRounded'
import type { AppConfig, FontSpec } from '@shared/config'
import { displayName, localDisplayName } from '../lib/cities'
import { fontStack } from '../lib/fonts'
import { hexToRgba, m3Colors, type M3Colors } from '../lib/theme'
import {
  dayRelation,
  dayRelationLabel,
  formatDate,
  formatDiff,
  formatTime,
  isDaytime,
  mainZone,
  offsetMinutes
} from '../lib/time'
import { tr } from '@shared/i18n'

export interface ClockModel {
  key: string
  timeZone: string
  name: string
  isLocal: boolean
}

/** Список часов для отрисовки: локальные + пользовательские */
export function clockModels(cfg: AppConfig): ClockModel[] {
  const list: ClockModel[] = []
  if (cfg.local.show) list.push({ key: 'local', timeZone: mainZone(), name: localDisplayName(cfg.local.label), isLocal: true })
  for (const c of cfg.clocks) list.push({ key: c.id, timeZone: c.timeZone, name: displayName(c.timeZone, c.label), isLocal: false })
  return list
}

export interface Visuals {
  c: M3Colors
  dark: boolean
  textColor: (base: string) => string
  textShadow: string
  surface: (base: string) => string
  border: string
  backdrop: string
  /** «Стекло»: системное размытие за окном включено */
  glass: boolean
  /** Блик поверх подложки карточки (у стекла — диагональный, как у настоящего стекла; иначе 'none') */
  gloss: string
  /** Внутренний отсвет по кромке карточки — объём «жидкого стекла» ('none' без стекла) */
  rim: string
}

export function visuals(cfg: AppConfig, dark: boolean): Visuals {
  const c = m3Colors(cfg.theme.seedColor, dark)
  const bg = cfg.theme.bgOpacity / 100
  const ta = cfg.theme.textOpacity / 100
  const s = cfg.theme.textShadow / 100
  // Тень должна контрастировать с цветом цифр: светлый текст — тёмная тень, тёмный — светлое свечение
  const shadowRgb = dark ? '0, 0, 0' : '255, 255, 255'
  const textShadow =
    s > 0
      ? `0 1px ${(1 + 3 * s).toFixed(1)}px rgba(${shadowRgb}, ${(0.35 + 0.55 * s).toFixed(2)}), 0 0 ${(4 + 14 * s).toFixed(1)}px rgba(${shadowRgb}, ${(0.6 * s).toFixed(2)})`
      : 'none'
  return {
    c,
    dark,
    textColor: (base) => hexToRgba(base, ta),
    textShadow,
    surface: (base) => (bg > 0 ? hexToRgba(base, bg) : 'transparent'),
    // Стекло: тонкая светлая рамка-кромка и диагональный блик (как на образце «liquid glass»)
    border: cfg.theme.backdrop ? `1px solid rgba(255, 255, 255, ${dark ? 0.24 : 0.6})` : bg > 0 ? `1px solid ${hexToRgba(c.outlineVariant, Math.min(1, bg * 0.7))}` : '1px solid transparent',
    backdrop: bg > 0 && cfg.theme.blur > 0 ? `blur(${cfg.theme.blur}px) saturate(1.4)` : 'none',
    glass: cfg.theme.backdrop,
    rim: !cfg.theme.backdrop ? 'none' : dark ? 'inset 0 1px 0 rgba(255,255,255,.3), inset 0 -1px 0 rgba(0,0,0,.3), inset 0 0 16px rgba(255,255,255,.07)' : 'inset 0 1px 0 rgba(255,255,255,.85), inset 0 -1px 0 rgba(0,0,0,.12), inset 0 0 16px rgba(255,255,255,.28)',
    gloss: cfg.theme.backdrop ? `linear-gradient(135deg, rgba(255,255,255,${dark ? 0.16 : 0.5}) 0%, rgba(255,255,255,${dark ? 0.05 : 0.2}) 45%, rgba(255,255,255,${dark ? 0.02 : 0.08}) 100%)` : 'none'
  }
}

interface CardProps {
  model: ClockModel
  now: Date
  cfg: AppConfig
  v: Visuals
  main: boolean
  font: FontSpec
  framed: boolean
  style?: CSSProperties
}

const ClockCard = memo(function ClockCard({ model, now, cfg, v, main, font, framed, style }: CardProps) {
  const { c } = v
  const f = cfg.format
  const t = formatTime(now, model.timeZone, f.hour12, f.showSeconds)
  const diffMin = offsetMinutes(now, model.timeZone) - offsetMinutes(now, mainZone())
  const rel = dayRelation(now, model.timeZone)
  const day = isDaytime(now, model.timeZone)

  const fg = main ? c.onPrimaryContainer : c.onSurface
  const fgMuted = main ? c.onPrimaryContainer : c.onSurfaceVariant
  const labelFont = cfg.fonts.label

  const chipSx = {
    height: Math.round(labelFont.size * 1.7),
    fontSize: Math.max(10, labelFont.size - 1),
    fontWeight: 600,
    color: v.textColor(main ? c.onPrimaryContainer : c.onSecondaryContainer),
    bgcolor: hexToRgba(main ? c.primaryContainer : c.secondaryContainer, Math.max(0.35, cfg.theme.bgOpacity / 100)),
    border: `1px solid ${hexToRgba(main ? c.primary : c.outline, 0.35)}`,
    fontVariantNumeric: 'tabular-nums',
    '& .MuiChip-label': { px: 1 },
    textShadow: 'none',
    backdropFilter: 'blur(6px)'
  } as const

  return (
    <Box
      sx={{
        position: 'relative',
        display: 'flex',
        flexDirection: 'column',
        gap: 0.5,
        minWidth: 0,
        px: framed ? `${cfg.layout.padding}px` : 0.5,
        py: framed ? `${Math.round(cfg.layout.padding * 0.75)}px` : 0.25,
        borderRadius: `${cfg.layout.radius}px`,
        bgcolor: framed ? v.surface(main ? c.primaryContainer : c.surfaceContainer) : 'transparent',
        backgroundImage: framed ? v.gloss : 'none',
        boxShadow: framed ? v.rim : 'none',
        border: framed ? v.border : 'none',
        backdropFilter: framed ? v.backdrop : 'none',
        color: v.textColor(fg),
        textShadow: v.textShadow,
        transition: 'background-color .3s, color .3s',
        ...style
      }}
    >
      {/* Заголовок: день/ночь, город, бейджи */}
      {(f.showCity || f.showDayNight || f.showDiff) && (
      <Box data-part="clock-head" sx={{ display: 'flex', alignItems: 'center', gap: 1, minHeight: labelFont.size * 1.7 }}>
        {f.showDayNight &&
          (day ? (
            <LightModeRounded sx={{ fontSize: labelFont.size + 4, color: v.textColor('#FFB300'), filter: v.textShadow === 'none' ? 'none' : 'drop-shadow(0 1px 2px rgba(0,0,0,.35))' }} />
          ) : (
            <DarkModeRounded sx={{ fontSize: labelFont.size + 4, color: v.textColor(v.dark ? c.tertiary : c.primary) }} />
          ))}
        <Box
          component="span"
          sx={{
            fontSize: labelFont.size,
            fontWeight: labelFont.weight,
            color: v.textColor(fgMuted),
            letterSpacing: 0.2,
            whiteSpace: 'nowrap',
            overflow: 'hidden',
            textOverflow: 'ellipsis',
            flex: 1
          }}
        >
          {f.showCity ? model.name : ''}
        </Box>
        {f.showDiff && (
          <Box sx={{ display: 'flex', gap: 0.5, flexShrink: 0 }}>
            {!model.isLocal && <Chip size="small" label={formatDiff(diffMin)} sx={chipSx} />}
            {/* День — только когда он другой («Завтра»/«Вчера»): одинаковое «Сегодня» у всех поясов было шумом */}
            {!model.isLocal && rel !== 0 && <Chip size="small" label={dayRelationLabel(rel)} sx={{ ...chipSx, color: v.textColor(c.onTertiaryContainer), bgcolor: hexToRgba(c.tertiaryContainer, Math.max(0.45, cfg.theme.bgOpacity / 100)), border: `1px solid ${hexToRgba(c.tertiary, 0.4)}` }} />}
          </Box>
        )}
      </Box>
      )}

      {/* Время */}
      <Box
        sx={{
          display: 'flex',
          alignItems: 'baseline',
          fontSize: font.size,
          fontWeight: font.weight,
          lineHeight: 1.05,
          fontVariantNumeric: 'tabular-nums',
          fontFeatureSettings: '"tnum" 1',
          letterSpacing: font.size > 40 ? -1 : 0,
          whiteSpace: 'nowrap'
        }}
      >
        <span>{t.hm}</span>
        {t.seconds !== null && (
          <Box component="span" sx={{ fontSize: '0.5em', opacity: 0.75, ml: '0.12em' }}>
            :{t.seconds}
          </Box>
        )}
        {t.period && (
          <Box component="span" sx={{ fontSize: '0.38em', fontWeight: 500, ml: '0.3em', opacity: 0.85 }}>
            {t.period}
          </Box>
        )}
      </Box>

      {f.showDate && (
        <Box component="span" sx={{ fontSize: labelFont.size, fontWeight: 400, color: v.textColor(fgMuted), whiteSpace: 'nowrap' }}>
          {formatDate(now, model.timeZone)}
        </Box>
      )}
    </Box>
  )
})

interface WorldClockProps {
  cfg: AppConfig
  dark: boolean
  now: Date
  /** Без собственной общей подложки (её рисует родитель) */
  bare?: boolean
}

/** Компоновка всех часов: колонка, ряд или сетка */
export function WorldClock({ cfg, dark, now, bare = false }: WorldClockProps) {
  const v = visuals(cfg, dark)
  const models = clockModels(cfg)
  const L = cfg.layout
  const combined = L.cardStyle === 'combined'
  const emphasize = L.emphasizeMain

  const containerLayout: CSSProperties =
    L.mode === 'grid'
      ? { display: 'grid', gridTemplateColumns: `repeat(${Math.max(1, Math.min(L.gridColumns, models.length))}, minmax(max-content, 1fr))` }
      : { display: 'flex', flexDirection: L.mode === 'row' ? 'row' : 'column', alignItems: 'stretch' }

  return (
    <Box
      sx={{
        ...containerLayout,
        gap: `${L.gap}px`,
        fontFamily: fontStack(cfg.fonts.family),
        ...(combined && !bare && {
          p: `${L.padding}px`,
          borderRadius: `${L.radius}px`,
          bgcolor: v.surface(v.c.surfaceContainer),
          border: v.border,
          backdropFilter: v.backdrop
        })
      }}
    >
      {models.length === 0 && (
        <Box sx={{ p: 2, color: v.textColor(v.c.onSurface), textShadow: v.textShadow, fontSize: 14 }}>
          {tr('Нет часов — добавьте города в настройках')}
        </Box>
      )}
      {models.map((m, i) => {
        const main = emphasize && i === 0
        return (
          <ClockCard
            key={m.key}
            model={m}
            now={now}
            cfg={cfg}
            v={v}
            main={main}
            font={main ? cfg.fonts.main : cfg.fonts.secondary}
            framed={!combined}
            style={main && L.mode === 'grid' ? { gridColumn: '1 / -1' } : undefined}
          />
        )
      })}
    </Box>
  )
}
