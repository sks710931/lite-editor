# Side-by-side memory comparison on this machine: Lite Editor vs VS Code (and Notepad).
# VS Code runs with a throwaway --user-data-dir so it never touches the user's instance;
# its memory is the sum over every process whose command line contains that dir.
param([string]$Out = "")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$lite = Join-Path $root "target\release\lite-editor.exe"
$code = "C:\Program Files\Microsoft VS Code\Code.exe"
$data = Join-Path $root "target\bench-data"
$f10 = Join-Path $data "10mb.rs"
$f50 = Join-Path $data "50mb.rs"
$main = Join-Path $root "src\main.rs"

function Sum-Tree([int[]]$pids, [string]$cmdMatch) {
  $procs = Get-CimInstance Win32_Process
  $set = @{}
  if ($cmdMatch) { $procs | Where-Object { $_.CommandLine -and $_.CommandLine.Contains($cmdMatch) } | ForEach-Object { $set[[int]$_.ProcessId] = 1 } }
  foreach ($p in $pids) { $set[$p] = 1 }
  # add descendants
  do {
    $added = 0
    foreach ($pr in $procs) { if ($set.ContainsKey([int]$pr.ParentProcessId) -and -not $set.ContainsKey([int]$pr.ProcessId)) { $set[[int]$pr.ProcessId] = 1; $added++ } }
  } while ($added)
  $ws = 0; $priv = 0; $n = 0
  foreach ($id in $set.Keys) { $g = Get-Process -Id $id -ErrorAction SilentlyContinue; if ($g) { $ws += $g.WorkingSet64; $priv += $g.PrivateMemorySize64; $n++ } }
  [pscustomobject]@{ WS = $ws / 1MB; Private = $priv / 1MB; Procs = $n; Ids = @($set.Keys) }
}

$rows = @()
function Add($editor, $scenario, $m, $ready) {
  $script:rows += "| {0} | {1} | {2:N1} | {3:N1} | {4} | {5} |" -f $editor, $scenario, $m.WS, $m.Private, $m.Procs, $ready
}

$scenarios = @(
  @{ Name = "Empty window"; Folder = $null; File = $null },
  @{ Name = "Folder + small source file"; Folder = $root; File = $main },
  @{ Name = "10 MB file"; Folder = $null; File = $f10 },
  @{ Name = "50 MB file"; Folder = $null; File = $f50 }
)

foreach ($s in $scenarios) {
  # --- Lite Editor (CPU renderer)
  $args = @("--renderer", "cpu"); if ($s.Folder) { $args += "`"$($s.Folder)`"" }; if ($s.File) { $args += "`"$($s.File)`"" }
  $sw = [Diagnostics.Stopwatch]::StartNew()
  $p = Start-Process $lite -ArgumentList $args -PassThru
  $want = if ($s.File) { Split-Path $s.File -Leaf } else { "" }
  $ready = $null
  for ($t = 0; $t -lt 600; $t++) { Start-Sleep -Milliseconds 100; $p.Refresh(); if ($p.MainWindowHandle -ne 0 -and ($want -eq "" -or $p.MainWindowTitle -like "*$want*")) { $ready = $sw.ElapsedMilliseconds; break } }
  Start-Sleep 5
  Add "Lite Editor (CPU)" $s.Name (Sum-Tree @($p.Id) $null) $ready
  Stop-Process $p.Id; Start-Sleep 1

  # --- VS Code, fresh profile, default built-in extensions / and with --disable-extensions
  foreach ($mode in @("default", "no-ext")) {
    $ud = Join-Path $env:TEMP ("lite-cmp-vscode-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
    New-Item -ItemType Directory $ud | Out-Null
    # Skip telemetry/welcome noise in the throwaway profile.
    New-Item -ItemType Directory (Join-Path $ud "User") | Out-Null
    '{ "workbench.startupEditor": "none", "telemetry.telemetryLevel": "off", "update.mode": "none", "extensions.autoCheckUpdates": false, "workbench.enableExperiments": false, "security.workspace.trust.enabled": false }' | Set-Content (Join-Path $ud "User\settings.json")
    $cargs = @("--user-data-dir", "`"$ud`"", "--extensions-dir", "`"$ud\ext`"", "--new-window", "--skip-release-notes", "--skip-welcome", "--disable-workspace-trust")
    if ($mode -eq "no-ext") { $cargs += "--disable-extensions" }
    if ($s.Folder) { $cargs += "`"$($s.Folder)`"" }; if ($s.File) { $cargs += "`"$($s.File)`"" }
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process $code -ArgumentList $cargs -PassThru
    $ready = $null
    for ($t = 0; $t -lt 600; $t++) {
      Start-Sleep -Milliseconds 100
      $w = Get-CimInstance Win32_Process -Filter "Name='Code.exe'" | Where-Object { $_.CommandLine -and $_.CommandLine.Contains($ud) } | ForEach-Object { Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue } | Where-Object { $_.MainWindowHandle -ne 0 -and ($want -eq "" -or $_.MainWindowTitle -like "*$want*") }
      if ($w) { $ready = $sw.ElapsedMilliseconds; break }
    }
    Start-Sleep 8
    $m = Sum-Tree @() $ud
    Add "VS Code 1.108 ($mode)" $s.Name $m $ready
    foreach ($id in $m.Ids) { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }
    Start-Sleep 2
    Remove-Item -Recurse -Force $ud -ErrorAction SilentlyContinue
  }
}

# --- Windows Notepad (empty only, to avoid leaving test files in its session restore)
if (-not (Get-Process Notepad -ErrorAction SilentlyContinue)) {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  Start-Process notepad.exe | Out-Null
  $np = $null
  for ($t = 0; $t -lt 100; $t++) { Start-Sleep -Milliseconds 100; $np = Get-Process Notepad -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1; if ($np) { break } }
  $ready = $sw.ElapsedMilliseconds
  Start-Sleep 5
  if ($np) {
    Add "Windows Notepad 11" "Empty window" (Sum-Tree @($np.Id) $null) $ready
    $np.CloseMainWindow() | Out-Null; Start-Sleep 2
    Get-Process Notepad -ErrorAction SilentlyContinue | Stop-Process -ErrorAction SilentlyContinue
  }
}

$table = @("| Editor | Scenario | Working set (MB) | Private (MB) | Processes | Ready (ms) |", "|---|---|---|---|---|---|") + $rows
$table
if ($Out) { $table | Set-Content $Out -Encoding UTF8 }
