// Встроенные шрифты (офлайн, из @fontsource). Google Sans не распространяется
// свободно — используется, если установлен в системе, иначе подменяется на Roboto.
import '@fontsource/roboto/300.css'
import '@fontsource/roboto/400.css'
import '@fontsource/roboto/500.css'
import '@fontsource/roboto/700.css'
import '@fontsource/roboto-mono/300.css'
import '@fontsource/roboto-mono/400.css'
import '@fontsource/roboto-mono/500.css'
import '@fontsource/roboto-mono/700.css'
import '@fontsource/inter/300.css'
import '@fontsource/inter/400.css'
import '@fontsource/inter/500.css'
import '@fontsource/inter/700.css'
import '@fontsource/jetbrains-mono/300.css'
import '@fontsource/jetbrains-mono/400.css'
import '@fontsource/jetbrains-mono/500.css'
import '@fontsource/jetbrains-mono/700.css'

export function fontStack(family: string): string {
  const fallback = family === 'Google Sans' ? '"Google Sans", "Product Sans", "Google Sans Text", ' : ''
  return `${fallback}"${family.replace(/"/g, '')}", "Roboto", "Segoe UI Variable", "Segoe UI", sans-serif`
}
