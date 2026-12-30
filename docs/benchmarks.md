# Lite Editor — Benchmark History

Chronological memory and startup benchmark log tracked after every completed coding task
(required by [Agents.md](../Agents.md) and [Requirements.md](../Requirements.md) R1).

- **Environment:** Windows x64, release build (`cargo build --release`), 1100×720 window,
  CPU renderer (`tiny-skia`, default).
- **Commands:**
  ```powershell
  powershell -File scripts\bench.ps1 -Renderers cpu   # standard post-task check
  powershell -File scripts\bench.ps1                  # both CPU and GPU renderers
  powershell -File scripts\compare_taskmgr.ps1        # Task Manager private WS vs VS Code/Notepad
  cargo run --release --example editor_memory         # headless 10 MB scroll & edit check
  ```
- **R1.1 Budgets (Task Manager private WS / hard limits):** Empty ≤ 10 MB (hard 20 MB),
  Folder + file ≤ 15 MB (hard 25 MB), 10 MB file ≤ 60 MB (hard 80 MB), Release exe ≤ 15 MB.

---

## Summary Timeline (CPU Renderer, Working Set / Private MB)

| Date (IST) | Task / Milestone | Exe (MB) | Empty WS / Priv | Folder + `main.rs` | 5k-File Folder | 10 MB File | 50 MB File | Ready (10 MB) | Notes / Delta |
|---|---|---:|---:|---:|---:|---:|---:|---:|---|
| 2026-12-27 14:58 | Initial baseline (`wgpu` default) | 10.03 | 213.7 / 243.5 | — | — | — | — | — | GPU backend overhead (~200 MB) |
| 2026-12-27 15:05 | Switch default to `tiny-skia` CPU | 2.81 | 20.7 / 8.9 | — | — | — | — | — | **−193 MB** empty window (−90 %) |
| 2026-12-27 15:45 | Runtime CPU/GPU switcher (`settings.json`) | 6.90 | 21.9 / 9.4 | — | — | — | — | — | +4.1 MB exe (both backends); +1.2 MB WS |
| 2026-12-27 16:15 | Explorer & open file (stock iced 0.14) | 6.98 | 22.1 / 9.5 | 28.2 / 15.0 | 66.9 / 54.6 | 3,121.9 / 3,238.4 | 14,229.3 / 15,868.0 | 8,142 ms | Found cosmic-text full-doc shaping bug |
| 2026-12-27 16:40 | Virtualized tree + `vendor/` shaping patches | 6.98 | 22.6 / 9.5 | 22.9 / 9.6 | 23.7 / 11.4 | 62.8 / 53.9 | 216.2 / 320.5 | 384 ms | **−98 %** on 10 MB file; flat scroll |
| 2026-12-27 23:50 | Native Win32 menus, save, undo/redo | 7.15 | 23.2 / 9.3 | 24.8 / 10.5 | 25.8 / 11.9 | 64.7 / 54.8 | 217.9 / 321.2 | 489 ms | +0.6–1.9 MB WS; undo capped at 32 MB |
| 2026-12-28 00:45 | Modular refactor (`Agents.md` layout) | 7.15 | 24.0 / 10.1 | 24.8 / 10.4 | 25.1 / 11.2 | 64.6 / 54.7 | 218.1 / 321.7 | 478 ms | Neutral (~0 MB delta) |
| 2026-12-28 02:50 | `#8` & `#9`: Encoding/EOL + Status bar | 7.16 | 24.0 / 10.1 | 23.8 / 9.6 | 25.1 / 11.2 | 64.5 / 54.4 | 218.1 / 321.6 | 507 ms | **~0 MB delta**; +0.01 MB exe; all R1.1 ✅ |
| 2026-12-28 03:16 | `#7` & `#6`: Indent settings, auto-indent, Tab/Shift+Tab | 7.18 | 23.3 / 9.3 | 23.9 / 10.2 | 25.0 / 12.0 | 64.7 / 54.7 | 218.2 / 321.7 | 583 ms | **~0 MB delta**; +0.02 MB exe; CPU+GPU checked |
| 2026-12-28 04:12 | `#5`: Go to Line (`Ctrl+G`) + O(viewport) jump patch | 7.24 | 23.4 / 9.3 | 24.0 / 10.2 | 26.2 / 12.2 | 64.8 / 54.8 | 218.3 / 321.7 | 723 ms | **~0 MB delta**; +0.06 MB exe (`text_input`); CPU+GPU checked |
| 2026-12-28 04:28 | `#3` & `#4`: Find/Replace (`regex-lite`) + highlight | 7.34 | 23.3 / 10.1 | 24.0 / 10.2 | 25.3 / 11.5 | 65.0 / 55.0 | 218.3 / 321.8 | 513 ms | **~0 MB delta**; +0.10 MB exe (`regex-lite`); CPU+GPU checked |
| 2026-12-28 04:57 | Fix scroll crash on pruned line layouts | 7.34 | 23.4 / 9.3 | 24.7 / 10.3 | 25.3 / 11.5 | 64.9 / 54.8 | 218.2 / 321.6 | 482 ms | **~0 MB delta**; +0.00 MB exe; CPU+GPU checked |
| 2026-12-28 05:09 | Viewport-only Find highlighting + `librechatlog.txt` bench | 7.34 | 24.4 / 10.1 | 24.7 / 10.3 | 25.9 / 11.9 | 64.8 / 54.7 | 218.2 / 321.6 | 493 ms | **Find+scroll: +693 → +1.6 MB**; `librechatlog.txt` 145.8 MB CPU / 339.2 MB GPU |
| 2026-12-28 14:22 | `#2` & `#10`: Line numbers gutter + Current-line highlight | 7.35 | 24.5 / 10.2 | 25.0 / 10.7 | 25.3 / 12.0 | 64.8 / 54.8 | 218.2 / 321.6 | 373 ms | **~0 MB delta**; +0.01 MB exe; `librechatlog.txt` 146.1 MB CPU (`findDelta +1.6 MB`) |
| 2026-12-28 15:04 | `#1`: Multi-tab support, dehydration & shared undo budget | 7.38 | 23.6 / 9.4 | 25.1 / 10.6 | 26.0 / 12.0 | 65.2 / 55.1 | 218.6 / 321.8 | 388 ms | **~0 MB delta**; **10 small tabs: 23.8 / 10.1 MB (~0.08 MB/tab)**; +0.03 MB exe |
| 2026-12-28 16:52 | `#13`: External formatter (`Shift+Alt+F`) | 7.44 | 24.6 / 10.1 | 24.9 / 10.3 | 25.4 / 11.2 | 65.0 / 54.7 | 218.3 / 321.4 | 484 ms | **~0 MB delta**; **10 small tabs: 24.6 / 10.2 MB**; +0.06 MB exe |
| 2026-12-28 17:08 | Fix gutter scroll repaint (`Text::Cached::visible_bounds`) | 7.44 | 24.5 / 10.2 | 24.8 / 10.3 | 25.4 / 12.4 | 64.9 / 54.8 | 218.3 / 321.7 | 682 ms | **~0 MB delta**; +0.00 MB exe; CPU+GPU checked |
| 2026-12-28 21:21 | Fix Tab/Indent scroll jump to bottom | 7.44 | 23.5 / 9.4 | 24.2 / 10.3 | 26.0 / 12.0 | 64.9 / 54.8 | 218.3 / 321.7 | 376 ms | **~0 MB delta**; 10 small tabs `23.6 / 9.2 MB`; +0.00 MB exe |
| 2026-12-28 21:38 | Fix `Shift+Alt+F` menu hijack & char insert | 7.44 | 23.5 / 9.4 | 24.2 / 10.3 | 25.9 / 12.0 | 64.9 / 54.8 | 218.3 / 321.5 | 386 ms | **0.0 MB delta**; +0.00 MB exe; release `Shift+Alt+F` verified |
| 2026-12-29 02:30 | `#14`: Hot-exit backup & crash/relaunch recovery | 7.50 | 23.5 / 9.4 | 24.8 / 10.4 | 26.2 / 12.0 | 64.9 / 54.8 | 218.5 / 321.7 | 357 ms | **0.0 MB delta**; +0.06 MB exe; zero idle timer overhead |
| 2026-12-29 14:24 | `#11`: Data-only language pack schema & registry (`F8.1`) | 7.60 | 23.6 / 9.4 | 24.9 / 10.3 | 25.6 / 12.0 | 65.1 / 54.9 | 218.5 / 321.7 | 390 ms | **~0 MB delta** (`0.0 MB` priv); +0.10 MB exe (28 JSON packs); 0 new deps |
| 2026-12-29 15:42 | `#11`: Built-in formatter & LSP defaults for popular languages | 7.60 | 23.6 / 9.4 | 24.5 / 10.4 | 25.3 / 12.1 | 65.1 / 54.8 | 218.3 / 321.3 | 374 ms | **0.0 MB delta**; +0.00 MB exe; 13 pack manifests enriched |
| 2026-12-30 12:46 | `#12`: Tree-sitter syntax highlighting (`F5.1–F5.3, F5.5`) — **MVP Complete** | 9.55 | 24.4 / 10.2 | 26.8 / 10.8 | 25.8 / 11.6 | 67.8 / 56.1 | 220.7 / 322.0 | 466 ms | **+0.4 MB priv** on Rust (`≤ 3 MB` F5.5 ✅); 256 KB hybrid windowed cap (`1mb.rs` 31.5 / 16.5 MB) |
| 2026-12-30 13:05 | Clean-tab reuse on open + `Close Folder` closes all tabs | 9.55 | 24.8 / 10.2 | 26.9 / 10.8 | 25.3 / 11.3 | 67.3 / 55.2 | 220.7 / 322.1 | 419 ms | **0.0 MB delta**; +0.00 MB exe; `menu_test.ps1` 37/37 |
| 2026-12-30 13:21 | `#51` & `#49`: 10 MB typing latency (`p95 6.44 ms`) + PR R1 memory gate | 9.55 | 24.5 / 10.1 | 27.1 / 10.9 | 26.5 / 12.2 | 67.9 / 56.2 | 221.2 / 322.6 | 730 ms | **TaskMgr Priv WS: 8.6 / 9.1 / 49.4 MB**; `memory_gate.ps1` PASS |
| 2026-12-30 14:22 | `#32`: Model B external `grammar.dll` packs (`0` compiled-in grammars) | **8.51** | 24.8 / 10.2 | 27.1 / 11.0 | 25.7 / 12.1 | 68.1 / 56.0 | 220.8 / 322.0 | 468 ms | **−1.04 MB exe**; **TaskMgr Priv WS: 7.8 / 9.2 / 49.4 MB**; typing `p95 5.47 ms` |
| 2026-12-30 15:11 | `#26`, `#53`, `#50`, `#54`: 11 external `grammar.dll` packs, `FreeLibrary` unload, cache caps & portable `.zip` | **8.51** | 24.8 / 10.2 | 27.2 / 11.0 | 26.6 / 12.3 | 67.3 / 55.2 | 220.8 / 322.1 | 621 ms | **+0.00 MB exe** (`5.02 MB` zip w/ 11 DLLs); **TaskMgr Priv WS: 7.9 / 10.0 / 49.6 MB**; `+0.4–1.3 MB`/grammar (`F5.5` ✅) |

---

## Latest Run Detail

### 2026-12-30 15:11 — `#26` (`[F5.4]`), `#53` (`[F8.5]`), `#50` (`[R1.2.8]`), & `#54` (`[F12.5]`): 11 Bundled External Grammar Packs, `FreeLibrary` Tab-Close/LRU Unloading, Bounded-Caches Audit & Portable `.zip` Release
- **Exe size & Portable Archive:** **`8.51 MB`** (`+0.00 MB` vs `8.51 MB`, limit `≤ 15.0 MB` ✅); `scripts/package_release.ps1` produces `target/dist/lite-editor-windows-x64.zip` (**`5.02 MB`** compressed archive bundling `lite-editor.exe`, 28 `language.json` manifests, and 11 external `grammar.dll` + `highlights.scm` packs: `rust`, `json`, `toml`, `python`, `javascript`/JSX, `typescript`, `tsx`, `markdown`, `c`, `cpp`, `csharp`).
- **Tests:** `cargo test` **87/87** across 16 integration test suites (new `tests/bounded_caches_test.rs` + expanded 11-language & OS-level `FreeLibrary` checks in `tests/syntax_test.rs`), `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/package_release.ps1` 2/2 standalone + bare-exe smoke checks PASS, `scripts/menu_test.ps1` 37/37 PASS, `scripts/real_file_test.ps1 -Renderers cpu` PASS (`findDelta +1.6 MB`), `scripts/memory_gate.ps1` PASS.
- **Task Manager Private Working Set (`R1.1` & `F5.5` per-grammar overhead):**
  - **Empty window (`0` DLLs loaded):** **`7.9 MB`** (`≤ 10.0 MB` ✅, hard `20.0 MB`)
  - **Folder + `src\main.rs` (`rust/grammar.dll` loaded):** **`10.0 MB`** (`≤ 15.0 MB` ✅, hard `25.0 MB`)
  - **10 MB Rust file (`10mb.rs`):** **`49.6 MB`** (`≤ 60.0 MB` ✅, hard `80.0 MB`)
  - **`F5.5` per-grammar Private WS delta (vs `7.7 MB` empty sample baseline, budget `≤ +3.0 MB`):** Python `8.2 MB` (**`+0.5 MB`**), TSX `8.4 MB` (**`+0.7 MB`**), C++ `9.0 MB` (**`+1.3 MB`**), C# `8.1 MB` (**`+0.4 MB`**) — all `≤ 3.0 MB` ✅.
- **10 MB Typing & Scroll Latency (`R1.3.2`, `examples/typing_latency.rs --assert`):**
  - **Char Insert:** `p50 = 6.38 ms`, **`p95 = 8.62 ms`**, `p99 = 9.74 ms` (`≤ 16.0 ms` ✅)
  - **Enter:** `p50 = 7.26 ms`, **`p95 = 8.48 ms`**, `p99 = 9.08 ms` (`≤ 16.0 ms` ✅)
  - **Backspace:** `p50 = 6.43 ms`, **`p95 = 9.32 ms`**, `p99 = 9.78 ms` (`≤ 16.0 ms` ✅)
  - **Scroll:** `p50 = 2.23 ms`, **`p95 = 3.79 ms`**, `p99 = 5.34 ms` (`≤ 16.0 ms` ✅)
- **Results (`scripts/bench.ps1 -Renderers cpu`):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window (`0` DLLs loaded) | 24.8 | 10.2 | 24.8 | 540 | 0.0 MB |
| CPU | Folder: project root | 24.9 | 10.3 | 24.9 | 154 | +0.8 MB |
| CPU | Folder: 5,000 files, flat | 26.6 | 12.3 | 26.6 | 158 | +0.9 MB |
| CPU | Folder + `src\main.rs` (`rust/grammar.dll`) | 27.2 | 11.0 | 27.2 | 386 | +0.1 MB |
| CPU | 10 small tabs | 26.2 | 10.2 | 26.4 | 483 | −0.1 MB |
| CPU | 1 MB file (`1mb.rs`) | 31.6 | 16.6 | 31.6 | 376 | −0.1 MB |
| CPU | 10 MB file (`10mb.rs`) | 67.3 | 55.2 | 75.6 | 621 | −0.8 MB |
| CPU | 50 MB file (`50mb.rs`) | 220.8 | 322.1 | 377.0 | 837 | 0.0 MB |
| CPU | `librechatlog.txt` (27.7 MB) | 146.2 | 169.9 | 201.2 | 727 | −0.1 MB |

- **Status:** All R1.1 budgets, R1.2.8 cache bounds, F5.5 per-grammar limits, and R1.3 targets sustained with `+0.00 MB` binary growth.

---

## Previous Run Detail

### 2026-12-30 14:22 — `#32` (`[F8.2 / R1.2.4]`) Model B Pivot: Lean `.exe` + External `grammar.dll` Language Packs
- **Exe size:** **`8.51 MB`** (**`−1.04 MB`** vs `9.55 MB`; zero compiled-in grammar crates — `rust/grammar.dll` `1,095 KB`, `json/grammar.dll` `14 KB`, `toml/grammar.dll` `30.5 KB` loaded on demand via Win32 `LoadLibraryW` / `FreeLibrary`)
- **Tests:** `cargo test` 82/82, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 37/37, `scripts/real_file_test.ps1 -Renderers cpu` PASS (`findDelta +1.6 MB`), `scripts/memory_gate.ps1` PASS
- **Task Manager Private Working Set (`R1.1`):**
  - **Empty window (`0` DLLs loaded):** **`7.8 MB`** (`≤ 10.0 MB` ✅)
  - **Folder + `src\main.rs` (`rust/grammar.dll` dynamically loaded):** **`9.2 MB`** (`≤ 15.0 MB` ✅)
  - **10 MB Rust file (`10mb.rs`):** **`49.4 MB`** (`≤ 60.0 MB` ✅)
- **10 MB Typing & Scroll Latency (`R1.3.2`, `examples/typing_latency.rs --assert`):**
  - **Char Insert:** `p50 = 4.03 ms`, **`p95 = 5.47 ms`**, `p99 = 7.24 ms` (`≤ 16.0 ms` ✅)
  - **Enter:** `p50 = 4.84 ms`, **`p95 = 6.20 ms`**, `p99 = 6.85 ms` (`≤ 16.0 ms` ✅)
  - **Backspace:** `p50 = 4.35 ms`, **`p95 = 6.39 ms`**, `p99 = 6.89 ms` (`≤ 16.0 ms` ✅)
  - **Scroll:** `p50 = 1.38 ms`, **`p95 = 3.10 ms`**, `p99 = 3.54 ms` (`≤ 16.0 ms` ✅)
- **Results (`scripts/bench.ps1 -Renderers cpu`):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window (`0` DLLs loaded) | 24.8 | 10.2 | 24.8 | 398 | +0.3 MB |
| CPU | Folder: project root | 24.1 | 9.6 | 24.5 | 138 | +0.2 MB |
| CPU | Folder: 5,000 files, flat | 25.7 | 12.1 | 26.3 | 141 | −0.8 MB |
| CPU | Folder + `src\main.rs` (`rust/grammar.dll`) | 27.1 | 11.0 | 27.1 | 374 | 0.0 MB |
| CPU | 10 small tabs | 26.3 | 10.6 | 26.3 | 372 | −0.6 MB |
| CPU | 1 MB file (`1mb.rs`) | 31.7 | 16.6 | 31.7 | 469 | +0.3 MB |
| CPU | 10 MB file (`10mb.rs`) | 68.1 | 56.0 | 75.7 | 468 | +0.2 MB |
| CPU | 50 MB file (`50mb.rs`) | 220.8 | 322.0 | 377.0 | 686 | −0.4 MB |
| CPU | `librechatlog.txt` (27.7 MB) | 146.3 | 170.0 | 201.1 | 466 | 0.0 MB |

- **Status:** All R1.1 budgets and R1.3 targets sustained with `0.0 MB` memory regression and `−1.04 MB` leaner core binary.

---

## Previous Run Detail

### 2026-12-30 13:21 — `#51` (`[R1.3.2]`) 10 MB Typing Latency & `#49` (`[R1.2.6 / R1.2.7]`) Automated R1 Memory Gate
- **Exe size:** `9.55 MB` (`+0.00 MB` vs `9.55 MB`, limit `≤ 15.0 MB`)
- **Tests:** `cargo test` 82/82 across 15 integration test suites, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/memory_gate.ps1 -SelfTest` PASS, `scripts/memory_gate.ps1` PASS
- **Task Manager Private Working Set (`R1.1`):**
  - **Empty window:** `8.6 MB` (budget `≤ 10.0 MB` ✅, hard `20.0 MB`)
  - **Folder + `src\main.rs`:** `9.1 MB` (budget `≤ 15.0 MB` ✅, hard `25.0 MB`)
  - **10 MB file (`10mb.rs`):** `49.4 MB` (budget `≤ 60.0 MB` ✅, hard `80.0 MB`)
- **10 MB Typing & Scroll Latency (`R1.3.2`, `examples/typing_latency.rs --assert`, 115,098 lines with windowed Rust Tree-sitter):**
  - **Char Insert:** `p50 = 4.73 ms`, **`p95 = 6.44 ms`**, `p99 = 7.32 ms`, `max = 7.92 ms` (`≤ 16.0 ms` ✅)
  - **Enter:** `p50 = 5.67 ms`, **`p95 = 6.94 ms`**, `p99 = 7.39 ms`, `max = 7.60 ms` (`≤ 16.0 ms` ✅)
  - **Backspace:** `p50 = 5.07 ms`, **`p95 = 8.37 ms`**, `p99 = 9.46 ms`, `max = 11.45 ms` (`≤ 16.0 ms` ✅)
  - **Scroll:** `p50 = 1.90 ms`, **`p95 = 3.35 ms`**, `p99 = 3.81 ms`, `max = 6.54 ms` (`≤ 16.0 ms` ✅)

---

## Previous Run Detail

### 2026-12-30 13:05 — Clean-Tab Reuse on File Open & `Close Folder` Tab Cleanup
- **Exe size:** `9.55 MB` (`+0.00 MB` vs `9.55 MB`)
- **Tests:** `cargo test` 81/81, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 37/37
- **Real-world log stress test (`scripts/real_file_test.ps1 -Renderers cpu` on `testdata/librechatlog.txt`):**
  - **CPU:** PASS — `open=146.5 MB`, `preFind=149.8 MB`, `postFind=151.5 MB`, `findDelta=+1.7 MB`
- **Results (`scripts/bench.ps1 -Renderers cpu`):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window | 24.8 | 10.2 | 24.8 | 378 | +0.4 MB |
| CPU | Folder: project root | 24.0 | 9.6 | 24.7 | 137 | −0.8 MB |
| CPU | Folder: 5,000 files, flat | 25.3 | 11.3 | 25.9 | 156 | −0.5 MB |
| CPU | Folder + `src\main.rs` | 26.9 | 10.8 | 26.9 | 417 | +0.1 MB |
| CPU | 10 small tabs | 26.1 | 10.1 | 26.3 | 374 | 0.0 MB |
| CPU | 1 MB file (`1mb.rs`) | 31.6 | 16.5 | 31.6 | 375 | +0.1 MB |
| CPU | 10 MB file (`10mb.rs`) | 67.3 | 55.2 | 75.4 | 419 | −0.5 MB |
| CPU | 50 MB file (`50mb.rs`) | 220.7 | 322.1 | 376.9 | 591 | 0.0 MB |
| CPU | `librechatlog.txt` (27.7 MB) | 146.5 | 170.4 | 201.0 | 484 | +0.4 MB |

- **Status:** All R1.1 budgets passing; `0.0 MB` delta.

---

## Previous Run Detail

### 2026-12-30 12:46 — `#12` (`[F5.1–F5.3, F5.5]`) Tree-Sitter Syntax Highlighting (P0 MVP Complete)
- **Exe size:** `9.55 MB` (`+1.95 MB` vs `7.60 MB`, adds `tree-sitter` runtime + Rust, JSON, and TOML grammars; well within `≤ 15 MB` R1.3.3 budget)
- **Tests:** `cargo test` 80/80 across 14 integration test suites, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 34/34
- **Real-world log stress test (`scripts/real_file_test.ps1` on `testdata/librechatlog.txt`):**
  - **CPU:** PASS — `open=146.2 MB`, `preFind=149.8 MB`, `postFind=149.8 MB`, **`findDelta=+0.0 MB`** (off-screen `AttrsList` pruning frees search highlight spans outside `±32` lines)
  - **GPU:** PASS — `open=344.2 MB`, `preFind=351.2 MB`, `postFind=353.3 MB`, `findDelta=+2.1 MB`
- **Results (`scripts/bench.ps1` — CPU & GPU renderers):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window (`0` grammars loaded) | 24.4 | 10.2 | 24.4 | 478 | +0.8 MB |
| CPU | Folder: project root | 24.8 | 10.3 | 24.8 | 138 | +0.9 MB |
| CPU | Folder: 5,000 files, flat | 25.8 | 11.6 | 26.1 | 156 | +0.5 MB |
| CPU | Folder + `src\main.rs` (Rust grammar + incremental `Tree`) | 26.8 | 10.8 | 26.8 | 375 | +2.3 MB (+0.4 MB priv) |
| CPU | 10 small tabs (10 `.rs` tabs, active-only `Tree`) | 26.1 | 10.1 | 26.4 | 403 | +2.2 MB (+0.7 MB priv) |
| CPU | 1 MB file (`1mb.rs`, windowed Tree-sitter) | 31.5 | 16.5 | 31.5 | 389 | +2.7 MB (+0.6 MB priv) |
| CPU | 10 MB file (`10mb.rs`, windowed Tree-sitter) | 67.8 | 56.1 | 75.5 | 466 | +2.7 MB (+1.3 MB priv) |
| CPU | 50 MB file (`50mb.rs`, windowed Tree-sitter) | 220.7 | 322.0 | 376.9 | 590 | +2.4 MB (+0.7 MB priv) |
| CPU | `librechatlog.txt` (27.7 MB, plain text) | 146.1 | 170.0 | 201.0 | 483 | 0.0 MB |
| GPU | Empty window | 218.2 | 254.6 | 218.2 | 159 | 0.0 MB |
| GPU | Folder: project root | 218.3 | 255.3 | 218.3 | 172 | −0.3 MB |
| GPU | Folder: 5,000 files, flat | 215.0 | 254.7 | 215.0 | 171 | +0.1 MB |
| GPU | Folder + `src\main.rs` | 225.5 | 256.0 | 225.5 | 1469 | +6.4 MB |
| GPU | 10 small tabs | 220.4 | 251.6 | 220.4 | 1592 | −2.2 MB |
| GPU | 1 MB file (`1mb.rs`) | 225.8 | 262.4 | 225.8 | 1627 | +2.4 MB |
| GPU | 10 MB file (`10mb.rs`) | 261.4 | 295.8 | 264.8 | 1708 | +2.3 MB |
| GPU | 50 MB file (`50mb.rs`) | 418.6 | 566.6 | 566.3 | 1987 | +6.4 MB |
| GPU | `librechatlog.txt` (27.7 MB) | 339.7 | 412.3 | 390.3 | 1930 | −4.2 MB |

- **Status:** All R1.1 budgets, R1.3 performance targets, and F5.5 (`≤ 3 MB/grammar`, viewport-proportional highlighting state) passing. Lowering `FULL_PARSE_MAX_BYTES` from `2 MB` to `256 KB` (~7,500 lines) cut `1mb.rs` working set from `81.0 MB` → `31.5 MB` (`−49.5 MB`) while keeping live Rust syntax highlighting across `1mb.rs`, `10mb.rs`, and `50mb.rs`.

---

## Previous Run Detail

### 2026-12-29 15:42 — `#11` (`[F8.1]`) Built-In Formatter & LSP Defaults for Popular Languages
- **Exe size:** `7.60 MB` (`+0.00 MB` vs `7.60 MB`)
- **Tests:** `cargo test` 74/74, `cargo clippy --all-targets -- -D warnings` 0 warnings
- **Real-world log stress test (`scripts/real_file_test.ps1 -Renderers cpu` on `testdata/librechatlog.txt`):**
  - **CPU:** PASS — `open=146.5 MB`, `preFind=149.6 MB`, `postFind=151.3 MB`, `findDelta=+1.7 MB`
- **Results (`scripts/bench.ps1 -Renderers cpu`):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window | 23.6 | 9.4 | 23.9 | 492 | 0.0 MB |
| CPU | Folder: project root | 23.9 | 9.5 | 24.3 | 152 | 0.0 MB |
| CPU | Folder: 5,000 files, flat | 25.3 | 12.1 | 25.4 | 141 | −0.3 MB |
| CPU | Folder + `src\main.rs` | 24.5 | 10.4 | 24.6 | 357 | −0.4 MB |
| CPU | 10 small tabs | 23.9 | 9.4 | 24.5 | 375 | +0.1 MB |
| CPU | 1 MB file | 28.8 | 15.9 | 29.1 | 356 | −0.6 MB |
| CPU | 10 MB file | 65.1 | 54.8 | 72.3 | 374 | 0.0 MB |
| CPU | 50 MB file | 218.3 | 321.3 | 376.9 | 683 | −0.2 MB |
| CPU | `librechatlog.txt` (27.7 MB) | 146.1 | 170.0 | 201.0 | 497 | 0.0 MB |

- **Status:** All R1.1 budgets passing; `0.0 MB` delta.

---

## Previous Run Detail

### 2026-12-29 14:24 — `#11` (`[F8.1]`) Data-Only Language Pack Schema & Registry
- **Exe size:** `7.60 MB` (`+0.10 MB` vs `7.50 MB`, embeds 28 `languages/<id>/language.json` manifests; 0 new crate dependencies)
- **Tests:** `cargo test` 74/74, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 34/34
- **Real-world log stress test (`scripts/real_file_test.ps1 -Renderers cpu` on `testdata/librechatlog.txt`):**
  - **CPU:** PASS — `open=146.5 MB`, `preFind=149.7 MB`, `postFind=151.4 MB`, `findDelta=+1.6 MB`
- **Results (`scripts/bench.ps1 -Renderers cpu`):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window | 23.6 | 9.4 | 24.1 | 405 | +0.1 MB |
| CPU | Folder: project root | 23.9 | 9.6 | 24.3 | 166 | +0.2 MB |
| CPU | Folder: 5,000 files, flat | 25.6 | 12.0 | 25.7 | 156 | −0.6 MB |
| CPU | Folder + `src\main.rs` | 24.9 | 10.3 | 24.9 | 388 | +0.1 MB |
| CPU | 10 small tabs | 23.8 | 9.4 | 24.4 | 451 | −0.8 MB |
| CPU | 1 MB file | 29.4 | 15.9 | 29.4 | 406 | −0.1 MB |
| CPU | 10 MB file | 65.1 | 54.9 | 72.3 | 390 | +0.2 MB |
| CPU | 50 MB file | 218.5 | 321.7 | 376.8 | 624 | 0.0 MB |
| CPU | `librechatlog.txt` (27.7 MB) | 146.1 | 170.0 | 201.0 | 515 | +0.1 MB |

- **Status:** All R1.1 budgets passing; ~0 MB memory delta (manifest metadata only; grammars/queries remain unloaded until first use in `#12`).

---

## Previous Run Detail

### 2026-12-29 02:30 — `#14` (`[F12.3]`) Hot-Exit Backup & Crash/Relaunch Recovery
- **Exe size:** `7.50 MB` (`+0.06 MB` vs `7.44 MB`)
- **Tests:** `cargo test` 70/70, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 34/34, live crash-kill E2E recovery PASS (debounced backup → hard kill → dirty restore → Save + cleanup)
- **Real-world log stress test (`scripts/real_file_test.ps1 -Renderers cpu` on `testdata/librechatlog.txt`):**
  - **CPU:** PASS — `open=146.0 MB`, `preFind=149.5 MB`, `postFind=151.1 MB`, `findDelta=+1.6 MB`
- **Results (`scripts/bench.ps1 -Renderers cpu`):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window | 23.5 | 9.4 | 24.1 | 339 | 0.0 MB |
| CPU | Folder: project root | 23.7 | 9.5 | 24.3 | 137 | −1.0 MB |
| CPU | Folder: 5,000 files, flat | 26.2 | 12.0 | 26.2 | 140 | +0.3 MB |
| CPU | Folder + `src\main.rs` | 24.8 | 10.4 | 24.8 | 356 | +0.6 MB |
| CPU | 10 small tabs | 24.6 | 10.2 | 24.6 | 373 | +0.9 MB |
| CPU | 1 MB file | 29.5 | 16.2 | 29.5 | 248 | +0.7 MB |
| CPU | 10 MB file | 64.9 | 54.8 | 72.1 | 357 | 0.0 MB |
| CPU | 50 MB file | 218.5 | 321.7 | 376.8 | 467 | +0.2 MB |
| CPU | `librechatlog.txt` (27.7 MB) | 146.0 | 169.9 | 200.9 | 373 | −0.3 MB |

- **Status:** All R1.1 budgets passing; zero regressions.

---

## Previous Run Detail

### 2026-12-28 21:38 — Fix `Shift+Alt+F` Win32 Menu Hijack & Editor Insert
- **Exe size:** `7.44 MB` (`+0.00 MB` vs `7.44 MB`)
- **Tests:** `cargo test` 66/66, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 34/34, release live `Shift+Alt+F` + `Ctrl+S` PASS on `.rs` file
- **Real-world log stress test (`scripts/real_file_test.ps1 -Renderers cpu` on `testdata/librechatlog.txt`):**
  - **CPU:** PASS — `open=146.0 MB`, `preFind=178.6 MB`, `postFind=179.7 MB`, `findDelta=+1.1 MB`
- **Results (`scripts/bench.ps1 -Renderers cpu`):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window | 23.5 | 9.4 | 24.1 | 381 | 0.0 MB |
| CPU | Folder: project root | 24.7 | 10.3 | 24.7 | 166 | +0.2 MB |
| CPU | Folder: 5,000 files, flat | 25.9 | 12.0 | 25.9 | 173 | −0.1 MB |
| CPU | Folder + `src\main.rs` | 24.2 | 10.3 | 24.3 | 402 | 0.0 MB |
| CPU | 10 small tabs | 23.7 | 9.4 | 24.2 | 404 | +0.1 MB |
| CPU | 1 MB file | 28.8 | 16.0 | 29.2 | 401 | −0.5 MB |
| CPU | 10 MB file | 64.9 | 54.8 | 72.1 | 386 | 0.0 MB |
| CPU | 50 MB file | 218.3 | 321.5 | 376.8 | 593 | 0.0 MB |
| CPU | `librechatlog.txt` (27.7 MB) | 146.3 | 170.3 | 200.8 | 375 | 0.0 MB |

- **Status:** All R1.1 budgets passing; zero regressions.

---

## Previous Run Detail

### 2026-12-28 21:21 — Fix Tab / Indent / Undo / Format Scroll Jump
- **Exe size:** `7.44 MB` (`+0.00 MB` vs `7.44 MB`)
- **Tests:** `cargo test` 66/66, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 34/34, scroll-and-Tab screenshot verified (`tabs.rs` line `85` stays locked at top of viewport)
- **Real-world log stress test (`scripts/real_file_test.ps1` on `testdata/librechatlog.txt`):**
  - **CPU:** PASS — `open=146.0 MB`, `preFind=149.7 MB`, `postFind=151.5 MB`, `findDelta=+1.9 MB`
  - **GPU:** PASS — `open=339.7 MB`, `preFind=348.4 MB`, `postFind=350.5 MB`, `findDelta=+2.1 MB`
- **Results (`scripts/bench.ps1` — CPU & GPU renderers):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window | 23.5 | 9.4 | 24.1 | 370 | −1.0 MB |
| CPU | Folder: project root | 24.5 | 10.3 | 24.5 | 153 | +0.8 MB |
| CPU | Folder: 5,000 files, flat | 26.0 | 12.0 | 26.0 | 153 | +0.6 MB |
| CPU | Folder + `src\main.rs` | 24.2 | 10.3 | 24.3 | 360 | −0.6 MB |
| CPU | 10 small tabs | 23.6 | 9.2 | 24.3 | 389 | −1.0 MB |
| CPU | 1 MB file | 29.3 | 15.9 | 29.3 | 370 | +0.6 MB |
| CPU | 10 MB file | 64.9 | 54.8 | 72.1 | 376 | 0.0 MB |
| CPU | 50 MB file | 218.3 | 321.7 | 376.7 | 576 | 0.0 MB |
| CPU | `librechatlog.txt` (27.7 MB) | 146.3 | 170.3 | 200.9 | 465 | +0.4 MB |
| GPU | Empty window | 218.2 | 253.3 | 218.2 | 141 | 0.0 MB |
| GPU | Folder: project root | 218.6 | 253.2 | 218.6 | 155 | +0.4 MB |
| GPU | Folder: 5,000 files, flat | 214.9 | 252.4 | 214.9 | 171 | −4.8 MB |
| GPU | Folder + `src\main.rs` | 219.1 | 250.8 | 219.1 | 1589 | +0.2 MB |
| GPU | 10 small tabs | 222.6 | 253.9 | 222.6 | 1496 | +3.9 MB |
| GPU | 1 MB file | 223.4 | 257.5 | 223.5 | 1696 | +0.1 MB |
| GPU | 10 MB file | 259.1 | 295.6 | 261.5 | 1804 | −3.9 MB |
| GPU | 50 MB file | 412.2 | 567.6 | 566.0 | 2200 | −0.3 MB |
| GPU | `librechatlog.txt` (27.7 MB) | 343.9 | 412.0 | 390.6 | 1804 | +0.2 MB |

- **Status:** All R1.1 budgets passing; zero regressions.

---

## Previous Run Detail

### 2026-12-28 17:08 — Fix Gutter Scroll Repaint (`vendor/iced_graphics/src/text.rs`)
- **Exe size:** `7.44 MB` (`+0.00 MB` vs `7.44 MB`)
- **Tests:** `cargo test` 65/65, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 34/34, scroll screenshot verified (`tabs.rs` lines `116–144`)
- **Real-world log stress test (`scripts/real_file_test.ps1` on `testdata/librechatlog.txt`):**
  - **CPU:** PASS — `open=145.9 MB`, `preFind=149.4 MB`, `postFind=151.5 MB`, `findDelta=+2.0 MB`
  - **GPU:** PASS — `open=339.5 MB`, `preFind=347.6 MB`, `postFind=350.1 MB`, `findDelta=+2.5 MB`
- **Results (`scripts/bench.ps1` — CPU & GPU renderers):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window | 24.5 | 10.2 | 24.5 | 604 | −0.1 MB |
| CPU | Folder: project root | 23.7 | 9.5 | 24.2 | 180 | −1.1 MB |
| CPU | Folder: 5,000 files, flat | 25.4 | 12.4 | 25.8 | 171 | 0.0 MB |
| CPU | Folder + `src\main.rs` | 24.8 | 10.3 | 24.8 | 509 | −0.1 MB |
| CPU | 10 small tabs | 24.6 | 10.1 | 24.6 | 512 | 0.0 MB |
| CPU | 1 MB file | 28.7 | 16.0 | 29.0 | 497 | −0.1 MB |
| CPU | 10 MB file | 64.9 | 54.8 | 72.1 | 682 | −0.1 MB |
| CPU | 50 MB file | 218.3 | 321.7 | 376.7 | 841 | 0.0 MB |
| CPU | `librechatlog.txt` (27.7 MB) | 145.9 | 169.9 | 200.9 | 608 | −0.6 MB |
| GPU | Empty window | 218.2 | 255.1 | 218.2 | 174 | −0.1 MB |
| GPU | Folder: project root | 218.2 | 252.6 | 218.2 | 187 | −0.2 MB |
| GPU | Folder: 5,000 files, flat | 219.7 | 254.7 | 219.7 | 184 | −0.4 MB |
| GPU | Folder + `src\main.rs` | 218.9 | 252.7 | 218.9 | 2131 | −0.4 MB |
| GPU | 10 small tabs | 218.7 | 250.4 | 218.7 | 2065 | new baseline |
| GPU | 1 MB file | 223.3 | 256.8 | 223.3 | 2053 | −0.3 MB |
| GPU | 10 MB file | 263.0 | 297.0 | 263.0 | 2132 | +3.8 MB |
| GPU | 50 MB file | 412.5 | 563.9 | 566.2 | 2948 | +0.1 MB |
| GPU | `librechatlog.txt` (27.7 MB) | 343.7 | 415.2 | 390.1 | 3237 | +3.7 MB |

- **Status:** All R1.1 budgets passing; zero regressions.

---

## Previous Run Detail

### 2026-12-28 16:52 — `#13` (`[F6.1 / F6.2]`) External Formatter (`Shift+Alt+F`)
- **Exe size:** `7.44 MB` (`+0.06 MB` vs `7.38 MB`)
- **Tests:** `cargo test` 64/64, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 34/34 (26 commands)
- **Real-world log stress test (`scripts/real_file_test.ps1 -Renderers cpu` on `testdata/librechatlog.txt`):**
  - **CPU:** PASS — `open=146.0 MB`, `preFind=149.6 MB`, `postFind=151.4 MB`, `findDelta=+1.9 MB`
- **Results (`scripts/bench.ps1 -Renderers cpu`):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window | 24.6 | 10.1 | 24.6 | 363 | +1.0 MB |
| CPU | Folder: project root | 24.8 | 10.2 | 24.8 | 136 | +1.0 MB |
| CPU | Folder: 5,000 files, flat | 25.4 | 11.2 | 26.0 | 142 | −0.6 MB |
| CPU | Folder + `src\main.rs` | 24.9 | 10.3 | 24.9 | 476 | −0.2 MB |
| CPU | 10 small tabs | 24.6 | 10.2 | 24.6 | 511 | +0.8 MB |
| CPU | 1 MB file | 28.8 | 15.9 | 29.3 | 483 | −0.5 MB |
| CPU | 10 MB file | 65.0 | 54.7 | 72.2 | 484 | −0.2 MB |
| CPU | 50 MB file | 218.3 | 321.4 | 376.8 | 700 | −0.3 MB |
| CPU | `librechatlog.txt` (27.7 MB) | 146.5 | 170.4 | 201.0 | 575 | +0.4 MB |

- **Status:** All R1.1 budgets passing; zero regressions (on-demand child process leaves zero resident memory after formatting).

---

## Previous Run Detail

### 2026-12-28 15:04 — `#1` (`[F4.2]`) Tabs for Multiple Open Files
- **Exe size:** `7.38 MB` (`+0.03 MB` vs `7.35 MB`)
- **Tests:** `cargo test` 58/58, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 33/33 (25 commands + multi-tab flows)
- **Real-world log stress test (`scripts/real_file_test.ps1 -Renderers cpu` on `testdata/librechatlog.txt`):**
  - **CPU:** PASS — `open=146.2 MB`, `preFind=149.5 MB`, `postFind=151.2 MB`, `findDelta=+1.6 MB`
- **Results (`scripts/bench.ps1 -Renderers cpu`):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window | 23.6 | 9.4 | 24.4 | 390 | −0.9 MB |
| CPU | Folder: project root | 23.8 | 9.5 | 24.3 | 134 | +0.2 MB |
| CPU | Folder: 5,000 files, flat | 26.0 | 12.0 | 26.0 | 156 | +0.7 MB |
| CPU | Folder + `src\main.rs` | 25.1 | 10.6 | 25.1 | 372 | +0.1 MB |
| CPU | 10 small tabs | 23.8 | 10.1 | 24.2 | 500 | new baseline (~0.08 MB/tab) |
| CPU | 1 MB file | 29.3 | 15.9 | 29.3 | 359 | −0.1 MB |
| CPU | 10 MB file | 65.2 | 55.1 | 72.2 | 388 | +0.4 MB |
| CPU | 50 MB file | 218.6 | 321.8 | 376.8 | 575 | +0.4 MB |
| CPU | `librechatlog.txt` (27.7 MB) | 146.1 | 170.0 | 201.0 | 465 | 0.0 MB |

- **Status:** All R1.1 budgets passing (`10 small tabs` adds `+0.7 MB` private across 9 extra tabs ≈ `0.08 MB/tab`, >12× below the `1 MB/tab` R1.1 target); zero regressions.

---

## Previous Run Detail

### 2026-12-28 14:22 — `#2` (`[F4.1]`) Line Numbers Gutter & `#10` (`[F4.4]`) Current-Line Highlight
- **Exe size:** `7.35 MB` (`+0.01 MB` vs `7.34 MB`)
- **Tests:** `cargo test` 52/52, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 28/28 (23 commands)
- **Real-world log stress test (`scripts/real_file_test.ps1` on `testdata/librechatlog.txt`):**
  - **CPU:** PASS — `open=145.9 MB`, `preFind=149.6 MB`, `postFind=151.2 MB`, `findDelta=+1.6 MB`
  - **GPU:** PASS — `open=340.0 MB`, `preFind=348.5 MB`, `postFind=350.6 MB`, `findDelta=+2.1 MB`
- **Results (`scripts/bench.ps1` — CPU & GPU renderers):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window | 24.5 | 10.2 | 24.5 | 461 | +0.1 MB |
| CPU | Folder: project root | 23.6 | 9.5 | 24.0 | 151 | 0.0 MB |
| CPU | Folder: 5,000 files, flat | 25.3 | 12.0 | 25.7 | 155 | −0.6 MB |
| CPU | Folder + `src\main.rs` | 25.0 | 10.7 | 25.0 | 374 | +0.3 MB |
| CPU | 1 MB file | 29.4 | 16.2 | 29.4 | 374 | +0.9 MB |
| CPU | 10 MB file | 64.8 | 54.8 | 72.0 | 373 | 0.0 MB |
| CPU | 50 MB file | 218.2 | 321.6 | 376.6 | 578 | 0.0 MB |
| CPU | `librechatlog.txt` (27.7 MB) | 146.1 | 170.2 | 200.8 | 482 | +0.3 MB |
| GPU | Empty window | 218.3 | 254.1 | 218.3 | 169 | +0.3 MB |
| GPU | Folder: project root | 218.4 | 254.7 | 218.4 | 157 | +0.5 MB |
| GPU | Folder: 5,000 files, flat | 220.1 | 256.8 | 220.1 | 155 | +0.5 MB |
| GPU | Folder + `src\main.rs` | 219.3 | 252.5 | 219.3 | 1581 | +0.4 MB |
| GPU | 1 MB file | 223.6 | 258.6 | 223.6 | 1576 | +0.3 MB |
| GPU | 10 MB file | 259.2 | 297.5 | 261.7 | 1684 | +0.5 MB |
| GPU | 50 MB file | 412.4 | 565.7 | 566.1 | 1805 | +0.1 MB |
| GPU | `librechatlog.txt` (27.7 MB) | 340.0 | 411.2 | 390.5 | 1788 | +0.8 MB |

- **Status:** All R1.1 budgets and R1.3 targets passing; zero regressions.

---

## Previous Run Detail

### 2026-12-28 05:09 — Viewport-Only Highlighting & `librechatlog.txt` Benchmark Integration
- **Exe size:** `7.34 MB` (`+0.00 MB` vs `7.34 MB`)
- **Tests:** `cargo test` 46/46, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 28/28 (23 commands)
- **Real-world log stress test (`scripts/real_file_test.ps1` on `testdata/librechatlog.txt`):**
  - **CPU:** PASS — `open=145.7 MB`, `preFind=149.4 MB`, `postFind=151.0 MB`, **`findDelta=+1.6 MB`** (down from `+693.3 MB`)
  - **GPU:** PASS — `open=339.5 MB`, `preFind=348.1 MB`, `postFind=349.8 MB`, **`findDelta=+1.6 MB`**
- **Results (`scripts/bench.ps1` — CPU & GPU renderers):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window | 24.4 | 10.1 | 24.4 | 524 | +1.0 MB |
| CPU | Folder: project root | 23.6 | 9.5 | 24.4 | 199 | 0.0 MB |
| CPU | Folder: 5,000 files, flat | 25.9 | 11.9 | 25.9 | 171 | +0.6 MB |
| CPU | Folder + `src\main.rs` | 24.7 | 10.3 | 24.7 | 386 | 0.0 MB |
| CPU | 1 MB file | 28.5 | 15.9 | 28.7 | 372 | 0.0 MB |
| CPU | 10 MB file | 64.8 | 54.7 | 72.0 | 493 | −0.1 MB |
| CPU | 50 MB file | 218.2 | 321.6 | 376.5 | 730 | 0.0 MB |
| CPU | `librechatlog.txt` (27.7 MB) | 145.8 | 169.9 | 200.8 | 586 | new baseline |
| GPU | Empty window | 218.0 | 254.4 | 218.0 | 156 | −0.3 MB |
| GPU | Folder: project root | 217.9 | 253.6 | 217.9 | 235 | −0.6 MB |
| GPU | Folder: 5,000 files, flat | 219.6 | 256.5 | 219.6 | 205 | +0.1 MB |
| GPU | Folder + `src\main.rs` | 218.9 | 251.4 | 218.9 | 1596 | −0.5 MB |
| GPU | 1 MB file | 223.3 | 257.3 | 223.3 | 1920 | 0.0 MB |
| GPU | 10 MB file | 258.7 | 296.9 | 261.1 | 1857 | −0.5 MB |
| GPU | 50 MB file | 412.3 | 562.4 | 566.0 | 2277 | −0.1 MB |
| GPU | `librechatlog.txt` (27.7 MB) | 339.2 | 414.0 | 390.2 | 2020 | new baseline |

- **Status:** All R1.1 budgets passing; no regressions.

---

## Previous Run Detail

### 2026-12-28 04:57 — Fix Scroll Crash on Pruned Line Layouts (`vendor/iced_graphics`)
- **Exe size:** `7.34 MB` (`+0.00 MB` vs `7.34 MB`)
- **Tests:** `cargo test` 45/45, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 28/28 (23 commands), GUI repro on `testdata/librechatlog.txt` PASS (CPU & GPU, empty stderr)
- **Results (`scripts/bench.ps1` — CPU & GPU renderers):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window | 23.4 | 9.3 | 24.3 | 479 | +0.1 MB |
| CPU | Folder: project root | 23.6 | 9.5 | 24.3 | 185 | 0.0 MB |
| CPU | Folder: 5,000 files, flat | 25.3 | 11.5 | 25.6 | 172 | 0.0 MB |
| CPU | Folder + `src\main.rs` | 24.7 | 10.3 | 24.7 | 374 | +0.7 MB |
| CPU | 1 MB file | 28.5 | 15.9 | 29.0 | 387 | −0.7 MB |
| CPU | 10 MB file | 64.9 | 54.8 | 72.0 | 482 | −0.1 MB |
| CPU | 50 MB file | 218.2 | 321.6 | 376.6 | 826 | −0.1 MB |
| GPU | Empty window | 218.3 | 255.0 | 218.3 | 155 | +0.4 MB |
| GPU | Folder: project root | 218.5 | 253.8 | 218.5 | 158 | +0.4 MB |
| GPU | Folder: 5,000 files, flat | 219.5 | 255.7 | 219.5 | 156 | +4.9 MB |
| GPU | Folder + `src\main.rs` | 219.4 | 254.6 | 219.4 | 1708 | +0.7 MB |
| GPU | 1 MB file | 223.3 | 256.2 | 223.3 | 1676 | −0.6 MB |
| GPU | 10 MB file | 259.2 | 295.3 | 261.5 | 1679 | +0.5 MB |
| GPU | 50 MB file | 412.4 | 563.9 | 565.9 | 1895 | +0.1 MB |

- **Status:** All R1.1 budgets passing; no regressions. (Note: during the `librechatlog.txt` GUI repro, WS rose from 146 MB on open to ~766 MB CPU / ~931 MB GPU after scrolling, emoji lines, Go to Line, selection, and `Ctrl+F "error"` — worth investigating separately.)

---

## Previous Run Detail

### 2026-12-28 04:28 — `#3` (`[F3.1]`) & `#4` (`[F3.2]`) Find & Replace
- **Exe size:** `7.34 MB` (`+0.10 MB` vs `7.24 MB`, adds pure-Rust `regex-lite`)
- **Tests:** `cargo test` 44/44, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 28/28 (23 commands)
- **Results (`scripts/bench.ps1` — CPU & GPU renderers):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window | 23.3 | 10.1 | 23.9 | 608 | −0.1 MB |
| CPU | Folder: project root | 23.6 | 9.5 | 24.4 | 165 | 0.0 MB |
| CPU | Folder: 5,000 files, flat | 25.3 | 11.5 | 26.1 | 170 | −0.9 MB |
| CPU | Folder + `src\main.rs` | 24.0 | 10.2 | 24.2 | 405 | 0.0 MB |
| CPU | 1 MB file | 29.2 | 15.9 | 29.2 | 389 | +0.7 MB |
| CPU | 10 MB file | 65.0 | 55.0 | 72.0 | 513 | +0.2 MB |
| CPU | 50 MB file | 218.3 | 321.8 | 376.5 | 605 | 0.0 MB |
| GPU | Empty window | 217.9 | 254.3 | 217.9 | 172 | +42.2 MB |
| GPU | Folder: project root | 218.1 | 252.9 | 218.1 | 155 | −0.1 MB |
| GPU | Folder: 5,000 files, flat | 214.6 | 252.9 | 214.6 | 155 | +0.1 MB |
| GPU | Folder + `src\main.rs` | 218.7 | 250.5 | 218.7 | 1944 | 0.0 MB |
| GPU | 1 MB file | 223.9 | 258.3 | 223.9 | 1960 | +0.7 MB |
| GPU | 10 MB file | 258.7 | 297.5 | 261.1 | 2008 | −0.1 MB |
| GPU | 50 MB file | 412.3 | 565.2 | 565.8 | 2687 | 0.0 MB |

- **Status:** All R1.1 budgets passing; no regressions (GPU empty returned to its normal ~218 MB baseline).

---

## Previous Run Detail

### 2026-12-28 04:12 — `#5` (`[F3.3]`) Go to Line (`Ctrl+G`)
- **Exe size:** `7.24 MB` (`+0.06 MB` vs `7.18 MB`, pulls in `iced::widget::text_input`)
- **Tests:** `cargo test` 37/37, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 28/28
- **Results (`scripts/bench.ps1` — CPU & GPU renderers):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window | 23.4 | 9.3 | 23.8 | 467 | +0.1 MB |
| CPU | Folder: project root | 23.6 | 9.5 | 24.1 | 164 | +0.1 MB |
| CPU | Folder: 5,000 files, flat | 26.2 | 12.2 | 26.2 | 138 | +1.2 MB |
| CPU | Folder + `src\main.rs` | 24.0 | 10.2 | 24.2 | 458 | +0.1 MB |
| CPU | 1 MB file | 28.5 | 15.9 | 28.8 | 1333 | −0.6 MB |
| CPU | 10 MB file | 64.8 | 54.8 | 72.0 | 723 | +0.1 MB |
| CPU | 50 MB file | 218.3 | 321.7 | 376.6 | 925 | +0.1 MB |
| GPU | Empty window | 175.7 | 210.7 | 175.7 | 170 | −42.2 MB |
| GPU | Folder: project root | 218.2 | 251.7 | 218.2 | 200 | 0.0 MB |
| GPU | Folder: 5,000 files, flat | 214.5 | 255.2 | 214.5 | 154 | −5.2 MB |
| GPU | Folder + `src\main.rs` | 218.7 | 251.7 | 218.7 | 2503 | −0.6 MB |
| GPU | 1 MB file | 223.2 | 260.5 | 223.2 | 2733 | −0.3 MB |
| GPU | 10 MB file | 258.8 | 298.4 | 261.2 | 1826 | −0.1 MB |
| GPU | 50 MB file | 412.3 | 565.9 | 566.0 | 2129 | −3.7 MB |

- **Status:** All R1.1 budgets passing; no regressions.

---

## Previous Run Detail

### 2026-12-28 03:16 — `#7` (`[F2.4]`) & `#6` (`[F2.3]`) Indent Settings, Auto-Indent & Tab/Shift+Tab
- **Exe size:** `7.18 MB` (`+0.02 MB` vs `7.16 MB`)
- **Tests:** `cargo test` 32/32, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 28/28
- **Results (`scripts/bench.ps1` — CPU & GPU renderers):**

| Renderer | Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---|---:|---:|---:|---:|---:|
| CPU | Empty window | 23.3 | 9.3 | 23.6 | 448 | −0.7 MB |
| CPU | Folder: project root | 23.5 | 9.4 | 24.0 | 193 | −1.0 MB |
| CPU | Folder: 5,000 files, flat | 25.0 | 12.0 | 25.4 | 215 | −0.1 MB |
| CPU | Folder + `src\main.rs` | 23.9 | 10.2 | 24.4 | 397 | +0.1 MB |
| CPU | 1 MB file | 29.1 | 15.9 | 29.1 | 507 | +0.7 MB |
| CPU | 10 MB file | 64.7 | 54.7 | 71.9 | 583 | +0.2 MB |
| CPU | 50 MB file | 218.2 | 321.7 | 376.5 | 613 | +0.1 MB |
| GPU | Empty window | 217.9 | 254.5 | 217.9 | 153 | +0.1 MB |
| GPU | Folder: project root | 218.2 | 253.4 | 218.2 | 170 | +0.1 MB |
| GPU | Folder: 5,000 files, flat | 219.7 | 256.6 | 219.7 | 169 | +0.3 MB |
| GPU | Folder + `src\main.rs` | 219.3 | 252.3 | 219.3 | 1902 | −0.2 MB |
| GPU | 1 MB file | 223.5 | 256.7 | 223.5 | 2502 | +0.4 MB |
| GPU | 10 MB file | 258.9 | 296.0 | 261.4 | 2069 | 0.0 MB |
| GPU | 50 MB file | 416.0 | 567.5 | 565.9 | 1964 | +4.0 MB |

- **Status:** All R1.1 budgets passing; no regressions.

---

## Previous Run Detail

### 2026-12-28 02:50 — `#8` (`[F1.4]`) & `#9` (`[F4.3]`) Encoding/EOL & Status Bar
- **Exe size:** `7.16 MB` (`+0.01 MB` vs `7.15 MB`)
- **Tests:** `cargo test` 27/27, `cargo clippy --all-targets -- -D warnings` 0 warnings, `scripts/menu_test.ps1` 26/26
- **Results (`scripts/bench.ps1 -Renderers cpu`):**

| Scenario | Working Set (MB) | Private (MB) | Peak WS (MB) | Ready (ms) | Delta vs Prev WS |
|---|---:|---:|---:|---:|---:|
| Empty window | 24.0 | 10.1 | 24.0 | 454 | 0.0 MB |
| Folder: project root | 24.5 | 10.2 | 24.5 | 166 | +1.0 MB |
| Folder: 5,000 files, flat | 25.1 | 11.2 | 25.5 | 184 | 0.0 MB |
| Folder + `src\main.rs` | 23.8 | 9.6 | 24.3 | 413 | −1.0 MB |
| 1 MB file | 28.4 | 15.9 | 28.8 | 382 | −0.6 MB |
| 10 MB file | 64.5 | 54.4 | 71.9 | 507 | −0.1 MB |
| 50 MB file | 218.1 | 321.6 | 376.5 | 706 | 0.0 MB |

- **Status:** All R1.1 budgets passing.

---

## Reference Comparisons vs Sublime Text 4, Zed & VS Code (2026-12-30, Post-MVP)

Measured empirically on the same Windows x64 machine via `scripts/compare_editors.ps1` using clean,
isolated throwaway sandboxes (`--safe-mode` / `--user-data-dir`, extensions & LSP disabled across
all editors for an apples-to-apples core editor comparison; metrics summed across each editor's
full process tree):

### Disk & Install Footprint

| Editor | Version | Main Binary | Total Install Size | Relative Footprint |
|---|---|---:|---:|---:|
| **Lite Editor** | `0.1.0` (MVP) | **9.55 MB** | **9.6 MB** (single portable `.exe`) | **1.0×** |
| Sublime Text 4 | Build `4215` | 7.61 MB | 70.1 MB | 7.3× |
| Zed | `1.33.0` (`stable.403`) | 272.45 MB | 282.5 MB | 29.6× |
| VS Code | `1.108.1` | 193.10 MB | 472.3 MB | 49.5× |

### Runtime Memory & Cold-Start Ready Time (`scripts/compare_editors.ps1`)

*`TaskMgr Memory` = `Win32_PerfFormattedData_PerfProc_Process.WorkingSetPrivate` (exact Windows Task Manager **Memory** column).*

| Scenario | Editor | TaskMgr Memory (MB) | Working Set (MB) | Private Commit (MB) | Procs | Ready (ms) | vs Lite (CPU) Memory |
|---|---|---:|---:|---:|---:|---:|---:|
| **Empty window** | **Lite Editor (CPU)** | **7.7** | **23.7** | **9.4** | **1** | **314** | **1.0×** |
| Empty window | Sublime Text 4 | 46.1 | 99.0 | 51.9 | 3 | 1,033 | 6.0× |
| Empty window | Zed 1.33 | 85.7 | 247.0 | 217.0 | 2 | 964 | 11.1× |
| Empty window | Lite Editor (GPU) | 138.0 | 218.1 | 252.0 | 1 | 143 | 17.9× |
| Empty window | VS Code 1.108 (`--disable-extensions`) | 535.5 | 1,091.0 | 868.0 | 8 | 1,365 | 69.5× |
| **Folder + Rust source** (`session.rs`) | **Lite Editor (CPU)** | **9.7** | **27.6** | **11.5** | **1** | **423** | **1.0×** |
| Folder + Rust source (`session.rs`) | Sublime Text 4 | 60.5 | 114.9 | 67.9 | 3 | 787 | 6.2× |
| Folder + Rust source (`session.rs`) | Zed 1.33 | 97.9 | 273.7 | 229.5 | 2 | 939 | 10.1× |
| Folder + Rust source (`session.rs`) | Lite Editor (GPU) | 140.3 | 222.4 | 252.7 | 1 | 1,429 | 14.5× |
| Folder + Rust source (`session.rs`) | VS Code 1.108 (`--disable-extensions`) | 598.8 | 1,140.2 | 981.8 | 7 | 3,603 | 61.7× |
| **10 MB Rust file** (`10mb.rs`, 115k lines) | **Lite Editor (CPU)** | **49.5** | **67.2** | **55.1** | **1** | **449** | **1.0×** |
| 10 MB Rust file (`10mb.rs`, 115k lines) | Sublime Text 4 | 105.4 | 159.2 | 113.5 | 3 | 822 | 2.1× |
| 10 MB Rust file (`10mb.rs`, 115k lines) | Lite Editor (GPU) | 179.2 | 261.1 | 295.6 | 1 | 1,508 | 3.6× |
| 10 MB Rust file (`10mb.rs`, 115k lines) | Zed 1.33 | 634.8 | 809.7 | 766.5 | 2 | 912 | 12.8× |
| 10 MB Rust file (`10mb.rs`, 115k lines) | VS Code 1.108 (`--disable-extensions`) | 687.8 | 1,229.6 | 1,067.7 | 7 | 2,784 | 13.9× |
| **27.7 MB log** (`librechatlog.txt`, 366k lines) | Sublime Text 4 | **85.6** | **139.4** | **92.0** | 3 | 849 | 0.66× |
| 27.7 MB log (`librechatlog.txt`, 366k lines) | **Lite Editor (CPU)** | **130.4** | **146.5** | **170.3** | **1** | **440** | **1.0×** |
| 27.7 MB log (`librechatlog.txt`, 366k lines) | Zed 1.33 | 188.3 | 361.7 | 320.5 | 2 | 937 | 1.4× |
| 27.7 MB log (`librechatlog.txt`, 366k lines) | Lite Editor (GPU) | 259.7 | 340.0 | 411.6 | 1 | 1,495 | 2.0× |
| 27.7 MB log (`librechatlog.txt`, 366k lines) | VS Code 1.108 (`--disable-extensions`) | 830.5 | 1,366.1 | 1,178.7 | 7 | 3,651 | 6.4× |

*(Windows Notepad 11 empty window baseline on this machine: `43.8 MB` Task Manager Private WS.)*

For technical breakdown of the `vendor/iced_graphics` and `vendor/cosmic-text` patches and headless
scrolling measurements, see [memory-metrics.md](memory-metrics.md).
