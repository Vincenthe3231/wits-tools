@echo off
rem Watch Windows Setup progress and activity using read-only checks.
setlocal

rem Run once for a quick snapshot, or sample every five seconds by default.
set "WITS_WATCH_UPDATE_ONCE="
if /i "%~1"=="--once" set "WITS_WATCH_UPDATE_ONCE=1"

rem Setup publishes its internal progress in the registry. Process presence
rem and log growth show activity even when the reported percent stalls.
powershell.exe -NoProfile -Command ^
  "$setupKey = 'HKLM:\SYSTEM\Setup\MoSetup\Volatile';" ^
  "$logPath = Join-Path $env:SystemDrive '$WINDOWS.~BT\Sources\Panther\setupact.log';" ^
  "$previousLength = $null;" ^
  "if (-not $env:WITS_WATCH_UPDATE_ONCE) { Write-Host 'Sampling every 5 seconds. Press Ctrl+C to stop monitoring.' };" ^
  "do {" ^
  "  $state = Get-ItemProperty -LiteralPath $setupKey -ErrorAction SilentlyContinue;" ^
  "  $setup = Get-Process -Name SetupHost,SetupPrep -ErrorAction SilentlyContinue;" ^
  "  $workers = Get-Process -Name TiWorker,TrustedInstaller,MoUsoCoreWorker -ErrorAction SilentlyContinue;" ^
  "  $log = Get-Item -LiteralPath $logPath -Force -ErrorAction SilentlyContinue;" ^
  "  $progress = 'unavailable';" ^
  "  if ($setup -and $null -ne $state.SetupProgress) { $progress = '{0} percent' -f $state.SetupProgress };" ^
  "  $setupText = if ($setup) { ($setup.ProcessName | Sort-Object -Unique) -join ', ' } else { 'none found' };" ^
  "  $workerText = if ($workers) { ($workers.ProcessName | Sort-Object -Unique) -join ', ' } else { 'none found' };" ^
  "  $logText = 'log unavailable';" ^
  "  if ($log) {" ^
  "    $logText = 'last write {0:HH:mm:ss}, {1:N0} bytes' -f $log.LastWriteTime, $log.Length;" ^
  "    if ($null -ne $previousLength -and $log.Length -ge $previousLength) {" ^
  "      $logText += ' (+{0:N0} bytes since last check)' -f ($log.Length - $previousLength);" ^
  "    };" ^
  "    $previousLength = $log.Length;" ^
  "  } else { $previousLength = $null };" ^
  "  Write-Host ('[{0:HH:mm:ss}] Progress: {1} | Setup: {2} | Servicing: {3} | Panther: {4}' -f (Get-Date), $progress, $setupText, $workerText, $logText);" ^
  "  if ($env:WITS_WATCH_UPDATE_ONCE) { break };" ^
  "  Start-Sleep -Seconds 5;" ^
  "} while ($true)"
