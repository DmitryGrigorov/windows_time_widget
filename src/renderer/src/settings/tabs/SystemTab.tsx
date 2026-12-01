import { useEffect, useState } from 'react'
import RocketLaunchRoundedSec from '@mui/icons-material/RocketLaunchRounded'
import KeyboardRoundedSec from '@mui/icons-material/KeyboardRounded'
import LayersRoundedSec from '@mui/icons-material/LayersRounded'
import SaveRoundedSec from '@mui/icons-material/SaveRounded'
import Alert from '@mui/material/Alert'
import Box from '@mui/material/Box'
import Button from '@mui/material/Button'
import Chip from '@mui/material/Chip'
import TextField from '@mui/material/TextField'
import Dialog from '@mui/material/Dialog'
import DialogActions from '@mui/material/DialogActions'
import DialogContent from '@mui/material/DialogContent'
import DialogTitle from '@mui/material/DialogTitle'
import Snackbar from '@mui/material/Snackbar'
import ToggleButton from '@mui/material/ToggleButton'
import ToggleButtonGroup from '@mui/material/ToggleButtonGroup'
import Typography from '@mui/material/Typography'
import { useTheme } from '@mui/material/styles'
import CenterFocusStrongRounded from '@mui/icons-material/CenterFocusStrongRounded'
import DesktopWindowsRounded from '@mui/icons-material/DesktopWindowsRounded'
import FileDownloadRounded from '@mui/icons-material/FileDownloadRounded'
import FileUploadRounded from '@mui/icons-material/FileUploadRounded'
import FlipToFrontRounded from '@mui/icons-material/FlipToFrontRounded'
import RestartAltRounded from '@mui/icons-material/RestartAltRounded'
import WebAssetRounded from '@mui/icons-material/WebAssetRounded'
import { DEFAULT_CONFIG, type AppConfig, type ConfigPatch, type WindowLevel } from '@shared/config'
import { Row, Section, SliderRow, SwitchRow } from '../ui'
import { tr } from '@shared/i18n'
import { UpdatesSection } from './Updates'

type HotkeyName = keyof AppConfig['hotkeys']

/** Перевод события клавиатуры в строку Electron Accelerator: «Ctrl+Alt+W» */
function toAccelerator(e: React.KeyboardEvent): string | null {
  const k = e.key
  if (['Control', 'Alt', 'Shift', 'Meta'].includes(k)) return null
  const named: Record<string, string> = { ArrowUp: 'Up', ArrowDown: 'Down', ArrowLeft: 'Left', ArrowRight: 'Right', ' ': 'Space', Escape: 'Esc', Enter: 'Enter', Tab: 'Tab', Home: 'Home', End: 'End', PageUp: 'PageUp', PageDown: 'PageDown', Insert: 'Insert' }
  let key = named[k] ?? ''
  if (!key && /^F\d{1,2}$/.test(k)) key = k
  if (!key && e.code.startsWith('Key')) key = e.code.slice(3)
  if (!key && e.code.startsWith('Digit')) key = e.code.slice(5)
  if (!key) return null
  const mods = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Super'].filter(Boolean)
  if (!mods.length && !/^F\d{1,2}$/.test(key)) return null
  return [...mods, key].join('+')
}

function HotkeyRow({ cfg, update, name, label }: { cfg: AppConfig; update: (p: ConfigPatch) => void; name: HotkeyName; label: string }) {
  const [status, setStatus] = useState<string>('off')
  const value = cfg.hotkeys[name]
  useEffect(() => {
    const t = setTimeout(() => void window.api.getHotkeyStatus().then((s) => setStatus(s[name])), 300)
    return () => clearTimeout(t)
  }, [value, name])
  const chip =
    status === 'ok' ? <Chip size="small" color="success" variant="outlined" label={tr('Работает')} /> :
    status === 'busy' ? <Chip size="small" color="warning" variant="outlined" label={tr('Занято другой программой')} /> :
    status === 'invalid' ? <Chip size="small" color="error" variant="outlined" label={tr('Неверное сочетание')} /> : null
  return (
    <Row label={label}>
      {chip}
      <TextField
        size="small"
        value={value}
        placeholder={tr('Не назначено')}
        onKeyDown={(e) => {
          e.preventDefault()
          if (e.key === 'Backspace' || e.key === 'Delete') return update({ hotkeys: { [name]: '' } })
          const acc = toAccelerator(e)
          if (acc) update({ hotkeys: { [name]: acc } })
        }}
        inputProps={{ readOnly: true, style: { cursor: 'pointer', textAlign: 'center', fontFamily: 'Roboto Mono, monospace' } }}
        sx={{ width: 190 }}
      />
    </Row>
  )
}

export function SystemTab({ cfg, update, replace }: { cfg: AppConfig; update: (p: ConfigPatch) => void; replace: (c: AppConfig) => void }) {
  const t = useTheme()
  const [path, setPath] = useState('')
  const [toast, setToast] = useState<string | null>(null)
  const [confirmReset, setConfirmReset] = useState(false)
  useEffect(() => {
    void window.api.configPath().then(setPath)
  }, [])
  const w = cfg.window

  return (
    <>
      <Section icon={<RocketLaunchRoundedSec />} title={tr('Запуск')}>
        <SwitchRow
          label={tr('Автозапуск при входе в Windows')}
          hint={tr('Запись в реестр (HKCU, раздел Run); при автозапуске открывается только виджет и значок в трее')}
          checked={cfg.system.autostart}
          onChange={(v) => update({ system: { autostart: v } })}
        />
      </Section>

      <Section icon={<KeyboardRoundedSec />} title={tr('Горячие клавиши')} subtitle={tr('Глобальные: работают из любой программы. Нажмите поле и затем сочетание; Backspace — очистить')}>
        <HotkeyRow cfg={cfg} update={update} name="cycleMode" label={tr('Переключить режим виджета (1 → 4)')} />
        <HotkeyRow cfg={cfg} update={update} name="quickAdd" label={tr('Быстрое событие / напоминание')} />
        <HotkeyRow cfg={cfg} update={update} name="flyout" label={tr('Всплывающий календарь у трея')} />
        <HotkeyRow cfg={cfg} update={update} name="pomodoroToggle" label={tr('Pomodoro: старт / пауза')} />
        <HotkeyRow cfg={cfg} update={update} name="pomodoroWindow" label={tr('Показать/скрыть мини-таймер')} />
      </Section>

      <Section icon={<LayersRoundedSec />} defaultOpen title={tr('Поведение окна')}>
        <Row label={tr('Уровень отображения')}>
          <ToggleButtonGroup exclusive size="small" value={w.level} onChange={(_, v: WindowLevel | null) => v && update({ window: { level: v } })}>
            <ToggleButton value="top" sx={{ gap: 1, px: 1.5 }}>
              <FlipToFrontRounded fontSize="small" /> {tr('Поверх всех')}
            </ToggleButton>
            <ToggleButton value="normal" sx={{ gap: 1, px: 1.5 }}>
              <WebAssetRounded fontSize="small" /> {tr('Обычное')}
            </ToggleButton>
            <ToggleButton value="desktop" sx={{ gap: 1, px: 1.5 }}>
              <DesktopWindowsRounded fontSize="small" /> {tr('Рабочий стол')}
            </ToggleButton>
          </ToggleButtonGroup>
        </Row>
        <SwitchRow
          label={tr('Закрепить позицию')}
          hint={tr('Виджет нельзя случайно перетащить; клики и правая кнопка мыши продолжают работать')}
          checked={w.locked}
          onChange={(v) => update({ window: { locked: v } })}
        />
        <SwitchRow
          label={tr('Клики сквозь виджет')}
          hint={tr('Виджет не реагирует на мышь — клики проходят к окнам под ним. Выключить можно здесь или в меню значка в трее')}
          checked={w.clickThrough}
          onChange={(v) => update({ window: { clickThrough: v } })}
        />
        <Row label={tr('Виджет пропал?')} hint={tr('Показывает виджет, возвращает его в центр экрана, снимает закрепление и «клики сквозь»')}>
          <Button variant="outlined" startIcon={<CenterFocusStrongRounded />} onClick={() => window.api.resetPosition()}>
            {tr('Вернуть виджет на экран')}
          </Button>
        </Row>
        <Row label={tr('Режим «Призрака»')} hint={tr('Виджет полупрозрачный, чтобы не отвлекать')}>
          <ToggleButtonGroup
            exclusive
            size="small"
            value={!w.ghost ? 'off' : w.ghostWhen}
            onChange={(_, v: 'off' | 'away' | 'hover' | null) => v && update({ window: v === 'off' ? { ghost: false } : { ghost: true, ghostWhen: v } })}
          >
            <ToggleButton value="off" sx={{ px: 1.5 }}>
              {tr('Выключен')}
            </ToggleButton>
            <ToggleButton value="away" sx={{ px: 1.5 }} title={tr('Тусклый, пока курсор в стороне; при наведении — яркий')}>
              {tr('Яркий при наведении')}
            </ToggleButton>
            <ToggleButton value="hover" sx={{ px: 1.5 }} title={tr('Почти прозрачный, когда над ним курсор')}>
              {tr('Тусклый под курсором')}
            </ToggleButton>
          </ToggleButtonGroup>
        </Row>
        {w.ghost && (
          <SliderRow label={w.ghostWhen === 'away' ? tr('Непрозрачность, пока курсор в стороне') : tr('Непрозрачность под курсором')} value={w.ghostOpacity} min={5} max={80} unit=" %" onChange={(v) => update({ window: { ghostOpacity: v } })} />
        )}
      </Section>

      <UpdatesSection cfg={cfg} update={update} />

      <Section icon={<SaveRoundedSec />} title={tr('Настройки')} subtitle={tr('Все изменения сохраняются автоматически и сразу применяются к виджету')}>
        <Box sx={{ p: 1.5, borderRadius: 3, bgcolor: t.m3.surfaceContainer, fontFamily: 'Roboto Mono, monospace', fontSize: 13, wordBreak: 'break-all', color: t.m3.onSurfaceVariant }}>
          {path}
        </Box>
        <Box sx={{ display: 'flex', gap: 1.5, flexWrap: 'wrap' }}>
          <Button
            variant="contained"
            disableElevation
            startIcon={<FileDownloadRounded />}
            onClick={async () => {
              const p = await window.api.exportConfig()
              if (p) setToast(tr('Сохранено: {path}', { path: p }))
            }}
          >
            {tr('Экспорт в JSON')}
          </Button>
          <Button
            variant="outlined"
            startIcon={<FileUploadRounded />}
            onClick={async () => {
              const c = await window.api.importConfig()
              if (c) {
                replace(c)
                setToast(tr('Настройки импортированы'))
              }
            }}
          >
            {tr('Импорт из JSON')}
          </Button>
          <Box sx={{ flex: 1 }} />
          <Button color="error" startIcon={<RestartAltRounded />} onClick={() => setConfirmReset(true)}>
            {tr('Сбросить всё')}
          </Button>
        </Box>
      </Section>

      <Typography variant="body2" sx={{ color: t.m3.onSurfaceVariant, textAlign: 'center' }}>
        World Clock Widget · Electron + React + MUI · Material You
      </Typography>

      <Dialog open={confirmReset} onClose={() => setConfirmReset(false)} PaperProps={{ sx: { borderRadius: 7, p: 1, bgcolor: t.m3.surfaceContainerHigh } }}>
        <DialogTitle>{tr('Сбросить настройки?')}</DialogTitle>
        <DialogContent>
          <Typography>{tr('Города, тема, шрифты и компоновка вернутся к значениям по умолчанию. Автозапуск и позиция окна сохранятся.')}</Typography>
        </DialogContent>
        <DialogActions>
          <Button onClick={() => setConfirmReset(false)}>{tr('Отмена')}</Button>
          <Button
            color="error"
            onClick={async () => {
              setConfirmReset(false)
              const next = await window.api.replaceConfig({ ...structuredClone(DEFAULT_CONFIG), window: { ...DEFAULT_CONFIG.window, x: w.x, y: w.y }, system: cfg.system })
              replace(next)
            }}
          >
            {tr('Сбросить')}
          </Button>
        </DialogActions>
      </Dialog>

      <Snackbar open={!!toast} autoHideDuration={4000} onClose={() => setToast(null)} anchorOrigin={{ vertical: 'bottom', horizontal: 'center' }}>
        <Alert severity="success" variant="filled" onClose={() => setToast(null)} sx={{ borderRadius: 2 }}>
          {toast}
        </Alert>
      </Snackbar>
    </>
  )
}
