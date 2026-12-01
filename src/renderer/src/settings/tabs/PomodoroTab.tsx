import { useEffect, useMemo, useState } from 'react'
import InsightsRoundedSec from '@mui/icons-material/InsightsRounded'
import PictureInPictureRoundedSec from '@mui/icons-material/PictureInPictureRounded'
import HourglassTopRoundedSec from '@mui/icons-material/HourglassTopRounded'
import ShieldRoundedSec from '@mui/icons-material/ShieldRounded'
import EventAvailableRoundedSec from '@mui/icons-material/EventAvailableRounded'
import VolumeUpRoundedSec from '@mui/icons-material/VolumeUpRounded'
import Box from '@mui/material/Box'
import Button from '@mui/material/Button'
import Chip from '@mui/material/Chip'
import MenuItem from '@mui/material/MenuItem'
import Paper from '@mui/material/Paper'
import Select from '@mui/material/Select'
import TextField from '@mui/material/TextField'
import ToggleButton from '@mui/material/ToggleButton'
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup'
import Typography from '@mui/material/Typography'
import { useTheme } from '@mui/material/styles'
import DeleteOutlineRounded from '@mui/icons-material/DeleteOutlineRounded'
import PictureInPictureAltRounded from '@mui/icons-material/PictureInPictureAltRounded'
import SpaceDashboardRounded from '@mui/icons-material/SpaceDashboardRounded'
import VolumeUpRounded from '@mui/icons-material/VolumeUpRounded'
import { activeProfile, type AppConfig, type ConfigPatch } from '@shared/config'
import { locale, tr } from '@shared/i18n'
import { BUILTIN_PROFILES, type PomoProfile, type PomoSession } from '../../../../shared/pomodoro'
import { useNow } from '../../lib/useConfig'
import { usePomodoro } from '../../lib/usePomodoro'
import { AMBIENT_KINDS, PomodoroCard } from '../../widget/Pomodoro'
import { Row, Section, SliderRow, SwitchRow } from '../ui'

const dayKey = (ms: number) => {
  const d = new Date(ms)
  return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`
}
const fmtMin = (ms: number) => {
  const m = Math.round(ms / 60_000)
  return m >= 60 ? tr('{h} ч {m} мин', { h: Math.floor(m / 60), m: m % 60 }) : tr('{m} мин', { m })
}

/** Мини-статистика фокуса: неделя столбиками (SVG), итоги дня, разбивка по тегам и задачам */
function FocusStats() {
  const t = useTheme()
  const c = t.m3
  const pomo = usePomodoro()
  const [history, setHistory] = useState<PomoSession[]>([])
  const reload = () => void window.api.getPomodoroHistory().then(setHistory)
  useEffect(reload, [pomo.completedInSet, pomo.taskSessions, pomo.phase])

  const stats = useMemo(() => {
    const now = new Date()
    const days = Array.from({ length: 7 }, (_, i) => {
      const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 6 + i)
      const list = history.filter((s) => dayKey(s.start) === dayKey(d.getTime()))
      return { d, ms: list.reduce((a, s) => a + s.ms, 0), count: list.length }
    })
    const weekStart = days[0].d.getTime()
    const week = history.filter((s) => s.start >= weekStart)
    const group = (key: (s: PomoSession) => string) => {
      const m = new Map<string, number>()
      for (const s of week) m.set(key(s), (m.get(key(s)) ?? 0) + s.ms)
      return [...m.entries()].sort((a, b) => b[1] - a[1]).slice(0, 6)
    }
    return {
      days,
      today: days[6],
      weekMs: week.reduce((a, s) => a + s.ms, 0),
      weekCount: week.length,
      tags: group((s) => (s.tag ? `#${s.tag}` : tr('без тега'))),
      tasks: group((s) => s.title || tr('Без задачи'))
    }
  }, [history])

  const max = Math.max(30 * 60_000, ...stats.days.map((d) => d.ms))
  const W = 560
  const H = 150
  const bw = 52
  const gap = (W - bw * 7) / 6
  const wd = new Intl.DateTimeFormat(locale(), { weekday: 'short' })
  const bars = (rows: [string, number][], color: string) => {
    const top = rows[0]?.[1] ?? 1
    return rows.length === 0 ? (
      <Typography variant="body2" sx={{ color: c.onSurfaceVariant }}>
        {tr('Пока нет данных')}
      </Typography>
    ) : (
      rows.map(([name, ms]) => (
        <Box key={name} sx={{ display: 'grid', gridTemplateColumns: '1fr 80px', alignItems: 'center', gap: 1 }}>
          <Box sx={{ position: 'relative', height: 26, borderRadius: 2, overflow: 'hidden', bgcolor: c.surfaceContainerHigh }}>
            <Box sx={{ position: 'absolute', inset: 0, width: `${(ms / top) * 100}%`, bgcolor: color, opacity: 0.85, borderRadius: 2 }} />
            <Typography variant="body2" noWrap sx={{ position: 'relative', px: 1, lineHeight: '26px', fontWeight: 500, color: c.onSurface }}>
              {name}
            </Typography>
          </Box>
          <Typography variant="body2" sx={{ textAlign: 'right', fontVariantNumeric: 'tabular-nums', color: c.onSurfaceVariant }}>
            {fmtMin(ms)}
          </Typography>
        </Box>
      ))
    )
  }

  return (
    <Section
      icon={<InsightsRoundedSec />}
      title={tr('Статистика фокуса')}
      action={
        <Button size="small" color="error" startIcon={<DeleteOutlineRounded />} onClick={() => void window.api.clearPomodoroHistory().then(reload)}>
          {tr('Очистить историю')}
        </Button>
      }
    >
      <Box sx={{ display: 'grid', gridTemplateColumns: 'repeat(4, 1fr)', gap: 1 }}>
        {[
          [tr('Сессий сегодня'), String(stats.today.count)],
          [tr('Фокус сегодня'), fmtMin(stats.today.ms)],
          [tr('Сессий за неделю'), String(stats.weekCount)],
          [tr('Фокус за неделю'), fmtMin(stats.weekMs)]
        ].map(([label, value]) => (
          <Paper key={label} sx={{ p: 1.5, borderRadius: 4, bgcolor: c.surfaceContainer }}>
            <Typography variant="caption" sx={{ color: c.onSurfaceVariant }}>
              {label}
            </Typography>
            <Typography variant="h6" sx={{ fontWeight: 600, fontVariantNumeric: 'tabular-nums' }}>
              {value}
            </Typography>
          </Paper>
        ))}
      </Box>

      {/* Неделя: чистое время фокуса по дням */}
      <Box sx={{ overflowX: 'auto' }}>
        <svg viewBox={`0 -20 ${W} ${H + 56}`} width="100%" style={{ maxWidth: W, display: 'block' }} role="img" aria-label={tr('Фокус за неделю')}>
          {stats.days.map((d, i) => {
            const h = Math.max(d.ms > 0 ? 4 : 2, (d.ms / max) * H)
            const x = i * (bw + gap)
            const isToday = i === 6
            return (
              <g key={i}>
                <rect x={x} y={H - h} width={bw} height={h} rx={10} fill={isToday ? c.primary : c.secondaryContainer} opacity={d.ms ? 1 : 0.5} />
                {d.ms > 0 && (
                  <text x={x + bw / 2} y={H - h - 6} textAnchor="middle" fontSize="12" fill={c.onSurfaceVariant} style={{ fontVariantNumeric: 'tabular-nums' }}>
                    {Math.round(d.ms / 60_000)}
                  </text>
                )}
                <text x={x + bw / 2} y={H + 18} textAnchor="middle" fontSize="12" fontWeight={isToday ? 700 : 400} fill={isToday ? c.primary : c.onSurfaceVariant}>
                  {wd.format(d.d)}
                </text>
                <text x={x + bw / 2} y={H + 32} textAnchor="middle" fontSize="11" fill={c.outline}>
                  {d.count ? `🍅×${d.count}` : ''}
                </text>
              </g>
            )
          })}
        </svg>
        <Typography variant="caption" sx={{ color: c.onSurfaceVariant }}>
          {tr('Минуты чистого фокуса по дням (без пауз и бездействия)')}
        </Typography>
      </Box>

      <Box sx={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 2 }}>
        <Box sx={{ display: 'flex', flexDirection: 'column', gap: 0.75 }}>
          <Typography variant="subtitle2" sx={{ fontWeight: 600 }}>
            {tr('По тегам за неделю')}
          </Typography>
          {bars(stats.tags, c.tertiaryContainer)}
        </Box>
        <Box sx={{ display: 'flex', flexDirection: 'column', gap: 0.75 }}>
          <Typography variant="subtitle2" sx={{ fontWeight: 600 }}>
            {tr('По задачам за неделю')}
          </Typography>
          {bars(stats.tasks, c.primaryContainer)}
        </Box>
      </Box>
    </Section>
  )
}

export function PomodoroTab({ cfg, update }: { cfg: AppConfig; update: (p: ConfigPatch) => void }) {
  const t = useTheme()
  const c = t.m3
  const pm = cfg.pomodoro
  const now = useNow()
  const state = usePomodoro()
  const profile = activeProfile(cfg)
  const custom = pm.profiles.find((p) => p.id === pm.profileId)
  const [newName, setNewName] = useState('')

  const presetValue = BUILTIN_PROFILES.some((p) => p.id === pm.profileId) ? pm.profileId : 'custom'
  /** Изменение таймингов: встроенный пресет копируется в свой профиль «Свой» */
  const editProfile = (patch: Partial<PomoProfile>) => {
    if (custom) update({ pomodoro: { profiles: pm.profiles.map((p) => (p.id === custom.id ? { ...p, ...patch } : p)) } })
    else {
      const base = pm.profiles.find((p) => p.id === 'custom')
      const next = { ...(base ?? { ...profile, id: 'custom', name: 'Свой' }), ...patch, id: 'custom', name: base?.name ?? 'Свой' }
      update({ pomodoro: { profileId: 'custom', profiles: [...pm.profiles.filter((p) => p.id !== 'custom'), next] } })
    }
  }

  return (
    <>
      <Section icon={<PictureInPictureRoundedSec />} defaultOpen title={tr('Режим отображения')} subtitle={tr('Таймер может быть частью общего виджета или жить в своём плавающем окне со своей позицией, масштабом и прозрачностью')}>
        <SwitchRow label={tr('Включить Pomodoro')} checked={pm.enabled} onChange={(v) => update({ pomodoro: { enabled: v } })} />
        <ToggleButtonGroup exclusive fullWidth value={pm.display} onChange={(_, v) => v && update({ pomodoro: { display: v, visible: true } })} disabled={!pm.enabled}>
          <ToggleButton value="embedded" sx={{ flexDirection: 'column', py: 1.25, gap: 0.25 }}>
            <SpaceDashboardRounded />
            <Typography sx={{ fontWeight: 600 }}>{tr('Встроен в основной виджет')}</Typography>
            <Typography variant="caption" sx={{ opacity: 0.8 }}>
              {tr('карточка в хабе, сегмент в мини-бейдже, кнопки «Фокус» в повестке')}
            </Typography>
          </ToggleButton>
          <ToggleButton value="detached" sx={{ flexDirection: 'column', py: 1.25, gap: 0.25 }}>
            <PictureInPictureAltRounded />
            <Typography sx={{ fontWeight: 600 }}>{tr('Отдельное плавающее окно')}</Typography>
            <Typography variant="caption" sx={{ opacity: 0.8 }}>
              {tr('своё окно поверх остальных, перетаскивание, click-through')}
            </Typography>
          </ToggleButton>
        </ToggleButtonGroup>
        {pm.display === 'embedded' ? (
          <SwitchRow label={tr('Показывать карточку таймера, когда он не запущен')} checked={pm.showWhenIdle} onChange={(v) => update({ pomodoro: { showWhenIdle: v } })} />
        ) : (
          <>
            <Row label={tr('Вид окна')}>
              <ToggleButtonGroup exclusive size="small" value={pm.window.style} onChange={(_, v) => v && update({ pomodoro: { window: { style: v } } })}>
                <ToggleButton value="pill" sx={{ px: 2 }}>
                  {tr('Капсула')}
                </ToggleButton>
                <ToggleButton value="card" sx={{ px: 2 }}>
                  {tr('Карточка')}
                </ToggleButton>
              </ToggleButtonGroup>
            </Row>
            <SliderRow label={tr('Масштаб')} value={Math.round(pm.window.scale * 100)} min={60} max={200} step={10} unit=" %" onChange={(v) => update({ pomodoro: { window: { scale: v / 100 } } })} />
            <SliderRow label={tr('Непрозрачность окна')} value={pm.window.opacity} min={20} max={100} unit=" %" onChange={(v) => update({ pomodoro: { window: { opacity: v } } })} />
            <SwitchRow label={tr('Поверх всех окон')} checked={pm.window.alwaysOnTop} onChange={(v) => update({ pomodoro: { window: { alwaysOnTop: v } } })} />
            <SwitchRow
              label={tr('Клики сквозь окно (click-through)')}
              hint={tr('Мышь ловят только кнопки таймера и ручка перетаскивания')}
              checked={pm.window.clickThrough}
              onChange={(v) => update({ pomodoro: { window: { clickThrough: v } } })}
            />
            <SwitchRow label={tr('Окно видно')} hint={tr('То же делает горячая клавиша «Показать/скрыть мини-таймер»')} checked={pm.visible} onChange={(v) => update({ pomodoro: { visible: v } })} />
          </>
        )}
        <Box sx={{ display: 'grid', placeItems: 'center', p: 2, borderRadius: 4, bgcolor: c.surfaceContainer }}>
          <PomodoroCard cfg={cfg} c={c} state={state} now={now} width={320} update={update} />
        </Box>
      </Section>

      <Section icon={<HourglassTopRoundedSec />} title={tr('Тайминги и циклы')}>
        <ToggleButtonGroup
          exclusive
          fullWidth
          value={presetValue}
          onChange={(_, v) => {
            if (!v) return
            if (v === 'custom') editProfile({})
            else update({ pomodoro: { profileId: v } })
          }}
        >
          {BUILTIN_PROFILES.map((p) => (
            <ToggleButton key={p.id} value={p.id} sx={{ px: 1 }}>
              {p.flow ? 'Flowtime' : `${p.work}/${p.short}`}
            </ToggleButton>
          ))}
          <ToggleButton value="custom">{tr('Свой')}</ToggleButton>
        </ToggleButtonGroup>
        <Typography variant="body2" sx={{ color: c.onSurfaceVariant }}>
          {tr(profile.name)}
          {profile.flow
            ? ` — ${tr('секундомер вверх, отдых = {r}% от отработанного', { r: profile.flowRatio })}`
            : ` — ${tr('{w} мин работа / {s} мин перерыв / {l} мин длинный после {n} сессий', { w: profile.work, s: profile.short, l: profile.long, n: profile.cycles })}`}
        </Typography>
        {profile.flow ? (
          <SliderRow label={tr('Отдых, % от времени потока')} value={profile.flowRatio} min={5} max={50} unit=" %" onChange={(v) => editProfile({ flowRatio: v, flow: true })} />
        ) : (
          <>
            <SliderRow label={tr('Работа')} value={profile.work} min={5} max={120} step={5} unit={tr(' мин')} onChange={(v) => editProfile({ work: v, flow: false })} />
            <SliderRow label={tr('Короткий перерыв')} value={profile.short} min={1} max={30} unit={tr(' мин')} onChange={(v) => editProfile({ short: v, flow: false })} />
            <SliderRow label={tr('Длинный перерыв')} value={profile.long} min={5} max={60} step={5} unit={tr(' мин')} onChange={(v) => editProfile({ long: v, flow: false })} />
            <SliderRow label={tr('Сессий до длинного перерыва')} value={profile.cycles} min={1} max={8} onChange={(v) => editProfile({ cycles: v, flow: false })} />
          </>
        )}
        <Row label={tr('Свои профили')}>
          <Box sx={{ display: 'flex', gap: 0.75, flexWrap: 'wrap', justifyContent: 'flex-end', maxWidth: 420 }}>
            {pm.profiles.map((p) => (
              <Chip
                key={p.id}
                label={tr(p.name)}
                color={p.id === pm.profileId ? 'primary' : 'default'}
                variant={p.id === pm.profileId ? 'filled' : 'outlined'}
                onClick={() => update({ pomodoro: { profileId: p.id } })}
                onDelete={() => update({ pomodoro: { profiles: pm.profiles.filter((x) => x.id !== p.id), ...(p.id === pm.profileId ? { profileId: 'classic' } : {}) } })}
              />
            ))}
          </Box>
        </Row>
        <Box sx={{ display: 'flex', gap: 1 }}>
          <TextField size="small" label={tr('Название профиля')} value={newName} onChange={(e) => setNewName(e.target.value)} sx={{ flex: 1 }} />
          <Button
            variant="outlined"
            disabled={!newName.trim()}
            onClick={() => {
              const id = `p-${Date.now().toString(36)}`
              update({ pomodoro: { profileId: id, profiles: [...pm.profiles, { ...profile, id, name: newName.trim() }] } })
              setNewName('')
            }}
          >
            {tr('Сохранить текущие тайминги как профиль')}
          </Button>
        </Box>
      </Section>

      <Section icon={<ShieldRoundedSec />} title={tr('Автоматизация и защита фокуса')}>
        <SwitchRow label={tr('Автостарт перерывов')} checked={pm.autoStartBreaks} onChange={(v) => update({ pomodoro: { autoStartBreaks: v } })} />
        <SwitchRow label={tr('Автостарт следующей рабочей сессии')} checked={pm.autoStartWork} onChange={(v) => update({ pomodoro: { autoStartWork: v } })} />
        <SwitchRow
          label={tr('Пауза при блокировке Windows (Win + L) и сне')}
          hint={tr('После разблокировки таймер продолжит сам')}
          checked={pm.pauseOnLock}
          onChange={(v) => update({ pomodoro: { pauseOnLock: v } })}
        />
        <SwitchRow
          label={tr('Пауза при бездействии (AFK)')}
          hint={tr('Время бездействия не засчитывается в фокус; при возвращении таймер продолжит сам')}
          checked={pm.pauseOnAfk}
          onChange={(v) => update({ pomodoro: { pauseOnAfk: v } })}
        />
        {pm.pauseOnAfk && <SliderRow label={tr('Бездействие дольше')} value={pm.afkMinutes} min={1} max={30} unit={tr(' мин')} onChange={(v) => update({ pomodoro: { afkMinutes: v } })} />}
      </Section>

      <Section icon={<EventAvailableRoundedSec />} title={tr('Интеграция с календарём и повесткой')}>
        <SwitchRow
          label={tr('Записывать сессии в календарь (Time Blocking)')}
          hint={tr('Завершённая сессия появляется в «Моём планировщике» блоком «🍅 Задача» с фактическим временем')}
          checked={pm.logToCalendar}
          onChange={(v) => update({ pomodoro: { logToCalendar: v } })}
        />
        <SwitchRow
          label={tr('«Не беспокоить» во время фокуса')}
          hint={tr('Во время рабочих интервалов всплывают только напоминания о встречах со ссылкой на видеозвонок')}
          checked={pm.muteDuringFocus}
          onChange={(v) => update({ pomodoro: { muteDuringFocus: v } })}
        />
        <SliderRow
          label={tr('Отмечать задачу выполненной после N сессий')}
          hint={tr('0 — не отмечать. Работает для задач из «Моего планировщика»')}
          value={pm.autoCompleteAfter}
          min={0}
          max={8}
          onChange={(v) => update({ pomodoro: { autoCompleteAfter: v } })}
        />
      </Section>

      <Section icon={<VolumeUpRoundedSec />} title={tr('Звук и визуал')}>
        <Row label={tr('Звук завершения этапа')}>
          <Select size="small" value={pm.sound} onChange={(e) => update({ pomodoro: { sound: e.target.value as AppConfig['pomodoro']['sound'] } })} sx={{ minWidth: 200 }}>
            <MenuItem value="gong">{tr('Мягкий гонг')}</MenuItem>
            <MenuItem value="bell">{tr('Колокольчик')}</MenuItem>
            <MenuItem value="system">{tr('Системный сигнал')}</MenuItem>
            <MenuItem value="none">{tr('Без звука')}</MenuItem>
          </Select>
          <Button size="small" startIcon={<VolumeUpRounded />} onClick={() => window.api.previewSound(pm.sound)} disabled={pm.sound === 'none'}>
            {tr('Прослушать')}
          </Button>
        </Row>
        <SliderRow label={tr('Громкость сигнала')} value={pm.soundVolume} min={0} max={100} unit=" %" onChange={(v) => update({ pomodoro: { soundVolume: v } })} />
        <Row label={tr('Фоновый звук')} hint={tr('Синтезируется локально (Web Audio), играет, пока таймер идёт')}>
          <Select size="small" value={pm.ambient} onChange={(e) => update({ pomodoro: { ambient: e.target.value as AppConfig['pomodoro']['ambient'] } })} sx={{ minWidth: 200 }}>
            {AMBIENT_KINDS.map((a) => (
              <MenuItem key={a.id} value={a.id}>
                {tr(a.label)}
              </MenuItem>
            ))}
          </Select>
        </Row>
        <SliderRow label={tr('Громкость фона')} value={pm.ambientVolume} min={0} max={100} unit=" %" onChange={(v) => update({ pomodoro: { ambientVolume: v } })} />
        <SwitchRow label={tr('Фон только во время работы (не в перерывах)')} checked={pm.ambientOnlyFocus} onChange={(v) => update({ pomodoro: { ambientOnlyFocus: v } })} />
        <Row label={tr('Цвет фазы «Работа»')} hint={pm.workColor ? pm.workColor.toUpperCase() : tr('Из темы (Primary)')}>
          <PhaseColor value={pm.workColor} fallback={c.primary} onChange={(v) => update({ pomodoro: { workColor: v } })} />
        </Row>
        <Row label={tr('Цвет фазы «Отдых»')} hint={pm.breakColor ? pm.breakColor.toUpperCase() : tr('Из темы (Tertiary)')}>
          <PhaseColor value={pm.breakColor} fallback={c.tertiary} onChange={(v) => update({ pomodoro: { breakColor: v } })} />
        </Row>
        <Typography variant="caption" sx={{ color: c.onSurfaceVariant }}>
          {tr('Прозрачность, размытие и шрифты наследуются из вкладок «Тема» и «Шрифты».')}
        </Typography>
      </Section>

      <FocusStats />
    </>
  )
}

function PhaseColor({ value, fallback, onChange }: { value: string; fallback: string; onChange: (v: string) => void }) {
  return (
    <>
      {value && (
        <Button size="small" onClick={() => onChange('')}>
          {tr('Из темы')}
        </Button>
      )}
      <Box component="label" sx={{ position: 'relative', width: 40, height: 28, borderRadius: 2, bgcolor: value || fallback, cursor: 'pointer', boxShadow: 'inset 0 0 0 1px rgba(0,0,0,.2)' }}>
        <input type="color" value={value || fallback} onChange={(e) => onChange(e.target.value)} style={{ position: 'absolute', inset: 0, opacity: 0, width: '100%', height: '100%', cursor: 'pointer' }} />
      </Box>
    </>
  )
}
