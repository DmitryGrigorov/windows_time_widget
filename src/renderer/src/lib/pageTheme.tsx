import { useEffect, useMemo, type ReactNode } from 'react'
import CssBaseline from '@mui/material/CssBaseline'
import { ThemeProvider, type Theme } from '@mui/material/styles'
import type { AppConfig } from '@shared/config'
import { setLang } from '@shared/i18n'
import { applyColorScheme, buildMuiTheme } from './theme'
import { resolveDark, useConfig, useSystemDark } from './useConfig'
import { setMainZone } from './time'

/** Общая обвязка служебных окон: конфиг, язык, тема Material You */
export function usePageTheme(): { cfg: AppConfig | null; theme: Theme; dark: boolean } {
  const [cfg] = useConfig()
  const systemDark = useSystemDark()
  const dark = cfg ? resolveDark(cfg.theme.mode, systemDark) : systemDark
  const seed = cfg?.theme.seedColor ?? '#3F51B5'
  const theme = useMemo(() => buildMuiTheme(seed, dark), [seed, dark])
  if (cfg) setLang(cfg.language)
  if (cfg) setMainZone(cfg.local.timeZone)
  return { cfg, theme, dark }
}

export function PageShell({ theme, transparent = false, children }: { theme: Theme; transparent?: boolean; children: ReactNode }) {
  useEffect(() => {
    if (!transparent) return
    const style = document.createElement('style')
    style.textContent = 'html, body { background: transparent !important; margin: 0; overflow: hidden; } #root { display: inline-block; }'
    document.head.appendChild(style)
    return () => style.remove()
  }, [transparent])
  const dark = theme.palette.mode === 'dark'
  useEffect(() => applyColorScheme(dark, transparent), [dark, transparent])
  return (
    <ThemeProvider theme={theme}>
      {!transparent && <CssBaseline />}
      {children}
    </ThemeProvider>
  )
}

/** Сообщает main размер содержимого (окна без рамки подгоняются под него) */
export function useAutoSize(el: HTMLElement | null): void {
  useEffect(() => {
    if (!el) return
    const send = () => {
      const r = el.getBoundingClientRect()
      window.api.resizeWidget(r.width, r.height)
    }
    const ro = new ResizeObserver(send)
    ro.observe(el)
    send()
    return () => ro.disconnect()
  }, [el])
}
