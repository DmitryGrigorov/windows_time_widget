import { execFile } from 'node:child_process'

/** Список установленных семейств шрифтов Windows (из реестра, без PowerShell и консольных окон) */
const KEYS = [
  'HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts',
  'HKCU\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts'
]

const STYLE_WORDS =
  /\s+(Regular|Bold|Italic|Oblique|Light|Semilight|SemiLight|Semibold|SemiBold|Demibold|Black|Heavy|Medium|Thin|Hairline|ExtraLight|UltraLight|ExtraBold|UltraBold|Condensed|SemiCondensed|Narrow|Variable|Book|Roman)\b.*$/i

function queryKey(key: string): Promise<string> {
  return new Promise((resolve) => {
    execFile('reg', ['query', key], { windowsHide: true, encoding: 'utf8', maxBuffer: 8 * 1024 * 1024 }, (err, stdout) =>
      resolve(err ? '' : stdout)
    )
  })
}

let cache: string[] | null = null

export async function listSystemFonts(): Promise<string[]> {
  if (cache) return cache
  if (process.platform !== 'win32') return (cache = [])
  const families = new Set<string>()
  for (const out of await Promise.all(KEYS.map(queryKey))) {
    for (const line of out.split(/\r?\n/)) {
      const m = line.match(/^\s{4}(.+?)\s{4}REG_(?:SZ|EXPAND_SZ)\s{4}/)
      if (!m) continue
      for (const part of m[1].replace(/\s*\(.*?\)\s*$/, '').split(/\s*&\s*/)) {
        const name = part.replace(STYLE_WORDS, '').trim()
        if (name && !name.startsWith('@')) families.add(name)
      }
    }
  }
  cache = [...families].sort((a, b) => a.localeCompare(b))
  return cache
}
