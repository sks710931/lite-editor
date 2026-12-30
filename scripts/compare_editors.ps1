# Apples-to-apples empirical benchmark on this PC:
#   Lite Editor (CPU & GPU) vs Sublime Text 4 vs Zed vs VS Code
#
# All third-party editors launch in isolated throwaway sandboxes (--safe-mode / --user-data-dir)
# with extensions/telemetry/session-restore disabled so your personal profiles and workspaces
# are never modified.
#
# Metrics collected (summed across each editor's entire process tree after a 6 s settle window):
#   - TaskMgr Memory (MB): Win32_PerfFormattedData_PerfProc_Process.WorkingSetPrivate
#                          (exact value shown in Windows Task Manager's "Memory" column)
#   - Working Set (MB):    Process.WorkingSet64
#   - Private Commit (MB): Process.PrivateMemorySize64
#   - Processes:           Count of live processes in the editor's process tree
#   - Ready (ms):          Cold-start time until main window handle + target title is ready
param([string]$Out = "")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

$liteExe = Join-Path $root "target\release\lite-editor.exe"
$sublExe = "C:\Program Files\Sublime Text\sublime_text.exe"
$zedExe  = "C:\Users\Skumar\AppData\Local\Programs\Zed\Zed.exe"
$codeExe = "C:\Program Files\Microsoft VS Code\Code.exe"

if (-not (Test-Path $liteExe)) { throw "Missing $liteExe — run 'cargo build --release' first" }

# Ensure 10mb.rs exists (same generator as scripts/bench.ps1).
$dataDir = Join-Path $root "target\bench-data"
New-Item -ItemType Directory -Force $dataDir | Out-Null
$f10 = Join-Path $dataDir "10mb.rs"
if (-not (Test-Path $f10)) {
  $line = "    let value_{0} = compute(input[{0}], &config, Some(`"item-{0}`"))?; // sample line`r`n"
  $sb = New-Object System.Text.StringBuilder
  $i = 0
  while ($sb.Length -lt 10 * 1MB) { [void]$sb.AppendFormat($line, $i); $i++ }
  [IO.File]::WriteAllText($f10, $sb.ToString())
}
$rustSample = Join-Path $root "src\syntax\session.rs"
$libreLog   = Join-Path $root "testdata\librechatlog.txt"

# Safety guard: Zed and Sublime Text use single-instance locks unless closed first.
$existingZed = @(Get-Process Zed -ErrorAction SilentlyContinue)
if ($existingZed.Count -gt 0) {
  throw "Zed is currently running (PID $($existingZed[0].Id), '$($existingZed[0].MainWindowTitle)'). Please close Zed before running compare_editors.ps1 so Zed's single-instance lock does not intercept the isolated --user-data-dir benchmark."
}
$existingSubl = @(Get-Process sublime_text -ErrorAction SilentlyContinue)
if ($existingSubl.Count -gt 0) {
  throw "Sublime Text is currently running (PID $($existingSubl[0].Id)). Please close it before running compare_editors.ps1."
}

function Measure-ProcessTree([int[]]$rootPids, [string]$cmdMatch, [string[]]$extraNames = @()) {
  $procs = Get-CimInstance Win32_Process
  $set = @{}
  foreach ($rp in $rootPids) { if ($rp -gt 0) { $set[$rp] = 1 } }
  if ($cmdMatch) {
    $procs | Where-Object { $_.CommandLine -and $_.CommandLine.Contains($cmdMatch) } |
      ForEach-Object { $set[[int]$_.ProcessId] = 1 }
  }
  foreach ($en in $extraNames) {
    $procs | Where-Object { $_.Name -like $en } |
      ForEach-Object { $set[[int]$_.ProcessId] = 1 }
  }
  do {
    $added = 0
    foreach ($pr in $procs) {
      if ($set.ContainsKey([int]$pr.ParentProcessId) -and -not $set.ContainsKey([int]$pr.ProcessId)) {
        $set[[int]$pr.ProcessId] = 1
        $added++
      }
    }
  } while ($added -gt 0)

  $ids = [int[]]@($set.Keys)
  $perfAll = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process
  $privWsBytes = ($perfAll | Where-Object { $ids -contains [int]$_.IDProcess } |
    Measure-Object WorkingSetPrivate -Sum).Sum

  $wsBytes = 0L
  $commitBytes = 0L
  $liveCount = 0
  foreach ($id in $ids) {
    $gp = Get-Process -Id $id -ErrorAction SilentlyContinue
    if ($gp -and -not $gp.HasExited) {
      $wsBytes += $gp.WorkingSet64
      $commitBytes += $gp.PrivateMemorySize64
      $liveCount++
    }
  }

  [pscustomobject]@{
    PrivWS  = [math]::Round($privWsBytes / 1MB, 1)
    WS      = [math]::Round($wsBytes / 1MB, 1)
    Commit  = [math]::Round($commitBytes / 1MB, 1)
    Procs   = $liveCount
    Ids     = $ids
  }
}

function Wait-WindowReady([scriptblock]$finder, [string]$titleSubstr, [int]$timeoutMs = 30000) {
  $sw = [Diagnostics.Stopwatch]::StartNew()
  while ($sw.ElapsedMilliseconds -lt $timeoutMs) {
    $wins = @(& $finder)
    foreach ($w in $wins) {
      if ($w -and -not $w.HasExited -and $w.MainWindowHandle -ne 0) {
        if (-not $titleSubstr -or $w.MainWindowTitle -like "*$titleSubstr*") {
          return $sw.ElapsedMilliseconds
        }
      }
    }
    Start-Sleep -Milliseconds 50
  }
  return $sw.ElapsedMilliseconds
}

$scenarios = @(
  @{ Name = "Empty window";             Folder = $null; File = $null;        TitleHint = "" },
  @{ Name = "Folder + Rust source";     Folder = $root; File = $rustSample;  TitleHint = "session.rs" },
  @{ Name = "10 MB Rust file";          Folder = $null; File = $f10;         TitleHint = "10mb.rs" }
)
if (Test-Path $libreLog) {
  $scenarios += @{ Name = "27.7 MB log (librechatlog)"; Folder = $null; File = $libreLog; TitleHint = "librechatlog" }
}

$rows = New-Object System.Collections.Generic.List[string]
function Add-Row($editor, $scenario, $m, $readyMs) {
  $line = "| {0} | {1} | {2:N1} | {3:N1} | {4:N1} | {5} | {6} |" -f `
    $editor, $scenario, $m.PrivWS, $m.WS, $m.Commit, $m.Procs, $readyMs
  Write-Output $line
  $rows.Add($line)
}

Write-Output "| Editor | Scenario | TaskMgr Memory (MB) | Working Set (MB) | Private Commit (MB) | Processes | Ready (ms) |"
Write-Output "|---|---|---:|---:|---:|---:|---:|"

foreach ($s in $scenarios) {
  # 1. Lite Editor (CPU & GPU)
  foreach ($rend in @("cpu", "gpu")) {
    $label = if ($rend -eq "cpu") { "Lite Editor (CPU)" } else { "Lite Editor (GPU)" }
    $args = @("--renderer", $rend, "--no-restore")
    if ($s.Folder) { $args += "`"$($s.Folder)`"" }
    if ($s.File)   { $args += "`"$($s.File)`"" }
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process $liteExe -ArgumentList $args -PassThru
    $ready = Wait-WindowReady { $p.Refresh(); $p } $s.TitleHint
    $readyTotal = $sw.ElapsedMilliseconds
    Start-Sleep 5
    $m = Measure-ProcessTree @($p.Id) $null
    Add-Row $label $s.Name $m $readyTotal
    foreach ($id in $m.Ids) { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }
    Start-Sleep 1
  }

  # 2. Sublime Text 4 (--safe-mode clean sandbox)
  if (Test-Path $sublExe) {
    $sargs = @("--safe-mode")
    if ($s.Folder) { $sargs += "`"$($s.Folder)`"" }
    if ($s.File)   { $sargs += "`"$($s.File)`"" }
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process $sublExe -ArgumentList $sargs -PassThru
    $null = Wait-WindowReady { Get-Process sublime_text -ErrorAction SilentlyContinue } $s.TitleHint
    $readyTotal = $sw.ElapsedMilliseconds
    Start-Sleep 6
    $m = Measure-ProcessTree @($p.Id) $null @("sublime_text*", "plugin_host*")
    Add-Row "Sublime Text 4" $s.Name $m $readyTotal
    foreach ($id in $m.Ids) { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }
    Start-Sleep 2
  }

  # 3. Zed (--user-data-dir + ZED_CONFIG_DIR isolated throwaway profile, LSP disabled for apples-to-apples editor core comparison)
  if (Test-Path $zedExe) {
    $zd = Join-Path $env:TEMP ("lite-cmp-zed-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
    New-Item -ItemType Directory -Force "$zd\config" | Out-Null
    '{"telemetry":{"diagnostics":false,"metrics":false},"auto_update":false,"restore_on_startup":"none","enable_language_server":false,"session":{"restore_unsaved_buffers":false}}' |
      Set-Content "$zd\config\settings.json" -Encoding UTF8
    $env:ZED_CONFIG_DIR = "$zd\config"
    $zargs = @("--user-data-dir", "`"$zd`"")
    if ($s.Folder) { $zargs += "`"$($s.Folder)`"" }
    if ($s.File)   { $zargs += "`"$($s.File)`"" }
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process $zedExe -ArgumentList $zargs -PassThru
    Remove-Item Env:ZED_CONFIG_DIR -ErrorAction SilentlyContinue
    $null = Wait-WindowReady { Get-Process Zed -ErrorAction SilentlyContinue } $s.TitleHint
    $readyTotal = $sw.ElapsedMilliseconds
    Start-Sleep 7
    $m = Measure-ProcessTree @($p.Id) $zd @("Zed*")
    Add-Row "Zed 1.33" $s.Name $m $readyTotal
    foreach ($id in $m.Ids) { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }
    Start-Sleep 2
    Remove-Item -Recurse -Force $zd -ErrorAction SilentlyContinue
  }

  # 4. VS Code (--user-data-dir isolated throwaway profile, --disable-extensions)
  if (Test-Path $codeExe) {
    $ud = Join-Path $env:TEMP ("lite-cmp-vscode-" + [guid]::NewGuid().ToString("N").Substring(0, 8))
    New-Item -ItemType Directory -Force "$ud\User" | Out-Null
    '{"workbench.startupEditor":"none","telemetry.telemetryLevel":"off","update.mode":"none","extensions.autoCheckUpdates":false,"workbench.enableExperiments":false,"security.workspace.trust.enabled":false}' |
      Set-Content "$ud\User\settings.json" -Encoding UTF8
    $cargs = @("--user-data-dir", "`"$ud`"", "--extensions-dir", "`"$ud\ext`"", "--new-window", "--disable-extensions", "--skip-welcome", "--skip-release-notes", "--disable-workspace-trust")
    if ($s.Folder) { $cargs += "`"$($s.Folder)`"" }
    if ($s.File)   { $cargs += "`"$($s.File)`"" }
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $null = Start-Process $codeExe -ArgumentList $cargs -PassThru
    $null = Wait-WindowReady {
      Get-CimInstance Win32_Process -Filter "Name='Code.exe'" |
        Where-Object { $_.CommandLine -and $_.CommandLine.Contains($ud) } |
        ForEach-Object { Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue }
    } $s.TitleHint
    $readyTotal = $sw.ElapsedMilliseconds
    Start-Sleep 9
    $m = Measure-ProcessTree @() $ud
    Add-Row "VS Code 1.108 (no ext)" $s.Name $m $readyTotal
    foreach ($id in $m.Ids) { Stop-Process -Id $id -Force -ErrorAction SilentlyContinue }
    Start-Sleep 2
    Remove-Item -Recurse -Force $ud -ErrorAction SilentlyContinue
  }
}

if ($Out) {
  @(
    "| Editor | Scenario | TaskMgr Memory (MB) | Working Set (MB) | Private Commit (MB) | Processes | Ready (ms) |",
    "|---|---|---:|---:|---:|---:|---:|"
  ) + $rows | Set-Content $Out -Encoding UTF8
}
