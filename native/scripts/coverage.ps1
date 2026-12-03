# Полный замер покрытия тестами, без исключений живого слоя:
#   юнит-тесты + живой прогон настоящей программы, собранной со счётчиками (трей, меню, звук, реестр, запуск
#   программ, main(), перезапуск после сбоя) + живой тест мышью (scripts\live-test.ps1).
# Запуск (из папки native):  powershell -ExecutionPolicy Bypass -File scripts\coverage.ps1 [-NoMouse]
# Программа запускается с отдельным %APPDATA% и своим WCW_INSTANCE: настройки, задачи и автозапуск пользователя
# не затрагиваются; браузер и Проводник подменяются безвредной командой (WCW_TEST_LAUNCHER), звуки — на нулевой
# громкости (кроме системного сигнала). Отчёт — ..\coverage\html\index.html.
param([switch]$NoMouse)
# stderr у cargo — не ошибка (PowerShell 5 иначе остановится на строке info:); проверяем коды возврата
$ErrorActionPreference = 'Continue'
$root = Split-Path $PSScriptRoot
Set-Location $root

Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class CovWin {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
}
'@

cargo llvm-cov clean --workspace 2>&1 | Out-Null
# окружение сборки со счётчиками
foreach ($line in (cmd /c 'cargo +nightly llvm-cov show-env 2>nul')) {
    if ($line -match "^([A-Za-z_][A-Za-z0-9_]*)='?(.*?)'?$") { Set-Item "env:$($matches[1])" $matches[2] }
}
cmd /c 'cargo +nightly build 2>&1'
if ($LASTEXITCODE) { throw 'build failed' }
cmd /c 'cargo +nightly test 2>&1' | Select-String 'test result|FAILED|panicked'
if ($LASTEXITCODE) { throw 'tests failed' }
$exe = Join-Path $root 'target\debug\windows-time-widget.exe'
$env:WCW_TEST_LAUNCHER = Join-Path $env:SystemRoot 'System32\where.exe'

function New-Run([string]$name, [hashtable]$config) {
    $work = Join-Path $env:TEMP "wcw-cov-$PID-$name"
    $data = Join-Path $work 'appdata\WorldClockWidgetNative'
    New-Item -ItemType Directory -Force $data | Out-Null
    [IO.File]::WriteAllText((Join-Path $data 'config.json'), ($config | ConvertTo-Json -Depth 10), (New-Object Text.UTF8Encoding $false))
    $env:APPDATA = Join-Path $work 'appdata'
    $env:WCW_INSTANCE = "cov-$PID-$name"
    foreach ($k in 'WCW_TEST_STEPS', 'WCW_TEST_MENU_AFTER', 'WCW_TEST_PANIC_AFTER', 'WCW_RESTARTS', 'WCW_WAIT_PID', 'WCW_TEST_QUIT', 'WCW_TEST_SKIP_VIEWPORT') { Remove-Item "env:$k" -ErrorAction SilentlyContinue }
    $work
}
function Wait-Exit($p, [int]$sec) {
    if (-not $p.WaitForExit($sec * 1000)) { Write-Warning "$($p.Id) не завершился сам — остановлен (его счётчики потеряны)"; Stop-Process -Id $p.Id -Force }
}
function Window-Of($cls, [string]$title, [int]$procId) {
    $h = [IntPtr]::Zero
    while ($true) {
        $h = [CovWin]::FindWindowEx([IntPtr]::Zero, $h, $cls, $title)
        if ($h -eq [IntPtr]::Zero) { return $h }
        $wpid = 0; [CovWin]::GetWindowThreadProcessId($h, [ref]$wpid) | Out-Null
        if ($wpid -eq $procId) { return $h }
    }
}

# 1. Шаги трея и меню, звуки, вопрос, второй экземпляр, выход из трея
$work = New-Run 'steps' @{ pomodoro = @{ enabled = $true; ambient = 'rain'; soundVolume = 0; ambientVolume = 0 }; calendar = @{ production = @{ enabled = $false } } }
$env:WCW_TEST_STEPS = '2:tray:Lock;2.5:tray:Lock;3:tray:ClickThrough;3.5:tray:ClickThrough;4:tray:Autostart;5:tray:Autostart;' +
    '6:tray:Toggle;7:tray:Toggle;7.5:tray:Show;8:tray:Settings;9:tray:Calendar;10:tray:Rescue;11:url:https://example.com/;' +
    '11.2:url:not a link;11.5:folder;11.7:menu0;12:chime:gong;12.2:chime:none;12.3:chime:unknown;12.5:chime:bell;13:chime:system;13.5:beep;14:ambient:rain;16:ambient:off;17:hotkeys:Ctrl+Alt+Shift+F22;' +
    '18:set:/language="en";19:update;20:confirm:coverage test;26:tray:Quit'
$env:WCW_TEST_MENU_AFTER = '23'
# дочерние окна «не создаются» первые 2 кадра (как при сбое OpenGL) — проверка перехвата
$env:WCW_TEST_SKIP_VIEWPORT = '2'
# автозапуск этой тестовой копии указывает на удалённый файл — программа должна его починить (запись — своя, тестовая)
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$runName = "WorldClockWidgetNative.$env:WCW_INSTANCE"
Set-ItemProperty $runKey $runName '"C:\nonexistent\WindowsTimeWidget-0.0.1.exe" --autostart'
$p = Start-Process $exe -ArgumentList '--tasks', '--settings', '1' -PassThru
Start-Sleep 5
# второй запуск той же копии: показывает первую и сразу выходит
$second = Start-Process $exe -PassThru
Wait-Exit $second 15
# пока программа работает: на вопрос «Да/Нет» (шаг confirm) ответить «Нет», меню правой кнопки (WCW_TEST_MENU_AFTER)
# закрыть отменой (WM_CANCELMODE владельцу — клавиша Esc ушла бы в другое окно)
$deadline = (Get-Date).AddSeconds(45)
while (-not $p.HasExited -and (Get-Date) -lt $deadline) {
    $box = Window-Of '#32770' 'Windows Time Widget' $p.Id
    if ($box -ne [IntPtr]::Zero) { [CovWin]::PostMessage($box, 0x0111, [IntPtr]7, [IntPtr]::Zero) | Out-Null }
    if ((Window-Of '#32768' ([NullString]::Value) $p.Id) -ne [IntPtr]::Zero) {
        [CovWin]::PostMessage((Window-Of ([NullString]::Value) 'Windows Time Widget' $p.Id), 0x001F, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
    }
    Start-Sleep -Milliseconds 300
}
Wait-Exit $p 30
Remove-ItemProperty $runKey $runName -ErrorAction SilentlyContinue
Get-Content (Join-Path $work 'appdata\WorldClockWidgetNative\crash.log') -ErrorAction SilentlyContinue | ForEach-Object { "[steps] $_" }
Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue

# 2. Сбой и перезапуск: паника → перезапуск (#5) → снова паника → предел перезапусков
$work = New-Run 'panic' @{}
$env:WCW_TEST_PANIC_AFTER = '3'
$env:WCW_RESTARTS = '4'
$p = Start-Process $exe -PassThru
Wait-Exit $p 20
Start-Sleep 8
Get-Process windows-time-widget -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | ForEach-Object { Wait-Exit $_ 15 }
Remove-Item $work -Recurse -Force -ErrorAction SilentlyContinue

# окружение сценариев не должно попасть в живой тест (иначе, например, паника через 3 секунды)
foreach ($k in 'WCW_TEST_STEPS', 'WCW_TEST_MENU_AFTER', 'WCW_TEST_PANIC_AFTER', 'WCW_RESTARTS', 'WCW_WAIT_PID', 'WCW_TEST_QUIT', 'WCW_TEST_SKIP_VIEWPORT', 'WCW_INSTANCE') { Remove-Item "env:$k" -ErrorAction SilentlyContinue }

# 3. Живой тест мышью — основной виджет и отдельные карточки
if (-not $NoMouse) { & (Join-Path $PSScriptRoot 'live-test.ps1') -Exe $exe }

cmd /c 'cargo +nightly llvm-cov report --html --output-dir ..\coverage 2>&1'
cmd /c 'cargo +nightly llvm-cov report --summary-only 2>&1'
