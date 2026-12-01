import type { AppConfig } from '../shared/config'
import { isDnd } from '../shared/config'
import { dateKey, itemsForDay, type AgendaItem, type EventsSnapshot, type NotifyCard } from '../shared/events'

export type { NotifyCard }

const GRACE = 2 * 60_000

/**
 * Раз в 20 секунд проверяет ближайшие события и выдаёт карточки за N минут до начала.
 * В режиме «Не беспокоить» напоминания не показываются (и не всплывают потом пачкой).
 */
export class Reminders {
  cards: NotifyCard[] = []
  private fired = new Set<string>()
  private snoozed = new Map<string, { item: AgendaItem; at: number }>()
  private timer: NodeJS.Timeout | null = null

  constructor(
    private getCfg: () => AppConfig,
    private getSnap: () => EventsSnapshot,
    private onCards: (cards: NotifyCard[]) => void,
    /** Глушить ли напоминание сейчас (например, идёт сессия фокуса, а у события нет видеозвонка) */
    private isMuted: (it: AgendaItem) => boolean = () => false
  ) {}

  start(): void {
    this.timer = setInterval(() => this.tick(), 20_000)
    setTimeout(() => this.tick(), 3000)
  }

  stop(): void {
    if (this.timer) clearInterval(this.timer)
  }

  private toCard(it: AgendaItem, lead: number): NotifyCard {
    return {
      id: `${it.id}|${lead}|${Date.now()}`,
      itemId: it.id,
      title: it.title,
      start: it.start ?? Date.now(),
      end: it.end ?? it.start ?? Date.now(),
      color: it.color,
      sourceName: it.sourceName,
      location: it.location,
      joinUrl: it.joinUrl,
      joinService: it.joinService,
      lead,
      createdAt: Date.now()
    }
  }

  private push(card: NotifyCard): void {
    this.cards = [...this.cards.filter((c) => c.itemId !== card.itemId), card].slice(-4)
    this.onCards(this.cards)
  }

  tick(now = Date.now()): void {
    const cfg = this.getCfg()
    const n = cfg.notifications
    const dnd = isDnd(cfg, now)
    for (const [id, s] of this.snoozed) {
      if (now >= s.at) {
        this.snoozed.delete(id)
        if (!dnd && n.enabled) this.push(this.toCard(s.item, -1))
      }
    }
    if (!n.enabled) return
    const snap = this.getSnap()
    const today = new Date(now)
    const keys = [dateKey(today), dateKey(new Date(today.getFullYear(), today.getMonth(), today.getDate() + 1))]
    for (const key of keys) {
      for (const it of itemsForDay(snap, cfg, key)) {
        if (it.done || it.allDay || it.start === undefined) continue
        for (const lead of n.leads) {
          const at = it.start - lead * 60_000
          const k = `${it.id}|${it.start}|${lead}`
          if (this.fired.has(k) || now < at || now - at > GRACE) continue
          this.fired.add(k)
          if (!dnd && !this.isMuted(it)) this.push(this.toCard(it, lead))
        }
      }
    }
  }

  /** Тестовая карточка из настроек */
  test(title: string): void {
    const start = Date.now() + 5 * 60_000
    this.push({
      id: `test|${Date.now()}`,
      itemId: 'test',
      title,
      start,
      end: start + 30 * 60_000,
      color: this.getCfg().calendar.localColor,
      sourceName: 'World Clock',
      location: '',
      joinUrl: 'https://meet.google.com/abc-defg-hij',
      joinService: 'Google Meet',
      lead: 5,
      createdAt: Date.now()
    })
  }

  action(id: string, action: 'dismiss' | 'snooze' | 'dismissAll'): void {
    if (action === 'dismissAll') this.cards = []
    else {
      const card = this.cards.find((c) => c.id === id)
      this.cards = this.cards.filter((c) => c.id !== id)
      if (card && action === 'snooze') {
        const cfg = this.getCfg()
        const snap = this.getSnap()
        const item = itemsForDay(snap, cfg, dateKey(new Date(card.start))).find((i) => i.id === card.itemId)
        if (item) this.snoozed.set(card.itemId, { item, at: Date.now() + 5 * 60_000 })
      }
    }
    this.onCards(this.cards)
  }
}
