import { contextBridge, ipcRenderer, IpcRendererEvent } from 'electron'
import type { AppConfig, NotesData, WidgetApi } from '../shared/config'

/** Подписка на событие main → окно; возвращает функцию отписки */
function on<T>(channel: string, cb: (data: T) => void): () => void {
  const listener = (_e: IpcRendererEvent, data: T) => cb(data)
  ipcRenderer.on(channel, listener)
  return () => ipcRenderer.removeListener(channel, listener)
}

const api: WidgetApi = {
  getConfig: () => ipcRenderer.invoke('config:get'),
  updateConfig: (patch) => ipcRenderer.invoke('config:update', patch),
  replaceConfig: (cfg) => ipcRenderer.invoke('config:replace', cfg),
  onConfig: (cb) => {
    const listener = (_e: IpcRendererEvent, cfg: AppConfig) => cb(cfg)
    ipcRenderer.on('config:changed', listener)
    return () => ipcRenderer.removeListener('config:changed', listener)
  },
  resizeWidget: (w, h) => ipcRenderer.send('widget:resize', w, h),
  openSettings: () => ipcRenderer.send('settings:open'),
  resetPosition: () => ipcRenderer.send('widget:reset-position'),
  arrangeCards: () => ipcRenderer.send('cards:arrange'),
  cardExpanded: (on) => ipcRenderer.send('card:expanded', on),
  onHover: (cb) => on('widget:hover', cb),
  setInteractive: (interactive) => ipcRenderer.send('widget:interactive', interactive),
  drag: (phase) => ipcRenderer.send('widget:drag', phase),
  showCompactMenu: () => ipcRenderer.send('compact:menu'),
  showCardMenu: (card) => ipcRenderer.send('card:menu', card),
  showWidgetMenu: () => ipcRenderer.send('widget:menu'),
  caldavDiscover: (server, user, password) => ipcRenderer.invoke('caldav:discover', server, user, password),
  onGotoTab: (cb) => {
    const listener = (_e: IpcRendererEvent, tab: number) => cb(tab)
    ipcRenderer.on('settings:goto', listener)
    return () => ipcRenderer.removeListener('settings:goto', listener)
  },
  exportConfig: () => ipcRenderer.invoke('config:export'),
  importConfig: () => ipcRenderer.invoke('config:import'),
  listSystemFonts: () => ipcRenderer.invoke('fonts:list'),
  configPath: () => ipcRenderer.invoke('config:path'),
  getNotes: () => ipcRenderer.invoke('notes:get'),
  setDayNotes: (date, notes) => ipcRenderer.invoke('notes:set', date, notes),
  onNotes: (cb) => {
    const listener = (_e: IpcRendererEvent, notes: NotesData) => cb(notes)
    ipcRenderer.on('notes:changed', listener)
    return () => ipcRenderer.removeListener('notes:changed', listener)
  },
  openCalendar: (date, editId) => ipcRenderer.send('calendar:open', date, editId),
  getEvents: () => ipcRenderer.invoke('events:get'),
  onEvents: (cb) => on('events:changed', cb),
  syncCalendars: () => ipcRenderer.invoke('calendar:sync'),
  importIcs: () => ipcRenderer.invoke('calendar:import-ics'),
  openExternal: (url) => ipcRenderer.send('shell:open', url),
  openQuickAdd: (date) => ipcRenderer.send('quick:open', date),
  closeWindow: () => ipcRenderer.send('win:close'),
  setMode: (mode) => ipcRenderer.send('mode:set', mode),
  cycleMode: () => ipcRenderer.send('mode:cycle'),
  setDnd: (mode) => ipcRenderer.send('dnd:set', mode),
  toggleFlyout: () => ipcRenderer.send('flyout:toggle'),
  onFlyoutShown: (cb) => on('flyout:shown', cb),
  setTrayIcon: (reps) => ipcRenderer.send('tray:icon', reps),
  getTaskbarLight: () => ipcRenderer.invoke('system:taskbar-light'),
  getHotkeyStatus: () => ipcRenderer.invoke('hotkeys:status'),
  onNotifyCards: (cb) => on('notify:cards', cb),
  getNotifyCards: () => ipcRenderer.invoke('notify:get'),
  getPomodoro: () => ipcRenderer.invoke('pomodoro:get'),
  onPomodoro: (cb) => on('pomodoro:changed', cb),
  pomodoro: (cmd, task) => ipcRenderer.send('pomodoro:cmd', cmd, task),
  getPomodoroHistory: () => ipcRenderer.invoke('pomodoro:history'),
  clearPomodoroHistory: () => ipcRenderer.invoke('pomodoro:clear-history'),
  onChime: (cb) => on('pomodoro:chime', cb),
  previewSound: (kind) => ipcRenderer.send('sound:preview', kind),
  notifyAction: (id, action) => ipcRenderer.send('notify:action', id, action),
  testNotification: () => ipcRenderer.send('notify:test'),
  getUpdateState: () => ipcRenderer.invoke('update:get'),
  onUpdateState: (cb) => on('update:changed', cb),
  checkUpdate: () => ipcRenderer.invoke('update:check'),
  updateAction: (action) => ipcRenderer.send('update:action', action),
  onGotoDate: (cb) => {
    const listener = (_e: IpcRendererEvent, date: string, editId?: string) => cb(date, editId)
    ipcRenderer.on('calendar:goto', listener)
    return () => ipcRenderer.removeListener('calendar:goto', listener)
  }
}

contextBridge.exposeInMainWorld('api', api)
