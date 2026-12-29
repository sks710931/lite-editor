# Memory benchmark for Lite Editor (release build).
# Usage: powershell -File scripts\bench.ps1 [-Renderers cpu,gpu] [-Out bench.md]
param([string[]]$Renderers = @("cpu", "gpu"), [string]$Out = "")
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$exe = Join-Path $root "target\release\lite-editor.exe"
$data = Join-Path $root "target\bench-data"
New-Item -ItemType Directory -Force $data | Out-Null

# Generate code-like test files once.
function Make-File($name, $mb) {
  $path = Join-Path $data $name
  if (Test-Path $path) { return $path }
  $line = "    let value_{0} = compute(input[{0}], &config, Some(`"item-{0}`"))?; // sample line`r`n"
  $sb = New-Object System.Text.StringBuilder
  $i = 0
  while ($sb.Length -lt $mb * 1MB) { [void]$sb.AppendFormat($line, $i); $i++ }
  [IO.File]::WriteAllText($path, $sb.ToString())
  $path
}
$f1 = Make-File "1mb.rs" 1
$f10 = Make-File "10mb.rs" 10
$f50 = Make-File "50mb.rs" 50
$deps = Join-Path $data "many-files"
if (-not (Test-Path $deps)) {
  New-Item -ItemType Directory $deps | Out-Null
  1..5000 | ForEach-Object { [IO.File]::WriteAllText((Join-Path $deps ("module_{0:D4}.rs" -f $_)), "// $_`n") }
}
$depsCount = (Get-ChildItem $deps).Count

$tenTabs = 1..10 | ForEach-Object { Join-Path $deps ("module_{0:D4}.rs" -f $_) }

$scenarios = @(
  @{ Name = "Empty window";                         Args = @();                                   Wait = "" },
  @{ Name = "Folder: project root";                 Args = @($root);                              Wait = "" },
  @{ Name = "Folder: $depsCount files, flat";       Args = @($deps);                              Wait = "" },
  @{ Name = "Folder + src\main.rs";                 Args = @($root, "$root\src\main.rs");         Wait = "main.rs" },
  @{ Name = "10 small tabs";                        Args = $tenTabs;                              Wait = "module_00" },
  @{ Name = "1 MB file";                            Args = @($f1);                                Wait = "1mb.rs" },
  @{ Name = "10 MB file";                           Args = @($f10);                               Wait = "10mb.rs" },
  @{ Name = "50 MB file";                           Args = @($f50);                               Wait = "50mb.rs" }
)
$libre = Join-Path $root "testdata\librechatlog.txt"
if (Test-Path $libre) {
  $libreMb = [math]::Round((Get-Item $libre).Length / 1MB, 1)
  $scenarios += @{ Name = "librechatlog.txt (${libreMb} MB)"; Args = @($libre); Wait = "librechatlog.txt" }
}

$rows = @()
foreach ($r in $Renderers) {
  foreach ($s in $scenarios) {
    $argList = @("--renderer", $r, "--no-restore") + ($s.Args | ForEach-Object { "`"$_`"" })
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process $exe -ArgumentList $argList -PassThru
    # Wait for the window, and for the file to load (title shows the file name).
    $loadMs = $null
    for ($t = 0; $t -lt 600; $t++) {
      Start-Sleep -Milliseconds 100; $p.Refresh()
      if ($p.HasExited) { break }
      if ($p.MainWindowHandle -ne 0 -and ($s.Wait -eq "" -or $p.MainWindowTitle -like "*$($s.Wait)*")) { $loadMs = $sw.ElapsedMilliseconds; break }
    }
    Start-Sleep 3; $p.Refresh()
    if ($p.HasExited) { $rows += "| $r | $($s.Name) | exited | | | |"; continue }
    $rows += "| {0} | {1} | {2:N1} | {3:N1} | {4:N1} | {5} |" -f $r.ToUpper(), $s.Name, ($p.WorkingSet64/1MB), ($p.PrivateMemorySize64/1MB), ($p.PeakWorkingSet64/1MB), $loadMs
    Stop-Process $p.Id
    Start-Sleep -Milliseconds 500
  }
}
$table = @("| Renderer | Scenario | Working set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) |", "|---|---|---|---|---|---|") + $rows
$table | ForEach-Object { $_ }
if ($Out) { $table | Set-Content $Out }
