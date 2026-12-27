# Build and run Lite Editor (Windows)

## Prerequisites

Already installed on this machine:

- **Rust** (stable, MSVC toolchain) via rustup: `rustc` 1.88 or newer
- **Visual Studio Build Tools 2026** with the C++ workload (MSVC linker and Windows SDK)

Check them:

```powershell
rustc --version
cargo --version
```

If `cargo` is not found, refresh PATH for the current shell:

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;" + $env:Path
```

> Use the Build Tools install. The Visual Studio Professional install on this machine has incomplete C++ libraries (`LNK1104: msvcrt.lib`).

## Build and run (debug)

```powershell
cd E:\Development\research\ide
cargo run
```

- The first build downloads crates and compiles iced. It takes about 2–3 minutes. Later builds are much faster.
- Release builds use full LTO, so a release rebuild after code changes takes longer than a debug one. Use debug for day-to-day work.
- A console window opens next to the app in debug builds. This is expected.

Build only, without running:

```powershell
cargo build
.\target\debug\lite-editor.exe
```

## Build and run (release)

Release builds are optimized, smaller, and open without a console window.

```powershell
cargo build --release
.\target\release\lite-editor.exe
```

Or build and run in one step:

```powershell
cargo run --release
```

## Using the editor

Everything is in the native menu bar (Alt+F, Alt+E, Alt+A also open the menus).

| Menu | Command | Shortcut |
|---|---|---|
| File | New File | Ctrl+N |
| | Open File... | Ctrl+O |
| | Open Folder... | Ctrl+Shift+O |
| | Save | Ctrl+S |
| | Save As... | Ctrl+Shift+S |
| | Close File | Ctrl+W |
| | Close Folder | |
| | Exit | Alt+F4 |
| Edit | Undo | Ctrl+Z |
| | Redo | Ctrl+Y (or Ctrl+Shift+Z) |
| | Cut / Copy / Paste | Ctrl+X / Ctrl+C / Ctrl+V |
| | Select All | Ctrl+A |
| About | Keyboard Shortcuts, About Lite Editor | |

- Click a folder in the explorer tree to expand it, and a file to open it.
- Command line: `lite-editor.exe <folder> [file]` opens a folder as the explorer root and/or a file.
- New, open, close, exit and the renderer switch ask to save if there are unsaved changes (● in the title).
- Saving writes through a temporary file and a rename, and keeps the file's line endings.
- Undo keeps up to 32 MB of history. For files over 32 MB undo is off, and the status bar says so.
- Binary files and files over 64 MB are refused, with a message in the status bar.

Memory numbers are in [docs/memory-metrics.md](docs/memory-metrics.md).
Menu UI test: `powershell -File scripts\menu_test.ps1` (needs a release build).

## Choosing the renderer (CPU / GPU)

Both renderers are built into the exe. **CPU is the default.**

| Renderer | Backend | RAM at startup | When to use |
|---|---|---|---|
| CPU (default) | tiny-skia | ~21 MB | Normal use, low memory |
| GPU | wgpu (DirectX 12 / Vulkan) | ~211 MB | Very large screens or files, smoother scrolling |

Three ways to choose:

1. **In the app:** click `Renderer: CPU → switch to GPU` at the right of the status bar. The choice is saved and the app restarts itself with the new renderer. The renderer is fixed once the window opens, so switching needs this restart.
2. **Settings file:** `%APPDATA%\LiteEditor\settings.json`
   ```json
   { "renderer": "cpu" }
   ```
   Use `"gpu"` for the GPU renderer. A missing or invalid file means CPU.
3. **One run only, not saved:**
   ```powershell
   .\target\release\lite-editor.exe --renderer gpu
   cargo run --release -- --renderer gpu
   ```

If GPU is selected but no usable graphics adapter is found, the app falls back to CPU.

## Check memory use

Release build: about 21 MB working set with the CPU renderer (the default), about 211 MB with the GPU renderer.

```powershell
powershell -File scripts\measure.ps1                 # start, wait 6 s, print RAM, close
powershell -File scripts\snapshot.ps1 -Out shot.png  # screenshot plus maximized RAM
```

Or manually, with the app running:

```powershell
Get-Process lite-editor | Select-Object Name, @{n='WorkingSet(MB)';e={[math]::Round($_.WorkingSet64/1MB,1)}}
```

## Tests and lint

```powershell
cargo test                                  # unit & integration tests under tests/
cargo clippy --all-targets -- -D warnings   # lint (must pass with zero warnings)
cargo fmt --check                           # formatting check
powershell -File scripts\menu_test.ps1      # native menu UI test (needs release build)
```

See [Agents.md](Agents.md) for project structure and coding rules.

## Clean

```powershell
cargo clean
```

## Troubleshooting

| Problem | Fix |
|---|---|
| `cargo` not recognized | Refresh PATH (see above) or open a new terminal |
| `LNK1104: cannot open file 'msvcrt.lib'` | Run from a "Developer PowerShell for VS 2026 (Build Tools)", or run `"C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\VC\Auxiliary\Build\vcvars64.bat"` first in `cmd` |
| Window does not open, or graphics errors | Switch to the CPU renderer: set `"renderer": "cpu"` in settings.json or run with `--renderer cpu` |
| Build output looks red in PowerShell | Cargo writes progress to stderr. Check for `error:` lines, not the color |
