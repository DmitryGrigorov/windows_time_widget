import Box from '@mui/material/Box'
import VisibilityRoundedSec from '@mui/icons-material/VisibilityRounded'
import AutoModeRoundedSec from '@mui/icons-material/AutoModeRounded'
import ChecklistRoundedSec from '@mui/icons-material/ChecklistRounded'
import PublicRoundedSec from '@mui/icons-material/PublicRounded'
import WidgetsRoundedSec from '@mui/icons-material/WidgetsRounded'
import TuneRoundedSec from '@mui/icons-material/TuneRounded'
import Button from '@mui/material/Button'
import Chip from '@mui/material/Chip'
import IconButton from '@mui/material/IconButton'
import Radio from '@mui/material/Radio'
import TextField from '@mui/material/TextField'
import ToggleButton from '@mui/material/ToggleButton'
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup'
import Typography from '@mui/material/Typography'
import { useTheme } from '@mui/material/styles'
import ArrowDownwardRounded from '@mui/icons-material/ArrowDownwardRounded'
import ArrowUpwardRounded from '@mui/icons-material/ArrowUpwardRounded'
import DeleteOutlineRounded from '@mui/icons-material/DeleteOutlineRounded'
import HomeRounded from '@mui/icons-material/HomeRounded'
import PictureInPictureAltRounded from '@mui/icons-material/PictureInPictureAltRounded'
import { isCompact, LOCAL_ZONE, type AppConfig, type ClockEntry, type ConfigPatch, type ViewMode } from '@shared/config'
import MenuItem from '@mui/material/MenuItem'
import Select from '@mui/material/Select'
import AutoModeRounded from '@mui/icons-material/AutoModeRounded'
import FlipToFrontRounded from '@mui/icons-material/FlipToFrontRounded'
import DashboardRounded from '@mui/icons-material/DashboardRounded'
import { useEvents } from '../../lib/calendar'
import { usePomodoro } from '../../lib/usePomodoro'
import { useLayoutEffect, useRef, useState as useStateFit, type ReactNode } from 'react'

/** Уменьшает содержимое (широкую капсулу) так, чтобы оно влезало по ширине превью */
function FitWidth({ children }: { children: ReactNode }) {
  const outer = useRef<HTMLDivElement>(null)
  const inner = useRef<HTMLDivElement>(null)
  const [box, setBox] = useStateFit({ k: 1, h: 40 })
  useLayoutEffect(() => {
    const o = outer.current
    const i = inner.current
    if (!o || !i) return
    // transform не влияет на offsetWidth/offsetHeight — меряем «настоящий» размер капсулы
    const fit = () => {
      const k = Math.min(1, o.clientWidth / Math.max(1, i.offsetWidth))
      setBox((b) => (Math.abs(b.k - k) < 0.005 && b.h === i.offsetHeight ? b : { k, h: i.offsetHeight }))
    }
    const ro = new ResizeObserver(fit)
    ro.observe(o)
    ro.observe(i)
    fit()
    return () => ro.disconnect()
  }, [])
  return (
    <Box ref={outer} sx={{ position: 'relative', width: '100%', height: box.h * box.k }}>
      <Box ref={inner} sx={{ position: 'absolute', left: '50%', top: 0, width: 'max-content', whiteSpace: 'nowrap', transform: `translateX(-50%) scale(${box.k})`, transformOrigin: 'top center' }}>
        {children}
      </Box>
    </Box>
  )
}
import { compactZoneName, resolveZone } from '../../lib/compact'
import { formatTime, formatUtcOffset, offsetMinutes } from '../../lib/time'
import { useNow } from '../../lib/useConfig'
import { CompactClock } from '../../widget/CompactClock'
import { Row, Section, SliderRow, SwitchRow } from '../ui'
import { ZoneSearch } from './ClocksTab'
import { tr } from '@shared/i18n'

const newId = () => `m-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`

export function TopTab({ cfg, update }: { cfg: AppConfig; update: (p: ConfigPatch) => void }) {
  const t = useTheme()
  const now = useNow()
  const snap = useEvents()
  const pomoState = usePomodoro()
  const cm = cfg.compact
  const zones = cm.zones
  const single = cm.display === 'single'
  const dark = t.palette.mode === 'dark'
  const active = isCompact(cfg)
  const showWhen = cfg.view.autoSwitch ? 'auto' : cfg.view.mode === 'pill' ? 'always' : cfg.view.topMode === 'pill' ? 'top' : 'never'

  const setZones = (next: ClockEntry[]) => update({ compact: { zones: next } })
  const move = (from: number, to: number) => {
    if (to < 0 || to >= zones.length) return
    const next = [...zones]
    const [z] = next.splice(from, 1)
    next.splice(to, 0, z)
    setZones(next)
  }
  const add = (timeZone: string) => {
    const z = { id: newId(), timeZone, label: '' }
    // В режиме «одна зона» только что добавленная сразу становится рабочей
    update({ compact: { zones: [...zones, z], ...(single || zones.length === 0 ? { activeId: z.id } : {}) } })
  }
  const remove = (id: string) => setZones(zones.filter((z) => z.id !== id))
  const hasLocal = zones.some((z) => z.timeZone === LOCAL_ZONE)

  return (
    <>
      <Section
        icon={<VisibilityRoundedSec />}
        defaultOpen
        title={tr('Превью')}
        subtitle={tr('Так выглядят мини-часы поверх окон. Любое изменение сразу применяется и к часам на экране')}
        action={
          active ? (
            <Chip color="primary" size="small" label={tr('Сейчас на экране')} />
          ) : (
            <Button
              variant="contained"
              disableElevation
              size="small"
              startIcon={<PictureInPictureAltRounded />}
              onClick={() => update({ window: { level: 'top' }, view: { topMode: 'pill' } })}
            >
              {tr('Включить поверх окон')}
            </Button>
          )
        }
      >
        <Box
          sx={{
            display: 'grid',
            placeItems: 'center',
            minHeight: 120,
            p: 3,
            overflow: 'hidden',
            borderRadius: 4,
            // имитация обоев рабочего стола, чтобы видеть прозрачность
            background: dark
              ? `linear-gradient(135deg, #1b2a4a 0%, #3b2350 50%, #0f3b3a 100%)`
              : `linear-gradient(135deg, #cfe3ff 0%, #f6d6ec 50%, #d4f2e4 100%)`
          }}
        >
          <FitWidth>
            <CompactClock cfg={cfg} dark={dark} now={now} snap={snap} pomo={pomoState} preview />
          </FitWidth>
        </Box>
      </Section>

      <Section
        icon={<AutoModeRoundedSec />}
        title={tr('Когда показывать мини-бейдж')}
        subtitle={tr('Режимы также переключаются кнопкой на виджете, из меню трея и горячей клавишей')}
      >
        <ToggleButtonGroup
          exclusive
          fullWidth
          orientation="vertical"
          sx={{ gap: 0.75, '& .MuiToggleButtonGroup-grouped': { borderRadius: '12px !important', border: (t) => `1px solid ${t.m3.outlineVariant} !important` } }}
          value={showWhen}
          onChange={(_, v: string | null) => {
            const detailed = cfg.view.mode === 'pill' ? 'month' : cfg.view.mode
            if (v === 'auto') update({ view: { autoSwitch: true, appMode: 'pill', mode: detailed }, window: { level: cfg.window.level === 'top' ? 'desktop' : cfg.window.level } })
            else if (v === 'top') update({ view: { autoSwitch: false, topMode: 'pill', mode: detailed } })
            else if (v === 'always') update({ view: { autoSwitch: false, mode: 'pill', topMode: 'pill' } })
            else if (v === 'never') update({ view: { autoSwitch: false, mode: detailed, topMode: 'same' } })
          }}
        >
          <ToggleButton value="auto" sx={{ justifyContent: 'flex-start', textAlign: 'left', gap: 1.5, py: 1.25 }}>
            <AutoModeRounded />
            <Box>
              <Typography sx={{ fontWeight: 600 }}>{tr('Автоматически: рабочий стол — подробно, приложения — бейдж')}</Typography>
              <Typography variant="caption" sx={{ opacity: 0.8 }}>
                {tr('Пока активен рабочий стол — подробный режим; как только вы переходите в любое приложение — мини-бейдж поверх окон')}
              </Typography>
            </Box>
          </ToggleButton>
          <ToggleButton value="top" sx={{ justifyContent: 'flex-start', gap: 1.5 }}>
            <FlipToFrontRounded />
            {tr('Когда виджет «Поверх всех окон»')}
          </ToggleButton>
          <ToggleButton value="always" sx={{ justifyContent: 'flex-start', gap: 1.5 }}>
            <PictureInPictureAltRounded />
            {tr('Всегда')}
          </ToggleButton>
          <ToggleButton value="never" sx={{ justifyContent: 'flex-start', gap: 1.5 }}>
            <DashboardRounded />
            {tr('Никогда')}
          </ToggleButton>
        </ToggleButtonGroup>
        {cfg.view.autoSwitch && (
          <>
            <Row label={tr('Переключаться в бейдж')}>
              <ToggleButtonGroup exclusive size="small" value={cfg.view.autoTrigger} onChange={(_, v) => v && update({ view: { autoTrigger: v } })}>
                <ToggleButton value="active" sx={{ px: 1.5 }}>
                  {tr('При любом активном приложении')}
                </ToggleButton>
                <ToggleButton value="covered" sx={{ px: 1.5 }}>
                  {tr('Только если окно закрывает виджет')}
                </ToggleButton>
              </ToggleButtonGroup>
            </Row>
            <Row label={tr('Подробный режим на рабочем столе')}>
              <Select size="small" value={cfg.view.mode === 'pill' ? 'month' : cfg.view.mode} onChange={(e) => update({ view: { mode: e.target.value as ViewMode } })} sx={{ minWidth: 280 }}>
                <MenuItem value="agenda">{tr('2. Часы + повестка')}</MenuItem>
                <MenuItem value="month">{tr('3. Часы + сетка месяца')}</MenuItem>
                <MenuItem value="split">{tr('4. Split View: часы, сетка и повестка')}</MenuItem>
                <MenuItem value="cards">{tr('5. Карточки: часы, календарь, Pomodoro, чек-лист')}</MenuItem>
              </Select>
            </Row>
            <Row label={tr('Подробный виджет на рабочем столе')} hint={tr('«На уровне рабочего стола» — под всеми окнами, не мешает работе')}>
              <ToggleButtonGroup exclusive size="small" value={cfg.window.level === 'normal' ? 'normal' : 'desktop'} onChange={(_, v) => v && update({ window: { level: v } })}>
                <ToggleButton value="desktop" sx={{ px: 1.5 }}>
                  {tr('На уровне рабочего стола')}
                </ToggleButton>
                <ToggleButton value="normal" sx={{ px: 1.5 }}>
                  {tr('Обычное окно')}
                </ToggleButton>
              </ToggleButtonGroup>
            </Row>
            <Chip
              sx={{ alignSelf: 'flex-start' }}
              color={cfg.view.autoState === 'app' ? 'primary' : 'default'}
              label={cfg.view.autoState === 'app' ? tr('Сейчас: приложение — мини-бейдж') : tr('Сейчас: рабочий стол — подробный режим')}
            />
          </>
        )}
      </Section>

      <Section icon={<ChecklistRoundedSec />} title={tr('Что показывать')}>
        <ToggleButtonGroup exclusive fullWidth value={cm.display} onChange={(_, v) => v && update({ compact: { display: v } })}>
          <ToggleButton value="single" sx={{ flexDirection: 'column', py: 1.25, gap: 0.25 }}>
            <Typography sx={{ fontWeight: 600 }}>{tr('Одну рабочую зону')}</Typography>
            <Typography variant="caption" sx={{ opacity: 0.8 }}>
              {tr('ту, с которой работаете сейчас; переключать — колёсиком на ручке')}
            </Typography>
          </ToggleButton>
          <ToggleButton value="all" sx={{ flexDirection: 'column', py: 1.25, gap: 0.25 }}>
            <Typography sx={{ fontWeight: 600 }}>{tr('Несколько зон')}</Typography>
            <Typography variant="caption" sx={{ opacity: 0.8 }}>
              {tr('все пояса из списка ниже ({n})', { n: zones.length })}
            </Typography>
          </ToggleButton>
        </ToggleButtonGroup>
      </Section>

      <Section
        icon={<PublicRoundedSec />}
        title={tr('Пояса мини-часов')}
        subtitle={
          single
            ? tr('Отметьте кружком рабочую зону. Быстро сменить её можно правым кликом по ручке мини-часов или в меню трея')
            : tr('Список не зависит от большого виджета: добавьте любые пояса из полной базы IANA')
        }
        action={
          !hasLocal ? (
            <Button size="small" variant="outlined" startIcon={<HomeRounded />} onClick={() => add(LOCAL_ZONE)}>
              {tr('Местное время')}
            </Button>
          ) : undefined
        }
      >
        <ZoneSearch onAdd={add} hour12={cfg.format.hour12} />

        {zones.length === 0 && (
          <Typography variant="body2" sx={{ color: t.m3.onSurfaceVariant, textAlign: 'center', py: 2 }}>
            {tr('Список пуст — найдите город в поиске выше')}
          </Typography>
        )}

        {zones.map((z, i) => {
          const tz = resolveZone(z.timeZone)
          const time = formatTime(now, tz, cfg.format.hour12, false)
          const isActive = cm.activeId === z.id
          return (
            <Box
              key={z.id}
              sx={{
                display: 'flex',
                alignItems: 'center',
                gap: 1.5,
                p: 1,
                pr: 0.5,
                borderRadius: 3,
                bgcolor: single && isActive ? t.m3.secondaryContainer : t.m3.surfaceContainer,
                color: single && isActive ? t.m3.onSecondaryContainer : undefined,
                transition: 'background-color .15s'
              }}
            >
              <Radio
                checked={single && isActive}
                onChange={() => update({ compact: { activeId: z.id, display: 'single' } })}
                title={tr('Сделать рабочей зоной')}
                sx={{ p: 0.5 }}
              />
              <Box sx={{ width: 84, flexShrink: 0 }}>
                <Typography sx={{ fontVariantNumeric: 'tabular-nums', fontWeight: 600, fontSize: 18, lineHeight: 1.2 }}>
                  {time.hm}
                  {time.period && <span style={{ fontSize: 11, marginLeft: 3 }}>{time.period}</span>}
                </Typography>
                <Typography variant="caption" sx={{ opacity: 0.75, fontVariantNumeric: 'tabular-nums' }}>
                  {formatUtcOffset(offsetMinutes(now, tz))}
                </Typography>
              </Box>
              <TextField
                size="small"
                value={z.label}
                onChange={(e) => setZones(zones.map((x) => (x.id === z.id ? { ...x, label: e.target.value } : x)))}
                placeholder={compactZoneName({ ...z, label: '' })}
                label={z.timeZone === LOCAL_ZONE ? tr('Основные часы ({tz})', { tz: resolveZone(z.timeZone) }) : z.timeZone}
                InputLabelProps={{ shrink: true }}
                sx={{ flex: 1 }}
              />
              <IconButton size="small" disabled={i === 0} onClick={() => move(i, i - 1)} title={tr('Выше')}>
                <ArrowUpwardRounded fontSize="small" />
              </IconButton>
              <IconButton size="small" disabled={i === zones.length - 1} onClick={() => move(i, i + 1)} title={tr('Ниже')}>
                <ArrowDownwardRounded fontSize="small" />
              </IconButton>
              <IconButton size="small" onClick={() => remove(z.id)} title={tr('Удалить «{name}»', { name: compactZoneName(z) })} sx={{ color: t.m3.error }}>
                <DeleteOutlineRounded fontSize="small" />
              </IconButton>
            </Box>
          )
        })}
      </Section>


      <Section icon={<WidgetsRoundedSec />} title={tr('Содержимое капсулы')} subtitle={tr('Что показывать в мини-бейдже кроме времени')}>
        <SwitchRow label={tr('Дата')} checked={cm.showDate} onChange={(v) => update({ compact: { showDate: v } })} />
        <SwitchRow label={tr('Номер недели')} checked={cm.showWeek} onChange={(v) => update({ compact: { showWeek: v } })} />
        <SwitchRow label={tr('Праздник или перенос (производственный календарь)')} checked={cm.showHoliday} onChange={(v) => update({ compact: { showHoliday: v } })} />
        <SwitchRow label={tr('Число незавершённых дел на сегодня')} checked={cm.showTasks} onChange={(v) => update({ compact: { showTasks: v } })} />
        <SwitchRow
          label={tr('Таймер до ближайшего события')}
          hint={tr('Например: «Созвон через 15 мин»')}
          checked={cm.showNextEvent}
          onChange={(v) => update({ compact: { showNextEvent: v } })}
        />
        <SwitchRow label={tr('Индикатор «Не беспокоить»')} checked={cm.showDnd} onChange={(v) => update({ compact: { showDnd: v } })} />
        <SwitchRow
          label={tr('Pomodoro: таймер вместо ближайшего события')}
          hint={tr('«🍅 24:15 • Задача • Сессия 2/4», пока идёт фокус или перерыв')}
          checked={cm.showPomodoro}
          onChange={(v) => update({ compact: { showPomodoro: v } })}
        />
        {cm.showPomodoro && (
          <SwitchRow
            label={tr('Кнопки «Старт/Пауза» и «Пропустить» в капсуле')}
            hint={tr('Кнопки ловят клики, остальная капсула по-прежнему пропускает их к окнам под ней')}
            checked={cm.pomodoroControls}
            onChange={(v) => update({ compact: { pomodoroControls: v } })}
          />
        )}
      </Section>

      <Section icon={<TuneRoundedSec />} title={tr('Вид и поведение')}>
        <Row label={tr('Расположение')}>
          <ToggleButtonGroup exclusive size="small" value={cm.orientation} onChange={(_, v) => v && update({ compact: { orientation: v } })}>
            <ToggleButton value="row" sx={{ px: 2 }}>
              {tr('В строку')}
            </ToggleButton>
            <ToggleButton value="column" sx={{ px: 2 }}>
              {tr('Столбиком')}
            </ToggleButton>
          </ToggleButtonGroup>
        </Row>
        <SliderRow label={tr('Размер цифр')} value={cm.fontSize} min={10} max={48} unit=" px" onChange={(v) => update({ compact: { fontSize: v } })} />
        <SwitchRow label={tr('Показывать секунды')} checked={cm.showSeconds} onChange={(v) => update({ compact: { showSeconds: v } })} />
        <SliderRow
          label={tr('Непрозрачность капсулы')}
          hint={tr('0 % — как у подложки виджета (не меньше 72 %)')}
          value={cm.bgOpacity}
          min={0}
          max={100}
          unit=" %"
          onChange={(v) => update({ compact: { bgOpacity: v } })}
        />
        <SwitchRow
          label={tr('Клики сквозь мини-бейдж')}
          hint={tr('Включено — клики проходят к окну под капсулой, мышь ловит только ручка ⋮⋮. Выключено — правая кнопка мыши работает на всей капсуле')}
          checked={cm.clickThrough}
          onChange={(v) => update({ compact: { clickThrough: v } })}
        />
        <SwitchRow
          label={tr('Растворяться под курсором')}
          hint={tr('Когда мышь над цифрами, часы почти исчезают и пропускают клики к окну под ними')}
          checked={cm.fadeOnHover}
          onChange={(v) => update({ compact: { fadeOnHover: v } })}
        />
        {cm.fadeOnHover && (
          <SliderRow label={tr('Непрозрачность под курсором')} value={cm.fadeOpacity} min={0} max={90} unit=" %" onChange={(v) => update({ compact: { fadeOpacity: v } })} />
        )}
        <Row label={tr('Двойной клик по ручке')}>
          <Select size="small" value={cm.gripAction} onChange={(e) => update({ compact: { gripAction: e.target.value as AppConfig['compact']['gripAction'] } })} sx={{ minWidth: 240 }}>
            <MenuItem value="flyout">{tr('Всплывающий календарь')}</MenuItem>
            <MenuItem value="calendar">{tr('Окно календаря')}</MenuItem>
            <MenuItem value="settings">{tr('Настройки')}</MenuItem>
          </Select>
        </Row>
        <Row label={tr('Угол экрана')} hint={tr('Куда ставить капсулу при сбросе позиции; свою позицию можно задать перетаскиванием')}>
          <Select size="small" value={cm.anchor} onChange={(e) => update({ compact: { anchor: e.target.value as AppConfig['compact']['anchor'] } })} sx={{ minWidth: 200 }}>
            <MenuItem value="top-right">{tr('Справа сверху')}</MenuItem>
            <MenuItem value="top-center">{tr('Сверху по центру')}</MenuItem>
            <MenuItem value="top-left">{tr('Слева сверху')}</MenuItem>
            <MenuItem value="bottom-right">{tr('Справа снизу')}</MenuItem>
            <MenuItem value="bottom-center">{tr('Снизу по центру')}</MenuItem>
            <MenuItem value="bottom-left">{tr('Слева снизу')}</MenuItem>
          </Select>
          <Button variant="outlined" onClick={() => window.api.resetPosition()} disabled={!active}>
            {tr('Поставить в угол')}
          </Button>
        </Row>
      </Section>
    </>
  )
}
