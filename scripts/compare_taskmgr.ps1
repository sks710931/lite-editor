# Task Manager's "Memory" column (private working set), summed over an editor's processes.
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$lite = Join-Path $root "target\release\lite-editor.exe"
$code = "C:\Program Files\Microsoft VS Code\Code.exe"
$f10 = Join-Path $root "target\bench-data\10mb.rs"

function PrivWS([int[]]$ids) {
  $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $ids -contains [int]$_.IDProcess }
  ($perf | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB
}
function TreeIds([string]$match, [int[]]$roots) {
  $procs = Get-CimInstance Win32_Process; $set = @{}
  if ($match) { $procs | Where-Object { $_.CommandLine -and $_.CommandLine.Contains($match) } | ForEach-Object { $set[[int]$_.ProcessId] = 1 } }
  foreach ($r in $roots) { $set[$r] = 1 }
  do { $a = 0; foreach ($pr in $procs) { if ($set.ContainsKey([int]$pr.ParentProcessId) -and -not $set.ContainsKey([int]$pr.ProcessId)) { $set[[int]$pr.ProcessId] = 1; $a++ } } } while ($a)
  [int[]]@($set.Keys)
}

foreach ($file in @($null, $f10)) {
  $label = if ($file) { "10 MB file" } else { "Empty window" }
  $a = @("--renderer", "cpu"); if ($file) { $a += "`"$file`"" }
  $p = Start-Process $lite -ArgumentList $a -PassThru; Start-Sleep 7
  "{0,-22} {1,-14} {2,8:N1} MB" -f "Lite Editor (CPU)", $label, (PrivWS @($p.Id)); Stop-Process $p.Id; Start-Sleep 1

  $ud = Join-Path $env:TEMP ("lite-cmp-vscode-" + [guid]::NewGuid().ToString("N").Substring(0, 8)); New-Item -ItemType Directory "$ud\User" -Force | Out-Null
  '{ "workbench.startupEditor": "none", "telemetry.telemetryLevel": "off", "update.mode": "none" }' | Set-Content "$ud\User\settings.json"
  $ca = @("--user-data-dir", "`"$ud`"", "--extensions-dir", "`"$ud\ext`"", "--new-window", "--disable-extensions", "--skip-welcome", "--skip-release-notes", "--disable-workspace-trust"); if ($file) { $ca += "`"$file`"" }
  Start-Process $code -ArgumentList $ca | Out-Null; Start-Sleep 12
  $ids = TreeIds $ud @()
  "{0,-22} {1,-14} {2,8:N1} MB  ({3} processes)" -f "VS Code (no ext)", $label, (PrivWS $ids), $ids.Count
  foreach ($i in $ids) { Stop-Process -Id $i -Force -ErrorAction SilentlyContinue }; Start-Sleep 2; Remove-Item -Recurse -Force $ud -ErrorAction SilentlyContinue
}

if (-not (Get-Process Notepad -ErrorAction SilentlyContinue)) {
  Start-Process notepad.exe | Out-Null; Start-Sleep 6
  $np = Get-Process Notepad | Select-Object -First 1
  "{0,-22} {1,-14} {2,8:N1} MB" -f "Windows Notepad 11", "Empty window", (PrivWS @($np.Id))
  $np.CloseMainWindow() | Out-Null; Start-Sleep 2; Get-Process Notepad -ErrorAction SilentlyContinue | Stop-Process
}
