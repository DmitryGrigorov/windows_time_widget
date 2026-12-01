// Генерирует иконки приложения без внешних зависимостей:
//   build/icon.ico, build/icon.png (для electron-builder)
//   resources/icon.png, resources/tray.png (для окна и трея)
import { deflateSync } from 'node:zlib'
import { mkdirSync, writeFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..')

const CRC_TABLE = new Uint32Array(256).map((_, n) => {
  let c = n
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1
  return c >>> 0
})
const crc32 = (buf) => {
  let c = 0xffffffff
  for (const b of buf) c = CRC_TABLE[(c ^ b) & 0xff] ^ (c >>> 8)
  return (c ^ 0xffffffff) >>> 0
}
const chunk = (type, data) => {
  const len = Buffer.alloc(4)
  len.writeUInt32BE(data.length)
  const td = Buffer.concat([Buffer.from(type, 'ascii'), data])
  const crc = Buffer.alloc(4)
  crc.writeUInt32BE(crc32(td))
  return Buffer.concat([len, td, crc])
}

function encodePng(size, rgba) {
  const ihdr = Buffer.alloc(13)
  ihdr.writeUInt32BE(size, 0)
  ihdr.writeUInt32BE(size, 4)
  ihdr[8] = 8 // bit depth
  ihdr[9] = 6 // RGBA
  const raw = Buffer.alloc((size * 4 + 1) * size)
  for (let y = 0; y < size; y++) {
    raw[y * (size * 4 + 1)] = 0
    rgba.copy(raw, y * (size * 4 + 1) + 1, y * size * 4, (y + 1) * size * 4)
  }
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', ihdr),
    chunk('IDAT', deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0))
  ])
}

// Расстояние от точки до отрезка
function segDist(px, py, ax, ay, bx, by) {
  const dx = bx - ax, dy = by - ay
  const t = Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy)))
  return Math.hypot(px - (ax + t * dx), py - (ay + t * dy))
}

// Иконка: коралловый скруглённый квадрат, на нём лист календаря с часами.
// Форма и цвет специально отличаются от круглых синих «часов» Windows и других приложений.
function roundRectSd(u, v, x0, y0, x1, y1, rad) {
  const cx = (x0 + x1) / 2, cy = (y0 + y1) / 2
  const hx = (x1 - x0) / 2 - rad, hy = (y1 - y0) / 2 - rad
  const qx = Math.abs(u - cx) - hx, qy = Math.abs(v - cy) - hy
  return Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - rad
}

function draw(size) {
  const buf = Buffer.alloc(size * size * 4)
  const SS = 4
  const top = [255, 154, 68]
  const bottom = [232, 72, 91]
  const header = [205, 52, 75]
  const white = [255, 255, 255]
  const ink = [214, 62, 80]
  // На маленьких размерах линии толще, чтобы рисунок читался в трее
  const k = size <= 20 ? 1.7 : size <= 32 ? 1.35 : size <= 48 ? 1.15 : 1
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      let r = 0, g = 0, b = 0, a = 0
      for (let sy = 0; sy < SS; sy++) {
        for (let sx = 0; sx < SS; sx++) {
          const u = ((x + (sx + 0.5) / SS) / size) * 2 - 1
          const v = ((y + (sy + 0.5) / SS) / size) * 2 - 1
          if (roundRectSd(u, v, -0.94, -0.94, 0.94, 0.94, 0.36) > 0) continue
          const t = (v + 1) / 2
          let c = [0, 1, 2].map((i) => top[i] + (bottom[i] - top[i]) * t)
          // Лист календаря с тёмной шапкой
          const sheet = roundRectSd(u, v, -0.62, -0.52, 0.62, 0.7, 0.16) <= 0
          if (sheet) c = v < -0.2 ? header : white
          // Кольца-крепления сверху
          const tabW = 0.07 * k
          for (const tx of [-0.3, 0.3]) {
            if (roundRectSd(u, v, tx - tabW, -0.72, tx + tabW, -0.36, tabW) <= 0) c = white
          }
          // Циферблат на листе
          const cx = 0, cy = 0.25, R = 0.3
          const d = Math.hypot(u - cx, v - cy)
          const w = 0.06 * k
          if (sheet && v >= -0.2) {
            if (Math.abs(d - R) < w) c = ink
            // стрелки: на 12 и на 3
            if (Math.abs(u - cx) < w * 0.9 && v <= cy + w * 0.5 && v >= cy - R * 0.68) c = ink
            if (Math.abs(v - cy) < w * 0.9 && u >= cx - w * 0.5 && u <= cx + R * 0.55) c = ink
          }
          r += c[0]; g += c[1]; b += c[2]; a += 1
        }
      }
      const i = (y * size + x) * 4
      if (a) {
        buf[i] = Math.round(r / a)
        buf[i + 1] = Math.round(g / a)
        buf[i + 2] = Math.round(b / a)
      }
      buf[i + 3] = Math.round((a / (SS * SS)) * 255)
    }
  }
  return encodePng(size, buf)
}

function encodeIco(pngs) {
  const header = Buffer.alloc(6)
  header.writeUInt16LE(0, 0)
  header.writeUInt16LE(1, 2)
  header.writeUInt16LE(pngs.length, 4)
  const dir = Buffer.alloc(16 * pngs.length)
  let offset = 6 + dir.length
  pngs.forEach(({ size, data }, i) => {
    const o = i * 16
    dir[o] = size >= 256 ? 0 : size
    dir[o + 1] = size >= 256 ? 0 : size
    dir.writeUInt16LE(1, o + 4) // planes
    dir.writeUInt16LE(32, o + 6) // bpp
    dir.writeUInt32LE(data.length, o + 8)
    dir.writeUInt32LE(offset, o + 12)
    offset += data.length
  })
  return Buffer.concat([header, dir, ...pngs.map((p) => p.data)])
}

const out = (p, data) => {
  const full = resolve(root, p)
  mkdirSync(dirname(full), { recursive: true })
  writeFileSync(full, data)
  console.log('written', p)
}

const sizes = [256, 64, 48, 32, 24, 20, 16]
const pngs = sizes.map((size) => ({ size, data: draw(size) }))
out('build/icon.ico', encodeIco(pngs))
out('build/icon.png', pngs[0].data)
out('resources/icon.png', pngs[0].data)
out('resources/tray.png', draw(32))
out('resources/tray.ico', encodeIco([16, 20, 24, 32, 48].map((size) => ({ size, data: draw(size) }))))
