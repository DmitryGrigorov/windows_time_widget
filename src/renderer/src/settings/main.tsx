import { StrictMode, useEffect, useMemo, useRef, useState } from 'react'
import { createRoot } from 'react-dom/client'
import Box from '@mui/material/Box'
import CssBaseline from '@mui/material/CssBaseline'
import Tab from '@mui/material/Tab'
import Tabs from '@mui/material/Tabs'
import { useTheme } from '@mui/material/styles'
import ToggleButton from '@mui/material/ToggleButton'
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup'
import Typography from '@mui/material/Typography'
import { ThemeProvider } from '@mui/material/styles'
import FontDownloadRounded from '@mui/icons-material/FontDownloadRounded'
import PaletteRounded from '@mui/icons-material/PaletteRounded'
import PublicRounded from '@mui/icons-material/PublicRounded'
import TuneRounded from '@mui/icons-material/TuneRounded'
import PictureInPictureAltRounded from '@mui/icons-material/PictureInPictureAltRounded'
import '../lib/fonts'
import { applyColorScheme, buildMuiTheme } from '../lib/theme'
import { resolveDark, useOptimisticConfig, useSystemDark } from '../lib/useConfig'
import { ClocksTab } from './tabs/ClocksTab'
import { FontsTab } from './tabs/FontsTab'
import { SystemTab } from './tabs/SystemTab'
import { ThemeTab } from './tabs/ThemeTab'
import { TopTab } from './tabs/TopTab'
import { CalendarTab } from './tabs/CalendarTab'
import { NotifyTab } from './tabs/NotifyTab'
import { PomodoroTab } from './tabs/PomodoroTab'
import TimerRounded from '@mui/icons-material/TimerRounded'
import DisplaySettingsRounded from '@mui/icons-material/DisplaySettingsRounded'
import { LookTab } from './tabs/LookTab'
import EventRounded from '@mui/icons-material/EventRounded'
import NotificationsRounded from '@mui/icons-material/NotificationsRounded'
import { setLang, tr } from '@shared/i18n'
import IconButton from '@mui/material/IconButton'
import MenuOpenRounded from '@mui/icons-material/MenuOpenRounded'
import MenuRounded from '@mui/icons-material/MenuRounded'
import { resetKeepingData } from '@shared/config'
import HomeRounded from '@mui/icons-material/HomeRounded'
import UnfoldMoreRounded from '@mui/icons-material/UnfoldMoreRounded'
import UnfoldLessRounded from '@mui/icons-material/UnfoldLessRounded'
import { HomeTab } from './tabs/HomeTab'
import { useUpdateState } from './tabs/Updates'
import { HintsContext, SectionsSignal } from './ui'
import HelpOutlineRounded from '@mui/icons-material/HelpOutlineRounded'
import { setMainZone } from '../lib/time'

// Номера вкладок используются в main (openSettings(4), LOOK_TAB…) — новые добавлять только в конец
const TABS = [
  { label: 'Часы', icon: <PublicRounded />, title: 'Часовые пояса и города', hint: 'Города, формат времени' },
  { label: 'Тема', icon: <PaletteRounded />, title: 'Тема и прозрачность', hint: 'Цвета, прозрачность, стекло' },
  { label: 'Шрифты', icon: <FontDownloadRounded />, title: 'Шрифты и компоновка', hint: 'Шрифт, размеры, отступы' },
  { label: 'Система', icon: <TuneRounded />, title: 'Система', hint: 'Автозапуск, горячие клавиши' },
  { label: 'Мини-бейдж', icon: <PictureInPictureAltRounded />, title: 'Мини-бейдж поверх окон', hint: 'Капсула поверх окон' },
  { label: 'Календарь', icon: <EventRounded />, title: 'Календарь и синхронизация', hint: 'Google, Яндекс, Outlook, iCloud' },
  { label: 'Уведомления', icon: <NotificationsRounded />, title: 'Уведомления и встречи', hint: 'Напоминания о встречах' },
  { label: 'Pomodoro', icon: <TimerRounded />, title: 'Pomodoro и фокус', hint: 'Таймер фокуса и статистика' },
  { label: 'Вид', icon: <DisplaySettingsRounded />, title: 'Рабочий стол и поверх приложений', hint: 'Свой вид для двух состояний' },
  { label: 'Главная', icon: <HomeRounded />, title: 'Быстрая настройка', hint: '' }
]
/** Главная — последняя по номеру, но первая в списке слева */
const HOME = TABS.length - 1
/** Меню слева — три группы (номера вкладок из TABS); порядок в списке не связан с номерами */
const GROUPS: { title: string; tabs: number[] }[] = [
  { title: 'Главное', tabs: [HOME, 3] },
  { title: 'Функции', tabs: [7, 5, 6, 0] },
  { title: 'Внешность', tabs: [8, 1, 2, 4] }
]
const ORDER = GROUPS.flatMap((g) => g.tabs)

/** Заголовок группы в меню вкладок (в свёрнутом меню — тонкая черта). Лишние свойства от Tabs игнорирует */
function GroupLabel({ text, open, first }: { text: string; open: boolean; first: boolean }) {
  const t = useTheme()
  return open ? (
    <Box data-tab-group={text} sx={{ px: 2.5, pt: first ? 0.5 : 1.75, pb: 0.5, fontSize: 11, fontWeight: 700, letterSpacing: 0.9, textTransform: 'uppercase', color: t.m3.onSurfaceVariant, opacity: 0.8, whiteSpace: 'nowrap' }}>
      {text}
    </Box>
  ) : first ? null : (
    <Box data-tab-group={text} title={text} sx={{ mx: 2, my: 0.75, borderTop: `1px solid ${t.m3.outlineVariant}` }} />
  )
}

function SettingsApp() {
  const [cfg, update, replace] = useOptimisticConfig()
  const systemDark = useSystemDark()
  // Вкладку можно открыть сразу: settings.html#tab=4 или событием из main; без номера — «Главная»
  const [tab, setTab] = useState(() => {
    const raw = new URLSearchParams(location.hash.slice(1)).get('tab')
    const n = raw === null ? HOME : Number(raw)
    return Number.isInteger(n) && n >= 0 && n < TABS.length ? n : HOME
  })
  useEffect(() => window.api.onGotoTab(setTab), [])
  const [signal, setSignal] = useState({ n: 0, open: false })
  const upd = useUpdateState()
  const [hints, setHints] = useState(() => localStorage.getItem('wcw.hints') === '1')
  const toggleHints = () =>
    setHints((v) => {
      localStorage.setItem('wcw.hints', v ? '0' : '1')
      return !v
    })
  const [railOpen, setRailOpen] = useState(() => localStorage.getItem('wcw.rail') !== '0')
  const toggleRail = () =>
    setRailOpen((v) => {
      localStorage.setItem('wcw.rail', v ? '0' : '1')
      return !v
    })
  /** Сброс настроек: вид и поведение — по умолчанию; города, календари, чек-лист, язык, горячие клавиши и автозапуск остаются */
  const resetAll = () => {
    if (!cfg) return
    replace(resetKeepingData(cfg))
    window.api.resetPosition()
  }
  const scrollRef = useRef<HTMLDivElement>(null)
  useEffect(() => scrollRef.current?.scrollTo({ top: 0 }), [tab])
  const dark = cfg ? resolveDark(cfg.theme.mode, systemDark) : systemDark
  const seed = cfg?.theme.seedColor ?? '#3F51B5'
  const theme = useMemo(() => buildMuiTheme(seed, dark), [seed, dark])
  useEffect(() => applyColorScheme(dark), [dark])
  // Язык задаётся до отрисовки вкладок: tr() во всех дочерних компонентах читает его
  if (cfg) setLang(cfg.language)
  if (cfg) setMainZone(cfg.local.timeZone)
  useEffect(() => {
    document.title = tr('Мировое время — Настройки')
  })

  return (
    <ThemeProvider theme={theme}>
      <CssBaseline />
      <Box sx={{ display: 'flex', height: '100vh', bgcolor: theme.m3.surface, color: theme.m3.onSurface }}>
        {/* Меню вкладок: развёрнуто — значок и подпись справа от него; свёрнуто — только значки (подпись во всплывающей подсказке) */}
        <Box sx={{ width: railOpen ? 216 : 64, flexShrink: 0, display: 'flex', flexDirection: 'column', alignItems: 'stretch', pt: 1, gap: 0.5, bgcolor: theme.m3.surfaceContainer, minHeight: 0, transition: 'width .18s ease', overflow: 'hidden' }}>
          <Box sx={{ display: 'flex', justifyContent: railOpen ? 'flex-end' : 'center', px: 1 }}>
            <IconButton size="small" onClick={toggleRail} title={railOpen ? tr('Свернуть меню') : tr('Развернуть меню')} aria-label={railOpen ? tr('Свернуть меню') : tr('Развернуть меню')} sx={{ color: theme.m3.onSurfaceVariant }}>
              {railOpen ? <MenuOpenRounded /> : <MenuRounded />}
            </IconButton>
          </Box>
          <Tabs
            orientation="vertical"
            variant="scrollable"
            scrollButtons={false}
            value={tab}
            onChange={(_, v) => setTab(v)}
            TabIndicatorProps={{ style: { display: 'none' } }}
            sx={{ width: '100%', flex: 1, minHeight: 0 }}
          >
            {GROUPS.flatMap((g, gi) => [
              <GroupLabel key={g.title} text={tr(g.title)} open={railOpen} first={gi === 0} />,
              ...g.tabs.map((i) => ({ t: TABS[i], i })).map(({ t, i }) => (
              <Tab
                key={t.label}
                value={i}
                data-tab={i}
                icon={t.icon}
                iconPosition="start"
                title={railOpen ? undefined : tr(t.label)}
                aria-label={tr(t.label)}
                label={railOpen ? tr(t.label) : undefined}
                sx={{
                  minWidth: 0,
                  minHeight: 44,
                  mx: 1,
                  my: 0.25,
                  px: railOpen ? 1.5 : 0,
                  py: 0.5,
                  gap: 1.5,
                  justifyContent: railOpen ? 'flex-start' : 'center',
                  borderRadius: 999,
                  fontSize: 14,
                  textTransform: 'none',
                  whiteSpace: 'nowrap',
                  textAlign: 'left',
                  color: theme.m3.onSurfaceVariant,
                  transition: 'background-color .15s',
                  '& .MuiTab-iconWrapper, & svg': { m: 0 },
                  '&:hover': { bgcolor: theme.m3.surfaceContainerHigh },
                  '&.Mui-selected': { color: theme.m3.onSecondaryContainer, bgcolor: theme.m3.secondaryContainer, fontWeight: 700 }
                }}
              />
              ))
            ])}
          </Tabs>
          {/* Переключатель языка интерфейса */}
          <ToggleButtonGroup
            exclusive
            size="small"
            orientation={railOpen ? 'horizontal' : 'vertical'}
            value={cfg?.language ?? 'ru'}
            onChange={(_, v) => v && update({ language: v })}
            sx={{ alignSelf: 'center' }}
            title={tr('Язык интерфейса')}
          >
            <ToggleButton value="ru" sx={{ px: 1, py: 0.5, fontWeight: 700, fontSize: 12 }}>
              RU
            </ToggleButton>
            <ToggleButton value="en" sx={{ px: 1, py: 0.5, fontWeight: 700, fontSize: 12 }}>
              EN
            </ToggleButton>
          </ToggleButtonGroup>
          {/* Версия приложения: видна на любой вкладке; клик — раздел «Обновления» */}
          <Box
            component="button"
            onClick={() => setTab(3)}
            title={upd?.newer ? tr('Доступна версия {v}', { v: upd.latest }) : tr('Версия приложения — открыть «Обновления»')}
            sx={{
              all: 'unset',
              cursor: 'pointer',
              alignSelf: 'center',
              mb: 1,
              px: 1,
              py: 0.25,
              borderRadius: 999,
              fontSize: 12,
              fontVariantNumeric: 'tabular-nums',
              whiteSpace: 'nowrap',
              color: upd?.newer ? theme.m3.onPrimaryContainer : theme.m3.onSurfaceVariant,
              bgcolor: upd?.newer ? theme.m3.primaryContainer : 'transparent',
              '&:hover': { bgcolor: theme.m3.surfaceContainerHigh },
              '&:focus-visible': { outline: `2px solid ${theme.m3.primary}`, outlineOffset: 2 }
            }}
          >
            {railOpen ? tr('Версия {v}', { v: upd?.current ?? '…' }) : `v${upd?.current ?? ''}`}
          </Box>
        </Box>

        <Box ref={scrollRef} sx={{ flex: 1, overflowY: 'auto' }}>
          <Box sx={{ maxWidth: 880, mx: 'auto', px: { xs: 2, md: 4 }, py: 3, display: 'flex', flexDirection: 'column', gap: 1.5 }}>
            <Box sx={{ display: 'flex', alignItems: 'center', gap: 1, mb: 0.5 }}>
              <Typography variant="h5" sx={{ fontWeight: 500, flex: 1, minWidth: 0 }}>
                {tr(TABS[tab].title)}
              </Typography>
              {tab !== HOME && (
                // Две кнопки-значка (подпись — в подсказке): не переносятся на новую строку в узком окне
                <Box sx={{ display: 'flex', flexShrink: 0, gap: 0.25, p: 0.25, borderRadius: 999, bgcolor: theme.m3.surfaceContainer }}>
                  <IconButton
                    size="small"
                    title={hints ? tr('Скрыть пояснения') : tr('Показать пояснения к настройкам')}
                    aria-label={tr('Пояснения к настройкам')}
                    aria-pressed={hints}
                    onClick={toggleHints}
                    sx={{ color: hints ? theme.m3.primary : undefined }}
                  >
                    <HelpOutlineRounded fontSize="small" />
                  </IconButton>
                  <IconButton size="small" title={tr('Развернуть все')} aria-label={tr('Развернуть все')} onClick={() => setSignal((s) => ({ n: s.n + 1, open: true }))}>
                    <UnfoldMoreRounded fontSize="small" />
                  </IconButton>
                  <IconButton size="small" title={tr('Свернуть все')} aria-label={tr('Свернуть все')} onClick={() => setSignal((s) => ({ n: s.n + 1, open: false }))}>
                    <UnfoldLessRounded fontSize="small" />
                  </IconButton>
                </Box>
              )}
            </Box>
            <HintsContext.Provider value={hints}>
            <SectionsSignal.Provider value={signal}>
            {!cfg ? null : tab === HOME ? (
              <HomeTab cfg={cfg} update={update} onGoto={setTab} onResetAll={resetAll} tabs={ORDER.filter((i) => i !== HOME).map((index) => ({ index, label: tr(TABS[index].label), hint: TABS[index].hint ? tr(TABS[index].hint) : '', icon: TABS[index].icon }))} />
            ) : tab === 0 ? (
              <ClocksTab cfg={cfg} update={update} />
            ) : tab === 1 ? (
              <ThemeTab cfg={cfg} update={update} />
            ) : tab === 2 ? (
              <FontsTab cfg={cfg} update={update} />
            ) : tab === 3 ? (
              <SystemTab cfg={cfg} update={update} replace={replace} />
            ) : (
              tab === 4 ? <TopTab cfg={cfg} update={update} /> : tab === 5 ? <CalendarTab cfg={cfg} update={update} /> : tab === 6 ? <NotifyTab cfg={cfg} update={update} /> : tab === 7 ? <PomodoroTab cfg={cfg} update={update} /> : <LookTab cfg={cfg} update={update} />
            )}
            </SectionsSignal.Provider>
            </HintsContext.Provider>
          </Box>
        </Box>
      </Box>
    </ThemeProvider>
  )
}

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <SettingsApp />
  </StrictMode>
)
