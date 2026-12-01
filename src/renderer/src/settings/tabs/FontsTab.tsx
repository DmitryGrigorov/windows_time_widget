import { useEffect, useMemo, useState } from 'react'
import TextFieldsRoundedSec from '@mui/icons-material/TextFieldsRounded'
import ViewQuiltRoundedSec from '@mui/icons-material/ViewQuiltRounded'
import SpaceDashboardRoundedSec from '@mui/icons-material/SpaceDashboardRounded'
import Autocomplete from '@mui/material/Autocomplete'
import Box from '@mui/material/Box'
import MenuItem from '@mui/material/MenuItem'
import Select from '@mui/material/Select'
import TextField from '@mui/material/TextField'
import ToggleButton from '@mui/material/ToggleButton'
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup'
import Typography from '@mui/material/Typography'
import { useTheme } from '@mui/material/styles'
import GridViewRounded from '@mui/icons-material/GridViewRounded'
import ViewAgendaRounded from '@mui/icons-material/ViewAgendaRounded'
import ViewColumnRounded from '@mui/icons-material/ViewColumnRounded'
import { PRESET_FONTS, type AppConfig, type ConfigPatch, type FontSpec, type LayoutMode, type ViewMode } from '@shared/config'
import { fontStack } from '../../lib/fonts'
import { FONT_WEIGHTS, Row, Section, SliderRow, SwitchRow } from '../ui'
import { tr } from '@shared/i18n'

interface FontOption {
  name: string
  group: string
}

function FontPicker({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const [system, setSystem] = useState<string[]>([])
  useEffect(() => {
    void window.api.listSystemFonts().then(setSystem)
  }, [])
  const options = useMemo<FontOption[]>(
    () => [
      ...PRESET_FONTS.map((name) => ({ name, group: tr('Встроенные') })),
      ...system.filter((n) => !PRESET_FONTS.includes(n)).map((name) => ({ name, group: tr('Системные шрифты Windows ({n})', { n: system.length }) }))
    ],
    [system]
  )
  return (
    <Autocomplete<FontOption, false, true, true>
      freeSolo
      disableClearable
      options={options}
      groupBy={(o) => o.group}
      value={{ name: value, group: '' }}
      getOptionLabel={(o) => (typeof o === 'string' ? o : o.name)}
      isOptionEqualToValue={(a, b) => a.name === b.name}
      onChange={(_, v) => {
        const name = typeof v === 'string' ? v : v?.name
        if (name) onChange(name)
      }}
      renderOption={(props, o) => {
        const { key, ...rest } = props as typeof props & { key: string }
        return (
          <Box component="li" key={key} {...rest} sx={{ display: 'flex', justifyContent: 'space-between', gap: 2 }}>
            <span>{o.name}</span>
            <span style={{ fontFamily: fontStack(o.name), fontSize: 18, opacity: 0.85 }}>12:34</span>
          </Box>
        )
      }}
      renderInput={(params) => <TextField {...params} label={tr('Семейство шрифта')} helperText={tr('Можно ввести имя любого установленного шрифта')} />}
    />
  )
}

function FontSpecEditor({ title, spec, min, max, onChange }: { title: string; spec: FontSpec; min: number; max: number; onChange: (s: Partial<FontSpec>) => void }) {
  const t = useTheme()
  return (
    <Box sx={{ p: 2, borderRadius: 4, bgcolor: t.m3.surfaceContainer, minWidth: 0 }}>
      <Typography variant="subtitle2" sx={{ fontWeight: 600, mb: 1 }}>
        {title}
      </Typography>
      <Box sx={{ mb: 1 }}>
        <Select fullWidth size="small" value={spec.weight} onChange={(e) => onChange({ weight: Number(e.target.value) })}>
          {FONT_WEIGHTS.map((w) => (
            <MenuItem key={w.value} value={w.value} sx={{ fontWeight: w.value }}>
              {w.label}
            </MenuItem>
          ))}
        </Select>
      </Box>
      <SliderRow label={tr('Размер')} value={spec.size} min={min} max={max} unit=" px" onChange={(size) => onChange({ size })} />
    </Box>
  )
}

const MODE_OPTIONS: { value: string; label: string }[] = [
  { value: 'pill', label: '1. Мини-бейдж' },
  { value: 'agenda', label: '2. Часы + повестка' },
  { value: 'month', label: '3. Часы + сетка месяца' },
  { value: 'split', label: '4. Split View: часы, сетка и повестка' },
  { value: 'cards', label: '5. Карточки: часы, календарь, Pomodoro, чек-лист' },
  { value: 'free', label: '6. Отдельные карточки — двигать по рабочему столу' }
]

function ModeSelect({ value, onChange, allowSame = false }: { value: string; onChange: (v: string) => void; allowSame?: boolean }) {
  return (
    <Select size="small" value={value} onChange={(e) => onChange(e.target.value)} sx={{ minWidth: 300 }}>
      {allowSame && <MenuItem value="same">{tr('Как на рабочем столе')}</MenuItem>}
      {MODE_OPTIONS.map((o) => (
        <MenuItem key={o.value} value={o.value}>
          {tr(o.label)}
        </MenuItem>
      ))}
    </Select>
  )
}

export function FontsTab({ cfg, update }: { cfg: AppConfig; update: (p: ConfigPatch) => void }) {
  const t = useTheme()
  const f = cfg.fonts
  const L = cfg.layout
  return (
    <>
      <Section icon={<TextFieldsRoundedSec />} title={tr('Шрифт')} subtitle={tr('Roboto, Roboto Mono, Inter и JetBrains Mono встроены; Google Sans используется, если установлен в системе')}>
        <FontPicker value={f.family} onChange={(family) => update({ fonts: { family } })} />
        <Box
          sx={{
            fontFamily: fontStack(f.family),
            fontVariantNumeric: 'tabular-nums',
            fontSize: 44,
            fontWeight: f.main.weight,
            textAlign: 'center',
            py: 1,
            borderRadius: 3,
            bgcolor: t.m3.primaryContainer,
            color: t.m3.onPrimaryContainer
          }}
        >
          09:41:07 · 11:11:11
        </Box>
        <Box sx={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 1.5 }}>
          <FontSpecEditor title={tr('Главные часы')} spec={f.main} min={20} max={160} onChange={(s) => update({ fonts: { main: s } })} />
          <FontSpecEditor title={tr('Дополнительные часы')} spec={f.secondary} min={12} max={120} onChange={(s) => update({ fonts: { secondary: s } })} />
          <FontSpecEditor title={tr('Подписи городов')} spec={f.label} min={9} max={32} onChange={(s) => update({ fonts: { label: s } })} />
        </Box>
      </Section>

      <Section icon={<ViewQuiltRoundedSec />} defaultOpen title={tr('Режимы виджета')} subtitle={tr('Переключаются кнопкой на виджете, из меню трея и горячей клавишей (вкладка «Система»)')}>
        <Row label={tr('Режим на рабочем столе')} hint={tr('Уровни «Обычное окно» и «На уровне рабочего стола»')}>
          <ModeSelect value={cfg.view.mode} onChange={(m) => update({ view: { mode: m as ViewMode } })} />
        </Row>
        <Row label={tr('Режим поверх всех окон')}>
          <ModeSelect value={cfg.view.topMode} allowSame onChange={(m) => update({ view: { topMode: m as ViewMode | 'same' } })} />
        </Row>
        <SwitchRow label={tr('Показывать часы')} checked={cfg.view.showClocks} onChange={(v) => update({ view: { showClocks: v } })} />
        <SwitchRow label={tr('Показывать календарь и повестку')} checked={cfg.view.showCalendar} onChange={(v) => update({ view: { showCalendar: v } })} />
        <SwitchRow
          label={tr('Показывать карточку Pomodoro')}
          hint={cfg.pomodoro.display === 'detached' ? tr('Сейчас таймер в отдельном окне — переключается на вкладке «Pomodoro»') : undefined}
          checked={cfg.pomodoro.enabled && cfg.pomodoro.visible}
          onChange={(v) => update({ pomodoro: v ? { enabled: true, visible: true } : { visible: false } })}
        />
        <Row label={tr('Расположение календаря')} hint={tr('Для режимов «Часы + повестка» и «Часы + сетка месяца»')}>
          <ToggleButtonGroup exclusive size="small" value={cfg.view.blocks} onChange={(_, v) => v && update({ view: { blocks: v } })}>
            <ToggleButton value="below" sx={{ px: 1.5 }}>
              {tr('Под часами')}
            </ToggleButton>
            <ToggleButton value="side" sx={{ px: 1.5 }}>
              {tr('Сбоку')}
            </ToggleButton>
            <ToggleButton value="tabs" sx={{ px: 1.5 }}>
              {tr('Вкладками')}
            </ToggleButton>
          </ToggleButtonGroup>
        </Row>
      </Section>

      <Section icon={<SpaceDashboardRoundedSec />} title={tr('Компоновка')}>
        <Row label={tr('Расположение часов')}>
          <ToggleButtonGroup exclusive size="small" value={L.mode} onChange={(_, v: LayoutMode | null) => v && update({ layout: { mode: v } })}>
            <ToggleButton value="column" sx={{ gap: 1, px: 2 }}>
              <ViewAgendaRounded fontSize="small" /> {tr('Колонка')}
            </ToggleButton>
            <ToggleButton value="row" sx={{ gap: 1, px: 2 }}>
              <ViewColumnRounded fontSize="small" /> {tr('Лента')}
            </ToggleButton>
            <ToggleButton value="grid" sx={{ gap: 1, px: 2 }}>
              <GridViewRounded fontSize="small" /> {tr('Сетка')}
            </ToggleButton>
          </ToggleButtonGroup>
        </Row>
        {L.mode === 'grid' && (
          <SliderRow label={tr('Колонок в сетке')} value={L.gridColumns} min={1} max={6} onChange={(v) => update({ layout: { gridColumns: v } })} />
        )}
        <SwitchRow
          label={tr('Акцент на главном времени')}
          hint={tr('Первые часы крупнее и в цвете primary container; иначе все одинакового размера')}
          checked={L.emphasizeMain}
          onChange={(v) => update({ layout: { emphasizeMain: v } })}
        />
        <SliderRow label={tr('Промежуток между часами (Gap)')} value={L.gap} min={0} max={48} unit=" px" onChange={(v) => update({ layout: { gap: v } })} />
        <SliderRow label={tr('Внутренние отступы (Padding)')} value={L.padding} min={0} max={48} unit=" px" onChange={(v) => update({ layout: { padding: v } })} />
        <SliderRow label={tr('Скругление углов (Border Radius)')} value={L.radius} min={0} max={48} unit=" px" onChange={(v) => update({ layout: { radius: v } })} />
      </Section>
    </>
  )
}
