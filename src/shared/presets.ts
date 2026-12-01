// Пресеты подложки виджета (вкладка «Тема»). Данные отдельно от интерфейса — тест сверяет виджет с ними.
// Просто прозрачных пресетов нет: фон за виджетом всегда размыт («стекло»), отличается только плотность подложки.
import type { AppConfig, ConfigPatch } from './config'

export interface GlassPreset {
  id: 'light' | 'glass' | 'dense' | 'solid'
  /** Название (русская строка — ключ перевода) */
  label: string
  /** Пояснение во всплывающей подсказке */
  hint: string
  bgOpacity: number
  blur: number
}

export const GLASS_PRESETS: GlassPreset[] = [
  { id: 'light', label: 'Лёгкое стекло', hint: 'Почти без подкраски: фон за виджетом размыт', bgOpacity: 15, blur: 16 },
  { id: 'glass', label: 'Стекло', hint: 'Матовое стекло: обои и окна за виджетом размыты', bgOpacity: 35, blur: 16 },
  { id: 'dense', label: 'Плотное стекло', hint: 'Заметная подкраска — текст читается на любом фоне', bgOpacity: 65, blur: 16 },
  { id: 'solid', label: 'Сплошной', hint: 'Непрозрачная подложка', bgOpacity: 100, blur: 0 }
]

export const glassPresetPatch = (p: GlassPreset): ConfigPatch => ({ theme: { bgOpacity: p.bgOpacity, blur: p.blur, textOpacity: 100, backdrop: true } })

export const glassPresetActive = (cfg: AppConfig, p: GlassPreset): boolean =>
  cfg.theme.bgOpacity === p.bgOpacity && cfg.theme.blur === p.blur
