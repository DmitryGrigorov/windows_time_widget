import Box from '@mui/material/Box'
import NotificationsActiveRoundedSec from '@mui/icons-material/NotificationsActiveRounded'
import DoNotDisturbOnRoundedSec from '@mui/icons-material/DoNotDisturbOnRounded'
import VideocamRoundedSec from '@mui/icons-material/VideocamRounded'
import Button from '@mui/material/Button'
import Chip from '@mui/material/Chip'
import Typography from '@mui/material/Typography'
import { useTheme } from '@mui/material/styles'
import NotificationsActiveRounded from '@mui/icons-material/NotificationsActiveRounded'
import NotificationsOffRounded from '@mui/icons-material/NotificationsOffRounded'
import VideocamRounded from '@mui/icons-material/VideocamRounded'
import { isDnd, type AppConfig, type ConfigPatch } from '@shared/config'
import { tr } from '@shared/i18n'
import { formatHm } from '../../../../shared/events'
import { Row, Section, SliderRow, SwitchRow } from '../ui'

const LEADS = [0, 5, 10, 15, 30, 60]

export function NotifyTab({ cfg, update }: { cfg: AppConfig; update: (p: ConfigPatch) => void }) {
  const t = useTheme()
  const n = cfg.notifications
  const dnd = isDnd(cfg)
  const toggleLead = (m: number) => update({ notifications: { leads: n.leads.includes(m) ? n.leads.filter((x) => x !== m) : [...n.leads, m] } })

  return (
    <>
      <Section
        icon={<NotificationsActiveRoundedSec />}
        defaultOpen
        title={tr('Напоминания о встречах')}
        subtitle={tr('Аккуратные карточки Material You в правом нижнем углу: время, кнопка «Подключиться» и «Отложить на 5 минут»')}
        action={
          <Button variant="outlined" startIcon={<NotificationsActiveRounded />} onClick={() => window.api.testNotification()}>
            {tr('Показать пример')}
          </Button>
        }
      >
        <SwitchRow label={tr('Показывать напоминания')} checked={n.enabled} onChange={(v) => update({ notifications: { enabled: v } })} />
        <Row label={tr('Когда напоминать')} hint={tr('Можно выбрать несколько вариантов')}>
          <Box sx={{ display: 'flex', gap: 0.75, flexWrap: 'wrap', justifyContent: 'flex-end', maxWidth: 380 }}>
            {LEADS.map((m) => {
              const on = n.leads.includes(m)
              return (
                <Chip
                  key={m}
                  label={m === 0 ? tr('В момент начала') : tr('За {n} мин', { n: m })}
                  onClick={() => toggleLead(m)}
                  color={on ? 'primary' : 'default'}
                  variant={on ? 'filled' : 'outlined'}
                  disabled={!n.enabled}
                />
              )
            })}
          </Box>
        </Row>
        <SliderRow
          label={tr('Сколько держать карточку на экране')}
          hint={tr('0 — пока не закроете')}
          value={n.durationSec}
          min={0}
          max={120}
          step={5}
          unit={tr(' с')}
          onChange={(v) => update({ notifications: { durationSec: v } })}
        />
      </Section>

      <Section icon={<DoNotDisturbOnRoundedSec />} title={tr('Не беспокоить')} subtitle={tr('Пауза всплывающих напоминаний. Пропущенные во время паузы напоминания потом не всплывают')}>
        <Box sx={{ display: 'flex', alignItems: 'center', gap: 1.5, p: 1.5, borderRadius: 3, bgcolor: dnd ? t.m3.secondaryContainer : t.m3.surfaceContainer }}>
          {dnd ? <NotificationsOffRounded /> : <NotificationsActiveRounded sx={{ color: t.m3.primary }} />}
          <Typography sx={{ flex: 1, fontWeight: 500 }}>
            {dnd ? tr('Включено до {t}', { t: formatHm(n.dndUntil, cfg.format.hour12) }) : tr('Выключено — напоминания приходят')}
          </Typography>
          <Button size="small" variant={dnd ? 'text' : 'outlined'} onClick={() => window.api.setDnd('hour')}>
            {tr('На 1 час')}
          </Button>
          <Button size="small" variant={dnd ? 'text' : 'outlined'} onClick={() => window.api.setDnd('day')}>
            {tr('До конца дня')}
          </Button>
          {dnd && (
            <Button size="small" variant="contained" disableElevation onClick={() => window.api.setDnd('off')}>
              {tr('Выключить')}
            </Button>
          )}
        </Box>
      </Section>

      <Section icon={<VideocamRoundedSec />} title={tr('Видеовстречи')}>
        <SwitchRow
          label={tr('Распознавать ссылки на видеозвонки')}
          hint={tr('Ищет ссылку в описании, месте и URL события и показывает кнопку «Подключиться» в повестке и в напоминании')}
          checked={n.detectLinks}
          onChange={(v) => update({ notifications: { detectLinks: v } })}
        />
        <Box sx={{ display: 'flex', gap: 1, flexWrap: 'wrap' }}>
          {['Zoom', 'Google Meet', 'Microsoft Teams', tr('Яндекс Телемост'), 'Jitsi'].map((s) => (
            <Chip key={s} icon={<VideocamRounded />} label={s} variant="outlined" size="small" />
          ))}
        </Box>
      </Section>
    </>
  )
}
