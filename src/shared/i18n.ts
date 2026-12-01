// Локализация RU/EN. Ключ — русская строка, английский перевод берётся из словаря EN.
// Нет перевода — показываем русский текст (и scripts/check-i18n.mjs об этом сообщит).
import { EN } from './i18n-en'

export type Lang = 'ru' | 'en'

let current: Lang = 'ru'

export function setLang(lang: unknown): void {
  current = lang === 'en' ? 'en' : 'ru'
}

export const getLang = (): Lang => current

/** Локаль для Intl: даты, дни недели, месяцы */
export const locale = (): string => (current === 'en' ? 'en-US' : 'ru-RU')

/** tr('Заметок: {n}', { n: 3 }) */
export function tr(ru: string, params?: Record<string, string | number>): string {
  let s = current === 'en' ? (EN[ru] ?? ru) : ru
  if (params) s = s.replace(/\{(\w+)\}/g, (_, k: string) => String(params[k] ?? ''))
  return s
}

/** Русские формы множественного числа: plural(5, 'час', 'часа', 'часов') */
export function plural(n: number, one: string, few: string, many: string): string {
  const m10 = n % 10
  const m100 = n % 100
  if (m10 === 1 && m100 !== 11) return one
  if (m10 >= 2 && m10 <= 4 && (m100 < 10 || m100 >= 20)) return few
  return many
}
