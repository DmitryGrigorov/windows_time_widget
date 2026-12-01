// Подключение внешних календарей: Google, Outlook / Microsoft 365, Яндекс, iCloud или любая ссылка .ics.
// Google и Outlook — секретная ссылка .ics (OAuth требует зарегистрированного ключа приложения).
// Яндекс и iCloud — ещё и CalDAV по паролю приложения: календарь не нужно делать публичным.
import { useState } from 'react'
import Alert from '@mui/material/Alert'
import Box from '@mui/material/Box'
import Button from '@mui/material/Button'
import Checkbox from '@mui/material/Checkbox'
import Chip from '@mui/material/Chip'
import TextField from '@mui/material/TextField'
import ToggleButton from '@mui/material/ToggleButton'
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup'
import Typography from '@mui/material/Typography'
import { useTheme } from '@mui/material/styles'
import AddLinkRounded from '@mui/icons-material/AddLinkRounded'
import OpenInNewRounded from '@mui/icons-material/OpenInNewRounded'
import SearchRounded from '@mui/icons-material/SearchRounded'
import type { CalendarProvider, CalendarSource } from '@shared/config'
import { tr } from '@shared/i18n'

export const SOURCE_COLORS = ['#0B8043', '#D50000', '#F4511E', '#F6BF26', '#039BE5', '#3F51B5', '#8E24AA', '#616161']

interface ProviderInfo {
  title: string
  color: string
  /** Где взять ссылку .ics */
  icsSteps: string
  icsLink: { label: string; url: string }
  /** Ожидаемый адрес ссылки (только предупреждение) */
  icsHost?: RegExp
  /** CalDAV: сервер, где создать пароль приложения, инструкция */
  caldav?: { server: string; steps: string; link: { label: string; url: string } }
}

function providers(): Record<CalendarProvider, ProviderInfo> {
  return {
    google: {
      title: 'Google Calendar',
      color: '#039BE5',
      icsSteps: tr('Откройте настройки Google Календаря → слева выберите нужный календарь → «Интеграция календаря» → скопируйте «Секретный адрес в формате iCal».'),
      icsLink: { label: tr('Настройки Google Календаря'), url: 'https://calendar.google.com/calendar/r/settings' },
      icsHost: /calendar\.google\.com/i
    },
    outlook: {
      title: 'Outlook / Microsoft 365',
      color: '#0078D4',
      icsSteps: tr('Outlook в браузере → Параметры → Календарь → «Общие календари» → «Опубликовать календарь»: выберите календарь и «Может просматривать все сведения» → «Опубликовать» → скопируйте ссылку ICS. Рабочий Microsoft 365 — то же на outlook.office.com.'),
      icsLink: { label: tr('Общие календари Outlook'), url: 'https://outlook.live.com/calendar/0/options/calendar/SharedCalendars' },
      icsHost: /outlook\.(live|office|office365)\.com/i
    },
    yandex: {
      title: tr('Яндекс Календарь'),
      color: '#FC3F1D',
      icsSteps: tr('Яндекс Календарь → наведите на календарь слева → ⚙ «Настроить» → «Экспорт» → скопируйте ссылку в формате iCal.'),
      icsLink: { label: tr('Открыть Яндекс Календарь'), url: 'https://calendar.yandex.ru/' },
      icsHost: /calendar\.yandex\./i,
      caldav: {
        server: 'https://caldav.yandex.ru',
        steps: tr('Создайте пароль приложения: Яндекс ID → «Безопасность» → «Пароли приложений» → «Календарь CalDAV». Логин — ваш адрес Яндекс Почты.'),
        link: { label: tr('Пароли приложений Яндекса'), url: 'https://id.yandex.ru/security/app-passwords' }
      }
    },
    icloud: {
      title: 'iCloud',
      color: '#8E8E93',
      icsSteps: tr('iCloud.com → Календарь → ⋯ у календаря → «Публичный календарь» → скопируйте ссылку webcal://. Публичная ссылка открывает календарь всем, у кого она есть — лучше вход по паролю приложения.'),
      icsLink: { label: tr('Открыть iCloud Календарь'), url: 'https://www.icloud.com/calendar/' },
      icsHost: /icloud\.com/i,
      caldav: {
        server: 'https://caldav.icloud.com',
        steps: tr('Создайте пароль приложения: account.apple.com → «Вход и безопасность» → «Пароли приложений». Логин — ваш Apple ID (e-mail). Нужна двухфакторная аутентификация.'),
        link: { label: tr('Пароли приложений Apple'), url: 'https://account.apple.com/account/manage' }
      }
    },
    other: {
      title: tr('Другая ссылка .ics'),
      color: '#616161',
      icsSteps: tr('Любой календарь с публичной или секретной ссылкой .ics / webcal:// — праздники, расписания, спортивные календари.'),
      icsLink: { label: '', url: '' }
    }
  }
}

const hostOf = (url: string) => {
  try {
    return new URL(url.trim().replace(/^webcals?/i, 'https')).hostname.replace(/^www\./, '')
  } catch {
    return ''
  }
}

export function CalendarConnect({ sources, setSources }: { sources: CalendarSource[]; setSources: (s: CalendarSource[]) => void }) {
  const t = useTheme()
  const all = providers()
  const [provider, setProvider] = useState<CalendarProvider | null>(null)
  const [method, setMethod] = useState<'caldav' | 'ics'>('caldav')
  const [url, setUrl] = useState('')
  const [name, setName] = useState('')
  const [login, setLogin] = useState('')
  const [password, setPassword] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const [found, setFound] = useState<{ calendars: { url: string; name: string; color: string }[]; secret: string } | null>(null)
  const [picked, setPicked] = useState<Set<string>>(new Set())
  const [added, setAdded] = useState('')

  const info = provider ? all[provider] : null
  const useCaldav = !!info?.caldav && method === 'caldav'
  const validUrl = /^(https?|webcals?):\/\/\S+$/i.test(url.trim())
  const hostWarning = !!info?.icsHost && validUrl && !info.icsHost.test(url)
  const nextColor = (i = 0) => SOURCE_COLORS[(sources.length + i) % SOURCE_COLORS.length]

  const choose = (p: CalendarProvider) => {
    setProvider(p === provider ? null : p)
    setMethod(all[p].caldav ? 'caldav' : 'ics')
    setError('')
    setFound(null)
    setAdded('')
  }

  const addIcs = () => {
    if (!validUrl || !provider) return
    const title = name.trim() || (provider === 'other' ? hostOf(url) || tr('Календарь') : all[provider].title)
    setSources([...sources, { id: `s-${Date.now().toString(36)}`, name: title, url: url.trim(), color: provider === 'other' ? nextColor() : all[provider].color, enabled: true, provider }])
    setUrl('')
    setName('')
    setAdded(tr('Подключено: {n}', { n: title }))
  }

  const discover = async () => {
    if (!info?.caldav || !login.trim() || !password) return
    setBusy(true)
    setError('')
    setFound(null)
    const res = await window.api.caldavDiscover(info.caldav.server, login.trim(), password)
    setBusy(false)
    if (!res.ok) return setError(res.error || tr('Не удалось подключиться'))
    if (!res.calendars.length) return setError(tr('Календари не найдены'))
    // Пароль дальше не нужен: в настройки попадает только зашифрованная копия
    setPassword('')
    setFound({ calendars: res.calendars, secret: res.secret })
    setPicked(new Set(res.calendars.map((c) => c.url)))
  }

  const addCaldav = () => {
    if (!found || !provider) return
    const have = new Set(sources.map((s) => s.url))
    const chosen = found.calendars.filter((c) => picked.has(c.url) && !have.has(c.url))
    setSources([
      ...sources,
      ...chosen.map<CalendarSource>((c, i) => ({
        id: `s-${Date.now().toString(36)}-${i}`,
        name: c.name || all[provider].title,
        url: c.url,
        color: c.color || nextColor(i),
        enabled: true,
        provider,
        caldav: { user: login.trim(), secret: found.secret }
      }))
    ])
    setAdded(tr('Подключено календарей: {n}', { n: chosen.length }))
    setFound(null)
  }

  const linkBtn = (l: { label: string; url: string }) =>
    l.url ? (
      <Button size="small" variant="outlined" startIcon={<OpenInNewRounded />} onClick={() => window.api.openExternal(l.url)}>
        {l.label}
      </Button>
    ) : null

  return (
    <Box sx={{ display: 'flex', flexDirection: 'column', gap: 1.25 }}>
      <Typography variant="body2" sx={{ fontWeight: 600 }}>
        {tr('Подключить календарь')}
      </Typography>
      <Box sx={{ display: 'flex', gap: 1, flexWrap: 'wrap' }}>
        {(Object.keys(all) as CalendarProvider[]).map((p) => (
          <Chip
            key={p}
            label={all[p].title}
            onClick={() => choose(p)}
            variant={provider === p ? 'filled' : 'outlined'}
            color={provider === p ? 'primary' : 'default'}
            icon={<Box component="span" sx={{ width: 10, height: 10, borderRadius: '50%', bgcolor: all[p].color, ml: '8px !important' }} />}
            sx={{ fontWeight: 600 }}
          />
        ))}
      </Box>

      {info && provider && (
        <Box sx={{ p: 2, borderRadius: 4, border: `1px solid ${t.m3.outlineVariant}`, bgcolor: t.m3.surfaceContainer, display: 'flex', flexDirection: 'column', gap: 1.5 }}>
          {info.caldav && (
            <ToggleButtonGroup exclusive size="small" value={method} onChange={(_, v) => v && setMethod(v)}>
              <ToggleButton value="caldav" sx={{ px: 2 }}>
                {tr('Логин и пароль приложения (CalDAV)')}
              </ToggleButton>
              <ToggleButton value="ics" sx={{ px: 2 }}>
                {tr('Ссылка .ics')}
              </ToggleButton>
            </ToggleButtonGroup>
          )}

          <Typography variant="body2" sx={{ color: t.m3.onSurfaceVariant }}>
            {useCaldav ? info.caldav!.steps : info.icsSteps}
          </Typography>
          <Box sx={{ display: 'flex', gap: 1, flexWrap: 'wrap' }}>{linkBtn(useCaldav ? info.caldav!.link : info.icsLink)}</Box>

          {useCaldav ? (
            <>
              <Box sx={{ display: 'flex', gap: 1, alignItems: 'flex-start', flexWrap: 'wrap' }}>
                <TextField size="small" label={tr('Логин (e-mail)')} value={login} onChange={(e) => setLogin(e.target.value)} autoComplete="off" sx={{ flex: 1, minWidth: 200 }} />
                <TextField
                  size="small"
                  type="password"
                  label={tr('Пароль приложения')}
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  onKeyDown={(e) => e.key === 'Enter' && void discover()}
                  autoComplete="new-password"
                  sx={{ flex: 1, minWidth: 200 }}
                />
                <Button variant="contained" disableElevation startIcon={<SearchRounded />} onClick={() => void discover()} disabled={busy || !login.trim() || !password} sx={{ height: 40 }}>
                  {busy ? tr('Подключение…') : tr('Найти календари')}
                </Button>
              </Box>
              <Typography variant="caption" sx={{ color: t.m3.onSurfaceVariant }}>
                {tr('Пароль приложения хранится только зашифрованным средствами Windows (DPAPI) и уходит лишь на {s}. Основной пароль аккаунта не подойдёт.', { s: hostOf(info.caldav!.server) })}
              </Typography>
              {found && (
                <Box sx={{ display: 'flex', flexDirection: 'column' }}>
                  {found.calendars.map((c) => {
                    const exists = sources.some((s) => s.url === c.url)
                    return (
                      <Box key={c.url} component="label" sx={{ display: 'flex', alignItems: 'center', gap: 1, cursor: exists ? 'default' : 'pointer', opacity: exists ? 0.6 : 1 }}>
                        <Checkbox
                          size="small"
                          disabled={exists}
                          checked={exists || picked.has(c.url)}
                          onChange={(_, v) => setPicked((s) => {
                            const n = new Set(s)
                            if (v) n.add(c.url)
                            else n.delete(c.url)
                            return n
                          })}
                        />
                        <Box sx={{ width: 10, height: 10, borderRadius: '50%', bgcolor: c.color || t.m3.outline }} />
                        <Typography variant="body2">{c.name}</Typography>
                        {exists && <Chip size="small" variant="outlined" label={tr('уже подключён')} />}
                      </Box>
                    )
                  })}
                  <Box sx={{ mt: 1 }}>
                    <Button variant="contained" disableElevation startIcon={<AddLinkRounded />} onClick={addCaldav} disabled={!found.calendars.some((c) => picked.has(c.url) && !sources.some((s) => s.url === c.url))}>
                      {tr('Подключить выбранные')}
                    </Button>
                  </Box>
                </Box>
              )}
            </>
          ) : (
            <>
              <Box sx={{ display: 'flex', gap: 1, alignItems: 'flex-start', flexWrap: 'wrap' }}>
                <TextField
                  size="small"
                  label={tr('Ссылка на календарь (.ics / webcal)')}
                  value={url}
                  onChange={(e) => setUrl(e.target.value)}
                  onKeyDown={(e) => e.key === 'Enter' && addIcs()}
                  error={!!url && !validUrl}
                  sx={{ flex: 2, minWidth: 260 }}
                />
                <TextField size="small" label={tr('Название')} placeholder={provider === 'other' ? '' : info.title} value={name} onChange={(e) => setName(e.target.value)} sx={{ flex: 1, minWidth: 140 }} />
                <Button variant="contained" disableElevation startIcon={<AddLinkRounded />} onClick={addIcs} disabled={!validUrl} sx={{ height: 40 }}>
                  {tr('Подключить')}
                </Button>
              </Box>
              {hostWarning && (
                <Alert severity="warning" sx={{ borderRadius: 3 }}>
                  {tr('Ссылка не похожа на адрес {p} — проверьте, что скопировали ссылку .ics, а не адрес страницы.', { p: info.title })}
                </Alert>
              )}
            </>
          )}
          {error && (
            <Alert severity="error" sx={{ borderRadius: 3 }}>
              {error}
            </Alert>
          )}
          {added && (
            <Alert severity="success" onClose={() => setAdded('')} sx={{ borderRadius: 3 }}>
              {added}
            </Alert>
          )}
        </Box>
      )}

      <Typography variant="caption" sx={{ color: t.m3.onSurfaceVariant }}>
        {tr('Внешние календари подключаются только для чтения. Вход через аккаунт Google или Microsoft (OAuth) не поддерживается — для него нужен зарегистрированный ключ приложения; секретная ссылка .ics работает без пароля.')}
      </Typography>
    </Box>
  )
}
