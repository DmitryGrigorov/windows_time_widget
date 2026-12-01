import { useCallback, useEffect, useRef, useState } from 'react'
import { mergeConfig, normalizeConfig, type AppConfig, type ConfigPatch } from '@shared/config'

/** Подписка на конфиг из main-процесса. Любое изменение мгновенно приходит во все окна (Live Preview). */
export function useConfig(): [AppConfig | null, (patch: ConfigPatch) => void] {
  const [cfg, setCfg] = useState<AppConfig | null>(null)

  useEffect(() => {
    let alive = true
    void window.api.getConfig().then((c) => alive && setCfg(c))
    const off = window.api.onConfig((c) => setCfg(c))
    return () => {
      alive = false
      off()
    }
  }, [])

  const update = useCallback((patch: ConfigPatch) => {
    void window.api.updateConfig(patch)
  }, [])

  return [cfg, update]
}

/** Тикает раз в секунду ровно на границе секунды, чтобы все часы менялись синхронно */
export function useNow(): Date {
  const [now, setNow] = useState(() => new Date())
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout>
    const tick = () => {
      const d = new Date()
      setNow(d)
      timer = setTimeout(tick, 1000 - d.getMilliseconds() + 5)
    }
    timer = setTimeout(tick, 1000 - new Date().getMilliseconds() + 5)
    return () => clearTimeout(timer)
  }, [])
  return now
}

export function useSystemDark(): boolean {
  const [dark, setDark] = useState(() => window.matchMedia('(prefers-color-scheme: dark)').matches)
  useEffect(() => {
    const mq = window.matchMedia('(prefers-color-scheme: dark)')
    const on = (e: MediaQueryListEvent) => setDark(e.matches)
    mq.addEventListener('change', on)
    return () => mq.removeEventListener('change', on)
  }, [])
  return dark
}

export function resolveDark(mode: AppConfig['theme']['mode'], systemDark: boolean): boolean {
  return mode === 'system' ? systemDark : mode === 'dark'
}

/**
 * Вариант для окна настроек: изменения применяются локально сразу (без задержки IPC),
 * а входящие broadcast-ы игнорируются, пока есть неподтверждённые изменения —
 * иначе при быстром наборе текста курсор в полях «прыгал» бы.
 */
export function useOptimisticConfig(): [AppConfig | null, (patch: ConfigPatch) => void, (cfg: AppConfig) => void] {
  const [cfg, setCfg] = useState<AppConfig | null>(null)
  const pending = useRef(0)

  useEffect(() => {
    let alive = true
    void window.api.getConfig().then((c) => alive && setCfg(c))
    const off = window.api.onConfig((c) => {
      if (pending.current === 0) setCfg(c)
    })
    return () => {
      alive = false
      off()
    }
  }, [])

  const update = useCallback((patch: ConfigPatch) => {
    setCfg((cur) => (cur ? normalizeConfig(mergeConfig(cur, patch)) : cur))
    pending.current++
    void window.api.updateConfig(patch).then((c) => {
      pending.current--
      if (pending.current === 0) setCfg(c)
    })
  }, [])

  return [cfg, update, setCfg]
}
