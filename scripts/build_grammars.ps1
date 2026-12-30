# Build standalone external Tree-sitter `grammar.dll` packs for Model B (`F5.3`, `F8.2`).
#
# Zero grammars are compiled into `lite-editor.exe`. Each grammar compiles as a pure-C
# shared library (`languages/<id>/grammar.dll`) loaded on demand via Win32 `LoadLibraryW`,
# and is mirrored alongside `target/release/lite-editor.exe` under `target/release/languages/`.
#
# Usage:
#   powershell -File scripts\build_grammars.ps1
#   powershell -File scripts\build_grammars.ps1 -Force
#   powershell -File scripts\build_grammars.ps1 -StageRelease
param(
  [switch]$Force,
  [switch]$StageRelease
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

$grammars = @(
  @{ Id = "rust";       Crate = "tree-sitter-rust";       Version = "0.24.2"; SubDir = "src";                      Symbol = "tree_sitter_rust" },
  @{ Id = "json";       Crate = "tree-sitter-json";       Version = "0.24.8"; SubDir = "src";                      Symbol = "tree_sitter_json" },
  @{ Id = "toml";       Crate = "tree-sitter-toml-ng";    Version = "0.7.0";  SubDir = "src";                      Symbol = "tree_sitter_toml" },
  @{ Id = "python";     Crate = "tree-sitter-python";     Version = "0.25.0"; SubDir = "src";                      Symbol = "tree_sitter_python" },
  @{ Id = "javascript"; Crate = "tree-sitter-javascript"; Version = "0.25.0"; SubDir = "src";                      Symbol = "tree_sitter_javascript" },
  @{ Id = "typescript"; Crate = "tree-sitter-typescript"; Version = "0.23.2"; SubDir = "typescript\src";           Symbol = "tree_sitter_typescript" },
  @{ Id = "tsx";        Crate = "tree-sitter-typescript"; Version = "0.23.2"; SubDir = "tsx\src";                  Symbol = "tree_sitter_tsx" },
  @{ Id = "markdown";   Crate = "tree-sitter-md";         Version = "0.5.4";  SubDir = "tree-sitter-markdown\src"; Symbol = "tree_sitter_markdown" },
  @{ Id = "c";          Crate = "tree-sitter-c";          Version = "0.24.2"; SubDir = "src";                      Symbol = "tree_sitter_c" },
  @{ Id = "cpp";        Crate = "tree-sitter-cpp";        Version = "0.23.4"; SubDir = "src";                      Symbol = "tree_sitter_cpp" },
  @{ Id = "csharp";     Crate = "tree-sitter-c-sharp";    Version = "0.25.1"; SubDir = "src";                      Symbol = "tree_sitter_c_sharp" }
)

function Find-VcVars64 {
  $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
  if (-not (Test-Path $vswhere)) { throw "vswhere.exe not found; install Visual Studio C++ Build Tools" }
  $installDir = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
  if (-not $installDir) { throw "MSVC x64 C++ Build Tools not found" }
  $vcvars = Join-Path $installDir "VC\Auxiliary\Build\vcvars64.bat"
  if (-not (Test-Path $vcvars)) { throw "vcvars64.bat not found at $vcvars" }
  return $vcvars
}

function Resolve-GrammarSourceDir($crate, $version, $subDir) {
  # 1. Check local Cargo registry cache first (instant, offline on developer machines)
  $cargoRoot = Get-ChildItem "$env:USERPROFILE\.cargo\registry\src\*\${crate}-${version}" -Directory -ErrorAction SilentlyContinue |
    Select-Object -First 1
  if ($cargoRoot) {
    $cargoSub = Join-Path $cargoRoot.FullName $subDir
    if (Test-Path (Join-Path $cargoSub "parser.c")) {
      return $cargoSub
    }
  }

  # 2. Check cached extraction in target/grammar-src/
  $cacheRoot = Join-Path $root "target\grammar-src"
  New-Item -ItemType Directory -Force $cacheRoot | Out-Null
  $extractedSrc = Join-Path (Join-Path $cacheRoot "${crate}-${version}") $subDir
  if (Test-Path (Join-Path $extractedSrc "parser.c")) {
    return $extractedSrc
  }

  # 3. Download pinned .crate tarball from static.crates.io CDN and extract via built-in tar.exe
  $archive = Join-Path $cacheRoot "${crate}-${version}.crate"
  if (-not (Test-Path $archive)) {
    $url = "https://static.crates.io/crates/$crate/${crate}-${version}.crate"
    Write-Output "Downloading $url ..."
    Invoke-WebRequest -Uri $url -OutFile $archive -UseBasicParsing
  }
  & tar.exe -xzf $archive -C $cacheRoot
  if ($LASTEXITCODE -ne 0 -or -not (Test-Path (Join-Path $extractedSrc "parser.c"))) {
    throw "Failed to extract $archive (missing $subDir\parser.c)"
  }
  return $extractedSrc
}

$vcvars = $null
$objScratch = Join-Path $root "target\grammar-obj"
New-Item -ItemType Directory -Force $objScratch | Out-Null

foreach ($g in $grammars) {
  $packDir = Join-Path $root "languages\$($g.Id)"
  $outDll  = Join-Path $packDir "grammar.dll"
  if ((Test-Path $outDll) -and (-not $Force)) {
    if (-not $StageRelease) {
      $kb = [math]::Round((Get-Item $outDll).Length / 1KB, 1)
      Write-Output ("SKIP  languages/{0}/grammar.dll ({1} KB already built)" -f $g.Id, $kb)
    }
    continue
  }

  if (-not $vcvars) { $vcvars = Find-VcVars64 }
  $srcDir = Resolve-GrammarSourceDir $g.Crate $g.Version $g.SubDir
  $cFiles = @("`"" + (Join-Path $srcDir "parser.c") + "`"")
  $scanner = Join-Path $srcDir "scanner.c"
  if (Test-Path $scanner) { $cFiles += ("`"" + $scanner + "`"") }

  $workDir = Join-Path $objScratch $g.Id
  Remove-Item -Recurse -Force $workDir -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force $workDir | Out-Null

  $clCmd = "call `"$vcvars`" >nul && cd /d `"$workDir`" && cl.exe /nologo /O2 /MD /LD /utf-8 /TC /I `"$srcDir`" $($cFiles -join ' ') /Fe:`"$outDll`" /link /OPT:REF /OPT:ICF /EXPORT:$($g.Symbol)"
  cmd.exe /c $clCmd
  if ($LASTEXITCODE -ne 0 -or -not (Test-Path $outDll)) {
    throw "Failed compiling grammar.dll for '$($g.Id)'"
  }
  # Remove MSVC import .lib / .exp emitted alongside outDll
  Remove-Item (Join-Path $packDir "grammar.lib"), (Join-Path $packDir "grammar.exp") -Force -ErrorAction SilentlyContinue
  $kb = [math]::Round((Get-Item $outDll).Length / 1KB, 1)
  Write-Output ("BUILT languages/{0}/grammar.dll ({1} KB)" -f $g.Id, $kb)
}

# Stage portable `languages/` bundle next to target/release/lite-editor.exe when target/release exists.
$relDir = Join-Path $root "target\release"
if (Test-Path $relDir) {
  $destLangs = Join-Path $relDir "languages"
  New-Item -ItemType Directory -Force $destLangs | Out-Null
  foreach ($dir in (Get-ChildItem (Join-Path $root "languages") -Directory)) {
    $destPack = Join-Path $destLangs $dir.Name
    New-Item -ItemType Directory -Force $destPack | Out-Null
    foreach ($f in (Get-ChildItem $dir.FullName -File)) {
      if ($f.Extension -in @(".json", ".scm", ".dll")) {
        Copy-Item $f.FullName (Join-Path $destPack $f.Name) -Force
      }
    }
  }
  Write-Output "STAGED portable language packs -> target\release\languages\"
}
