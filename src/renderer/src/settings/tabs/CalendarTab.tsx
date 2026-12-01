import { useState } from 'react'
import CloudSyncRoundedSec from '@mui/icons-material/CloudSyncRounded'
import CelebrationRoundedSec from '@mui/icons-material/CelebrationRounded'
import GridViewRoundedSec from '@mui/icons-material/GridViewRounded'
import Alert from '@mui/material/Alert'
import Box from '@mui/material/Box'
import Button from '@mui/material/Button'
import Chip from '@mui/material/Chip'
import IconButton from '@mui/material/IconButton'
import MenuItem from '@mui/material/MenuItem'
import Select from '@mui/material/Select'
import Switch from '@mui/material/Switch'
import TextField from '@mui/material/TextField'
import ToggleButton from '@mui/material/ToggleButton'
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup'
import Typography from '@mui/material/Typography'
import { useTheme } from '@mui/material/styles'
import CalendarMonthRounded from '@mui/icons-material/CalendarMonthRounded'
import DeleteOutlineRounded from '@mui/icons-material/DeleteOutlineRounded'
import EventNoteRounded from '@mui/icons-material/EventNoteRounded'
import FileUploadRounded from '@mui/icons-material/FileUploadRounded'
import SyncRounded from '@mui/icons-material/SyncRounded'
import type { AppConfig, CalendarProvider, CalendarSource, ConfigPatch, ProductionCountry } from '@shared/config'
import { CalendarConnect } from './CalendarConnect'
import { locale, tr } from '@shared/i18n'
import { PRODUCTION_COUNTRIES } from '../../../../shared/production'
import { useEvents } from '../../lib/calendar'
import { Row, Section, SliderRow, SwitchRow } from '../ui'

const PROVIDER_LABELS: Record<CalendarProvider, string> = { google: 'Google', outlook: 'Outlook', yandex: 'Яндекс', icloud: 'iCloud', other: '.ics' }

/** Кружок-выбор цвета календаря */
export function ColorDot({ value, onChange, title }: { value: string; onChange: (c: string) => void; title: string }) {
  return (
    <Box
      component="label"
      title={title}
      sx={{ position: 'relative', width: 26, height: 26, borderRadius: '50%', bgcolor: value, cursor: 'pointer', flexShrink: 0, boxShadow: 'inset 0 0 0 2px rgba(255,255,255,.35)' }}
    >
      <input type="color" value={value} onChange={(e) => onChange(e.target.value)} style={{ position: 'absolute', inset: 0, opacity: 0, width: '100%', height: '100%', cursor: 'pointer' }} />
    </Box>
  )
}

const ago = (ms: number) => (ms ? new Intl.DateTimeFormat(locale(), { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }).format(ms) : '—')

export function CalendarTab({ cfg, update }: { cfg: AppConfig; update: (p: ConfigPatch) => void }) {
  const t = useTheme()
  const snap = useEvents()
  const cal = cfg.calendar
  const [busy, setBusy] = useState(false)
  const [imported, setImported] = useState<number | null>(null)

  const setSources = (sources: CalendarSource[]) => update({ calendar: { sources } })
  const patchSource = (id: string, p: Partial<CalendarSource>) => setSources(cal.sources.map((s) => (s.id === id ? { ...s, ...p } : s)))
  const syncNow = async () => {
    setBusy(true)
    await window.api.syncCalendars()
    setBusy(false)
  }

  return (
    <>
      <Section
        icon={<CloudSyncRoundedSec />}
        defaultOpen
        title={tr('Источники событий')}
        subtitle={tr('Встроенный планировщик и подписки на внешние календари в формате .ics. Изменения во внешних календарях подтягиваются автоматически')}
        action={
          <Button variant="outlined" startIcon={<SyncRounded sx={{ animation: busy ? 'spin 1s linear infinite' : 'none', '@keyframes spin': { to: { transform: 'rotate(360deg)' } } }} />} onClick={syncNow} disabled={busy}>
            {tr('Синхронизировать')}
          </Button>
        }
      >
        {/* Встроенный планировщик */}
        <Box sx={{ display: 'flex', alignItems: 'center', gap: 1.5, p: 1.25, borderRadius: 3, bgcolor: t.m3.surfaceContainer }}>
          <ColorDot value={cal.localColor} onChange={(c) => update({ calendar: { localColor: c } })} title={tr('Цвет')} />
          <EventNoteRounded sx={{ color: t.m3.onSurfaceVariant }} />
          <Box sx={{ flex: 1 }}>
            <Typography sx={{ fontWeight: 500 }}>{tr('Мой планировщик')}</Typography>
            <Typography variant="caption" sx={{ color: t.m3.onSurfaceVariant }}>
              {tr('Локальные задачи и события (notes.json), можно отмечать выполненными')}
            </Typography>
          </Box>
          <Button size="small" startIcon={<FileUploadRounded />} onClick={async () => setImported(await window.api.importIcs())}>
            {tr('Импорт .ics')}
          </Button>
          <Switch checked={cal.localEnabled} onChange={(_, v) => update({ calendar: { localEnabled: v } })} />
        </Box>
        {imported !== null && (
          <Alert severity="success" onClose={() => setImported(null)} sx={{ borderRadius: 3 }}>
            {tr('Импортировано событий: {n}', { n: imported })}
          </Alert>
        )}

        {/* Подписки */}
        {cal.sources.map((s) => {
          const st = snap.sources.find((x) => x.id === s.id)
          return (
            <Box key={s.id} sx={{ display: 'flex', alignItems: 'center', gap: 1.5, p: 1.25, borderRadius: 3, bgcolor: t.m3.surfaceContainer, opacity: s.enabled ? 1 : 0.6 }}>
              <ColorDot value={s.color} onChange={(color) => patchSource(s.id, { color })} title={tr('Цвет')} />
              <Box sx={{ flex: 1, minWidth: 0 }}>
                <TextField variant="standard" value={s.name} onChange={(e) => patchSource(s.id, { name: e.target.value })} fullWidth InputProps={{ disableUnderline: true, sx: { fontWeight: 500 } }} />
                <Typography variant="caption" noWrap component="div" sx={{ color: t.m3.onSurfaceVariant }} title={s.url}>
                  {s.provider !== 'other' && `${s.provider === 'yandex' ? tr('Яндекс') : PROVIDER_LABELS[s.provider]} · `}
                  {s.caldav ? `CalDAV · ${s.caldav.user}` : s.url.replace(/^(https?|webcals?):\/\//i, '').slice(0, 70)}
                </Typography>
              </Box>
              {st?.error ? (
                <Chip size="small" color="error" variant="outlined" label={tr('Ошибка')} title={st.error} />
              ) : st?.lastSync ? (
                <Chip size="small" variant="outlined" label={tr('{n} соб. · {t}', { n: st.count, t: ago(st.lastSync) })} />
              ) : (
                <Chip size="small" variant="outlined" label={tr('Загрузка…')} />
              )}
              <Switch checked={s.enabled} onChange={(_, v) => patchSource(s.id, { enabled: v })} />
              <IconButton size="small" onClick={() => setSources(cal.sources.filter((x) => x.id !== s.id))} title={tr('Удалить')} sx={{ color: t.m3.error }}>
                <DeleteOutlineRounded fontSize="small" />
              </IconButton>
            </Box>
          )
        })}

        <CalendarConnect sources={cal.sources} setSources={setSources} />
        <SliderRow label={tr('Обновлять внешние календари каждые')} value={cal.syncMinutes} min={5} max={240} step={5} unit={tr(' мин')} onChange={(v) => update({ calendar: { syncMinutes: v } })} />
      </Section>

      <Section icon={<CelebrationRoundedSec />} title={tr('Производственный календарь')} subtitle={tr('Государственные праздники, перенесённые выходные, рабочие субботы и сокращённые дни. Данные: isdayoff.ru, обновляются раз в неделю')}>
        <SwitchRow label={tr('Подсвечивать праздники и переносы')} checked={cal.production.enabled} onChange={(v) => update({ calendar: { production: { enabled: v } } })} />
        <Row label={tr('Страна')}>
          <Select size="small" value={cal.production.country} onChange={(e) => update({ calendar: { production: { country: e.target.value as ProductionCountry } } })} sx={{ minWidth: 200 }} disabled={!cal.production.enabled}>
            {PRODUCTION_COUNTRIES.map((c) => (
              <MenuItem key={c.code} value={c.code}>
                {tr(c.name)}
              </MenuItem>
            ))}
          </Select>
        </Row>
        <SwitchRow
          label={tr('Отмечать сокращённые предпраздничные дни')}
          hint={tr('Дата подчёркивается пунктиром')}
          checked={cal.production.showShortened}
          onChange={(v) => update({ calendar: { production: { showShortened: v } } })}
        />
        {cal.production.enabled && (
          <Box sx={{ display: 'flex', gap: 1, flexWrap: 'wrap' }}>
            {snap.production.map((p) => (
              <Chip
                key={p.year}
                size="small"
                color={p.ok ? 'success' : 'default'}
                variant="outlined"
                label={p.ok ? tr('{y}: загружен', { y: p.year }) : p.error ? tr('{y}: нет данных — только фиксированные праздники', { y: p.year }) : tr('{y}: загрузка…', { y: p.year })}
                title={p.error}
              />
            ))}
          </Box>
        )}
      </Section>

      <Section
        icon={<GridViewRoundedSec />}
        title={tr('Сетка и повестка')}
        action={
          <Button variant="outlined" startIcon={<CalendarMonthRounded />} onClick={() => window.api.openCalendar()}>
            {tr('Открыть календарь')}
          </Button>
        }
      >
        <Row label={tr('Первый день недели')}>
          <ToggleButtonGroup exclusive size="small" value={cal.weekStart} onChange={(_, v) => v !== null && update({ calendar: { weekStart: v } })}>
            <ToggleButton value={1} sx={{ px: 2 }}>
              {tr('Понедельник')}
            </ToggleButton>
            <ToggleButton value={0} sx={{ px: 2 }}>
              {tr('Воскресенье')}
            </ToggleButton>
          </ToggleButtonGroup>
        </Row>
        <SwitchRow label={tr('Номера недель (ISO)')} checked={cal.showWeekNumbers} onChange={(v) => update({ calendar: { showWeekNumbers: v } })} />
        <SwitchRow label={tr('Показывать дни соседних месяцев')} checked={cal.showAdjacent} onChange={(v) => update({ calendar: { showAdjacent: v } })} />
        <SwitchRow label={tr('Выделять выходные и праздники')} checked={cal.highlightWeekends} onChange={(v) => update({ calendar: { highlightWeekends: v } })} />
        <Row label={tr('Горизонт повестки')} hint={tr('Сколько дней показывать в режиме «Часы + повестка»')}>
          <ToggleButtonGroup exclusive size="small" value={cfg.view.agendaHorizon} onChange={(_, v) => v && update({ view: { agendaHorizon: v } })}>
            <ToggleButton value="today" sx={{ px: 2 }}>
              {tr('Сегодня')}
            </ToggleButton>
            <ToggleButton value="3days" sx={{ px: 2 }}>
              {tr('3 дня')}
            </ToggleButton>
            <ToggleButton value="week" sx={{ px: 2 }}>
              {tr('Неделя')}
            </ToggleButton>
          </ToggleButtonGroup>
        </Row>
      </Section>
    </>
  )
}
