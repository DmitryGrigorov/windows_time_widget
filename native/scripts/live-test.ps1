# Живой функциональный тест виджета: настоящая мышь и настоящие окна.
# Два прогона — основной виджет и «Отдельные карточки» (бейджи часов, календаря и Pomodoro, вертикальные):
#  - «Призрак вдали»: тусклый, пока курсор в стороне, яркий под курсором (у карточек — каждая сама по себе);
#  - бейдж раскрывается кликом и сворачивается кнопкой;
#  - значок «клики сквозь»: включает, виджет тусклый и под курсором, зажатый Ctrl возвращает, им же выключается.
#
#   powershell -ExecutionPolicy Bypass -File scripts\live-test.ps1 [-Exe <exe>] [-Config <config.json>] [-Only widget|free]
#
# Своя папка настроек и своё имя «единственного экземпляра» — запущенную копию пользователя тест не трогает.
# Состояние программа пишет сама (WCW_TEST_STATE). Двигает настоящий курсор ~1 мин и возвращает его на место.
param(
    [string]$Exe = (Join-Path $PSScriptRoot '..\target\debug\windows-time-widget.exe'),
    [string]$Config = '',
    [string]$Only = ''
)
$ErrorActionPreference = 'Stop'

Add-Type @'
using System; using System.Runtime.InteropServices;
public static class LiveMouse {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  public static void Click(int x, int y) { SetCursorPos(x, y); System.Threading.Thread.Sleep(150); mouse_event(2, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(60); mouse_event(4, 0, 0, 0, UIntPtr.Zero); }
  public static void Ctrl(bool down) { keybd_event(0x11, 0, down ? 0u : 2u, UIntPtr.Zero); }
}
'@
$saved = New-Object LiveMouse+POINT
[LiveMouse]::GetCursorPos([ref]$saved) | Out-Null
$script:fails = 0
function Check([string]$name, [bool]$ok, [string]$detail = '') {
    if ($ok) { "PASS  $name" } else { "FAIL  $name  $detail"; $script:fails++ }
}
function Set-Prop($o, $name, $value) { if ($o.PSObject.Properties[$name]) { $o.$name = $value } else { $o | Add-Member -NotePropertyName $name -NotePropertyValue $value } }
function Center($h) { [int](($h.x0 + $h.x1) / 2), [int](($h.y0 + $h.y1) / 2) }
function Away { [LiveMouse]::SetCursorPos(20, 900) | Out-Null }

# Состояние основного окна (`state.txt`) и окон карточек (`state.txt.cards`)
function Read-State($file) {
    $s = @{ hits = @(); cards = @{} }
    if (-not (Test-Path $file)) { return $s }
    foreach ($line in (Get-Content $file)) {
        $f = $line -split "`t"
        switch ($f[0]) {
            'hit' {
                if ($f.Count -eq 7) { $s.hits += [pscustomobject]@{ card = $f[1]; action = $f[2]; x0 = [int]$f[3]; y0 = [int]$f[4]; x1 = [int]$f[5]; y1 = [int]$f[6] } }
                else { $s.hits += [pscustomobject]@{ card = ''; action = $f[1]; x0 = [int]$f[2]; y0 = [int]$f[3]; x1 = [int]$f[4]; y1 = [int]$f[5] } }
            }
            'card' { $c = @{}; foreach ($kv in $f[2..($f.Count - 1)]) { $k, $v = $kv -split '=', 2; $c[$k] = $v }; $s.cards[$f[1]] = $c }
            default { $s[$f[0]] = ($f[1..($f.Count - 1)] -join "`t") }
        }
    }
    $s
}
function Wait-State($file, [scriptblock]$cond, [int]$ms = 2500) {
    $t = [Diagnostics.Stopwatch]::StartNew()
    while ($t.ElapsedMilliseconds -lt $ms) { $s = Read-State $file; if (& $cond $s) { return $s }; Start-Sleep -Milliseconds 100 }
    Read-State $file
}

function Wait-Stable($file) {
    $prev = ''
    for ($i = 0; $i -lt 30; $i++) { Start-Sleep -Milliseconds 250; $s = Read-State $file; if ($s.size -and $s.size -eq $prev) { return $s }; $prev = $s.size }
    $s
}

function Start-Widget([string]$mode) {
    $work = Join-Path $env:TEMP "wcw-live-test-$PID-$mode"
    $data = Join-Path $work 'appdata\WorldClockWidgetNative'
    New-Item -ItemType Directory -Force $data | Out-Null
    $cfg = if ($Config) { Get-Content $Config -Raw | ConvertFrom-Json } else { [pscustomobject]@{} }
    foreach ($k in 'window', 'view', 'badges') { if (-not $cfg.PSObject.Properties[$k]) { Set-Prop $cfg $k ([pscustomobject]@{}) } }
    Set-Prop $cfg.window 'ghost' $true; Set-Prop $cfg.window 'ghostWhen' 'away'; Set-Prop $cfg.window 'clickThrough' $false
    Set-Prop $cfg.window 'locked' $false
    Set-Prop $cfg.window 'x' 400; Set-Prop $cfg.window 'y' 200
    foreach ($k in 'clocks', 'calendar', 'pomodoro') { Set-Prop $cfg.badges $k ([pscustomobject]@{ on = $true; vertical = $true }) }
    if (-not $cfg.PSObject.Properties['pomodoro']) { Set-Prop $cfg 'pomodoro' ([pscustomobject]@{}) }
    Set-Prop $cfg.pomodoro 'enabled' $true; Set-Prop $cfg.pomodoro 'visible' $true
    if ($mode -eq 'free') {
        Set-Prop $cfg.view 'mode' 'free'; Set-Prop $cfg.view 'showChecklist' $false
        # карточки рядом, слева направо
        Set-Prop $cfg 'cardWindows' ([pscustomobject]@{ clocks = @{ x = 400; y = 200 }; calendar = @{ x = 520; y = 200 }; pomodoro = @{ x = 640; y = 200 } })
    } elseif ($cfg.view.PSObject.Properties['mode'] -and $cfg.view.mode -eq 'free') { Set-Prop $cfg.view 'mode' 'month' }
    # без BOM: так файл пишет сама программа
    [IO.File]::WriteAllText((Join-Path $data 'config.json'), ($cfg | ConvertTo-Json -Depth 10), (New-Object Text.UTF8Encoding $false))
    $env:APPDATA = Join-Path $work 'appdata'
    $env:WCW_INSTANCE = "livetest-$PID"
    $env:WCW_TEST_STATE = Join-Path $work 'state.txt'
    $env:WCW_TEST_QUIT = Join-Path $work 'quit'
    $p = Start-Process $Exe -PassThru
    @{ p = $p; work = $work; state = $env:WCW_TEST_STATE; quit = $env:WCW_TEST_QUIT }
}
function Stop-Widget($w) {
    # штатный выход (как «Выход» в трее): так программа сохраняет данные и записывает счётчики покрытия
    New-Item -ItemType File -Force $w.quit | Out-Null
    if (-not $w.p.WaitForExit(15000)) { Stop-Process -Id $w.p.Id -Force }
    Start-Sleep -Milliseconds 400
    Remove-Item $w.work -Recurse -Force -ErrorAction SilentlyContinue
}

# --- основной виджет ---
function Test-Widget {
    '--- основной виджет ---'
    $w = Start-Widget 'widget'
    try {
        $f = $w.state
        $s = Wait-State $f { param($s) $s.hits.Count -gt 0 } 8000
        Check 'виджет запустился и пишет состояние' ($s.hits.Count -gt 0)
        if (-not $s.hits.Count) { return }
        $toggle = $s.hits | Where-Object action -eq 'ToggleClicks' | Select-Object -First 1
        $tx, $ty = Center $toggle

        Away
        $s = Wait-State $f { param($s) $s.dimmed -eq 'true' }
        Check 'призрак: вдали от курсора тусклый' ($s.dimmed -eq 'true') "dimmed=$($s.dimmed); $($s.ghost)"
        [LiveMouse]::SetCursorPos($tx - 30, $ty - 30) | Out-Null
        $s = Wait-State $f { param($s) $s.dimmed -eq 'false' }
        Check 'призрак: под курсором яркий' ($s.dimmed -eq 'false') "dimmed=$($s.dimmed)"

        $badges = @($s.hits | Where-Object action -like 'ExpandBadge*')
        Check 'бейджи есть на виджете' ($badges.Count -gt 0) 'нет ни одного ExpandBadge'
        foreach ($b in $badges) {
            $kind = ($b.action -replace '.*\((\w+)\).*', '$1').ToLower()
            # после сворачивания прошлого бейджа виджет меняет размер — координаты берём, когда он устоялся
            $s = Wait-Stable $f
            $b = $s.hits | Where-Object action -eq $b.action | Select-Object -First 1
            $before = $s.size
            # клик у нижнего края содержимого бейджа, в зоне подсветки значка кликов: раскрыть должен бейдж, а не включить «клики сквозь»
            $bx, $by = Center $b
            [LiveMouse]::Click($bx, $b.y1 - 19)
            $s = Wait-State $f { param($s) $s.expanded -match $kind }
            Check "бейдж ${kind}: клик по низу не включает клики сквозь" ($s.click_through -eq 'false') "click_through=$($s.click_through)"
            Check "бейдж ${kind}: раскрывается кликом" ($s.expanded -match $kind) "expanded=$($s.expanded)"
            Check "бейдж ${kind}: окно выросло" ($s.size -ne $before) "size $before -> $($s.size)"
            $col = $s.hits | Where-Object action -like 'CollapseBadge*' | Select-Object -First 1
            Check "бейдж ${kind}: есть кнопка сворачивания" ($null -ne $col)
            if ($col) {
                $ux, $uy = Center $col
                [LiveMouse]::Click($ux, $uy)
                $s = Wait-State $f { param($s) $s.expanded -notmatch $kind }
                Check "бейдж ${kind}: сворачивается кнопкой" ($s.expanded -notmatch $kind) "expanded=$($s.expanded)"
            }
        }

        # окно после сворачивания ещё подстраивает размер — значок сдвигается вместе с углом
        $s = Wait-Stable $f
        $toggle = $s.hits | Where-Object action -eq 'ToggleClicks' | Select-Object -First 1
        $tx, $ty = Center $toggle
        [LiveMouse]::Click($tx, $ty)
        $s = Wait-State $f { param($s) $s.click_through -eq 'true' }
        Check 'значок включает клики сквозь' ($s.click_through -eq 'true') "click_through=$($s.click_through)"
        [LiveMouse]::SetCursorPos($tx - 30, $ty - 30) | Out-Null
        $s = Wait-State $f { param($s) $s.dimmed -eq 'true' }
        Check 'клики сквозь: тусклый и под курсором' ($s.dimmed -eq 'true') "dimmed=$($s.dimmed)"
        [LiveMouse]::Ctrl($true)
        $s = Wait-State $f { param($s) $s.dimmed -eq 'false' }
        [LiveMouse]::Ctrl($false)
        Check 'клики сквозь: Ctrl возвращает виджет' ($s.dimmed -eq 'false') "dimmed=$($s.dimmed)"
        [LiveMouse]::Click($tx, $ty)
        $s = Wait-State $f { param($s) $s.click_through -eq 'false' }
        Check 'значок выключает клики сквозь' ($s.click_through -eq 'false') "click_through=$($s.click_through)"
        Away
        $s = Wait-State $f { param($s) $s.dimmed -eq 'true' }
        Check 'после выключения снова «Призрак вдали»' ($s.dimmed -eq 'true') "dimmed=$($s.dimmed)"
    } finally { [LiveMouse]::Ctrl($false); Stop-Widget $w }
}

# --- отдельные карточки ---
function Test-Free {
    '--- отдельные карточки ---'
    $w = Start-Widget 'free'
    try {
        $f = "$($w.state).cards"
        $s = Wait-State $f { param($s) $s.cards.Count -ge 3 } 10000
        Check 'карточки открылись (3 окна)' ($s.cards.Count -ge 3) "карточек: $($s.cards.Count)"
        if (-not $s.cards.Count) { return }
        Away
        $s = Wait-State $f { param($s) @($s.cards.Values | Where-Object { $_.dimmed -ne 'true' }).Count -eq 0 }
        Check 'призрак: все карточки тусклые вдали' (@($s.cards.Values | Where-Object { $_.dimmed -ne 'true' }).Count -eq 0) (($s.cards.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value.dimmed)" }) -join ' ')

        foreach ($kind in @($s.cards.Keys)) {
            $s = Read-State $f
            $b = $s.hits | Where-Object { $_.card -eq $kind -and $_.action -like 'ExpandBadge*' } | Select-Object -First 1
            Check "карточка ${kind}: свёрнута в бейдж" ($s.cards[$kind].collapsed -eq 'true' -and $null -ne $b) "collapsed=$($s.cards[$kind].collapsed)"
            if (-not $b) { continue }
            $bx, $by = Center $b
            [LiveMouse]::SetCursorPos($bx, $by) | Out-Null
            $s = Wait-State $f { param($s) $s.cards[$kind].dimmed -eq 'false' }
            Check "карточка ${kind}: под курсором яркая" ($s.cards[$kind].dimmed -eq 'false') "dimmed=$($s.cards[$kind].dimmed)"
            $others = @($s.cards.Keys | Where-Object { $_ -ne $kind -and $s.cards[$_].dimmed -ne 'true' })
            Check "карточка ${kind}: соседние остаются тусклыми" ($others.Count -eq 0) "яркие: $others"
            [LiveMouse]::Click($bx, $b.y1 - 19)
            $s = Wait-State $f { param($s) $s.cards[$kind].collapsed -eq 'false' }
            Check "бейдж ${kind}: раскрывается кликом" ($s.cards[$kind].collapsed -eq 'false') "collapsed=$($s.cards[$kind].collapsed)"
            $col = $s.hits | Where-Object { $_.card -eq $kind -and $_.action -like 'CollapseBadge*' } | Select-Object -First 1
            Check "бейдж ${kind}: есть кнопка сворачивания" ($null -ne $col)
            if ($col) {
                $ux, $uy = Center $col
                [LiveMouse]::Click($ux, $uy)
                $s = Wait-State $f { param($s) $s.cards[$kind].collapsed -eq 'true' }
                Check "бейдж ${kind}: сворачивается кнопкой" ($s.cards[$kind].collapsed -eq 'true') "collapsed=$($s.cards[$kind].collapsed)"
            }
        }

        $kind = @($s.cards.Keys)[0]
        $s = Read-State $f
        $t = $s.hits | Where-Object { $_.card -eq $kind -and $_.action -eq 'ToggleClicks' } | Select-Object -First 1
        Check "карточка ${kind}: есть значок кликов" ($null -ne $t)
        if ($t) {
            $tx, $ty = Center $t
            $b = $s.hits | Where-Object { $_.card -eq $kind -and $_.action -like 'ExpandBadge*' } | Select-Object -First 1
            $bx, $by = Center $b
            [LiveMouse]::Click($tx, $ty)
            [LiveMouse]::SetCursorPos($bx, $by - 4) | Out-Null
            $s = Wait-State $f { param($s) $s.cards[$kind].dimmed -eq 'true' }
            Check 'клики сквозь: карточка тусклая и под курсором' ($s.cards[$kind].dimmed -eq 'true') "dimmed=$($s.cards[$kind].dimmed)"
            [LiveMouse]::Ctrl($true)
            $s = Wait-State $f { param($s) $s.cards[$kind].dimmed -eq 'false' }
            [LiveMouse]::Ctrl($false)
            Check 'клики сквозь: Ctrl возвращает карточку' ($s.cards[$kind].dimmed -eq 'false') "dimmed=$($s.cards[$kind].dimmed)"
            [LiveMouse]::Click($tx, $ty)
            [LiveMouse]::SetCursorPos($bx, $by) | Out-Null
            $s = Wait-State $f { param($s) $s.cards[$kind].dimmed -eq 'false' }
            Check 'значок выключает клики сквозь (снова ярко под курсором)' ($s.cards[$kind].dimmed -eq 'false') "dimmed=$($s.cards[$kind].dimmed)"
        }
    } finally { [LiveMouse]::Ctrl($false); Stop-Widget $w }
}

try {
    if ($Only -ne 'free') { Test-Widget }
    if ($Only -ne 'widget') { Test-Free }
} finally {
    [LiveMouse]::Ctrl($false)
    [LiveMouse]::SetCursorPos($saved.X, $saved.Y) | Out-Null
}
if ($script:fails) { "ИТОГ: ошибок $($script:fails)"; exit 1 } else { 'ИТОГ: всё прошло'; exit 0 }
