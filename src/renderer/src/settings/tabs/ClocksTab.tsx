import Button from '@mui/material/Button'
import { useMemo, useState } from 'react'
import AddLocationAltRoundedSec from '@mui/icons-material/AddLocationAltRounded'
import ScheduleRoundedSec from '@mui/icons-material/ScheduleRounded'
import PinRoundedSec from '@mui/icons-material/PinRounded'
import Autocomplete, { createFilterOptions } from '@mui/material/Autocomplete'
import Box from '@mui/material/Box'

import Chip from '@mui/material/Chip'
import IconButton from '@mui/material/IconButton'
import Switch from '@mui/material/Switch'
import TextField from '@mui/material/TextField'
import ToggleButton from '@mui/material/ToggleButton'
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup'
import Typography from '@mui/material/Typography'
import { useTheme } from '@mui/material/styles'
import AddLocationAltRounded from '@mui/icons-material/AddLocationAltRounded'
import ArrowDownwardRounded from '@mui/icons-material/ArrowDownwardRounded'
import ArrowUpwardRounded from '@mui/icons-material/ArrowUpwardRounded'
import DeleteOutlineRounded from '@mui/icons-material/DeleteOutlineRounded'
import DragIndicatorRounded from '@mui/icons-material/DragIndicatorRounded'
import HomeRounded from '@mui/icons-material/HomeRounded'
import LightModeRounded from '@mui/icons-material/LightModeRounded'
import DarkModeRounded from '@mui/icons-material/DarkModeRounded'
import SearchRounded from '@mui/icons-material/SearchRounded'
import type { AppConfig, ClockEntry, ConfigPatch } from '@shared/config'
import { cityName, countryName } from '../../lib/cities'
import { useNow } from '../../lib/useConfig'
import {
  allTimeZones,
  dayRelation,
  dayRelationLabel,
  formatDiff,
  formatTime,
  formatUtcOffset,
  genericZoneName,
  isDaytime,
  LOCAL_TZ,
  mainZone,
  offsetMinutes
} from '../../lib/time'
import { Section, SwitchRow, Row } from '../ui'
import { tr } from '@shared/i18n'
import { getLang } from '@shared/i18n'

interface ZoneOption {
  tz: string
  city: string
  country: string
  generic: string
  offset: number
  search: string
}

const filter = createFilterOptions<ZoneOption>({ stringify: (o) => o.search, limit: 150 })

export function ZoneSearch({ onAdd, hour12, placeholder, size }: { onAdd: (tz: string) => void; hour12: boolean; placeholder?: string; size?: 'small' }) {
  const t = useTheme()
  const now = useNow()
  const [input, setInput] = useState('')
  const options = useMemo<ZoneOption[]>(() => {
    const d = new Date()
    return allTimeZones()
      .map((tz) => {
        const offset = offsetMinutes(d, tz)
        const city = cityName(tz)
        const country = countryName(tz)
        const generic = genericZoneName(tz)
        const utc = formatUtcOffset(offset)
        return {
          tz,
          city,
          country,
          generic,
          offset,
          // По чему ищем: id, русское и английское имя, страна, «utc+3», «gmt+3»
          search: `${tz} ${tz.replace(/_/g, ' ')} ${city} ${country} ${generic} ${utc} ${utc.replace('UTC', 'GMT')} utc${offset >= 0 ? '+' : '-'}${Math.abs(offset / 60)}`
        }
      })
      .sort((a, b) => a.offset - b.offset || a.city.localeCompare(b.city))
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [getLang()])

  return (
    <Autocomplete<ZoneOption>
      options={options}
      value={null}
      inputValue={input}
      onInputChange={(_, v, reason) => reason !== 'reset' && setInput(v)}
      onChange={(_, opt) => {
        if (opt) {
          onAdd(opt.tz)
          setInput('')
        }
      }}
      filterOptions={filter}
      getOptionLabel={(o) => `${o.city} — ${o.tz}`}
      isOptionEqualToValue={(a, b) => a.tz === b.tz}
      noOptionsText={tr('Ничего не найдено')}
      blurOnSelect
      renderInput={(params) => (
        <TextField
          {...params}
          size={size}
          placeholder={placeholder ?? tr('Город, страна, IANA-зона или UTC+3…')}
          InputProps={{
            ...params.InputProps,
            startAdornment: <SearchRounded sx={{ color: t.m3.onSurfaceVariant, ml: 0.5, mr: 0.5 }} />
          }}
        />
      )}
      renderOption={(props, o) => {
        const { key, ...rest } = props as typeof props & { key: string }
        const time = formatTime(now, o.tz, hour12, false)
        return (
          <Box component="li" key={key} {...rest} sx={{ display: 'flex', gap: 2, alignItems: 'center' }}>
            <Box sx={{ flex: 1, minWidth: 0 }}>
              <Typography variant="body1" noWrap>
                {o.city}
                <Typography component="span" variant="body2" sx={{ color: t.m3.onSurfaceVariant, ml: 1 }}>
                  {o.country}
                </Typography>
              </Typography>
              <Typography variant="caption" sx={{ color: t.m3.onSurfaceVariant }} noWrap component="div">
                {o.tz}
                {o.generic ? ` · ${o.generic}` : ''}
              </Typography>
            </Box>
            <Box sx={{ textAlign: 'right', flexShrink: 0 }}>
              <Typography variant="body1" sx={{ fontVariantNumeric: 'tabular-nums', fontWeight: 500 }}>
                {time.hm}
                {time.period ? ` ${time.period}` : ''}
              </Typography>
              <Typography variant="caption" sx={{ color: t.m3.onSurfaceVariant, fontVariantNumeric: 'tabular-nums' }}>
                {formatUtcOffset(offsetMinutes(now, o.tz))}
              </Typography>
            </Box>
          </Box>
        )
      }}
    />
  )
}

function ClockRow({
  entry,
  index,
  count,
  hour12,
  onChange,
  onMove,
  onRemove,
  dragProps,
  dragOver
}: {
  entry: ClockEntry
  index: number
  count: number
  hour12: boolean
  onChange: (label: string) => void
  onMove: (to: number) => void
  onRemove: () => void
  dragProps: React.HTMLAttributes<HTMLDivElement>
  dragOver: boolean
}) {
  const t = useTheme()
  const now = useNow()
  const time = formatTime(now, entry.timeZone, hour12, false)
  const diff = offsetMinutes(now, entry.timeZone) - offsetMinutes(now, mainZone())
  const rel = dayRelation(now, entry.timeZone)
  return (
    <Box
      {...dragProps}
      sx={{
        display: 'flex',
        alignItems: 'center',
        flexWrap: 'wrap',
        columnGap: 1.5,
        rowGap: 0.75,
        p: 1,
        pr: 0.5,
        borderRadius: 3,
        bgcolor: dragOver ? t.m3.secondaryContainer : t.m3.surfaceContainer,
        border: `1px solid ${dragOver ? t.m3.primary : 'transparent'}`,
        transition: 'background-color .15s'
      }}
    >
      <DragIndicatorRounded sx={{ color: t.m3.onSurfaceVariant, cursor: 'grab' }} />
      {isDaytime(now, entry.timeZone) ? <LightModeRounded sx={{ color: '#FFB300' }} /> : <DarkModeRounded sx={{ color: t.m3.tertiary }} />}
      <Box sx={{ width: 76, flexShrink: 0 }}>
        <Typography sx={{ fontVariantNumeric: 'tabular-nums', fontWeight: 600, fontSize: 18 }}>
          {time.hm}
          {time.period && <span style={{ fontSize: 11, marginLeft: 3 }}>{time.period}</span>}
        </Typography>
      </Box>
      <TextField
        size="small"
        value={entry.label}
        onChange={(e) => onChange(e.target.value)}
        placeholder={cityName(entry.timeZone)}
        label={entry.timeZone}
        InputLabelProps={{ shrink: true }}
        sx={{ flex: '1 1 200px', minWidth: 180 }}
      />
      {/* Бейджи и кнопки — одной группой: в узком окне уходят на вторую строку целиком */}
      <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.5, ml: 'auto', flexShrink: 0 }}>
        <Chip size="small" label={formatDiff(diff)} sx={{ bgcolor: t.m3.secondaryContainer, color: t.m3.onSecondaryContainer }} />
        {rel !== 0 && <Chip size="small" variant="outlined" label={dayRelationLabel(rel)} />}
        <IconButton size="small" disabled={index === 0} onClick={() => onMove(index - 1)} title={tr('Выше')}>
          <ArrowUpwardRounded fontSize="small" />
        </IconButton>
        <IconButton size="small" disabled={index === count - 1} onClick={() => onMove(index + 1)} title={tr('Ниже')}>
          <ArrowDownwardRounded fontSize="small" />
        </IconButton>
        <IconButton size="small" onClick={onRemove} title={tr('Удалить')} sx={{ color: t.m3.error }}>
          <DeleteOutlineRounded fontSize="small" />
        </IconButton>
      </Box>
    </Box>
  )
}

export function ClocksTab({ cfg, update }: { cfg: AppConfig; update: (p: ConfigPatch) => void }) {
  const t = useTheme()
  const [dragFrom, setDragFrom] = useState<number | null>(null)
  const [dragOver, setDragOver] = useState<number | null>(null)
  const clocks = cfg.clocks

  const setClocks = (next: ClockEntry[]) => update({ clocks: next })
  const move = (from: number, to: number) => {
    if (from === to || to < 0 || to >= clocks.length) return
    const next = [...clocks]
    const [item] = next.splice(from, 1)
    next.splice(to, 0, item)
    setClocks(next)
  }

  const add = (tz: string) =>
    setClocks([...clocks, { id: `c-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`, timeZone: tz, label: '' }])

  const f = cfg.format

  return (
    <>
      <Section icon={<AddLocationAltRoundedSec />} title={tr('Добавить город')} subtitle={tr('Поиск по полной базе IANA ({n} зон): по городу, стране, идентификатору или смещению', { n: allTimeZones().length })}>
        <ZoneSearch onAdd={add} hour12={f.hour12} />
      </Section>

      <Section
        icon={<ScheduleRoundedSec />}
        defaultOpen
        title={tr('Часы на виджете')}
        subtitle={tr('Переименуйте город, перетащите строку или используйте стрелки, чтобы изменить порядок')}
        action={<Chip icon={<AddLocationAltRounded />} label={tr('Часов: {n}', { n: clocks.length + (cfg.local.show ? 1 : 0) })} />}
      >
        <Box sx={{ display: 'flex', alignItems: 'center', flexWrap: 'wrap', columnGap: 1.5, rowGap: 1, p: 1, borderRadius: 3, bgcolor: t.m3.primaryContainer, color: t.m3.onPrimaryContainer }}>
          <HomeRounded />
          <Box sx={{ flex: '1 1 170px', minWidth: 0 }}>
            <Typography variant="body1" sx={{ fontWeight: 500 }}>
              {cfg.local.timeZone ? tr('Основные часы') : tr('Местное время')}
            </Typography>
            <Typography variant="caption">{mainZone()} · {tr('главные часы, всегда первые')}</Typography>
          </Box>
          <TextField
            size="small"
            value={cfg.local.label}
            onChange={(e) => update({ local: { label: e.target.value } })}
            placeholder={cfg.local.timeZone ? cityName(mainZone()) : tr('Местное время · {city}', { city: cityName(LOCAL_TZ) })}
            label={tr('Своё название')}
            InputLabelProps={{ shrink: true }}
            sx={{ flex: '1 1 220px', maxWidth: 320, '& .MuiOutlinedInput-root': { bgcolor: t.m3.surface } }}
          />
          <Switch checked={cfg.local.show} onChange={(_, v) => update({ local: { show: v } })} title={tr('Показывать местное время')} />
        </Box>
        {/* Основной пояс часов: как в системе или свой — от него считаются «+3 ч» и «Завтра» */}
        <Box sx={{ display: 'flex', alignItems: 'center', gap: 1.5, flexWrap: 'wrap', px: 1 }}>
          <Box sx={{ flex: '1 1 220px', minWidth: 0 }}>
            <Typography variant="body1">{tr('Основной часовой пояс')}</Typography>
            <Typography variant="body2" sx={{ color: t.m3.onSurfaceVariant }}>
              {cfg.local.timeZone
                ? tr('Свой: {city} ({tz}). В системе — {sys}', { city: cityName(cfg.local.timeZone), tz: cfg.local.timeZone, sys: LOCAL_TZ })
                : tr('Как в системе: {sys}. Выберите город, чтобы часы шли по другому поясу, не меняя время Windows', { sys: LOCAL_TZ })}
            </Typography>
          </Box>
          <Box sx={{ width: 300, maxWidth: '100%' }}>
            <ZoneSearch size="small" hour12={f.hour12} placeholder={tr('Выбрать другой пояс…')} onAdd={(tz) => update({ local: { timeZone: tz === LOCAL_TZ ? '' : tz, show: true } })} />
          </Box>
          {cfg.local.timeZone && (
            <Button size="small" variant="outlined" onClick={() => update({ local: { timeZone: '' } })}>
              {tr('Как в системе')}
            </Button>
          )}
        </Box>

        {clocks.length === 0 && (
          <Typography variant="body2" sx={{ color: t.m3.onSurfaceVariant, textAlign: 'center', py: 2 }}>
            {tr('Дополнительных часов нет — найдите город в поиске выше')}
          </Typography>
        )}

        {clocks.map((c, i) => (
          <ClockRow
            key={c.id}
            entry={c}
            index={i}
            count={clocks.length}
            hour12={f.hour12}
            onChange={(label) => setClocks(clocks.map((x) => (x.id === c.id ? { ...x, label } : x)))}
            onMove={(to) => move(i, to)}
            onRemove={() => setClocks(clocks.filter((x) => x.id !== c.id))}
            dragOver={dragOver === i && dragFrom !== i}
            dragProps={{
              draggable: true,
              onDragStart: (e) => {
                // не начинаем drag, если пользователь выделяет текст в поле ввода
                if ((e.target as HTMLElement).closest('input')) return e.preventDefault()
                setDragFrom(i)
                e.dataTransfer.effectAllowed = 'move'
              },
              onDragOver: (e) => {
                e.preventDefault()
                setDragOver(i)
              },
              onDragLeave: () => setDragOver((v) => (v === i ? null : v)),
              onDrop: (e) => {
                e.preventDefault()
                if (dragFrom !== null) move(dragFrom, i)
                setDragFrom(null)
                setDragOver(null)
              },
              onDragEnd: () => {
                setDragFrom(null)
                setDragOver(null)
              }
            }}
          />
        ))}
      </Section>

      <Section icon={<PinRoundedSec />} title={tr('Формат')}>
        <Row label={tr('Формат времени')}>
          <ToggleButtonGroup exclusive size="small" value={f.hour12 ? '12' : '24'} onChange={(_, v) => v && update({ format: { hour12: v === '12' } })}>
            <ToggleButton value="24" sx={{ px: 2 }}>
              {tr('24 ч · 18:30')}
            </ToggleButton>
            <ToggleButton value="12" sx={{ px: 2 }}>
              {tr('12 ч · 6:30 PM')}
            </ToggleButton>
          </ToggleButtonGroup>
        </Row>
        <SwitchRow label={tr('Показывать секунды')} checked={f.showSeconds} onChange={(v) => update({ format: { showSeconds: v } })} />
        <SwitchRow label={tr('Показывать дату')} hint={tr('День недели, число и месяц в каждом поясе')} checked={f.showDate} onChange={(v) => update({ format: { showDate: v } })} />
        <SwitchRow
          label={tr('Разница во времени')}
          hint={tr('Бейджи «+3 ч» и «Сегодня / Вчера / Завтра»')}
          checked={f.showDiff}
          onChange={(v) => update({ format: { showDiff: v } })}
        />
        <SwitchRow label={tr('Индикатор дня и ночи')} hint={tr('Солнце 6:00–18:00, луна в остальное время')} checked={f.showDayNight} onChange={(v) => update({ format: { showDayNight: v } })} />
        <SwitchRow label={tr('Название города')} hint={tr('Подпись над временем; без неё остаются только цифры')} checked={f.showCity} onChange={(v) => update({ format: { showCity: v } })} />
      </Section>

    </>
  )
}

