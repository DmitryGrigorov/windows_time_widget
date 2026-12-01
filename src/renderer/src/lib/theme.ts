import { createTheme, Theme } from '@mui/material/styles'
import { argbFromHex, hexFromArgb, Hct, SchemeTonalSpot } from '@material/material-color-utilities'

/** Роли цветов Material 3, сгенерированные из одного исходного цвета */
export interface M3Colors {
  primary: string
  onPrimary: string
  primaryContainer: string
  onPrimaryContainer: string
  secondary: string
  secondaryContainer: string
  onSecondaryContainer: string
  tertiary: string
  tertiaryContainer: string
  onTertiaryContainer: string
  surface: string
  surfaceDim: string
  surfaceContainerLow: string
  surfaceContainer: string
  surfaceContainerHigh: string
  surfaceContainerHighest: string
  onSurface: string
  onSurfaceVariant: string
  outline: string
  outlineVariant: string
  error: string
  inverseSurface: string
  shadow: string
}

const cache = new Map<string, M3Colors>()

export function m3Colors(seed: string, dark: boolean): M3Colors {
  const key = `${seed}-${dark}`
  const hit = cache.get(key)
  if (hit) return hit
  let argb: number
  try {
    argb = argbFromHex(seed)
  } catch {
    argb = argbFromHex('#3F51B5')
  }
  const s = new SchemeTonalSpot(Hct.fromInt(argb), dark, 0)
  const h = hexFromArgb
  const colors: M3Colors = {
    primary: h(s.primary),
    onPrimary: h(s.onPrimary),
    primaryContainer: h(s.primaryContainer),
    onPrimaryContainer: h(s.onPrimaryContainer),
    secondary: h(s.secondary),
    secondaryContainer: h(s.secondaryContainer),
    onSecondaryContainer: h(s.onSecondaryContainer),
    tertiary: h(s.tertiary),
    tertiaryContainer: h(s.tertiaryContainer),
    onTertiaryContainer: h(s.onTertiaryContainer),
    surface: h(s.surface),
    surfaceDim: h(s.surfaceDim),
    surfaceContainerLow: h(s.surfaceContainerLow),
    surfaceContainer: h(s.surfaceContainer),
    surfaceContainerHigh: h(s.surfaceContainerHigh),
    surfaceContainerHighest: h(s.surfaceContainerHighest),
    onSurface: h(s.onSurface),
    onSurfaceVariant: h(s.onSurfaceVariant),
    outline: h(s.outline),
    outlineVariant: h(s.outlineVariant),
    error: h(s.error),
    inverseSurface: h(s.inverseSurface),
    shadow: h(s.shadow)
  }
  cache.set(key, colors)
  return colors
}

/** Тональная полоска палитры (для превью в настройках) */
export function tonalStrip(seed: string): string[] {
  const hct = Hct.fromInt(argbFromHex(seed))
  return [10, 20, 30, 40, 50, 60, 70, 80, 90, 95].map((tone) => hexFromArgb(Hct.from(hct.hue, Math.max(hct.chroma, 36), tone).toInt()))
}

export function hexToRgba(hex: string, alpha: number): string {
  const v = hex.replace('#', '')
  const n = parseInt(v.length === 3 ? v.replace(/./g, (c) => c + c) : v, 16)
  return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${alpha})`
}

declare module '@mui/material/styles' {
  interface Theme {
    m3: M3Colors
  }
  interface ThemeOptions {
    m3?: M3Colors
  }
}

/** MUI-тема в духе Material 3: скругления, тональные поверхности, pill-кнопки */
export function buildMuiTheme(seed: string, dark: boolean, fontFamily = 'Roboto'): Theme {
  const c = m3Colors(seed, dark)
  return createTheme({
    m3: c,
    palette: {
      mode: dark ? 'dark' : 'light',
      primary: { main: c.primary, contrastText: c.onPrimary },
      secondary: { main: c.secondary },
      error: { main: c.error },
      background: { default: c.surface, paper: c.surfaceContainerLow },
      text: { primary: c.onSurface, secondary: c.onSurfaceVariant },
      divider: c.outlineVariant
    },
    shape: { borderRadius: 4 },
    typography: {
      fontFamily: `"${fontFamily}", "Roboto", "Segoe UI", sans-serif`,
      button: { textTransform: 'none', fontWeight: 500, letterSpacing: 0.1 }
    },
    components: {
      MuiCssBaseline: {
        styleOverrides: { body: { backgroundColor: c.surface } }
      },
      MuiPaper: {
        defaultProps: { elevation: 0 },
        styleOverrides: { root: { backgroundImage: 'none' } }
      },
      MuiButton: {
        styleOverrides: { root: { borderRadius: 20, paddingInline: 20, minHeight: 40 } }
      },
      MuiTab: {
        styleOverrides: { root: { textTransform: 'none', fontWeight: 500, minHeight: 56 } }
      },
      MuiChip: {
        styleOverrides: { root: { borderRadius: 8, fontWeight: 500 } }
      },
      MuiToggleButton: {
        styleOverrides: {
          root: {
            textTransform: 'none',
            borderColor: c.outline,
            '&.Mui-selected': { backgroundColor: c.secondaryContainer, color: c.onSecondaryContainer },
            '&.Mui-selected:hover': { backgroundColor: c.secondaryContainer }
          }
        }
      },
      MuiToggleButtonGroup: {
        styleOverrides: {
          root: { borderRadius: 20 },
          firstButton: { borderTopLeftRadius: 20, borderBottomLeftRadius: 20 },
          lastButton: { borderTopRightRadius: 20, borderBottomRightRadius: 20 }
        }
      },
      MuiSwitch: {
        styleOverrides: {
          root: { width: 58, height: 38, padding: 7 },
          switchBase: {
            padding: 9,
            '&.Mui-checked': { transform: 'translateX(20px)', color: c.onPrimary },
            '&.Mui-checked + .MuiSwitch-track': { backgroundColor: c.primary, opacity: 1, borderColor: c.primary }
          },
          thumb: { width: 20, height: 20, boxShadow: 'none' },
          track: { borderRadius: 16, backgroundColor: c.surfaceContainerHighest, border: `2px solid ${c.outline}`, opacity: 1 }
        }
      },
      MuiSlider: {
        styleOverrides: { thumb: { width: 4, height: 28, borderRadius: 2 }, track: { height: 12 }, rail: { height: 12, opacity: 1, backgroundColor: c.secondaryContainer } }
      },
      MuiOutlinedInput: {
        styleOverrides: { root: { borderRadius: 12 } }
      }
    }
  })
}

/**
 * Системные элементы (значки полей даты/времени, полосы прокрутки, выпадающие календари) рисуются по CSS color-scheme;
 * без неё в тёмной теме они остаются «светлыми»: чёрные значки на тёмном фоне, белые полосы прокрутки.
 * В прозрачных окнах ставим на #root, чтобы не перекрасить сам холст окна.
 */
export function applyColorScheme(dark: boolean, transparent = false): void {
  const el = transparent ? document.getElementById('root') : document.documentElement
  if (el) el.style.colorScheme = dark ? 'dark' : 'light'
}
