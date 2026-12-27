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

---

## Latest Run Detail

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

## Reference Comparisons (Task Manager Private WS, 2026-12-28)

Measured on the same machine via `scripts/compare_taskmgr.ps1`:

| Editor | Empty Window | 10 MB File | Processes |
|---|---:|---:|---:|
| **Lite Editor (CPU)** | **7.6 MB** | **48.9 MB** | 1 |
| Windows Notepad 11 | 43.8 MB | n/a | 1 |
| VS Code 1.108 (`--disable-extensions`) | 522.6 MB | 680.9 MB | 7 |

For technical breakdown of the `vendor/iced_graphics` and `vendor/cosmic-text` patches and headless
scrolling measurements, see [memory-metrics.md](memory-metrics.md).
