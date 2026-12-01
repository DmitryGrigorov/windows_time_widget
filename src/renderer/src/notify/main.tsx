// Карточки-напоминания Material You в правом нижнем углу экрана
import { StrictMode, useEffect, useState } from 'react'
import { createRoot } from 'react-dom/client'
import Box from '@mui/material/Box'
import Button from '@mui/material/Button'
import IconButton from '@mui/material/IconButton'
import Paper from '@mui/material/Paper'
import Typography from '@mui/material/Typography'
import CloseRounded from '@mui/icons-material/CloseRounded'
import NotificationsActiveRounded from '@mui/icons-material/NotificationsActiveRounded'
import SnoozeRounded from '@mui/icons-material/SnoozeRounded'
import VideocamRounded from '@mui/icons-material/VideocamRounded'
import type { AppConfig, UpdateState } from '@shared/config'
import SystemUpdateAltRounded from '@mui/icons-material/SystemUpdateAltRounded'
import OpenInNewRounded from '@mui/icons-material/OpenInNewRounded'
import { tr } from '@shared/i18n'
import { countdown, formatHm, type NotifyCard } from '../../../shared/events'
import '../lib/fonts'
import { PageShell, useAutoSize, usePageTheme } from '../lib/pageTheme'
import { useNow } from '../lib/useConfig'
import { fontStack } from '../lib/fonts'

const MARGIN = 12

function Card({ card, cfg, dark }: { card: NotifyCard; cfg: AppConfig; dark: boolean }) {
  const now = useNow()
  // Автозакрытие, если задана длительность
  useEffect(() => {
    if (!cfg.notifications.durationSec) return
    const t = setTimeout(() => window.api.notifyAction(card.id, 'dismiss'), cfg.notifications.durationSec * 1000)
    return () => clearTimeout(t)
  }, [card.id, cfg.notifications.durationSec])
  const item = { start: card.start, end: card.end } as Parameters<typeof countdown>[0]
  const when = `${formatHm(card.start, cfg.format.hour12)}–${formatHm(card.end, cfg.format.hour12)}`
  return (
    <Paper
      sx={{
        width: 360,
        borderRadius: 5,
        overflow: 'hidden',
        display: 'flex',
        bgcolor: 'background.paper',
        border: (t) => `1px solid ${t.m3.outlineVariant}`,
        boxShadow: `0 8px 24px ${dark ? 'rgba(0,0,0,.5)' : 'rgba(0,0,0,.18)'}`,
        animation: 'wcw-in .25s ease-out',
        '@keyframes wcw-in': { from: { transform: 'translateY(12px)', opacity: 0 }, to: { transform: 'none', opacity: 1 } }
      }}
    >
      <Box sx={{ width: 6, bgcolor: card.color, flexShrink: 0 }} />
      <Box sx={{ flex: 1, p: 1.75, pr: 1, minWidth: 0 }}>
        <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.75 }}>
          <NotificationsActiveRounded sx={{ fontSize: 18, color: 'primary.main' }} />
          <Typography variant="overline" sx={{ color: 'primary.main', fontWeight: 700, lineHeight: 1.6, flex: 1 }}>
            {countdown(item, now.getTime(), cfg.format.hour12)}
          </Typography>
          <IconButton size="small" onClick={() => window.api.notifyAction(card.id, 'dismiss')} title={tr('Закрыть')}>
            <CloseRounded fontSize="small" />
          </IconButton>
        </Box>
        <Typography sx={{ fontWeight: 600, fontSize: 16, lineHeight: 1.3, wordBreak: 'break-word' }}>{card.title}</Typography>
        <Typography variant="body2" sx={{ color: 'text.secondary', mb: 1 }}>
          {when} · {card.sourceName}
          {card.location && !card.joinUrl ? ` · ${card.location}` : ''}
        </Typography>
        <Box sx={{ display: 'flex', gap: 1 }}>
          {card.joinUrl && (
            <Button
              size="small"
              variant="contained"
              disableElevation
              startIcon={<VideocamRounded />}
              onClick={() => {
                window.api.openExternal(card.joinUrl)
                window.api.notifyAction(card.id, 'dismiss')
              }}
              title={card.joinService}
            >
              {tr('Подключиться')}
            </Button>
          )}
          <Button size="small" startIcon={<SnoozeRounded />} onClick={() => window.api.notifyAction(card.id, 'snooze')}>
            {tr('Через 5 мин')}
          </Button>
        </Box>
      </Box>
    </Paper>
  )
}

/** Карточка «Доступна новая версия»: только уведомление — скачивание в браузере, со страницы релиза на GitHub */
function UpdateCard({ st, dark }: { st: UpdateState; dark: boolean }) {
  return (
    <Paper
      sx={{
        width: 360,
        borderRadius: 5,
        overflow: 'hidden',
        display: 'flex',
        bgcolor: 'background.paper',
        border: (t) => `1px solid ${t.m3.outlineVariant}`,
        boxShadow: `0 8px 24px ${dark ? 'rgba(0,0,0,.5)' : 'rgba(0,0,0,.18)'}`,
        animation: 'wcw-in .25s ease-out',
        '@keyframes wcw-in': { from: { transform: 'translateY(12px)', opacity: 0 }, to: { transform: 'none', opacity: 1 } }
      }}
    >
      <Box sx={{ width: 6, bgcolor: 'primary.main', flexShrink: 0 }} />
      <Box sx={{ flex: 1, p: 1.75, pr: 1, minWidth: 0 }}>
        <Box sx={{ display: 'flex', alignItems: 'center', gap: 0.75 }}>
          <SystemUpdateAltRounded sx={{ fontSize: 18, color: 'primary.main' }} />
          <Typography variant="overline" sx={{ color: 'primary.main', fontWeight: 700, lineHeight: 1.6, flex: 1 }}>
            {tr('Доступно обновление')}
          </Typography>
          <IconButton size="small" onClick={() => window.api.updateAction('later')} title={tr('Закрыть')}>
            <CloseRounded fontSize="small" />
          </IconButton>
        </Box>
        <Typography sx={{ fontWeight: 600, fontSize: 16, lineHeight: 1.3 }}>
          World Clock Widget {st.latest}
          <Box component="span" sx={{ fontWeight: 400, fontSize: 13, color: 'text.secondary' }}>
            {' '}
            · {tr('у вас {v}', { v: st.current })}
          </Box>
        </Typography>
        {st.notes && (
          <Typography variant="body2" sx={{ color: 'text.secondary', mt: 0.5, whiteSpace: 'pre-line', display: '-webkit-box', WebkitLineClamp: 4, WebkitBoxOrient: 'vertical', overflow: 'hidden' }}>
            {st.notes}
          </Typography>
        )}
        <Box sx={{ display: 'flex', gap: 1, mt: 1, flexWrap: 'wrap' }}>
          <Button size="small" variant="contained" disableElevation startIcon={<OpenInNewRounded />} onClick={() => window.api.updateAction('open')}>
            {tr('Скачать')}
          </Button>
          <Button size="small" onClick={() => window.api.updateAction('later')}>
            {tr('Позже')}
          </Button>
          <Button size="small" onClick={() => void window.api.updateConfig({ system: { updates: { skipped: st.latest } } })}>
            {tr('Пропустить версию')}
          </Button>
        </Box>
      </Box>
    </Paper>
  )
}

function Notify({ cfg, dark }: { cfg: AppConfig; dark: boolean }) {
  const [upd, setUpd] = useState<UpdateState | null>(null)
  useEffect(() => {
    void window.api.getUpdateState().then(setUpd)
    return window.api.onUpdateState(setUpd)
  }, [])
  const showUpd = !!upd && upd.newer && !upd.dismissed && upd.latest !== cfg.system.updates.skipped
  const [cards, setCards] = useState<NotifyCard[]>([])
  const [root, setRoot] = useState<HTMLDivElement | null>(null)
  useAutoSize(root)
  useEffect(() => {
    // Карточки могли прийти до загрузки окна — забираем текущие
    void window.api.getNotifyCards().then(setCards)
    return window.api.onNotifyCards(setCards)
  }, [])
  return (
    <Box ref={setRoot} sx={{ p: `${MARGIN}px`, display: 'flex', flexDirection: 'column', gap: 1, alignItems: 'flex-end', fontFamily: fontStack(cfg.fonts.family) }}>
      {cards.length > 1 && (
        <Button size="small" variant="contained" color="inherit" disableElevation onClick={() => window.api.notifyAction('', 'dismissAll')} sx={{ borderRadius: 5 }}>
          {tr('Закрыть все')}
        </Button>
      )}
      {cards.map((c) => (
        <Card key={c.id} card={c} cfg={cfg} dark={dark} />
      ))}
      {showUpd && upd && <UpdateCard st={upd} dark={dark} />}
    </Box>
  )
}

function App() {
  const { cfg, theme, dark } = usePageTheme()
  return <PageShell theme={theme} transparent>{cfg && <Notify cfg={cfg} dark={dark} />}</PageShell>
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>
)
