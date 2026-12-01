import { useEffect, useState } from 'react'
import Brightness6RoundedSec from '@mui/icons-material/Brightness6Rounded'
import PaletteRoundedSec from '@mui/icons-material/PaletteRounded'
import ColorLensRoundedSec from '@mui/icons-material/ColorLensRounded'
import OpacityRoundedSec from '@mui/icons-material/OpacityRounded'
import Box from '@mui/material/Box'
import Button from '@mui/material/Button'
import TextField from '@mui/material/TextField'
import ToggleButton from '@mui/material/ToggleButton'
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup'
import Typography from '@mui/material/Typography'
import { useTheme } from '@mui/material/styles'
import CheckRounded from '@mui/icons-material/CheckRounded'
import ColorizeRounded from '@mui/icons-material/ColorizeRounded'
import DarkModeRounded from '@mui/icons-material/DarkModeRounded'
import LightModeRounded from '@mui/icons-material/LightModeRounded'
import SettingsBrightnessRounded from '@mui/icons-material/SettingsBrightnessRounded'
import { PALETTE_PRESETS, type AppConfig, type ConfigPatch, type ThemeMode } from '@shared/config'
import { m3Colors, tonalStrip } from '../../lib/theme'
import { resolveDark, useSystemDark } from '../../lib/useConfig'
import { Row, Section, SliderRow } from '../ui'
import { tr } from '@shared/i18n'
import { GLASS_PRESETS, glassPresetActive, glassPresetPatch } from '@shared/presets'

const HEX = /^#[0-9a-f]{6}$/i

function Swatch({ color, selected, onClick, title }: { color: string; selected: boolean; onClick: () => void; title: string }) {
  const t = useTheme()
  const c = m3Colors(color, t.palette.mode === 'dark')
  return (
    <Box
      component="button"
      onClick={onClick}
      title={title}
      sx={{
        width: 56,
        height: 56,
        p: 0,
        borderRadius: selected ? 3 : '50%',
        border: `3px solid ${selected ? t.m3.onSurface : 'transparent'}`,
        cursor: 'pointer',
        overflow: 'hidden',
        display: 'grid',
        gridTemplateColumns: '1fr 1fr',
        gridTemplateRows: '1fr 1fr',
        transition: 'border-radius .2s',
        position: 'relative',
        outline: 'none'
      }}
    >
      <Box sx={{ bgcolor: c.primary, gridRow: '1 / 3' }} />
      <Box sx={{ bgcolor: c.secondaryContainer }} />
      <Box sx={{ bgcolor: c.tertiaryContainer }} />
      {selected && (
        <CheckRounded sx={{ position: 'absolute', inset: 0, m: 'auto', color: c.onPrimary, fontSize: 22, filter: 'drop-shadow(0 0 2px rgba(0,0,0,.5))' }} />
      )}
    </Box>
  )
}

/** Цвет с возможностью вернуться к цвету темы (пустое значение) */
function ColorRow({ label, value, fallback, onChange }: { label: string; value: string; fallback: string; onChange: (c: string) => void }) {
  const shown = value || fallback
  return (
    <Row label={label} hint={value ? value.toUpperCase() : tr('Из темы')}>
      {value && (
        <Button size="small" onClick={() => onChange('')}>
          {tr('Из темы')}
        </Button>
      )}
      <Box component="label" sx={{ position: 'relative', width: 40, height: 28, borderRadius: 2, bgcolor: shown, cursor: 'pointer', boxShadow: 'inset 0 0 0 1px rgba(0,0,0,.2)' }}>
        <input type="color" value={shown} onChange={(e) => onChange(e.target.value)} style={{ position: 'absolute', inset: 0, opacity: 0, width: '100%', height: '100%', cursor: 'pointer' }} />
      </Box>
    </Row>
  )
}

export function ThemeTab({ cfg, update }: { cfg: AppConfig; update: (p: ConfigPatch) => void }) {
  const t = useTheme()
  const th = cfg.theme
  const systemDark = useSystemDark()
  const dark = resolveDark(th.mode, systemDark)
  const colors = m3Colors(th.seedColor, dark)
  const [hex, setHex] = useState(th.seedColor)
  useEffect(() => setHex(th.seedColor), [th.seedColor])

  const isPreset = PALETTE_PRESETS.some((p) => p.color.toLowerCase() === th.seedColor.toLowerCase())
  const setSeed = (seedColor: string) => update({ theme: { seedColor } })

  const roles: [string, string, string][] = [
    ['Primary', colors.primary, colors.onPrimary],
    ['Primary container', colors.primaryContainer, colors.onPrimaryContainer],
    ['Secondary container', colors.secondaryContainer, colors.onSecondaryContainer],
    ['Tertiary container', colors.tertiaryContainer, colors.onTertiaryContainer],
    ['Surface container', colors.surfaceContainer, colors.onSurface],
    ['Surface highest', colors.surfaceContainerHighest, colors.onSurfaceVariant]
  ]

  return (
    <>
      <Section icon={<Brightness6RoundedSec />} defaultOpen title={tr('Режим темы')} subtitle={tr('«Системная» следует за настройкой «Режим приложения» в Windows')}>
        <ToggleButtonGroup exclusive fullWidth value={th.mode} onChange={(_, v: ThemeMode | null) => v && update({ theme: { mode: v } })}>
          <ToggleButton value="light" sx={{ gap: 1, py: 1.25 }}>
            <LightModeRounded fontSize="small" /> {tr('Светлая')}
          </ToggleButton>
          <ToggleButton value="dark" sx={{ gap: 1, py: 1.25 }}>
            <DarkModeRounded fontSize="small" /> {tr('Тёмная')}
          </ToggleButton>
          <ToggleButton value="system" sx={{ gap: 1, py: 1.25 }}>
            <SettingsBrightnessRounded fontSize="small" /> {tr('Системная')}
          </ToggleButton>
        </ToggleButtonGroup>
      </Section>

      <Section icon={<PaletteRoundedSec />} title="Dynamic Color" subtitle={tr('Из одного исходного цвета алгоритм Material You (HCT, схема Tonal Spot) строит все тона поверхностей и текста')}>
        <Box sx={{ display: 'flex', gap: 2, flexWrap: 'wrap', alignItems: 'flex-start' }}>
          {PALETTE_PRESETS.map((p) => (
            <Box key={p.name} sx={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 0.5, width: 72 }}>
              <Swatch color={p.color} title={p.name} selected={p.color.toLowerCase() === th.seedColor.toLowerCase()} onClick={() => setSeed(p.color)} />
              <Typography variant="caption" sx={{ color: t.m3.onSurfaceVariant, textAlign: 'center' }}>
                {p.name}
              </Typography>
            </Box>
          ))}
          <Box sx={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 0.5, width: 72 }}>
            <Box
              component="label"
              title={tr('Свой цвет')}
              sx={{
                width: 56,
                height: 56,
                borderRadius: isPreset ? '50%' : 3,
                border: `3px solid ${isPreset ? t.m3.outline : t.m3.onSurface}`,
                display: 'grid',
                placeItems: 'center',
                cursor: 'pointer',
                bgcolor: isPreset ? 'transparent' : th.seedColor,
                position: 'relative',
                overflow: 'hidden',
                transition: 'border-radius .2s'
              }}
            >
              <ColorizeRounded sx={{ color: isPreset ? t.m3.onSurfaceVariant : colors.onPrimary }} />
              <input
                type="color"
                value={th.seedColor}
                onChange={(e) => setSeed(e.target.value)}
                style={{ position: 'absolute', inset: 0, opacity: 0, cursor: 'pointer', width: '100%', height: '100%' }}
              />
            </Box>
            <Typography variant="caption" sx={{ color: t.m3.onSurfaceVariant }}>
              {tr('Свой')}
            </Typography>
          </Box>
          <TextField
            size="small"
            label="HEX"
            value={hex}
            onChange={(e) => {
              setHex(e.target.value)
              if (HEX.test(e.target.value)) setSeed(e.target.value)
            }}
            error={!HEX.test(hex)}
            sx={{ width: 120, mt: 1 }}
          />
        </Box>

        <Typography variant="body2" sx={{ color: t.m3.onSurfaceVariant, mt: 1 }}>
          {tr('Тональная палитра primary (тона 10–95)')}
        </Typography>
        <Box sx={{ display: 'flex', borderRadius: 3, overflow: 'hidden', height: 32 }}>
          {tonalStrip(th.seedColor).map((c, i) => (
            <Box key={i} sx={{ flex: 1, bgcolor: c }} title={c} />
          ))}
        </Box>
        <Box sx={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 1 }}>
          {roles.map(([name, bg, fg]) => (
            <Box key={name} sx={{ bgcolor: bg, color: fg, borderRadius: 3, p: 1.5, minHeight: 64, border: `1px solid ${colors.outlineVariant}` }}>
              <Typography variant="body2" sx={{ fontWeight: 600 }}>
                {name}
              </Typography>
              <Typography variant="caption" sx={{ opacity: 0.8, fontFamily: 'Roboto Mono' }}>
                {bg.toUpperCase()}
              </Typography>
            </Box>
          ))}
        </Box>
      </Section>

      <Section icon={<ColorLensRoundedSec />} title={tr('Цвета календаря')} subtitle={tr('Точки-индикаторы событий под датами и выделение выходных и праздников')}>
        <ColorRow label={tr('Индикаторы событий')} value={cfg.calendar.eventColor} fallback={colors.primary} onChange={(c) => update({ calendar: { eventColor: c } })} />
        <ColorRow label={tr('Выходные и праздники')} value={cfg.calendar.weekendColor} fallback={colors.tertiary} onChange={(c) => update({ calendar: { weekendColor: c } })} />
        <ColorRow label={tr('Мой планировщик')} value={cfg.calendar.localColor} fallback={colors.primary} onChange={(c) => update({ calendar: { localColor: c } })} />
      </Section>

      <Section
        icon={<OpacityRoundedSec />}
        title={tr('Стекло и подложка')}
        subtitle={tr('Фон за виджетом всегда размыт, как за матовым стеклом; здесь — насколько плотно стекло подкрашено. Прозрачным виджет становится только в режиме «Призрак»')}
        action={
          <Box sx={{ display: 'flex', gap: 1, flexWrap: 'wrap' }}>
            {GLASS_PRESETS.map((p) => {
              const on = glassPresetActive(cfg, p)
              return (
                <Button key={p.id} data-preset={p.id} size="small" variant={on ? 'contained' : 'outlined'} disableElevation aria-pressed={on} title={tr(p.hint)} onClick={() => update(glassPresetPatch(p))}>
                  {tr(p.label)}
                </Button>
              )
            })}
          </Box>
        }
      >
        <SliderRow label={tr('Непрозрачность фона карточек')} hint={tr('0 % — чистое матовое стекло без подкраски')} value={th.bgOpacity} min={0} max={100} unit=" %" onChange={(v) => update({ theme: { bgOpacity: v } })} />
        <SliderRow label={tr('Непрозрачность текста')} value={th.textOpacity} min={10} max={100} unit=" %" onChange={(v) => update({ theme: { textOpacity: v } })} />
        <SliderRow
          label={tr('Размытие подложки (Blur)')}
          hint={tr('Дополнительно размывает то, что под карточкой внутри самого виджета. Обои и окна за виджетом Windows размывает всегда')}
          value={th.blur}
          min={0}
          max={60}
          unit=" px"
          onChange={(v) => update({ theme: { blur: v } })}
        />
        <Row label={tr('Подложка')} hint={tr('Отдельная карточка у каждого блока или одна общая подложка под всем виджетом (часы, Pomodoro, календарь)')}>
          <ToggleButtonGroup exclusive size="small" value={cfg.layout.cardStyle} onChange={(_, v) => v && update({ layout: { cardStyle: v } })}>
            <ToggleButton value="separate" sx={{ px: 2 }}>
              {tr('Отдельные')}
            </ToggleButton>
            <ToggleButton value="combined" sx={{ px: 2 }}>
              {tr('Общая')}
            </ToggleButton>
          </ToggleButtonGroup>
        </Row>
      </Section>
    </>
  )
}
