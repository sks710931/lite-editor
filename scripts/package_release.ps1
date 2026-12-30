# Package a standalone portable Windows x64 `.zip` distribution (`F12.2`, `F12.5`, `R1.3.3`).
#
# Produces `target\dist\lite-editor-windows-x64.zip` containing:
#   - `lite-editor.exe` (lean core binary, zero compiled-in Tree-sitter grammars)
#   - `languages/<id>/{language.json, highlights.scm, grammar.dll}` (external Model B packs)
# Excludes all build scratch, `.pdb`, `.lib`, `.exp`, `.obj`, and `.d` artifacts, then smoke-tests:
#   1. Extracted portable bundle outside the workspace loads external `grammar.dll` on file open
#   2. Bare `lite-editor.exe` without `languages/` runs cleanly with plain-text fallback
#
# Usage:
#   powershell -File scripts\package_release.ps1
#   powershell -File scripts\package_release.ps1 -SkipBuild
#   powershell -File scripts\package_release.ps1 -SkipBuild -SkipVerify
param(
  [switch]$SkipBuild,
  [switch]$SkipVerify,
  [string]$OutZip = ""
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
if (-not (Get-Command cargo -ErrorAction SilentlyContinue) -and (Test-Path "$env:USERPROFILE\.cargo\bin\cargo.exe")) {
  $env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
}

if (-not $SkipBuild) {
  Write-Output "=== Building release binary ==="
  cargo build --release
  if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed" }

  Write-Output "=== Building external Tree-sitter grammar.dll packs ==="
  powershell -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "build_grammars.ps1")
  if ($LASTEXITCODE -ne 0) { throw "scripts/build_grammars.ps1 failed" }
}

$exePath = Join-Path $root "target\release\lite-editor.exe"
if (-not (Test-Path $exePath)) {
  throw "Release binary not found at $exePath"
}

$expectedDllPacks = @(
  "c", "cpp", "csharp", "javascript", "json",
  "markdown", "python", "rust", "toml", "tsx", "typescript"
)
foreach ($id in $expectedDllPacks) {
  $dll = Join-Path $root "languages\$id\grammar.dll"
  $scm = Join-Path $root "languages\$id\highlights.scm"
  if (-not (Test-Path $dll)) { throw "Missing compiled grammar DLL: $dll (run scripts/build_grammars.ps1)" }
  if (-not (Test-Path $scm)) { throw "Missing highlight query: $scm" }
}

$distDir  = Join-Path $root "target\dist"
$stageDir = Join-Path $distDir "stage-windows-x64"
if (-not $OutZip) {
  $OutZip = Join-Path $distDir "lite-editor-windows-x64.zip"
}

Remove-Item -Recurse -Force $stageDir -ErrorAction SilentlyContinue
if (Test-Path $OutZip) { Remove-Item -Force $OutZip }
New-Item -ItemType Directory -Force $stageDir | Out-Null
New-Item -ItemType Directory -Force (Split-Path $OutZip -Parent) | Out-Null

Copy-Item $exePath (Join-Path $stageDir "lite-editor.exe") -Force

$stageLangs = Join-Path $stageDir "languages"
New-Item -ItemType Directory -Force $stageLangs | Out-Null
$packCount = 0
$dllCount  = 0

foreach ($dir in (Get-ChildItem (Join-Path $root "languages") -Directory | Sort-Object Name)) {
  $manifest = Join-Path $dir.FullName "language.json"
  if (-not (Test-Path $manifest)) { continue }

  $destPack = Join-Path $stageLangs $dir.Name
  New-Item -ItemType Directory -Force $destPack | Out-Null
  $packCount++

  foreach ($f in (Get-ChildItem $dir.FullName -File)) {
    if ($f.Extension -in @(".json", ".scm", ".dll")) {
      Copy-Item $f.FullName (Join-Path $destPack $f.Name) -Force
      if ($f.Name -eq "grammar.dll") { $dllCount++ }
    }
  }
}

# Guard against any accidental scratch/debug artifacts before archiving.
$forbidden = Get-ChildItem -Recurse -File $stageDir |
  Where-Object { $_.Extension -in @(".pdb", ".lib", ".exp", ".obj", ".ilk", ".d") }
if ($forbidden) {
  throw "Forbidden build artifacts found in staging folder: $($forbidden.FullName -join ', ')"
}

Compress-Archive -Path (Join-Path $stageDir "*") -DestinationPath $OutZip -CompressionLevel Optimal -Force
Remove-Item -Recurse -Force $stageDir -ErrorAction SilentlyContinue

$exeMb = [math]::Round((Get-Item $exePath).Length / 1MB, 2)
$zipMb = [math]::Round((Get-Item $OutZip).Length / 1MB, 2)
if ($exeMb -gt 15.0) {
  throw ("R1.3.3 violation: lite-editor.exe is {0:N2} MB (> 15.0 MB limit)" -f $exeMb)
}

Write-Output ("PACKAGED {0} ({1:N2} MB zip; core exe {2:N2} MB, {3} language manifests, {4} grammar.dll packs)" -f $OutZip, $zipMb, $exeMb, $packCount, $dllCount)

if (-not $SkipVerify) {
  $verifyRoot = Join-Path $env:TEMP ("lite-editor-pkg-verify-" + $PID)
  $portableDir = Join-Path $verifyRoot "portable"
  $bareDir     = Join-Path $verifyRoot "bare"
  Remove-Item -Recurse -Force $verifyRoot -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force $portableDir | Out-Null
  New-Item -ItemType Directory -Force $bareDir | Out-Null

  try {
    Expand-Archive -Path $OutZip -DestinationPath $portableDir -Force
    $leaked = Get-ChildItem -Recurse -File $portableDir |
      Where-Object { $_.Extension -in @(".pdb", ".lib", ".exp", ".obj", ".ilk", ".d") }
    if ($leaked) {
      throw "Archive leaked debug/scratch artifacts: $($leaked.FullName -join ', ')"
    }

    # 1. Standalone extracted portable folder loads external `languages\python\grammar.dll` on open.
    $portableExe = Join-Path $portableDir "lite-editor.exe"
    $samplePy    = Join-Path $portableDir "sample.py"
    Set-Content -Path $samplePy -Value "def greet(name: str) -> int:`n    return 42`n" -Encoding utf8

    $p1 = Start-Process -FilePath $portableExe -ArgumentList @("--renderer", "cpu", "--no-restore", "`"$samplePy`"") -WorkingDirectory $portableDir -PassThru
    for ($t = 0; $t -lt 60; $t++) {
      Start-Sleep -Milliseconds 100
      $p1.Refresh()
      if ($p1.HasExited -or $p1.MainWindowHandle -ne 0) { break }
    }
    Start-Sleep -Milliseconds 1500
    $p1.Refresh()
    if ($p1.HasExited) {
      throw "Portable lite-editor.exe exited unexpectedly with code $($p1.ExitCode)"
    }
    $expectedPyDll = Join-Path $portableDir "languages\python\grammar.dll"
    $loadedModules = @($p1.Modules | ForEach-Object { $_.FileName })
    $pyLoaded = $loadedModules | Where-Object { $_ -ieq $expectedPyDll }
    Stop-Process -Id $p1.Id -Force -ErrorAction SilentlyContinue
    $p1.WaitForExit(5000) | Out-Null
    if (-not $pyLoaded) {
      throw "Expected portable instance to dynamically load '$expectedPyDll', but module was not mapped"
    }
    Write-Output "VERIFY PASS [1/2]: Standalone portable zip ran outside workspace and loaded languages\python\grammar.dll"

    # 2. Bare `lite-editor.exe` without `languages/` runs cleanly with plain-text fallback (`F12.2`).
    $bareExe  = Join-Path $bareDir "lite-editor.exe"
    $barePy   = Join-Path $bareDir "sample.py"
    Copy-Item $portableExe $bareExe -Force
    Copy-Item $samplePy $barePy -Force

    $p2 = Start-Process -FilePath $bareExe -ArgumentList @("--renderer", "cpu", "--no-restore", "`"$barePy`"") -WorkingDirectory $bareDir -PassThru
    for ($t = 0; $t -lt 60; $t++) {
      Start-Sleep -Milliseconds 100
      $p2.Refresh()
      if ($p2.HasExited -or $p2.MainWindowHandle -ne 0) { break }
    }
    Start-Sleep -Milliseconds 1200
    $p2.Refresh()
    if ($p2.HasExited) {
      throw "Bare lite-editor.exe (without languages/) exited unexpectedly with code $($p2.ExitCode)"
    }
    $bareGrammars = @($p2.Modules | Where-Object { $_.ModuleName -ieq "grammar.dll" })
    Stop-Process -Id $p2.Id -Force -ErrorAction SilentlyContinue
    $p2.WaitForExit(5000) | Out-Null
    if ($bareGrammars.Count -ne 0) {
      throw "Expected bare lite-editor.exe to load 0 grammar.dll modules, found $($bareGrammars.Count)"
    }
    Write-Output "VERIFY PASS [2/2]: Bare lite-editor.exe without languages/ ran cleanly with plain-text fallback"
  } finally {
    Start-Sleep -Milliseconds 300
    Remove-Item -Recurse -Force $verifyRoot -ErrorAction SilentlyContinue
  }
}
