// Переносит таблицы из версии на Electron в Rust: словарь переводов (src/shared/i18n-en.ts) и названия городов
// (src/renderer/src/lib/cities.ts). Запуск из папки native: node scripts/gen-tables.mjs
// Результат — src/i18n_en.rs и src/cities_data.rs (не править руками).
import { readFileSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = dirname(fileURLToPath(import.meta.url))
const root = join(here, '..', '..')

/** Объектный литерал, который начинается после `marker` (до парной закрывающей скобки) */
function objectAfter(text, marker) {
  const at = text.indexOf(marker)
  if (at < 0) throw new Error(`не найдено: ${marker}`)
  const start = text.indexOf('{', text.indexOf('=', at))
  let depth = 0
  let quote = ''
  for (let i = start; i < text.length; i++) {
    const ch = text[i]
    if (quote) {
      if (ch === '\\') i++
      else if (ch === quote) quote = ''
    } else if (ch === "'" || ch === '"' || ch === '`') quote = ch
    else if (ch === '{') depth++
    else if (ch === '}' && --depth === 0) return (0, eval)(`(${text.slice(start, i + 1)})`)
  }
  throw new Error(`нет закрывающей скобки: ${marker}`)
}

/** Строковый литерал Rust */
const lit = (s) => JSON.stringify(s).replace(/\\u([0-9a-f]{4})/gi, '\\u{$1}')
const header = (from) => `// Сгенерировано scripts/gen-tables.mjs из ${from} — не править руками.\n`

const en = objectAfter(readFileSync(join(root, 'src/shared/i18n-en.ts'), 'utf8'), 'export const')
writeFileSync(
  join(here, '..', 'src', 'i18n_en.rs'),
  `${header('src/shared/i18n-en.ts')}pub const EN: &[(&str, &str)] = &[\n${Object.entries(en)
    .map(([k, v]) => `    (${lit(k)}, ${lit(v)}),`)
    .join('\n')}\n];\n`
)

const cities = readFileSync(join(root, 'src/renderer/src/lib/cities.ts'), 'utf8')
const ru = objectAfter(cities, 'const RU')
const enCity = objectAfter(cities, 'const EN_CITY')
const zones = [...new Set([...Object.keys(ru), ...Object.keys(enCity)])]
writeFileSync(
  join(here, '..', 'src', 'cities_data.rs'),
  `${header('src/renderer/src/lib/cities.ts')}/// (зона IANA, город по-русски, страна по-русски, город по-английски); пустая строка — названия нет\npub const CITIES: &[(&str, &str, &str, &str)] = &[\n${zones
    .map((z) => `    (${lit(z)}, ${lit(ru[z]?.[0] ?? '')}, ${lit(ru[z]?.[1] ?? '')}, ${lit(enCity[z] ?? '')}),`)
    .join('\n')}\n];\n`
)
console.log(`i18n: ${Object.keys(en).length} строк, города: ${zones.length} зон`)
