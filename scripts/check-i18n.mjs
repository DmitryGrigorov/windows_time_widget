// Проверяет, что у каждой строки tr('…') есть английский перевод в src/shared/i18n-en.ts
import { readFileSync, readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'

const walk = (d) => readdirSync(d).flatMap((f) => (statSync(join(d, f)).isDirectory() ? walk(join(d, f)) : [join(d, f)]))
const files = walk('src').filter((f) => /\.(ts|tsx)$/.test(f) && !f.endsWith('i18n-en.ts'))
const keys = new Set()
for (const f of files) {
  const s = readFileSync(f, 'utf8')
  for (const m of s.matchAll(/\btr\(\s*'([^']+)'/g)) keys.add(m[1])
  // строки, которые переводятся динамически (tr(переменная)): метки вкладок, заголовки, страны
  for (const m of s.matchAll(/\{ label: '([^']+)', icon:/g)) keys.add(m[1])
  for (const m of s.matchAll(/tr\(\[([^\]]+)\]/g)) for (const k of m[1].matchAll(/'([^']+)'/g)) keys.add(k[1])
}
for (const m of readFileSync('src/renderer/src/lib/cities.ts', 'utf8').matchAll(/\['[^']+', '([^']+)'\]/g)) keys.add(m[1])
// Файлы, где строки-ключи лежат в таблицах и переводятся через tr(переменная): все русские литералы
for (const f of ['src/shared/production.ts', 'src/main/tray.ts', 'src/renderer/src/widget/main.tsx', 'src/renderer/src/settings/tabs/FontsTab.tsx', 'src/shared/pomodoro.ts', 'src/renderer/src/widget/Pomodoro.tsx', 'src/shared/config.ts', 'src/renderer/src/lib/tasksUi.tsx', 'src/main/card-menu.ts', 'src/renderer/src/widget/Cards.tsx', 'src/renderer/src/settings/main.tsx', 'src/renderer/src/settings/tabs/HomeTab.tsx', 'src/shared/clockStyles.ts', 'src/shared/presets.ts']) {
  for (const m of readFileSync(f, 'utf8').matchAll(/'([^'\n]*[А-Яа-яЁё][^'\n]*)'/g)) keys.add(m[1])
}

const en = readFileSync('src/shared/i18n-en.ts', 'utf8')
const have = new Set([...en.matchAll(/^\s*'([^']+)':/gm)].map((m) => m[1]))
const missing = [...keys].filter((k) => !have.has(k))
const unused = [...have].filter((k) => !keys.has(k))
if (process.argv.includes('--list')) console.log(JSON.stringify([...keys], null, 1))
console.log(`keys: ${keys.size}, translated: ${keys.size - missing.length}, missing: ${missing.length}, unused: ${unused.length}`)
for (const k of missing) console.log('  MISSING', k)
for (const k of unused) console.log('  unused ', k)
process.exit(missing.length ? 1 : 0)
