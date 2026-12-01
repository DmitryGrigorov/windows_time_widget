import { resolve } from 'node:path'
import { defineConfig } from 'electron-vite'
import react from '@vitejs/plugin-react'

export default defineConfig({
  main: {
    // main импортирует общий код из renderer/src/lib — псевдоним нужен, чтобы модули не дублировались
    resolve: { alias: { '@shared': resolve(__dirname, 'src/shared') } },
    build: { rollupOptions: { external: ['koffi'] } }
  },
  preload: {},
  renderer: {
    root: resolve(__dirname, 'src/renderer'),
    resolve: { alias: { '@shared': resolve(__dirname, 'src/shared') } },
    plugins: [react()],
    build: {
      rollupOptions: {
        input: {
          widget: resolve(__dirname, 'src/renderer/widget.html'),
          settings: resolve(__dirname, 'src/renderer/settings.html'),
          calendar: resolve(__dirname, 'src/renderer/calendar.html'),
          flyout: resolve(__dirname, 'src/renderer/flyout.html'),
          quick: resolve(__dirname, 'src/renderer/quick.html'),
          notify: resolve(__dirname, 'src/renderer/notify.html'),
          pomo: resolve(__dirname, 'src/renderer/pomo.html'),
          card: resolve(__dirname, 'src/renderer/card.html')
        }
      }
    }
  }
})
