# Lite Editor — Session Handoff

Concise context summary for continuing work in a new session (e.g., Antigravity App). Read alongside [AGENTS.md](AGENTS.md) and [Requirements.md](Requirements.md) before making code changes.

---

## 1. Project Snapshot

- **Repository:** `https://github.com/sks710931/lite-editor` (`main`, latest commit `495dec8`)
- **Stack:** Rust (2024 edition) + `iced 0.14` (`tiny-skia` CPU renderer by default; `wgpu` GPU renderer opt-in) + `muda` / `rfd` / `windows-sys` + `tree-sitter 0.27`
- **Top Requirement (`R1`):** Lowest possible memory usage outranks every other feature.
- **MVP Status:** **All P0 MVP requirements are `✅` complete** (`0` open `P0-mvp` issues) and verified well below every `R1.1` memory budget.

### Recent Milestones (`git log` + uncommitted working tree)
- *Working tree* — **11 external grammar packs, `FreeLibrary` unloading, `R1.2.8` cache audit & portable `.zip` (`#26`, `#53`, `#50`, `#54`):** Added Python, JS/JSX, TS, TSX, Markdown, C, C++, and C# `grammar.dll` + `highlights.scm` packs (`+0.00 MB` on `lite-editor.exe`, `5.02 MB` portable `lite-editor-windows-x64.zip` via `scripts/package_release.ps1`), automatic `FreeLibrary` unloading when tabs close + `MAX_LOADED_GRAMMARS = 8` LRU cap, and full `R1.2.8` bounded-cache caps + `tests/bounded_caches_test.rs`.
- `495dec8` — **Model B external grammar DLLs (`#32`) & 4-editor empirical benchmark:** Removed all compiled-in Tree-sitter grammar crates from `lite-editor.exe` (`9.55 MB` → **`8.51 MB`**), added Win32 `LoadLibraryW`/`GetProcAddress`/`FreeLibrary` dynamic loader (`src/platform/dynlib.rs`), `scripts/build_grammars.ps1`, and `scripts/compare_editors.ps1`.
- `2955278` — **10 MB typing latency benchmark & CI memory gate (`#51`, `#49`):** Added `examples/typing_latency.rs`, `scripts/memory_baseline.json`, `scripts/memory_gate.ps1`, and `.github/workflows/ci.yml`.
- `37bf1c2` — **Declarative language packs, lazy viewport Tree-sitter highlighting & clean-tab reuse (`#11`, `#12`):** Added `src/plugins/`, `src/syntax/`, `src/ui/editor_highlighter.rs`, 28 `languages/<id>/language.json` manifests, clean-tab reuse on file open, and `Close Folder` tab cleanup.
- `1e1470b` — **Hot-exit unsaved buffer backup & restore (`#14`).**
- `fa62355` / `9f02a0e` — **Out-of-process document formatter (`Shift+Alt+F`, `#13`)** + scroll/gutter/Tab fixes.

---

## 2. Key Architecture & Invariants

1. **Strict Layering & File Size Limits ([AGENTS.md](AGENTS.md)):**
   - Target **≤ 300 lines** per `.rs` file (**400 hard cap**); zero inline `#[cfg(test)] mod tests` inside `src/` (all tests live in `tests/*_test.rs`).
   - `src/core/`: GUI/OS-agnostic domain logic (`commands`, `explorer`, `file_io`, `format`, `history`, `hot_exit`, `indent`, `search`, `tabs`).
   - `src/plugins/`: Declarative `language.json` schema (`manifest.rs`, `validate.rs`, `builtins.rs`, `registry.rs`).
   - `src/syntax/`: Lazy Tree-sitter highlighting (`registry.rs`, `session.rs`, `highlight.rs`, `line_index.rs`, `theme.rs`). Full-tree parses are capped at **`FULL_PARSE_MAX_BYTES = 256 KB`**; larger files automatically use viewport-windowed parsing (`±32` lines) to prevent multi-megabyte AST spikes.
   - `src/platform/`: Win32 isolation (`menu.rs`, `dialogs.rs`, `process.rs`, `dynlib.rs`). Every `unsafe` block carries a `// SAFETY:` comment.
   - `src/ui/` & `src/app/`: Stateless `iced` views and Elm-style state/update/action wiring. Inactive tabs dehydrate their `text_editor::Content` widget buffer so each extra tab costs `~0.08 MB`.
   - `vendor/`: Minimal `iced_graphics` / `cosmic-text` patches (marked `lite-editor patch`) for `O(viewport)` text shaping, off-screen `AttrsList` pruning, and bidirectional scroll highlighting.

2. **Model B Language Packs (Zero Compiled-In Grammars):**
   - `lite-editor.exe` embeds only `~15 KB` of fallback `language.json` metadata (`src/plugins/builtins.rs`) so a bare `.exe` still runs cleanly as plain text with extension, comment, and formatter defaults.
   - Layered pack discovery (`LanguageRegistry::discover()`):
     1. Embedded fallback metadata
     2. Portable `<exe_dir>\languages\` (or `./languages` in dev)
     3. User `%APPDATA%\LiteEditor\languages\` (drop-in packs & overrides, zero rebuild)
   - External `languages/<id>/grammar.dll` + `highlights.scm` (`MAX_QUERY_BYTES = 256 KB`) load strictly on first open of a matching file, unload automatically via `FreeLibrary` when the last tab of a language closes (`Editor::prune_unused_grammars`), and enforce a bounded LRU cap (`MAX_LOADED_GRAMMARS = 8`).
   - **RAII `FreeLibrary` safety:** Struct fields in `SyntaxSession` (`parser` → `state` → `registry`), `SnapshotMode::Full`, `ActiveState::Full`, and `CompiledSyntax` are ordered so `Parser` → `Tree` → `Query` → `Language` always drop **before** `GrammarLibrary` calls `FreeLibrary`.
   - Built DLLs (`languages/*/*.dll`) are gitignored; compile and stage all 11 packs (`rust`, `json`, `toml`, `python`, `javascript`, `typescript`, `tsx`, `markdown`, `c`, `cpp`, `csharp`) via `powershell -File scripts/build_grammars.ps1`, and package the standalone `5.02 MB` portable distribution (`target\dist\lite-editor-windows-x64.zip`) via `powershell -File scripts/package_release.ps1`.

---

## 3. Verified Benchmark Baseline (Commit `495dec8`, CPU Release)

Full history and 4-editor comparison live in [docs/benchmarks.md](docs/benchmarks.md) and [docs/memory-metrics.md](docs/memory-metrics.md).

| Metric | Lite Editor (CPU) | R1 Budget / Gate | Comparison (Same PC: Sublime 4 / Zed 1.33 / VS Code 1.108) |
| :--- | :---: | :---: | :--- |
| **Core `lite-editor.exe` size** | **`8.51 MB`** | `≤ 15 MB` | — |
| **Empty window (TaskMgr Private WS)** | **`7.8 MB`** (`398 ms`) | `≤ 10 MB` (hard `20 MB`) | `46.1 MB` (`6.0×`) / `85.7 MB` (`11.1×`) / `535.5 MB` (`69.5×`) |
| **Folder + Rust file (`rust/grammar.dll` loaded)** | **`9.2 MB`** (`374 ms`) | `≤ 15 MB` (hard `25 MB`) | `60.5 MB` (`6.2×`) / `97.9 MB` (`10.1×`) / `598.8 MB` (`61.7×`) |
| **10 MB `10mb.rs` (TaskMgr Private WS)** | **`49.4 MB`** (`468 ms`) | `≤ 60 MB` (hard `80 MB`) | `105.4 MB` (`2.1×`) / `634.8 MB` (`12.8×`) / `687.8 MB` (`13.9×`) |
| **27.7 MB `testdata/librechatlog.txt`** | **`130.4 MB`** (`+1.6 MB` Find) | No crash, flat scroll | `85.6 MB` (`849 ms`) / `188.3 MB` (`937 ms`) / `830.5 MB` (`3,651 ms`) |
| **10 MB p95 latency (Insert / Enter / Backspace / Scroll)** | **`5.47 / 6.20 / 6.39 / 3.10 ms`** | `≤ 16.0 ms` | — |

---

## 4. Build, Test & Mandatory Post-Task Gates

Run from `E:\Development\research\ide` in Windows PowerShell:

```powershell
# 1. Build external Tree-sitter grammar.dll packs (stages target\release\languages\ too)
powershell -ExecutionPolicy Bypass -File scripts/build_grammars.ps1

# 2. Format, lint (zero warnings required), unit/integration tests, and release build
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
powershell -ExecutionPolicy Bypass -File scripts/build_grammars.ps1 -StageRelease

# 3. Mandatory post-task benchmarks & regression suites (per AGENTS.md §4)
powershell -ExecutionPolicy Bypass -File scripts/memory_gate.ps1
powershell -ExecutionPolicy Bypass -File scripts/bench.ps1 -Renderers cpu
powershell -ExecutionPolicy Bypass -File scripts/real_file_test.ps1 -Renderers cpu
powershell -ExecutionPolicy Bypass -File scripts/menu_test.ps1
```

> **Guardrails ([AGENTS.md](AGENTS.md)):**
> - Log every post-task benchmark run and binary size delta in [docs/benchmarks.md](docs/benchmarks.md); flag any `> 10%` regression or `R1.1` budget breach.
> - Keep [Requirements.md](Requirements.md) and GitHub issues (`sks710931/lite-editor`) strictly in sync.
> - Do **not** run `git commit` or install system software unless explicitly requested by the user.

---

## 5. Open P1 Roadmap (Suggested Next Targets)

All 33 open issues (`P1` and `P2`) are mapped in [Requirements.md](Requirements.md) (Track 1: Model B Language Ecosystem & Packaging `#26`, `#50`, `#53`, `#54` is now `✅` complete). High-value **P1** next steps:

1. **Everyday Editing & Formatting Quick Wins:**
   - **[#17](https://github.com/sks710931/lite-editor/issues/17) (`F2.5`):** Toggle line comment (`Ctrl+/`) using `comments.line` already present in `language.json`.
   - **[#18](https://github.com/sks710931/lite-editor/issues/18) (`F2.6`):** Duplicate, move, and delete line shortcuts (`Shift+Alt+↓`, `Alt+↑/↓`, `Ctrl+Shift+K`).
   - **[#19](https://github.com/sks710931/lite-editor/issues/19) (`F2.7`):** Bracket matching & auto-closing pairs.
   - **[#27](https://github.com/sks710931/lite-editor/issues/27) (`F6.3`) & [#52](https://github.com/sks710931/lite-editor/issues/52) (`F11.6`):** Opt-in Format on Save & Settings UI (`Ctrl+,`).
2. **Workspace Navigation & Display:**
   - **[#21](https://github.com/sks710931/lite-editor/issues/21) (`F3.5`) & [#20](https://github.com/sks710931/lite-editor/issues/20) (`F3.4`):** Quick Open (`Ctrl+P`) and streaming Search in Files honoring `.gitignore`.
   - **[#22](https://github.com/sks710931/lite-editor/issues/22)–[#25](https://github.com/sks710931/lite-editor/issues/25) (`F4.5–F4.8`):** Word wrap (`Alt+Z`), font zoom (`Ctrl+=`/`Ctrl+-`), light/Windows theme, resizable/toggleable sidebar (`Ctrl+B`).
   - **[#15](https://github.com/sks710931/lite-editor/issues/15) & [#16](https://github.com/sks710931/lite-editor/issues/16) (`F1.6–F1.7`):** Disk change detection/reload & recent files/session restore.
3. **Explorer, On-Demand Git & On-Demand LSP:**
   - **Explorer:** `#37`, `#38`, `#39` (`F10.2–F10.4`)
   - **Git CLI (on-demand):** `#33`, `#34`, `#35`, `#36` (`F9.1–F9.4`)
   - **LSP (on-demand):** `#28`, `#29`, `#30`, `#31` (`F7.1–F7.4`)
