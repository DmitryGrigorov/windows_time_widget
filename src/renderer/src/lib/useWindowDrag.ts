import { useRef, type PointerEvent } from 'react'

/** Сдвиг мыши, после которого нажатие считается перетаскиванием, а не кликом */
const DRAG_THRESHOLD = 4

/** Нажатие на кнопку, поле, ползунок — это не перетаскивание окна */
const isControl = (el: EventTarget | null) => !!(el as HTMLElement | null)?.closest?.('button, input, textarea, select, a, [role=button], [role=slider], .MuiSlider-root')

/** Нажатие пришлось на полосу прокрутки списка (.wcw-scroll): тянуть нужно список, а не окно */
function onScrollbar(e: PointerEvent<HTMLElement>): boolean {
  const sc = (e.target as HTMLElement | null)?.closest?.('.wcw-scroll') as HTMLElement | null
  if (!sc || sc.scrollHeight <= sc.clientHeight) return false
  const r = sc.getBoundingClientRect()
  // Ширина полосы в пикселях окна (rect учитывает CSS zoom, offsetWidth/clientWidth — нет)
  const bar = (sc.offsetWidth - sc.clientWidth) * (r.width / Math.max(1, sc.offsetWidth))
  return e.clientX >= r.right - bar - 1
}

/**
 * Ручное перетаскивание окна за любое место, кроме кнопок и полей (IPC widget:drag, позицию двигает main по курсору).
 * Системная drag-область (-webkit-app-region) не используется: она перехватывает правую кнопку мыши и вместо
 * меню виджета показывает системное меню окна «Восстановить / Переместить / Закрыть».
 */
let lastDragEnd = 0
/** Только что закончилось перетаскивание: отпускание мыши после него — не клик (например, по бейджу) */
export const draggedRecently = (): boolean => Date.now() - lastDragEnd < 350

/** handleOnly — тянуть можно только за элемент с data-drag-handle (ручка отдельной карточки, бейдж) */
export function useWindowDrag(disabled: boolean, handleOnly = false) {
  const drag = useRef<{ x: number; y: number; id: number; active: boolean } | null>(null)
  const raf = useRef(0)
  return {
    onPointerDown: (e: PointerEvent<HTMLElement>) => {
      if (e.button !== 0 || disabled || isControl(e.target) || onScrollbar(e)) return
      if (handleOnly && !(e.target as HTMLElement | null)?.closest?.('[data-drag-handle]')) return
      // Координаты окна: до начала перетаскивания окно неподвижно, а screenX зависит от масштаба экрана
      drag.current = { x: e.clientX, y: e.clientY, id: e.pointerId, active: false }
    },
    onPointerMove: (e: PointerEvent<HTMLElement>) => {
      const d = drag.current
      if (!d) return
      if (!d.active) {
        if (Math.hypot(e.clientX - d.x, e.clientY - d.y) < DRAG_THRESHOLD) return
        d.active = true
        e.currentTarget.setPointerCapture(d.id)
        window.api.drag('start')
        return
      }
      if (raf.current) return
      raf.current = requestAnimationFrame(() => {
        raf.current = 0
        window.api.drag('move')
      })
    },
    onPointerUp: (e: PointerEvent<HTMLElement>) => {
      const d = drag.current
      drag.current = null
      if (!d?.active) return
      e.currentTarget.releasePointerCapture(d.id)
      lastDragEnd = Date.now()
      window.api.drag('end')
    }
  }
}

/** Непрозрачность «Призрака»: тусклый, пока курсор в стороне (away) или под курсором (hover) */
export function ghostOpacity(w: { ghost: boolean; ghostWhen: 'away' | 'hover'; ghostOpacity: number }, hover: boolean): number {
  if (!w.ghost) return 1
  const dim = w.ghostWhen === 'away' ? !hover : hover
  return dim ? Math.max(0.05, w.ghostOpacity / 100) : 1
}
