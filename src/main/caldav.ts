import { safeStorage } from 'electron'
import { parseIcs, type ExtEvent } from '../shared/ics'

/**
 * CalDAV только для чтения (Яндекс, iCloud, любой сервер с Basic-авторизацией и паролем приложения).
 * Поиск календарей: current-user-principal → calendar-home-set → список коллекций (PROPFIND Depth 1).
 * События: REPORT calendar-query с time-range, каждый calendar-data разбирается parseIcs.
 * Пароль хранится только зашифрованным через safeStorage (DPAPI Windows), в renderer не попадает.
 */

const TIMEOUT = 30_000

export interface CaldavCalendar {
  url: string
  name: string
  color: string
}

export function encryptSecret(password: string): string {
  if (!safeStorage.isEncryptionAvailable()) throw new Error('Windows encryption (DPAPI) is not available')
  return safeStorage.encryptString(password).toString('base64')
}

function decryptSecret(secret: string): string {
  return safeStorage.decryptString(Buffer.from(secret, 'base64'))
}

const decodeXml = (s: string) =>
  s
    .replace(/^\s*<!\[CDATA\[([\s\S]*)\]\]>\s*$/, '$1')
    .replace(/&#x([0-9a-f]+);/gi, (_, h) => String.fromCodePoint(parseInt(h, 16)))
    .replace(/&#(\d+);/g, (_, d) => String.fromCodePoint(Number(d)))
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&apos;/g, "'")
    .replace(/&amp;/g, '&')

/** Содержимое первого элемента с таким локальным именем (любой префикс пространства имён) */
function tag(xml: string, name: string): string | null {
  const m = new RegExp(`<(?:[\\w-]+:)?${name}(?:\\s[^>]*)?>([\\s\\S]*?)</(?:[\\w-]+:)?${name}>`, 'i').exec(xml)
  return m ? m[1] : null
}

function allTags(xml: string, name: string): string[] {
  return [...xml.matchAll(new RegExp(`<(?:[\\w-]+:)?${name}(?:\\s[^>]*)?>([\\s\\S]*?)</(?:[\\w-]+:)?${name}>`, 'gi'))].map((m) => m[1])
}

const responses = (xml: string) => allTags(xml, 'response')

async function dav(url: string, method: string, user: string, password: string, body: string, depth: '0' | '1'): Promise<{ text: string; url: string }> {
  let target = url
  for (let hop = 0; hop < 5; hop++) {
    const u = new URL(target)
    if (u.protocol !== 'https:') throw new Error('only https:// CalDAV servers are supported')
    const res = await fetch(target, {
      method,
      redirect: 'manual',
      signal: AbortSignal.timeout(TIMEOUT),
      headers: {
        Authorization: `Basic ${Buffer.from(`${user}:${password}`, 'utf8').toString('base64')}`,
        Depth: depth,
        'Content-Type': 'application/xml; charset=utf-8',
        'User-Agent': 'WorldClockWidget-CalDAV/1.0'
      },
      body
    })
    if (res.status >= 300 && res.status < 400 && res.headers.get('location')) {
      const next = new URL(res.headers.get('location')!, target)
      // Авторизацию пересылаем только внутри того же домена второго уровня (caldav.icloud.com → p12-caldav.icloud.com)
      const base = (h: string) => h.split('.').slice(-2).join('.')
      if (base(next.hostname) !== base(u.hostname)) throw new Error(`redirect to another server: ${next.hostname}`)
      target = next.href
      continue
    }
    if (res.status === 401 || res.status === 403) throw new Error('wrong login or app password (HTTP ' + res.status + ')')
    if (res.status !== 207 && !res.ok) throw new Error(`HTTP ${res.status}`)
    return { text: await res.text(), url: target }
  }
  throw new Error('too many redirects')
}

const PROP_PRINCIPAL = `<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:current-user-principal/></d:prop></d:propfind>`
const PROP_HOME = `<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><c:calendar-home-set/></d:prop></d:propfind>`
const PROP_LIST = `<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:a="http://apple.com/ns/ical/"><d:prop><d:displayname/><d:resourcetype/><c:supported-calendar-component-set/><a:calendar-color/></d:prop></d:propfind>`

/** Найти календари пользователя на сервере */
export async function discoverCalendars(server: string, user: string, password: string): Promise<CaldavCalendar[]> {
  const root = server.trim().replace(/\/?$/, '/')
  const p = await dav(root, 'PROPFIND', user, password, PROP_PRINCIPAL, '0')
  const principalHref = tag(tag(p.text, 'current-user-principal') ?? '', 'href')
  const principal = principalHref ? new URL(decodeXml(principalHref.trim()), p.url).href : p.url
  const h = await dav(principal, 'PROPFIND', user, password, PROP_HOME, '0')
  const homeHref = tag(tag(h.text, 'calendar-home-set') ?? '', 'href')
  if (!homeHref) throw new Error('calendar-home-set not found — is this a CalDAV server?')
  const home = new URL(decodeXml(homeHref.trim()), h.url).href
  const l = await dav(home, 'PROPFIND', user, password, PROP_LIST, '1')
  const out: CaldavCalendar[] = []
  for (const r of responses(l.text)) {
    const href = tag(r, 'href')
    const type = tag(r, 'resourcetype') ?? ''
    // <C:calendar/> или <calendar xmlns="urn:ietf:params:xml:ns:caldav"/> (iCloud)
    if (!href || !/<(?:[\w-]+:)?calendar(?:\s[^>]*)?\s*\/>/i.test(type)) continue
    const comps = tag(r, 'supported-calendar-component-set')
    if (comps && !/VEVENT/i.test(comps)) continue // только задачи (VTODO) — пропускаем
    const color = (tag(r, 'calendar-color') ?? '').trim().slice(0, 7)
    out.push({
      url: new URL(decodeXml(href.trim()), l.url).href,
      name: decodeXml((tag(r, 'displayname') ?? '').trim()) || decodeURIComponent(href.replace(/\/$/, '').split('/').pop() ?? ''),
      color: /^#[0-9a-f]{6}$/i.test(color) ? color : ''
    })
  }
  return out
}

const stamp = (ms: number) => new Date(ms).toISOString().replace(/[-:]/g, '').replace(/\.\d{3}/, '')

/** События календаря за окно [from, to] */
export async function fetchCaldavEvents(url: string, user: string, secret: string, sourceId: string, from: number, to: number): Promise<ExtEvent[]> {
  const body = `<?xml version="1.0" encoding="utf-8"?>
<c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav">
  <d:prop><c:calendar-data/></d:prop>
  <c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="VEVENT"><c:time-range start="${stamp(from)}" end="${stamp(to)}"/></c:comp-filter></c:comp-filter></c:filter>
</c:calendar-query>`
  const res = await dav(url, 'REPORT', user, decryptSecret(secret), body, '1')
  const events: ExtEvent[] = []
  for (const data of allTags(res.text, 'calendar-data')) {
    const ics = decodeXml(data)
    if (/BEGIN:VCALENDAR/i.test(ics)) events.push(...parseIcs(ics, sourceId, from, to))
  }
  return events
}
