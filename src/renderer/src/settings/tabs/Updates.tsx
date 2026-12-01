// Проверка новой версии (только уведомление) и ссылка на проект на GitHub.
import { useEffect, useState } from 'react'
import Box from '@mui/material/Box'
import Button from '@mui/material/Button'
import Typography from '@mui/material/Typography'
import { useTheme } from '@mui/material/styles'
import GitHubIcon from '@mui/icons-material/GitHub'
import OpenInNewRounded from '@mui/icons-material/OpenInNewRounded'
import RefreshRounded from '@mui/icons-material/RefreshRounded'
import SystemUpdateAltRounded from '@mui/icons-material/SystemUpdateAltRounded'
import type { AppConfig, ConfigPatch, UpdateState } from '@shared/config'
import { locale, tr } from '@shared/i18n'
import { Section, SwitchRow } from '../ui'

export const REPO_URL = 'https://github.com/DmitryGrigorov/windows_time_widget'

export function useUpdateState(): UpdateState | null {
  const [st, setSt] = useState<UpdateState | null>(null)
  useEffect(() => {
    void window.api.getUpdateState().then(setSt)
    return window.api.onUpdateState(setSt)
  }, [])
  return st
}

function statusText(st: UpdateState | null, skipped: string): string {
  if (!st) return ''
  if (st.checking) return tr('Проверяю…')
  if (st.error && !st.latest) return tr('Не удалось проверить: {e}', { e: st.error })
  if (!st.latest) return tr('Ещё не проверялось')
  if (st.newer) return st.latest === skipped ? tr('Доступна версия {v} (пропущена)', { v: st.latest }) : tr('Доступна версия {v}', { v: st.latest })
  return tr('Установлена последняя версия')
}

export function UpdatesSection({ cfg, update }: { cfg: AppConfig; update: (p: ConfigPatch) => void }) {
  const t = useTheme()
  const st = useUpdateState()
  const u = cfg.system.updates
  const when = st?.checkedAt ? new Intl.DateTimeFormat(locale(), { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }).format(st.checkedAt) : ''
  return (
    <Section
      icon={<SystemUpdateAltRounded />}
      title={tr('Обновления')}
      subtitle={tr('Приложение только сообщает о новой версии на GitHub: само ничего не скачивает и не устанавливает. Обращается лишь к api.github.com')}
    >
      <SwitchRow label={tr('Проверять новые версии')} hint={tr('Через минуту после запуска и затем раз в 6 часов')} checked={u.check} onChange={(v) => update({ system: { updates: { check: v } } })} />
      <Box sx={{ display: 'flex', gap: 1, flexWrap: 'wrap', alignItems: 'center' }}>
        <Button variant="outlined" startIcon={<RefreshRounded />} disabled={!!st?.checking} onClick={() => void window.api.checkUpdate()}>
          {tr('Проверить сейчас')}
        </Button>
        {st?.newer && (
          <Button variant="contained" disableElevation startIcon={<OpenInNewRounded />} onClick={() => window.api.updateAction('open')}>
            {tr('Открыть страницу релиза')}
          </Button>
        )}
        {st?.newer && st.latest === u.skipped && <Button onClick={() => update({ system: { updates: { skipped: '' } } })}>{tr('Снова напоминать')}</Button>}
        <Button startIcon={<GitHubIcon />} onClick={() => window.api.openExternal(REPO_URL)}>
          {tr('Проект на GitHub')}
        </Button>
      </Box>
      <Typography variant="body2" sx={{ color: t.m3.onSurfaceVariant }}>
        {tr('У вас версия {v}', { v: st?.current ?? '…' })}
        {statusText(st, u.skipped) && ` · ${statusText(st, u.skipped)}`}
        {when && ` · ${tr('проверено {t}', { t: when })}`}
      </Typography>
    </Section>
  )
}

/** Подвал главной страницы: версия, ссылка на GitHub и — если есть — новая версия */
export function AboutFooter({ cfg }: { cfg: AppConfig }) {
  const t = useTheme()
  const st = useUpdateState()
  const offer = !!st && st.newer && st.latest !== cfg.system.updates.skipped
  return (
    <Box sx={{ display: 'flex', alignItems: 'center', gap: 1, flexWrap: 'wrap', px: 0.5, color: t.m3.onSurfaceVariant }}>
      <Typography variant="body2" sx={{ flex: 1, minWidth: 160 }}>
        World Clock Widget {st?.current ?? ''}
      </Typography>
      {offer && (
        <Button size="small" variant="contained" disableElevation startIcon={<SystemUpdateAltRounded />} onClick={() => window.api.updateAction('open')}>
          {tr('Доступна версия {v}', { v: st!.latest })}
        </Button>
      )}
      <Button size="small" startIcon={<GitHubIcon />} onClick={() => window.api.openExternal(REPO_URL)} title={REPO_URL}>
        {tr('Проект на GitHub')}
      </Button>
    </Box>
  )
}
