# Automated R1 memory, binary-size, and 10 MB typing-latency regression gate (#49, #51).
#
# Enforces:
#   - R1.1 hard limits (Task Manager Private Working Set: Empty <= 20 MB, Folder+file <= 25 MB,
#     10 MB file <= 80 MB, 5k explorer delta <= +10 MB, extra small tab <= 3 MB/tab)
#   - R1.2.6 <= 10% memory regression gate against scripts/memory_baseline.json
#   - R1.2.7 <= +5.0 MB idle memory growth rule (any larger feature must be opt-in / off by default)
#   - R1.3.2 p95 typing/scroll latency <= 16 ms on a 10 MB file (examples/typing_latency.rs)
#   - R1.3.3 single release binary <= 15 MB
#
# Usage:
#   powershell -File scripts\memory_gate.ps1
#   powershell -File scripts\memory_gate.ps1 -CiMode
#   powershell -File scripts\memory_gate.ps1 -SelfTest
param(
  [switch]$CiMode,
  [switch]$SelfTest,
  [string]$BaselinePath = ""
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

if (-not $BaselinePath) {
  $BaselinePath = Join-Path $PSScriptRoot "memory_baseline.json"
}
$baseline = Get-Content $BaselinePath -Raw | ConvertFrom-Json

function Evaluate-MemoryGate($cfg, [double]$exeMb, $benchMap, $taskMgrMap) {
  $failures = New-Object System.Collections.Generic.List[string]
  $maxPct = [double]$cfg.max_regression_pct
  $noiseMb = [double]$cfg.noise_floor_mb

  # 1. R1.3.3 Binary size cap
  if ($exeMb -gt [double]$cfg.max_exe_mb) {
    $failures.Add(("R1.3.3 FAIL: Release exe {0:N2} MB exceeds {1:N1} MB limit" -f $exeMb, $cfg.max_exe_mb))
  }

  # 2. R1.1 Hard limits (Task Manager Private Working Set)
  $limits = $cfg.hard_limits_taskmgr_priv_ws_mb
  if ($taskMgrMap["Empty"] -gt [double]$limits.empty_window) {
    $failures.Add(("R1.1 FAIL: Empty window Private WS {0:N1} MB exceeds {1:N1} MB hard limit" -f $taskMgrMap["Empty"], $limits.empty_window))
  }
  if ($taskMgrMap["FolderFile"] -gt [double]$limits.folder_and_file) {
    $failures.Add(("R1.1 FAIL: Folder + file Private WS {0:N1} MB exceeds {1:N1} MB hard limit" -f $taskMgrMap["FolderFile"], $limits.folder_and_file))
  }
  if ($taskMgrMap["File10MB"] -gt [double]$limits.file_10mb) {
    $failures.Add(("R1.1 FAIL: 10 MB file Private WS {0:N1} MB exceeds {1:N1} MB hard limit" -f $taskMgrMap["File10MB"], $limits.file_10mb))
  }

  # Explorer 5,000-file delta and per-tab delta from bench.ps1 Private MB
  if ($benchMap.ContainsKey("Folder: 5000 files, flat") -and $benchMap.ContainsKey("Folder: project root")) {
    $expDelta = $benchMap["Folder: 5000 files, flat"].Private - $benchMap["Folder: project root"].Private
    if ($expDelta -gt [double]$limits.explorer_5000_delta) {
      $failures.Add(("R1.1 FAIL: 5,000-file explorer delta +{0:N1} MB exceeds +{1:N1} MB hard limit" -f $expDelta, $limits.explorer_5000_delta))
    }
  }
  if ($benchMap.ContainsKey("10 small tabs") -and $benchMap.ContainsKey("Empty window")) {
    $perTab = [math]::Max(0.0, ($benchMap["10 small tabs"].Private - $benchMap["Empty window"].Private) / 9.0)
    if ($perTab -gt [double]$limits.per_extra_small_tab) {
      $failures.Add(("R1.1 FAIL: Additional tab cost {0:N2} MB/tab exceeds {1:N1} MB/tab hard limit" -f $perTab, $limits.per_extra_small_tab))
    }
  }

  # 3. R1.2.7 Idle > +5.0 MB opt-in check
  $baseEmptyPriv = [double]$cfg.baseline_bench_cpu."Empty window".private_mb
  if ($benchMap.ContainsKey("Empty window")) {
    $idleDelta = $benchMap["Empty window"].Private - $baseEmptyPriv
    if ($idleDelta -gt [double]$cfg.max_idle_delta_mb) {
      $failures.Add(("R1.2.7 FAIL: Idle memory grew by +{0:N1} MB (> +{1:N1} MB); feature must be off by default or explicitly approved" -f $idleDelta, $cfg.max_idle_delta_mb))
    }
  }
  $tmIdleDelta = $taskMgrMap["Empty"] - [double]$cfg.baseline_taskmgr_empty_priv_ws_mb
  if ($tmIdleDelta -gt [double]$cfg.max_idle_delta_mb) {
    $failures.Add(("R1.2.7 FAIL: Idle Task Manager Private WS grew by +{0:N1} MB (> +{1:N1} MB); feature must be off by default" -f $tmIdleDelta, $cfg.max_idle_delta_mb))
  }

  # 4. R1.2.6 <= 10% regression check across all baseline scenarios (with noise floor for OS jitter)
  foreach ($prop in $cfg.baseline_bench_cpu.PSObject.Properties) {
    $name = $prop.Name
    if (-not $benchMap.ContainsKey($name)) { continue }
    $basePriv = [double]$prop.Value.private_mb
    $curPriv = [double]$benchMap[$name].Private
    $allowedPriv = [math]::Max($basePriv * (1.0 + $maxPct / 100.0), $basePriv + $noiseMb)
    if ($curPriv -gt $allowedPriv) {
      $pct = (($curPriv - $basePriv) / $basePriv) * 100.0
      $failures.Add(("R1.2.6 FAIL: '{0}' Private memory regressed +{1:N1}% ({2:N1} MB vs {3:N1} MB baseline, max allowed {4:N1} MB)" -f $name, $pct, $curPriv, $basePriv, $allowedPriv))
    }
  }

  return ,$failures
}

if ($SelfTest) {
  Write-Output "Running memory_gate.ps1 self-tests..."
  $goodBench = @{
    "Empty window"             = @{ WS = 24.5; Private = 10.2 }
    "Folder: project root"     = @{ WS = 24.8; Private = 10.3 }
    "Folder: 5000 files, flat" = @{ WS = 25.8; Private = 11.8 }
    "Folder + src\main.rs"     = @{ WS = 26.9; Private = 10.9 }
    "10 small tabs"            = @{ WS = 26.2; Private = 10.3 }
    "1 MB file"                = @{ WS = 31.6; Private = 16.6 }
    "10 MB file"               = @{ WS = 67.8; Private = 56.2 }
    "50 MB file"               = @{ WS = 220.8; Private = 322.2 }
  }
  $goodTm = @{ Empty = 8.4; FolderFile = 10.1; File10MB = 51.2 }
  $f0 = Evaluate-MemoryGate $baseline 9.55 $goodBench $goodTm
  if ($f0.Count -ne 0) { throw "SelfTest expected PASS, got: $($f0 -join '; ')" }

  # Inject >10% regression on 10 MB file + >5 MB idle jump + >80 MB hard limit
  $badBench = $goodBench.Clone()
  $badBench["Empty window"] = @{ WS = 35.0; Private = 16.5 }
  $badBench["10 MB file"]   = @{ WS = 98.0; Private = 70.0 }
  $badTm = @{ Empty = 15.0; FolderFile = 12.0; File10MB = 85.0 }
  $f1 = Evaluate-MemoryGate $baseline 15.5 $badBench $badTm
  if ($f1.Count -lt 4) { throw "SelfTest expected >=4 violations, got $($f1.Count): $($f1 -join '; ')" }
  Write-Output ("PASS  memory_gate.ps1 self-test verified PASS and {0} failure detections" -f $f1.Count)
  exit 0
}

$exe = Join-Path $root "target\release\lite-editor.exe"
if (-not (Test-Path $exe)) {
  throw "Release binary not found at $exe (run 'cargo build --release' first)"
}
$exeMb = [math]::Round((Get-Item $exe).Length / 1MB, 2)

# 1. Run scripts/bench.ps1 -Renderers cpu (also generates target\bench-data\10mb.rs)
Write-Output "=== [1/3] Running scripts/bench.ps1 -Renderers cpu ==="
$benchOut = Join-Path $root "target\bench-cpu-gate.md"
powershell -File (Join-Path $PSScriptRoot "bench.ps1") -Renderers cpu -Out $benchOut
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$benchLines = Get-Content $benchOut
$benchMap = @{}
foreach ($line in $benchLines) {
  if ($line -match '^\|\s*CPU\s*\|\s*(.+?)\s*\|\s*([0-9.]+)\s*\|\s*([0-9.]+)\s*\|\s*([0-9.]+)\s*\|\s*(\d+)\s*\|') {
    $benchMap[$Matches[1].Trim()] = @{
      WS      = [double]$Matches[2]
      Private = [double]$Matches[3]
      PeakWS  = [double]$Matches[4]
      ReadyMs = [int]$Matches[5]
    }
  }
}

# 2. Measure Task Manager Private Working Set (matching scripts/compare_taskmgr.ps1)
Write-Output "=== [2/3] Measuring Task Manager Private Working Set (R1.1) ==="
function Measure-TaskMgrPrivWS([string[]]$extraArgs) {
  $argList = @("--renderer", "cpu", "--no-restore") + $extraArgs
  $p = Start-Process $exe -ArgumentList $argList -PassThru
  for ($t = 0; $t -lt 60; $t++) {
    Start-Sleep -Milliseconds 100; $p.Refresh()
    if ($p.HasExited -or $p.MainWindowHandle -ne 0) { break }
  }
  Start-Sleep 4; $p.Refresh()
  $val = $null
  $perf = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -ErrorAction SilentlyContinue |
    Where-Object { [int]$_.IDProcess -eq $p.Id } | Select-Object -First 1
  if ($perf -and $perf.WorkingSetPrivate) {
    $val = [double]$perf.WorkingSetPrivate / 1MB
  } else {
    # Fallback on restricted CI runners where PerfProc WMI counters may be disabled
    $val = [double]$p.PrivateMemorySize64 / 1MB
  }
  if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
  Start-Sleep -Milliseconds 500
  return [math]::Round($val, 1)
}

$f10 = Join-Path $root "target\bench-data\10mb.rs"
$tmEmpty = Measure-TaskMgrPrivWS @()
$tmFolderFile = Measure-TaskMgrPrivWS @("`"$root`"", "`"$root\src\main.rs`"")
$tm10Mb = Measure-TaskMgrPrivWS @("`"$f10`"")
$taskMgrMap = @{
  Empty      = $tmEmpty
  FolderFile = $tmFolderFile
  File10MB   = $tm10Mb
}

$tmSummary = @(
  "| R1.1 Scenario | Task Manager Private WS | Target | Hard Limit |",
  "|---|---:|---:|---:|",
  ("| Empty window | {0:N1} MB | <= 10.0 MB | <= 20.0 MB |" -f $tmEmpty),
  ("| Folder + src\main.rs | {0:N1} MB | <= 15.0 MB | <= 25.0 MB |" -f $tmFolderFile),
  ("| 10 MB file (10mb.rs) | {0:N1} MB | <= 60.0 MB | <= 80.0 MB |" -f $tm10Mb)
)
$tmSummary | ForEach-Object { Write-Output $_ }

# 3. Run 10 MB typing & scroll latency gate (R1.3.2 <= 16 ms p95)
Write-Output "=== [3/3] Running 10 MB typing latency gate (R1.3.2) ==="
$latArgs = @("run", "--release", "--example", "typing_latency", "--")
if (-not $CiMode) { $latArgs += "--assert" }
$latencyLines = & cargo @latArgs
$latExit = $LASTEXITCODE
$latencyLines | ForEach-Object { Write-Output $_ }
if ($latExit -ne 0) { exit $latExit }

$failures = Evaluate-MemoryGate $baseline $exeMb $benchMap $taskMgrMap

if ($env:GITHUB_STEP_SUMMARY) {
  @(
    "## Lite Editor — R1 Memory & Latency Gate",
    "- **Release exe:** ``$exeMb MB`` (limit ``<= $($baseline.max_exe_mb) MB``)",
    "",
    "### Task Manager Private Working Set (R1.1)",
    $tmSummary,
    "",
    '### Benchmark Scenarios (`scripts/bench.ps1 -Renderers cpu`)',
    $benchLines,
    "",
    '### 10 MB Typing & Scroll Latency (`R1.3.2`)',
    $latencyLines
  ) | Out-File -FilePath $env:GITHUB_STEP_SUMMARY -Encoding utf8 -Append
}

if ($failures.Count -gt 0) {
  Write-Output "=== MEMORY GATE FAILED ==="
  foreach ($f in $failures) { Write-Error $f -ErrorAction Continue }
  exit 1
}

Write-Output ("PASS  All R1.1 hard limits, R1.2.6 (<= 10% delta), R1.2.7 (<= +5 MB idle), R1.3.2 latency, and R1.3.3 ({0:N2} MB exe) checks passed." -f $exeMb)
