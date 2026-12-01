import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from 'react'
import Box from '@mui/material/Box'
import Collapse from '@mui/material/Collapse'
import ExpandMoreRounded from '@mui/icons-material/ExpandMoreRounded'
import Paper from '@mui/material/Paper'
import Slider from '@mui/material/Slider'
import Switch from '@mui/material/Switch'
import Typography from '@mui/material/Typography'
import { useTheme } from '@mui/material/styles'

/**
 * Показывать ли пояснения (подзаголовки разделов и подсказки под настройками). По умолчанию выключено:
 * вкладка — это названия и переключатели, а пояснение любой строки видно во всплывающей подсказке при наведении.
 */
export const HintsContext = createContext(false)

/** «Развернуть все / Свернуть все»: n растёт при каждом нажатии, open — что сделать */
export const SectionsSignal = createContext<{ n: number; open: boolean }>({ n: 0, open: false })

const secKey = (title: string) => `wcw.section.${title}`

/**
 * Сворачиваемая карточка-секция Material 3: в свёрнутом виде — одна строка «значок + название»,
 * так что вкладка читается как короткий список разделов. Состояние запоминается (localStorage).
 */
export function Section({
  title,
  subtitle,
  action,
  children,
  icon,
  defaultOpen = false
}: {
  title: string
  subtitle?: string
  action?: ReactNode
  children: ReactNode
  icon?: ReactNode
  defaultOpen?: boolean
}) {
  const t = useTheme()
  const hints = useContext(HintsContext)
  const signal = useContext(SectionsSignal)
  const [open, setOpenState] = useState(() => {
    const saved = localStorage.getItem(secKey(title))
    return saved === null ? defaultOpen : saved === '1'
  })
  const setOpen = (v: boolean) => {
    setOpenState(v)
    localStorage.setItem(secKey(title), v ? '1' : '0')
  }
  const seen = useRef(signal.n)
  useEffect(() => {
    if (signal.n === seen.current) return
    seen.current = signal.n
    setOpen(signal.open)
  }, [signal.n])

  return (
    <Paper sx={{ borderRadius: 6, bgcolor: t.m3.surfaceContainerLow, border: `1px solid ${t.m3.outlineVariant}`, overflow: 'hidden' }}>
      <Box
        role="button"
        tabIndex={0}
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        onKeyDown={(e) => {
          if (e.target !== e.currentTarget || (e.key !== 'Enter' && e.key !== ' ')) return
          e.preventDefault()
          setOpen(!open)
        }}
        sx={{
          // Шапка не переносится: значок слева и стрелка справа всегда на месте; в узком окне
          // переносится только действие — под текст, внутри средней колонки
          display: 'flex',
          alignItems: 'center',
          gap: 1.5,
          px: 2.5,
          py: 1.5,
          cursor: 'pointer',
          userSelect: 'none',
          transition: 'background-color .15s',
          '&:hover': { bgcolor: t.m3.surfaceContainer },
          '&:focus-visible': { outline: `2px solid ${t.m3.primary}`, outlineOffset: -2 }
        }}
      >
        {icon && (
          <Box
            sx={{
              width: 36,
              height: 36,
              flexShrink: 0,
              borderRadius: 3,
              display: 'grid',
              placeItems: 'center',
              bgcolor: open ? t.m3.primaryContainer : t.m3.surfaceContainerHigh,
              color: open ? t.m3.onPrimaryContainer : t.m3.onSurfaceVariant,
              transition: 'background-color .2s, color .2s',
              '& svg': { fontSize: 20 }
            }}
          >
            {icon}
          </Box>
        )}
        <Box sx={{ flex: 1, minWidth: 0, display: 'flex', alignItems: 'center', flexWrap: 'wrap', columnGap: 1.5, rowGap: 1 }}>
          {/* Тексту — не меньше 220 px: иначе действие уходит строкой ниже, а не дробит заголовок по словам */}
          <Box sx={{ flex: '1 1 220px', minWidth: 0 }}>
            <Typography variant="subtitle1" title={!hints && subtitle ? subtitle : undefined} sx={{ fontWeight: 600, color: t.m3.onSurface, lineHeight: 1.3 }}>
              {title}
            </Typography>
            {hints && open && subtitle && (
              <Typography variant="body2" sx={{ color: t.m3.onSurfaceVariant, mt: 0.25 }}>
                {subtitle}
              </Typography>
            )}
          </Box>
          {open && action && (
            <Box onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.stopPropagation()} sx={{ flexShrink: 0, maxWidth: '100%' }}>
              {action}
            </Box>
          )}
        </Box>
        <ExpandMoreRounded sx={{ color: t.m3.onSurfaceVariant, flexShrink: 0, transform: open ? 'rotate(180deg)' : 'none', transition: 'transform .2s' }} />
      </Box>
      <Collapse in={open} timeout={180} unmountOnExit>
        <Box sx={{ display: 'flex', flexDirection: 'column', gap: 1.5, px: 2.5, pb: 2.5, pt: 0.5 }}>{children}</Box>
      </Collapse>
    </Paper>
  )
}

/** Строка настройки: подпись слева, контрол справа */
export function Row({ label, hint, children }: { label: ReactNode; hint?: ReactNode; children: ReactNode }) {
  const t = useTheme()
  const hints = useContext(HintsContext)
  return (
    <Box title={!hints && typeof hint === 'string' ? hint : undefined} sx={{ display: 'flex', alignItems: 'center', flexWrap: 'wrap', columnGap: 2, rowGap: 0.75, minHeight: 40 }}>
      <Box sx={{ flex: '1 1 200px', minWidth: 0 }}>
        <Typography variant="body1" sx={{ color: t.m3.onSurface }}>
          {label}
        </Typography>
        {hints && hint && (
          <Typography variant="body2" sx={{ color: t.m3.onSurfaceVariant }}>
            {hint}
          </Typography>
        )}
      </Box>
      {/* Контрол не шире карточки: длинные списки и группы кнопок сжимаются или переносятся, а не вылезают за край */}
      <Box sx={{ flex: '0 1 auto', minWidth: 0, maxWidth: '100%', ml: 'auto', display: 'flex', alignItems: 'center', flexWrap: 'wrap', gap: 1, '& .MuiSelect-root, & .MuiInputBase-root': { maxWidth: '100%' }, '& .MuiToggleButtonGroup-root': { flexWrap: 'wrap' } }}>{children}</Box>
    </Box>
  )
}

export function SwitchRow({ label, hint, checked, onChange }: { label: ReactNode; hint?: ReactNode; checked: boolean; onChange: (v: boolean) => void }) {
  return (
    <Row label={label} hint={hint}>
      <Switch checked={checked} onChange={(_, v) => onChange(v)} />
    </Row>
  )
}

export function SliderRow({
  label,
  hint,
  value,
  min,
  max,
  step = 1,
  unit = '',
  onChange
}: {
  label: ReactNode
  hint?: ReactNode
  value: number
  min: number
  max: number
  step?: number
  unit?: string
  onChange: (v: number) => void
}) {
  const t = useTheme()
  const hints = useContext(HintsContext)
  return (
    <Box title={!hints && typeof hint === 'string' ? hint : undefined}>
      <Box sx={{ display: 'flex', alignItems: 'baseline', justifyContent: 'space-between' }}>
        <Typography variant="body1" sx={{ color: t.m3.onSurface }}>
          {label}
        </Typography>
        <Typography variant="body2" sx={{ color: t.m3.primary, fontWeight: 600, fontVariantNumeric: 'tabular-nums' }}>
          {value}
          {unit}
        </Typography>
      </Box>
      {hints && hint && (
        <Typography variant="body2" sx={{ color: t.m3.onSurfaceVariant }}>
          {hint}
        </Typography>
      )}
      <Box sx={{ px: 1 }}>
        <Slider value={value} min={min} max={max} step={step} onChange={(_, v) => onChange(v as number)} valueLabelDisplay="auto" />
      </Box>
    </Box>
  )
}

export const FONT_WEIGHTS = [
  { value: 100, label: 'Thin 100' },
  { value: 200, label: 'ExtraLight 200' },
  { value: 300, label: 'Light 300' },
  { value: 400, label: 'Regular 400' },
  { value: 500, label: 'Medium 500' },
  { value: 600, label: 'SemiBold 600' },
  { value: 700, label: 'Bold 700' },
  { value: 800, label: 'ExtraBold 800' },
  { value: 900, label: 'Black 900' }
]
