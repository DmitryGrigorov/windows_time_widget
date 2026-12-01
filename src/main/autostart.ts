import { app } from 'electron'

/**
 * Автозапуск через стандартный API Electron. На Windows он пишет значение в
 * HKCU\Software\Microsoft\Windows\CurrentVersion\Run — права администратора не нужны.
 * Флаг --hidden говорит приложению стартовать тихо: только виджет и иконка в трее.
 */
export const HIDDEN_FLAG = '--hidden'

function launchTarget(): { path: string; args: string[] } {
  // Portable-сборка распаковывается во временную папку; в реестр нужно писать
  // путь к исходному .exe, который electron-builder кладёт в эту переменную.
  const portable = process.env.PORTABLE_EXECUTABLE_FILE
  if (portable) return { path: portable, args: [HIDDEN_FLAG] }
  if (app.isPackaged) return { path: process.execPath, args: [HIDDEN_FLAG] }
  // Режим разработки: electron.exe "<папка проекта>" --hidden
  return { path: process.execPath, args: [app.getAppPath(), HIDDEN_FLAG] }
}

export function setAutostart(enabled: boolean): void {
  const { path, args } = launchTarget()
  app.setLoginItemSettings({ openAtLogin: enabled, path, args })
}

export function getAutostart(): boolean {
  const { path, args } = launchTarget()
  return app.getLoginItemSettings({ path, args }).openAtLogin
}

export const launchedHidden = (): boolean =>
  process.argv.includes(HIDDEN_FLAG) || app.getLoginItemSettings().wasOpenedAtLogin === true
