// Общая логика мини-часов: используется и виджетом, и main-процессом (меню трея).
import { LOCAL_ZONE, type AppConfig, type ClockEntry } from '../../../shared/config'
import { cityName } from './cities'
import { isCustomMainZone, mainZone } from './time'
import { tr } from '../../../shared/i18n'

/** 'local' → основной пояс часов (свой из настроек или системный) */
export function resolveZone(tz: string): string {
  return tz === LOCAL_ZONE ? mainZone() : tz
}

export function compactZoneName(z: ClockEntry): string {
  if (z.label.trim()) return z.label.trim()
  if (z.timeZone !== LOCAL_ZONE) return cityName(z.timeZone)
  return isCustomMainZone() ? cityName(mainZone()) : tr('Местное · {city}', { city: cityName(mainZone()) })
}

/** Что сейчас показывают мини-часы */
export function compactVisibleZones(cfg: AppConfig): ClockEntry[] {
  const zones = cfg.compact.zones
  if (cfg.compact.display === 'single') {
    const active = zones.find((z) => z.id === cfg.compact.activeId) ?? zones[0]
    return active ? [active] : []
  }
  return zones
}

/** Соседняя зона для переключения колёсиком */
export function cycleZone(cfg: AppConfig, step: 1 | -1): string {
  const zones = cfg.compact.zones
  if (!zones.length) return ''
  const i = Math.max(0, zones.findIndex((z) => z.id === cfg.compact.activeId))
  return zones[(i + step + zones.length) % zones.length].id
}
