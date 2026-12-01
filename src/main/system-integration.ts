import { execFile } from 'node:child_process'
import { globalShortcut } from 'electron'
import type { AppConfig } from '../shared/config'

/** Светлая ли панель задач Windows (настройка «Режим Windows», не «Режим приложений») */
export function taskbarIsLight(): Promise<boolean> {
  if (process.platform !== 'win32') return Promise.resolve(false)
  return new Promise((resolve) => {
    execFile(
      'reg',
      ['query', 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize', '/v', 'SystemUsesLightTheme'],
      { windowsHide: true },
      (err, stdout) => resolve(!err && /SystemUsesLightTheme\s+REG_DWORD\s+0x1\b/i.test(stdout))
    )
  })
}

export type HotkeyName = keyof AppConfig['hotkeys']

/** Глобальные горячие клавиши. Возвращает, какие удалось зарегистрировать (могут быть заняты другой программой). */
export class Hotkeys {
  status: Record<HotkeyName, 'ok' | 'busy' | 'invalid' | 'off'> = { cycleMode: 'off', quickAdd: 'off', flyout: 'off', pomodoroToggle: 'off', pomodoroWindow: 'off' }
  private current = ''

  constructor(private handlers: Record<HotkeyName, () => void>) {}

  apply(cfg: AppConfig): void {
    const sig = JSON.stringify(cfg.hotkeys)
    if (sig === this.current) return
    this.current = sig
    globalShortcut.unregisterAll()
    for (const name of Object.keys(this.handlers) as HotkeyName[]) {
      const acc = cfg.hotkeys[name].trim()
      if (!acc) {
        this.status[name] = 'off'
        continue
      }
      try {
        this.status[name] = globalShortcut.register(acc, this.handlers[name]) ? 'ok' : 'busy'
      } catch {
        this.status[name] = 'invalid'
      }
    }
  }

  dispose(): void {
    globalShortcut.unregisterAll()
  }
}
