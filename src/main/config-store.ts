import { app } from 'electron'
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { AppConfig, ConfigPatch, DEFAULT_CONFIG, mergeConfig, normalizeConfig } from '../shared/config'

/** Хранит настройки в %APPDATA%\World Clock Widget\config.json с отложенной атомарной записью */
export class ConfigStore {
  readonly path = join(app.getPath('userData'), 'config.json')
  readonly isFirstRun: boolean
  private cfg: AppConfig
  private saveTimer: NodeJS.Timeout | null = null

  constructor() {
    this.isFirstRun = !existsSync(this.path)
    this.cfg = structuredClone(DEFAULT_CONFIG)
    if (!this.isFirstRun) {
      try {
        this.cfg = normalizeConfig(JSON.parse(readFileSync(this.path, 'utf8')))
      } catch (err) {
        console.error('config.json повреждён, используются значения по умолчанию', err)
      }
    }
  }

  get(): AppConfig {
    return this.cfg
  }

  update(patch: ConfigPatch): AppConfig {
    this.cfg = normalizeConfig(mergeConfig(this.cfg, patch))
    this.scheduleSave()
    return this.cfg
  }

  replace(next: unknown): AppConfig {
    this.cfg = normalizeConfig(next)
    this.scheduleSave()
    return this.cfg
  }

  private scheduleSave(): void {
    if (this.saveTimer) clearTimeout(this.saveTimer)
    this.saveTimer = setTimeout(() => this.flush(), 250)
  }

  flush(): void {
    if (this.saveTimer) clearTimeout(this.saveTimer)
    this.saveTimer = null
    try {
      mkdirSync(dirname(this.path), { recursive: true })
      const tmp = `${this.path}.tmp`
      writeFileSync(tmp, JSON.stringify(this.cfg, null, 2), 'utf8')
      renameSync(tmp, this.path)
    } catch (err) {
      console.error('Не удалось сохранить config.json', err)
    }
  }
}
