// Быстрые стили часов (главная страница настроек). Данные лежат отдельно от интерфейса,
// чтобы функциональный тест сверял виджет с теми же значениями.
import type { AppConfig, ConfigPatch } from './config'

export interface ClockStyle {
  id: string
  /** Название (русская строка — ключ перевода) */
  label: string
  /** Шрифт, [размер, толщина] главных / дополнительных часов / подписей */
  family: string
  main: [number, number]
  secondary: [number, number]
  label2: [number, number]
  seconds: boolean
  date: boolean
  /** Подложка карточек и тень цифр, % */
  bg: number
  shadow: number
  /** Размер цифр в превью, px */
  preview: number
}

/**
 * Каждый стиль — полный набор (шрифт, размеры, детали, подложка), чтобы стили
 * переключались между собой без «хвостов» от предыдущего.
 */
export const CLOCK_STYLES: ClockStyle[] = [
  { id: 'big', label: 'Крупные', family: 'Roboto', main: [84, 300], secondary: [38, 400], label2: [14, 500], seconds: true, date: true, bg: 55, shadow: 35, preview: 34 },
  { id: 'normal', label: 'Обычные', family: 'Roboto', main: [56, 300], secondary: [30, 400], label2: [13, 500], seconds: true, date: true, bg: 55, shadow: 35, preview: 24 },
  { id: 'compact', label: 'Компактные', family: 'Roboto', main: [34, 500], secondary: [22, 500], label2: [12, 500], seconds: false, date: false, bg: 55, shadow: 35, preview: 16 },
  { id: 'bold', label: 'Жирные без секунд', family: 'Roboto', main: [64, 700], secondary: [32, 600], label2: [13, 600], seconds: false, date: true, bg: 55, shadow: 35, preview: 28 },
  { id: 'thin', label: 'Тонкие', family: 'Roboto', main: [76, 100], secondary: [34, 200], label2: [13, 400], seconds: false, date: true, bg: 40, shadow: 45, preview: 32 },
  { id: 'mono', label: 'Моноширинные', family: 'Roboto Mono', main: [50, 400], secondary: [26, 400], label2: [12, 500], seconds: true, date: true, bg: 70, shadow: 20, preview: 21 },
  { id: 'terminal', label: 'Терминал', family: 'JetBrains Mono', main: [44, 700], secondary: [24, 700], label2: [12, 600], seconds: true, date: false, bg: 100, shadow: 0, preview: 20 },
  { id: 'digits', label: 'Только цифры', family: 'Roboto', main: [68, 300], secondary: [34, 300], label2: [13, 500], seconds: false, date: false, bg: 0, shadow: 70, preview: 28 }
]

export const clockStylePatch = (st: ClockStyle): ConfigPatch => ({
  fonts: { family: st.family, main: { size: st.main[0], weight: st.main[1] }, secondary: { size: st.secondary[0], weight: st.secondary[1] }, label: { size: st.label2[0], weight: st.label2[1] } },
  format: { showSeconds: st.seconds, showDate: st.date },
  theme: { bgOpacity: st.bg, textShadow: st.shadow }
})

/** Совпадают ли настройки со стилем целиком (любая ручная правка снимает выделение плитки) */
export const clockStyleActive = (cfg: AppConfig, st: ClockStyle): boolean =>
  cfg.fonts.family === st.family &&
  cfg.fonts.main.size === st.main[0] &&
  cfg.fonts.main.weight === st.main[1] &&
  cfg.fonts.secondary.size === st.secondary[0] &&
  cfg.fonts.secondary.weight === st.secondary[1] &&
  cfg.fonts.label.size === st.label2[0] &&
  cfg.format.showSeconds === st.seconds &&
  cfg.format.showDate === st.date &&
  cfg.theme.bgOpacity === st.bg &&
  true
