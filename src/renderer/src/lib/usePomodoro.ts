import { createContext, useContext, useEffect, useState } from 'react'
import { IDLE_STATE, type PomodoroState } from '../../../shared/pomodoro'

/** Состояние таймера из main (меняется только по событиям: старт, пауза, смена фазы) */
export function usePomodoro(): PomodoroState {
  const [s, setS] = useState<PomodoroState>(IDLE_STATE)
  useEffect(() => {
    let alive = true
    void window.api.getPomodoro().then((x) => alive && setS(x))
    const off = window.api.onPomodoro(setS)
    return () => {
      alive = false
      off()
    }
  }, [])
  return s
}

/** Контекст, чтобы кнопка «▶ Фокус» в строках повестки знала о таймере без пробрасывания props */
export const PomodoroContext = createContext<{ state: PomodoroState; enabled: boolean } | null>(null)
export const usePomodoroContext = () => useContext(PomodoroContext)
