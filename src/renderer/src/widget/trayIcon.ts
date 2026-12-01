// Динамический значок трея: листок календаря с текущим числом.
// Рамка и цифры — цвета текста панели задач (белые на тёмной, тёмные на светлой), шапка — фирменный коралловый.

const ACCENT = '#E8484F'

function roundRect(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
  ctx.beginPath()
  ctx.moveTo(x + r, y)
  ctx.arcTo(x + w, y, x + w, y + h, r)
  ctx.arcTo(x + w, y + h, x, y + h, r)
  ctx.arcTo(x, y + h, x, y, r)
  ctx.arcTo(x, y, x + w, y, r)
  ctx.closePath()
}

function draw(size: number, day: number, light: boolean): string {
  const canvas = document.createElement('canvas')
  canvas.width = size
  canvas.height = size
  const ctx = canvas.getContext('2d')!
  const fg = light ? '#1B1B1F' : '#FFFFFF'
  const s = size / 32
  const x = 2.5 * s
  const y = 4.5 * s
  const w = size - 5 * s
  const h = size - 6.5 * s
  const r = 5 * s
  const header = 7 * s
  // Корпус листка
  roundRect(ctx, x, y, w, h, r)
  ctx.lineWidth = Math.max(1, 2.2 * s)
  ctx.strokeStyle = fg
  ctx.stroke()
  // Шапка
  ctx.save()
  roundRect(ctx, x, y, w, h, r)
  ctx.clip()
  ctx.fillStyle = ACCENT
  ctx.fillRect(x, y, w, header)
  ctx.restore()
  // Кольца
  ctx.fillStyle = fg
  for (const cx of [x + w * 0.3, x + w * 0.7]) {
    roundRect(ctx, cx - 1.3 * s, 1.5 * s, 2.6 * s, 6 * s, 1.3 * s)
    ctx.fill()
  }
  // Число
  const text = String(day)
  const fontPx = (text.length > 1 ? 15.5 : 17) * s
  ctx.font = `700 ${fontPx}px "Segoe UI Variable Display", "Segoe UI", Roboto, sans-serif`
  ctx.fillStyle = fg
  ctx.textAlign = 'center'
  ctx.textBaseline = 'middle'
  ctx.fillText(text, x + w / 2, y + header + (h - header) / 2 + 0.8 * s)
  return canvas.toDataURL('image/png')
}

/** PNG для масштабов экрана 100–200 % */
export function trayIconReps(day: number, light: boolean): { scale: number; dataUrl: string }[] {
  return [
    { scale: 1, dataUrl: draw(16, day, light) },
    { scale: 1.25, dataUrl: draw(20, day, light) },
    { scale: 1.5, dataUrl: draw(24, day, light) },
    { scale: 2, dataUrl: draw(32, day, light) }
  ]
}

/**
 * Значок трея, пока идёт Pomodoro: кольцо прогресса цвета фазы и оставшиеся минуты в центре
 * (для Flowtime — прошедшие). На паузе кольцо приглушено.
 */
function drawPomodoro(size: number, progress: number, minutes: number, color: string, light: boolean, paused: boolean): string {
  const canvas = document.createElement('canvas')
  canvas.width = size
  canvas.height = size
  const ctx = canvas.getContext('2d')!
  const fg = light ? '#1B1B1F' : '#FFFFFF'
  const s = size / 32
  const cx = size / 2
  const r = size / 2 - 2.4 * s
  ctx.lineWidth = 3.6 * s
  ctx.strokeStyle = light ? 'rgba(0,0,0,.18)' : 'rgba(255,255,255,.25)'
  ctx.beginPath()
  ctx.arc(cx, cx, r, 0, Math.PI * 2)
  ctx.stroke()
  ctx.strokeStyle = paused ? (light ? 'rgba(0,0,0,.45)' : 'rgba(255,255,255,.55)') : color
  ctx.lineCap = 'round'
  ctx.beginPath()
  ctx.arc(cx, cx, r, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * Math.max(0.02, Math.min(1, progress)))
  ctx.stroke()
  const text = minutes > 99 ? '99+' : String(minutes)
  ctx.font = `700 ${(text.length > 2 ? 11 : text.length > 1 ? 14 : 16) * s}px "Segoe UI Variable Display", "Segoe UI", Roboto, sans-serif`
  ctx.fillStyle = fg
  ctx.textAlign = 'center'
  ctx.textBaseline = 'middle'
  ctx.fillText(text, cx, cx + 0.8 * s)
  return canvas.toDataURL('image/png')
}

export function pomodoroIconReps(progress: number, minutes: number, color: string, light: boolean, paused: boolean): { scale: number; dataUrl: string }[] {
  return [16, 20, 24, 32].map((size, i) => ({ scale: [1, 1.25, 1.5, 2][i], dataUrl: drawPomodoro(size, progress, minutes, color, light, paused) }))
}
