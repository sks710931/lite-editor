# Lite Editor: Requirements

Minimum feature set for Lite Editor, a lightweight native code editor for Windows.

**Status:** ✅ done · 🟡 partial · ⬜ not started
**Priority:** **P0** needed for a usable code editor (MVP) · **P1** expected soon after · **P2** later
**Issue tracker:** [sks710931/lite-editor/issues](https://github.com/sks710931/lite-editor/issues) — every `⬜` and `🟡` item maps to a GitHub issue (kept in sync per [Agents.md](Agents.md)).

---

## R1. Lowest possible memory usage (top requirement)

Memory use outranks every other requirement. A feature that can't meet its memory budget is
redesigned, made optional, or dropped.

### R1.1 Memory budgets

Measured as Task Manager's **Memory** column (private working set) for the release build with the
CPU renderer, using `scripts/compare_taskmgr.ps1` / `scripts/bench.ps1`.

| Scenario | Budget | Hard limit | Current |
|---|---|---|---|
| Empty window | ≤ 10 MB | 20 MB | 7.6 MB ✅ |
| Folder open + small source file | ≤ 15 MB | 25 MB | ~10 MB ✅ |
| 10 MB file open | ≤ 60 MB | 80 MB | 48.9 MB ✅ |
| Scrolling through a whole file | no growth | +5 MB | flat ✅ |
| Explorer with 5,000 entries | ≤ +5 MB over the folder baseline | +10 MB | +2 MB ✅ |
| Each additional open tab (small file) | ≤ 1 MB | 3 MB | n/a ⬜ ([#1](https://github.com/sks710931/lite-editor/issues/1)) |
| Undo history | ≤ 32 MB total | 32 MB | capped ✅ |

### R1.2 Memory rules for every feature

| ID | Rule | Status | Issue |
|---|---|---|---|
| R1.2.1 | No Electron, no WebView, no embedded browser or JS runtime. Native Rust only. | ✅ | — |
| R1.2.2 | **CPU renderer by default.** The GPU renderer (~+190 MB) is opt-in via a setting. | ✅ | — |
| R1.2.3 | Single process. External tools (language servers, formatters, git) are separate processes, started **on demand** and stopped when idle. | 🟡 | [#28](https://github.com/sks710931/lite-editor/issues/28) |
| R1.2.4 | **Lazy everything:** load directories on expand, and load grammars and language packs on first use of a language. Never preload. | 🟡 | [#12](https://github.com/sks710931/lite-editor/issues/12), [#32](https://github.com/sks710931/lite-editor/issues/32) |
| R1.2.5 | **Viewport-proportional work:** only visible lines are shaped, highlighted and turned into widgets. Off-screen data is freed. | ✅ | — |
| R1.2.6 | Every feature PR records its memory delta (`scripts/bench.ps1`). A regression above 10 % or over budget blocks the merge. | 🟡 | [#49](https://github.com/sks710931/lite-editor/issues/49) |
| R1.2.7 | Any feature that adds more than 5 MB at idle must be off by default or explicitly approved. | ⬜ | [#49](https://github.com/sks710931/lite-editor/issues/49) |
| R1.2.8 | Caches are bounded (size or count) and documented. No unbounded growth over a long session. | 🟡 | [#50](https://github.com/sks710931/lite-editor/issues/50) |
| R1.2.9 | External processes (LSP etc.) are reported separately from the editor's own memory, e.g. in an About or status view. | ⬜ | [#31](https://github.com/sks710931/lite-editor/issues/31) |

### R1.3 Related performance targets

| ID | Target | Status | Issue |
|---|---|---|---|
| R1.3.1 | Cold start to an interactive window ≤ 500 ms | ✅ ~400 ms | — |
| R1.3.2 | Typing latency ≤ 16 ms (one frame at 60 Hz) on files up to 10 MB | ⬜ measure | [#51](https://github.com/sks710931/lite-editor/issues/51) |
| R1.3.3 | Release exe ≤ 15 MB, a single file, no installer required | ✅ 7.2 MB | — |
| R1.3.4 | Open a 10 MB file in ≤ 1 s | ✅ ~0.5 s | — |

---

## F1. Files and documents

| ID | Requirement | Pri | Status | Issue |
|---|---|---|---|---|
| F1.1 | New, Open File, Open Folder, Save, Save As, Close File, Close Folder, Exit | P0 | ✅ | — |
| F1.2 | Prompt to save unsaved changes before discarding (close, exit, open, renderer switch) | P0 | ✅ | — |
| F1.3 | Atomic save (temp file + rename) so a failed save never truncates the original | P0 | ✅ | — |
| F1.4 | Detect and preserve the encoding (UTF-8, UTF-8 BOM, UTF-16) and line endings (CRLF/LF), shown in the status bar | P0 | 🟡 UTF-8 and EOL kept; no UTF-16, not shown | [#8](https://github.com/sks710931/lite-editor/issues/8) |
| F1.5 | Refuse binary files; size limit with a clear message | P0 | ✅ (64 MB) | — |
| F1.6 | Detect changes on disk to an open file and offer to reload | P1 | ⬜ | [#15](https://github.com/sks710931/lite-editor/issues/15) |
| F1.7 | Recent files and folders list; reopen the last session | P1 | ⬜ | [#16](https://github.com/sks710931/lite-editor/issues/16) |
| F1.8 | Open from the command line: `lite-editor <folder> [file]` | P0 | ✅ | — |
| F1.9 | Large files above the limit open read-only via a viewport-only buffer (rope); target 1 GB | P2 | ⬜ | [#40](https://github.com/sks710931/lite-editor/issues/40) |

## F2. Editing

| ID | Requirement | Pri | Status | Issue |
|---|---|---|---|---|
| F2.1 | Undo / redo with sensible grouping | P0 | ✅ | — |
| F2.2 | Cut, copy, paste, select all | P0 | ✅ | — |
| F2.3 | Indent / outdent the selection (Tab / Shift+Tab); auto-indent on Enter | P0 | 🟡 Tab via the widget; no auto-indent | [#6](https://github.com/sks710931/lite-editor/issues/6) |
| F2.4 | Settings for tabs vs spaces and indent width | P0 | ⬜ | [#7](https://github.com/sks710931/lite-editor/issues/7) |
| F2.5 | Toggle line comment (Ctrl+/) per language | P1 | ⬜ | [#17](https://github.com/sks710931/lite-editor/issues/17) |
| F2.6 | Duplicate, move and delete line (Shift+Alt+↓, Alt+↑/↓, Ctrl+Shift+K) | P1 | ⬜ | [#18](https://github.com/sks710931/lite-editor/issues/18) |
| F2.7 | Bracket matching and auto-closing pairs | P1 | ⬜ | [#19](https://github.com/sks710931/lite-editor/issues/19) |
| F2.8 | Multiple cursors | P2 | ⬜ | [#41](https://github.com/sks710931/lite-editor/issues/41) |

## F3. Navigation and search

| ID | Requirement | Pri | Status | Issue |
|---|---|---|---|---|
| F3.1 | Find in file (Ctrl+F): match case, whole word, regex; next/previous; highlight matches | P0 | ⬜ | [#3](https://github.com/sks710931/lite-editor/issues/3) |
| F3.2 | Replace in file (Ctrl+H): replace and replace all, undoable as one step | P0 | ⬜ | [#4](https://github.com/sks710931/lite-editor/issues/4) |
| F3.3 | Go to line (Ctrl+G) | P0 | ⬜ | [#5](https://github.com/sks710931/lite-editor/issues/5) |
| F3.4 | Search in files across the folder, streaming results and honoring `.gitignore` | P1 | ⬜ | [#20](https://github.com/sks710931/lite-editor/issues/20) |
| F3.5 | Quick open file by name (Ctrl+P) with fuzzy match | P1 | ⬜ | [#21](https://github.com/sks710931/lite-editor/issues/21) |

## F4. Display and layout

| ID | Requirement | Pri | Status | Issue |
|---|---|---|---|---|
| F4.1 | Line numbers gutter | P0 | ⬜ | [#2](https://github.com/sks710931/lite-editor/issues/2) |
| F4.2 | Tabs for multiple open files, each with its own undo and dirty state; Ctrl+Tab to switch | P0 | ⬜ | [#1](https://github.com/sks710931/lite-editor/issues/1) |
| F4.3 | Status bar: Ln/Col, encoding, line ending, language, renderer | P0 | 🟡 Ln/Col and renderer | [#9](https://github.com/sks710931/lite-editor/issues/9) |
| F4.4 | Current-line highlight; visible selection | P0 | 🟡 selection only | [#10](https://github.com/sks710931/lite-editor/issues/10) |
| F4.5 | Word wrap toggle (Alt+Z) | P1 | ⬜ | [#22](https://github.com/sks710931/lite-editor/issues/22) |
| F4.6 | Zoom font size (Ctrl+= / Ctrl+-) | P1 | ⬜ | [#23](https://github.com/sks710931/lite-editor/issues/23) |
| F4.7 | Dark and light themes; follow the Windows setting | P1 | 🟡 dark only | [#24](https://github.com/sks710931/lite-editor/issues/24) |
| F4.8 | Resizable sidebar; toggle explorer (Ctrl+B) | P1 | ⬜ | [#25](https://github.com/sks710931/lite-editor/issues/25) |
| F4.9 | High DPI and per-monitor scaling | P0 | ✅ (winit) | — |

## F5. Syntax highlighting

| ID | Requirement | Pri | Status | Issue |
|---|---|---|---|---|
| F5.1 | Tree-sitter highlighting, with the language detected from the file extension | P0 | ⬜ | [#12](https://github.com/sks710931/lite-editor/issues/12) |
| F5.2 | Highlight only the visible range plus a margin; incremental reparse on edit | P0 | ⬜ | [#12](https://github.com/sks710931/lite-editor/issues/12) |
| F5.3 | Grammars load lazily on first use and come from language packs (F8) | P0 | ⬜ | [#12](https://github.com/sks710931/lite-editor/issues/12) |
| F5.4 | Built-in languages at minimum: Rust, Python, JavaScript/TypeScript, JSON, TOML, Markdown, C/C++ | P1 | ⬜ | [#26](https://github.com/sks710931/lite-editor/issues/26) |
| F5.5 | Memory: each loaded grammar ≤ 3 MB; highlighting state proportional to the viewport | P0 | ⬜ | [#12](https://github.com/sks710931/lite-editor/issues/12) |

## F6. Code formatting

| ID | Requirement | Pri | Status | Issue |
|---|---|---|---|---|
| F6.1 | Format document (Shift+Alt+F) via an external formatter configured per language (rustfmt, prettier, black, clang-format) | P0 | ⬜ | [#13](https://github.com/sks710931/lite-editor/issues/13) |
| F6.2 | Formatter runs out of process with a timeout; the result applies as one undo step | P0 | ⬜ | [#13](https://github.com/sks710931/lite-editor/issues/13) |
| F6.3 | Format on save, opt-in setting | P1 | ⬜ | [#27](https://github.com/sks710931/lite-editor/issues/27) |
| F6.4 | Use LSP formatting when a language server provides it | P2 | ⬜ | [#42](https://github.com/sks710931/lite-editor/issues/42) |

## F7. Language intelligence (LSP)

| ID | Requirement | Pri | Status | Issue |
|---|---|---|---|---|
| F7.1 | LSP client: diagnostics (squiggles plus a problems list), hover, go to definition (F12) | P1 | ⬜ | [#29](https://github.com/sks710931/lite-editor/issues/29) |
| F7.2 | Completion (Ctrl+Space and as-you-type) | P1 | ⬜ | [#30](https://github.com/sks710931/lite-editor/issues/30) |
| F7.3 | Language servers start only when a file of that language opens, and stop after idle or when the last file closes | P1 | ⬜ | [#28](https://github.com/sks710931/lite-editor/issues/28) |
| F7.4 | Server memory shown separately; a setting can disable LSP per language | P1 | ⬜ | [#31](https://github.com/sks710931/lite-editor/issues/31) |
| F7.5 | Rename symbol, find references | P2 | ⬜ | [#43](https://github.com/sks710931/lite-editor/issues/43) |

## F8. Language plugins (language packs)

| ID | Requirement | Pri | Status | Issue |
|---|---|---|---|---|
| F8.1 | A language pack is **data, not code**: file extensions, Tree-sitter grammar, highlight queries, comment tokens, formatter command, LSP command | P0 | ⬜ | [#11](https://github.com/sks710931/lite-editor/issues/11) |
| F8.2 | Packs live in a folder (`%APPDATA%\LiteEditor\languages\`); adding one needs no rebuild | P1 | ⬜ | [#32](https://github.com/sks710931/lite-editor/issues/32) |
| F8.3 | No in-process scripting host. If code plugins are ever added, they run out of process or in a capped WASM sandbox with their own memory budget | P2 | ⬜ | [#44](https://github.com/sks710931/lite-editor/issues/44) |
| F8.4 | VS Code extension compatibility is **not** a goal (it would need a Node.js host, against R1) | n/a | n/a | — |

## F9. Git

| ID | Requirement | Pri | Status | Issue |
|---|---|---|---|---|
| F9.1 | Current branch in the status bar | P1 | ⬜ | [#34](https://github.com/sks710931/lite-editor/issues/34) |
| F9.2 | File status in the explorer (modified, added, untracked, ignored) | P1 | ⬜ | [#35](https://github.com/sks710931/lite-editor/issues/35) |
| F9.3 | Gutter markers for changed lines against HEAD | P1 | ⬜ | [#36](https://github.com/sks710931/lite-editor/issues/36) |
| F9.4 | Uses the `git` CLI on demand (no resident library), with debounced refresh | P1 | ⬜ | [#33](https://github.com/sks710931/lite-editor/issues/33) |
| F9.5 | View a diff of the current file | P2 | ⬜ | [#45](https://github.com/sks710931/lite-editor/issues/45) |
| F9.6 | Stage and commit from the editor | P2 | ⬜ | [#46](https://github.com/sks710931/lite-editor/issues/46) |

## F10. Explorer

| ID | Requirement | Pri | Status | Issue |
|---|---|---|---|---|
| F10.1 | Lazy file tree: load on expand, free on collapse, virtualized rows | P0 | ✅ | — |
| F10.2 | New file / new folder, rename, delete (to the Recycle Bin) | P1 | ⬜ | [#37](https://github.com/sks710931/lite-editor/issues/37) |
| F10.3 | Hide or dim ignored folders (`.git`, `target`, `node_modules`, `.gitignore`) | P1 | ⬜ | [#38](https://github.com/sks710931/lite-editor/issues/38) |
| F10.4 | Refresh when files change on disk | P1 | ⬜ | [#39](https://github.com/sks710931/lite-editor/issues/39) |

## F11. Settings and keybindings

| ID | Requirement | Pri | Status | Issue |
|---|---|---|---|---|
| F11.1 | JSON settings file in `%APPDATA%\LiteEditor\settings.json` | P0 | ✅ (renderer) | — |
| F11.2 | One command table drives the menus, shortcuts and help dialog | P0 | ✅ | — |
| F11.3 | Native menu bar (File, Edit, About) with shortcuts shown | P0 | ✅ | — |
| F11.4 | User-configurable keybindings | P2 | ⬜ | [#47](https://github.com/sks710931/lite-editor/issues/47) |
| F11.5 | Command palette (Ctrl+Shift+P) | P2 | ⬜ | [#48](https://github.com/sks710931/lite-editor/issues/48) |

## F12. Platform and reliability

| ID | Requirement | Pri | Status | Issue |
|---|---|---|---|---|
| F12.1 | Native Windows 10/11 x64 app; works fully offline; no telemetry | P0 | ✅ | — |
| F12.2 | Portable single exe; installer optional | P0 | ✅ | — |
| F12.3 | No data loss: atomic saves, an unsaved-changes prompt, and backup/hot-exit of unsaved buffers | P0 | 🟡 no hot-exit | [#14](https://github.com/sks710931/lite-editor/issues/14) |
| F12.4 | Automated tests: unit tests, a headless editor memory test, a menu UI test, and memory benchmarks | P0 | ✅ | — |

---

## MVP definition

Lite Editor counts as a usable **minimum code editor** when every **P0** item is ✅ while staying
within the **R1.1** budgets. Remaining P0 work, in suggested order:

1. **F4.2 Tabs** ([#1](https://github.com/sks710931/lite-editor/issues/1)) and **F4.1 line numbers** ([#2](https://github.com/sks710931/lite-editor/issues/2))
2. **F3.1 to F3.3** Find, replace, go to line ([#3](https://github.com/sks710931/lite-editor/issues/3), [#4](https://github.com/sks710931/lite-editor/issues/4), [#5](https://github.com/sks710931/lite-editor/issues/5))
3. **F2.3 / F2.4** Auto-indent and indent settings ([#6](https://github.com/sks710931/lite-editor/issues/6), [#7](https://github.com/sks710931/lite-editor/issues/7))
4. **F5** Tree-sitter syntax highlighting ([#12](https://github.com/sks710931/lite-editor/issues/12)) with **F8.1** language pack format ([#11](https://github.com/sks710931/lite-editor/issues/11))
5. **F6.1 / F6.2** External formatter ([#13](https://github.com/sks710931/lite-editor/issues/13))
6. **F1.4 / F4.3 / F4.4** Encoding & line endings, status bar indicators, current-line highlight ([#8](https://github.com/sks710931/lite-editor/issues/8), [#9](https://github.com/sks710931/lite-editor/issues/9), [#10](https://github.com/sks710931/lite-editor/issues/10))
7. **F12.3** Hot-exit backup of unsaved buffers ([#14](https://github.com/sks710931/lite-editor/issues/14))

Each step re-runs `scripts/bench.ps1` and records the memory delta in `docs/memory-metrics.md`.
