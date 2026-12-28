# Lite Editor — Agent & Engineering Guidelines

Rules for every agent and contributor working on this repository. Read this alongside
[Requirements.md](Requirements.md) before editing code.

---

## 1. Manageable, Scalable Code Files

Design every file assuming this codebase will grow into a full, globally used code editor.

- **File size limits:** Aim for **≤ 300 lines** per `.rs` file; **400 lines is the hard cap**
  (excluding vendored crates). If a change pushes a file past 300 lines, split it by
  responsibility first.
- **Focused functions:** Keep functions concise (aim for **≤ 50 lines**) with shallow nesting
  (use early returns, `?`, and helper functions).
- **Single responsibility:** One clear concern per module. `src/main.rs` is a thin bootstrap
  only (≤ 50 lines).
- **Strict layer boundaries:**
  - `src/core/` holds pure domain logic and must not depend on iced widgets or OS APIs.
  - `src/config/` handles settings and CLI parsing.
  - `src/platform/` isolates OS-specific integrations (Win32 menus, dialogs, process relaunch).
  - `src/ui/` contains stateless view builders (layout/widgets only; no disk I/O or OS calls).
  - `src/app/` wires state, messages, commands, and subscriptions together.
- **Built for global scale:**
  - Treat all text as UTF-8 and handle Unicode safely (never slice `&str` at raw byte offsets
    without char-boundary guarantees).
  - Use `Path` / `PathBuf` / `OsStr` for filesystem paths; never assume ASCII paths or `/`
    separators.
  - Keep user-facing text centralized and clean (e.g., `src/core/commands.rs`) so future
    localization (i18n) does not require untangling business logic.
  - Keep OS-specific code behind `src/platform/` so future platforms can be added cleanly.

---

## 2. Modular Folder Structure

Expose a library crate (`src/lib.rs`) plus a thin binary (`src/main.rs`).

```text
src/
├── main.rs            # Thin binary entrypoint (bootstrap only)
├── lib.rs             # Crate root exporting public modules
├── app/               # Application state, update loop, command dispatch
│   ├── mod.rs         # Editor struct, Message, run(), subscription(), title()
│   ├── update.rs      # Message handling, save/load & unsaved-change flow
│   └── actions.rs     # Command dispatch (File / Edit / About) & edit glue
├── config/            # Persistent settings and CLI arguments
│   ├── mod.rs         # Settings & Renderer serialization
│   └── cli.rs         # CLI flag & path parsing
├── core/              # Pure, GUI-agnostic domain logic
│   ├── mod.rs
│   ├── commands.rs    # Single source of truth for commands, menus, shortcuts
│   ├── explorer.rs    # Lazy file tree model
│   ├── file_io.rs     # Async file reading, atomic saving, formatting helpers
│   └── history.rs     # Bounded, grouped undo/redo history
├── platform/          # OS-specific integrations (Windows)
│   ├── mod.rs
│   ├── dialogs.rs     # Native file/folder/message dialogs & parent HWND
│   ├── menu.rs        # Native menu bar (muda + Win32 graying)
│   └── process.rs     # Process relaunch & native window handle extraction
└── ui/                # Stateless iced view builders
    ├── mod.rs         # Top-level layout composition
    ├── sidebar.rs     # Virtualized explorer tree view
    ├── editor_pane.rs # Active document header & text editor widget
    └── status_bar.rs  # Cursor info, file stats, status & renderer toggle

tests/                 # Separate Rust test files (one per domain module)
examples/              # Headless benchmarks & memory regression harnesses
scripts/               # Automated UI tests & memory/comparison scripts
docs/                  # Benchmarks log (`benchmarks.md`) & memory notes (`memory-metrics.md`)
vendor/                # Minimal upstream patches (marked `lite-editor patch`)
```

As future features from [Requirements.md](Requirements.md) are added, place them in their own
top-level modules under `src/` (e.g., `src/syntax/`, `src/lsp/`, `src/git/`, `src/plugins/`).

---

## 3. Separate Test Files

- **Keep production files free of inline test blocks.** Do not place large
  `#[cfg(test)] mod tests { ... }` blocks inside `src/` files.
- **Place unit and integration tests under `tests/`**, named `<module>_test.rs` (e.g.,
  `tests/commands_test.rs`, `tests/explorer_test.rs`, `tests/history_test.rs`).
- Test through the library's public API (`lite_editor::...`). If a module needs read-only
  inspection for tests (e.g., cache counts), expose small, clean accessor methods rather than
  leaking mutable internals.
- If white-box testing of private internals is ever unavoidable, place it in a separate sibling
  file included via `#[cfg(test)] #[path = "..._tests.rs"] mod tests;`.
- Every new module, feature, or bug fix must include corresponding tests in `tests/`.
- End-to-end UI and memory checks live in `scripts/` and `examples/`.

---

## 4. Rust & Project Best Practices

### Memory First (Requirements.md R1)
- Lowest memory usage is the **#1 requirement**. Never trade away the R1 budgets for
  convenience.
- Keep work and allocations **viewport-proportional** (virtualize lists, shape/highlight only
  visible lines, free off-screen caches).
- Load resources **lazily** (directories on expand, grammars/LSPs on first use).
- Bound every cache by bytes or entry count and document the cap in code.
- Prefer borrowing (`&str`, `&Path`, `&[T]`) over `.clone()` in hot paths (`view()`, `update()`,
  rendering loops).

### Error Handling & Safety
- **No `.unwrap()` or `.expect()` in production code** on fallible I/O, parsing, OS calls, or
  user input. Propagate `Result` and surface actionable errors to the user (e.g., status bar).
- Do not silently ignore errors except intentional best-effort cleanup (e.g., removing a
  temporary file), and make that intent explicit (`let _ = ...`).
- Keep `unsafe` to the bare minimum and isolated in `src/platform/` or startup bootstrap.
  **Every `unsafe` block must have a `// SAFETY:` comment** justifying its invariants.

### Concurrency & UI Responsiveness
- Never run blocking disk I/O, directory walks of unknown depth, or external tools on the UI
  thread. Use `iced::Task::perform` or background workers.
- External tools (formatters, `git`, LSP servers) run as on-demand child processes with
  timeouts and clean shutdown.

### Code Quality & Tooling
- **Zero warnings:** `cargo test`, `cargo build`, and `cargo clippy --all-targets -- -D warnings`
  must pass with zero warnings before finishing a task.
- **Consistent formatting:** Follow `rustfmt` defaults (`cargo fmt`).
- **Documentation:**
  - Start every module with a concise `//!` doc comment stating its role and key invariants.
  - Add `///` doc comments to public items where invariants, units, or edge cases matter.
  - Comment *why*, not *what*.
- **Idiomatic Rust:**
  - Use strong types (`Command`, `Renderer`, `Document`) over raw strings or booleans.
  - Prefer exhaustive `match` over wildcard `_ =>` on internal enums so new variants produce
    compile errors where handling is missing.
  - Keep visibility minimal (`pub(crate)` or private by default; `pub` for library/test APIs).

### Dependencies & Vendored Patches
- Evaluate every new crate for transitive dependencies, compile time, binary size, and RAM.
- Disable unused default features (`default-features = false`) on heavy crates such as `iced`.
- Mark every modification under `vendor/` with `lite-editor patch` and summarize it in
  `Cargo.toml` and `docs/memory-metrics.md`.

### Workflow Guardrails
- Do **not** install new system software without explicit user permission.
- Do **not** run `git commit` or modify git history unless the user explicitly asks.
- **Mandatory post-task memory benchmark & real-file testing:** After **every coding task completion**, build
  the release binary (`cargo build --release`), run the memory benchmark
  (`powershell -File scripts/bench.ps1 -Renderers cpu`, plus `scripts/bench.ps1` for both
  renderers when touching rendering/dependencies; `scripts/bench.ps1` automatically includes
  [testdata/librechatlog.txt](testdata/librechatlog.txt) when present), run the real-world log
  regression test (`powershell -File scripts/real_file_test.ps1 -Renderers cpu`, or both renderers
  when touching rendering/editor/dependencies), and run `scripts/menu_test.ps1` for UI changes.
  Record the timestamped results, binary size, and delta against the previous entry in
  [docs/benchmarks.md](docs/benchmarks.md). Flag any regression exceeding 10 % or an R1.1
  hard limit before closing the task.

---

## 5. Requirements & GitHub Issue Tracking

[Requirements.md](Requirements.md) and the GitHub issue tracker
(`sks710931/lite-editor`) must always stay in sync.

- **Every incomplete item (`⬜` or `🟡`) in `Requirements.md` must have a linked GitHub issue**
  in its `Issue` column (`[#N](https://github.com/sks710931/lite-editor/issues/N)`).
- **Adding or splitting a requirement:** When adding a new requirement or breaking an existing
  one into sub-items in `Requirements.md`, create or update the matching GitHub issue(s) with
  priority label (`P0-mvp`, `P1`, `P2`), area label (`area:*`), milestone, and R1 memory
  guardrails, then add the issue link to `Requirements.md`.
- **Completing or progressing a requirement:** When implementing work for a requirement:
  1. Update its `Status` in `Requirements.md` (`⬜` → `🟡` or `✅`) and R1.1 measurements if
     relevant.
  2. Update the mapped GitHub issue: check off completed acceptance criteria / post a concise
     progress comment (including memory delta from `scripts/bench.ps1`), or close the issue once
     the requirement is `✅` (using `Closes #N` in commits/PRs when committing, or `gh issue close`).
- **Keep links accurate:** Never leave stale, closed, or unmapped issue links in
  `Requirements.md`.
