import { app, powerMonitor } from 'electron'
import { existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { activeProfile, type AppConfig, type PomoCommand } from '../shared/config'
import {
  elapsedMs,
  IDLE_STATE,
  isBreakPhase,
  isFocusPhase,
  remainingMs,
  type PauseReason,
  type PomoPhase,
  type PomoSession,
  type PomoTask,
  type PomodoroState
} from '../shared/pomodoro'

interface Persisted {
  state: PomodoroState
  history: PomoSession[]
}

export interface EngineHooks {
  getCfg: () => AppConfig
  onState: (s: PomodoroState) => void
  /** Конец фазы: звук и т.п. */
  onPhaseEnd: (finished: PomoPhase, next: PomoPhase) => void
  /** Завершена сессия фокуса: лог в календарь, автоотметка задачи */
  onSession: (session: PomoSession, state: PomodoroState) => void
}

const HISTORY_DAYS = 120

/**
 * Движок Pomodoro. Источник истины — отметки времени (startedAt + accumulated), а не счётчик тиков:
 * setTimeout лишь будит движок к концу фазы и перепроверяет остаток по Date.now(), так что при нагрузке
 * на CPU, сне системы и паузах отсчёт не уплывает. Состояние и история — в pomodoro.json.
 */
export class PomodoroEngine {
  readonly path = join(app.getPath('userData'), 'pomodoro.json')
  state: PomodoroState = { ...IDLE_STATE }
  history: PomoSession[] = []
  private timer: NodeJS.Timeout | null = null
  private afkTimer: NodeJS.Timeout | null = null
  private saveTimer: NodeJS.Timeout | null = null

  constructor(private h: EngineHooks) {
    if (existsSync(this.path)) {
      try {
        const raw = JSON.parse(readFileSync(this.path, 'utf8')) as Partial<Persisted>
        this.history = Array.isArray(raw.history) ? raw.history.filter((x) => x && typeof x.start === 'number') : []
        if (raw.state && typeof raw.state.phase === 'string') {
          // После перезапуска таймер не продолжает тикать сам — восстанавливаем на паузе
          const s = { ...IDLE_STATE, ...raw.state }
          if (s.running) {
            s.accumulated = elapsedMs(s)
            s.running = false
            s.pausedReason = 'user'
          }
          this.state = s
        }
      } catch (err) {
        console.error('pomodoro.json повреждён', err)
      }
    }
  }

  // ---------------------------------------------------------------- системные события
  attachSystem(): void {
    powerMonitor.on('lock-screen', () => this.systemPause('lock'))
    powerMonitor.on('suspend', () => this.systemPause('suspend'))
    powerMonitor.on('unlock-screen', () => this.systemResume('lock'))
    powerMonitor.on('resume', () => {
      this.systemResume('suspend')
      this.check()
    })
    // AFK-детектор: системный счётчик бездействия (мышь/клавиатура), раз в 10 секунд
    this.afkTimer = setInterval(() => this.checkAfk(), 10_000)
  }

  private systemPause(reason: Exclude<PauseReason, '' | 'user'>): void {
    const cfg = this.h.getCfg()
    if (!this.state.running || !isFocusPhase(this.state.phase)) return
    if (reason === 'lock' && !cfg.pomodoro.pauseOnLock) return
    if (reason === 'afk' && !cfg.pomodoro.pauseOnAfk) return
    this.pause(reason)
  }

  private systemResume(reason: PauseReason): void {
    if (!this.state.running && this.state.pausedReason === reason) this.resume()
  }

  private checkAfk(): void {
    const cfg = this.h.getCfg()
    const idleSec = powerMonitor.getSystemIdleTime()
    const s = this.state
    if (s.running && isFocusPhase(s.phase) && cfg.pomodoro.pauseOnAfk && idleSec >= cfg.pomodoro.afkMinutes * 60) {
      // Время бездействия не считается фокусом — вычитаем его
      const idleMs = idleSec * 1000
      this.pause('afk')
      this.state = { ...this.state, accumulated: Math.max(0, this.state.accumulated - idleMs) }
      this.emit()
    } else if (!s.running && s.pausedReason === 'afk' && idleSec < 5) {
      this.resume()
    }
  }

  // ---------------------------------------------------------------- команды
  command(cmd: PomoCommand, task?: PomoTask | null): void {
    switch (cmd) {
      case 'start':
        if (task !== undefined) this.setTask(task, false)
        if (this.state.phase === 'idle') this.begin(this.focusPhase(), true)
        else if (!this.state.running) this.resume()
        else if (task) this.emit()
        break
      case 'toggle':
        if (this.state.phase === 'idle') this.begin(this.focusPhase(), true)
        else if (this.state.running) this.pause('user')
        else this.resume()
        break
      case 'pause':
        this.pause('user')
        break
      case 'resume':
        this.resume()
        break
      case 'reset':
        this.reset()
        break
      case 'skip':
        this.finish(false)
        break
      case 'stopFlow':
        if (this.state.phase === 'flow') this.finish(true)
        break
      case 'setTask':
        this.setTask(task ?? null, true)
        break
      case 'focus':
        // Простая карточка: «Фокус» / «Перерыв» готовят фазу на паузе, «▶» её запускает
        if (this.state.phase === 'idle' || !isFocusPhase(this.state.phase)) this.begin(this.focusPhase(), false)
        break
      case 'break':
        if (!isBreakPhase(this.state.phase)) this.begin('short', false)
        break
      case 'plus':
      case 'minus':
        this.adjust(cmd === 'plus' ? 1 : -1)
        break
    }
  }

  /** ± к длительности текущей фазы: шаг 5 минут (1 минута для коротких фаз), не меньше минуты и уже прошедшего */
  private adjust(dir: 1 | -1): void {
    if (this.state.phase === 'idle') this.begin(this.focusPhase(), false)
    const s = this.state
    if (s.duration <= 0) return
    const min = Math.round(s.duration / 60_000)
    const step = min > 10 || (dir > 0 && min >= 10) ? 5 : 1
    const target = dir > 0 ? (min % step ? Math.ceil(min / step) * step : min + step) : min % step ? Math.floor(min / step) * step : min - step
    const next = Math.max(1, Math.min(240, target)) * 60_000
    if (next <= elapsedMs(s) + 30_000 && dir < 0) return
    this.state = { ...s, duration: next }
    this.emit()
  }

  private focusPhase(): PomoPhase {
    return activeProfile(this.h.getCfg()).flow ? 'flow' : 'work'
  }

  private phaseDuration(phase: PomoPhase): number {
    const p = activeProfile(this.h.getCfg())
    const min = phase === 'work' ? p.work : phase === 'short' ? p.short : phase === 'long' ? p.long : 0
    return min * 60_000
  }

  private begin(phase: PomoPhase, running: boolean, duration = this.phaseDuration(phase)): void {
    const now = Date.now()
    this.state = {
      ...this.state,
      phase,
      running,
      startedAt: now,
      accumulated: 0,
      duration,
      phaseStartedAt: now,
      pausedReason: running ? '' : 'user',
      profileId: this.h.getCfg().pomodoro.profileId
    }
    this.emit()
  }

  private pause(reason: PauseReason): void {
    if (!this.state.running) return
    this.state = { ...this.state, running: false, accumulated: elapsedMs(this.state), pausedReason: reason }
    this.emit()
  }

  private resume(): void {
    if (this.state.running || this.state.phase === 'idle') return
    this.state = { ...this.state, running: true, startedAt: Date.now(), pausedReason: '' }
    this.emit()
  }

  reset(): void {
    this.state = { ...IDLE_STATE, task: this.state.task, taskSessions: this.state.taskSessions, profileId: this.h.getCfg().pomodoro.profileId }
    this.emit()
  }

  private setTask(task: PomoTask | null, emit: boolean): void {
    const same = task && this.state.task && task.title === this.state.task.title && task.noteId === this.state.task.noteId
    this.state = { ...this.state, task: task && (task.title || task.tag) ? task : null, taskSessions: same ? this.state.taskSessions : 0 }
    if (emit) this.emit()
  }

  /** Завершить фазу (по таймеру, «Пропустить» или «Стоп» во Flowtime) и перейти к следующей */
  private finish(countIt: boolean): void {
    const s = this.state
    if (s.phase === 'idle') return
    const cfg = this.h.getCfg()
    const p = activeProfile(cfg)
    const now = Date.now()
    const worked = elapsedMs(s, now)
    let next: PomoPhase = 'idle'
    let nextDuration = 0
    let running = false

    if (isFocusPhase(s.phase)) {
      if (countIt && worked >= 60_000) {
        const session: PomoSession = { start: s.phaseStartedAt, end: now, ms: worked, kind: s.phase === 'flow' ? 'flow' : 'work', title: s.task?.title ?? '', tag: s.task?.tag ?? '' }
        this.history.push(session)
        this.state = { ...this.state, completedInSet: s.phase === 'work' ? s.completedInSet + 1 : s.completedInSet, taskSessions: s.taskSessions + 1 }
        this.h.onSession(session, this.state)
      }
      if (s.phase === 'flow') {
        next = 'flowBreak'
        nextDuration = Math.max(60_000, Math.round((worked * p.flowRatio) / 100 / 60_000) * 60_000)
      } else {
        const long = this.state.completedInSet > 0 && this.state.completedInSet % p.cycles === 0
        next = long ? 'long' : 'short'
        nextDuration = this.phaseDuration(next)
      }
      running = cfg.pomodoro.autoStartBreaks
    } else {
      if (s.phase === 'long') this.state = { ...this.state, completedInSet: 0 }
      next = this.focusPhase()
      nextDuration = this.phaseDuration(next)
      running = cfg.pomodoro.autoStartWork
    }
    this.h.onPhaseEnd(s.phase, next)
    this.begin(next, running, nextDuration)
  }

  /** Проверка конца фазы по реальному времени */
  check(): void {
    const s = this.state
    if (s.running && s.duration > 0 && remainingMs(s) <= 0) this.finish(true)
  }

  private schedule(): void {
    if (this.timer) clearTimeout(this.timer)
    this.timer = null
    const s = this.state
    if (!s.running || s.duration <= 0) return
    // Просыпаемся чуть позже конца фазы; длинные интервалы дробим, чтобы не зависеть от точности таймеров ОС
    const wait = Math.min(remainingMs(s) + 50, 60_000)
    this.timer = setTimeout(() => {
      this.check()
      this.schedule()
    }, wait)
  }

  private emit(): void {
    this.schedule()
    this.h.onState(this.state)
    this.scheduleSave()
  }

  clearHistory(): void {
    this.history = []
    this.scheduleSave()
  }

  private scheduleSave(): void {
    if (this.saveTimer) clearTimeout(this.saveTimer)
    this.saveTimer = setTimeout(() => this.flush(), 500)
  }

  flush(): void {
    if (this.saveTimer) clearTimeout(this.saveTimer)
    this.saveTimer = null
    const cutoff = Date.now() - HISTORY_DAYS * 86_400_000
    this.history = this.history.filter((x) => x.end >= cutoff)
    try {
      mkdirSync(dirname(this.path), { recursive: true })
      const data: Persisted = { state: this.state, history: this.history }
      writeFileSync(`${this.path}.tmp`, JSON.stringify(data), 'utf8')
      renameSync(`${this.path}.tmp`, this.path)
    } catch (err) {
      console.error('Не удалось сохранить pomodoro.json', err)
    }
  }

  stop(): void {
    if (this.timer) clearTimeout(this.timer)
    if (this.afkTimer) clearInterval(this.afkTimer)
    this.flush()
  }
}
