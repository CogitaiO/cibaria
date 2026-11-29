# Cibaria — Agent Operating Guide

Cibaria is a local-first desktop app for food-lab calculations. This guide is the
operating contract for AI agents and subagents. A task brief may narrow scope; it
does not silently override the invariants in §5.

UI copy is Russian. This guide and code identifiers are English.

## 1. Project Summary and Scope

- Desktop Rust 2021 app on eframe/egui 0.37 and winit 0.30; Windows and Linux only.
- Two modes: KRAS/BC (КРАС и БЦ) and BreadCalc.
- Local-first and offline: a workspace is an ordinary folder the user can copy,
  archive, or move between machines.
- No mobile, web, cloud sync, accounts, server dependency, or collaboration features.
- Not a spreadsheet, not a LIMS, not a mobile app.
- No invented formulas. KRAS/BC follows [SPEC.md](SPEC.md) and the methodology;
  BreadCalc follows `legacy/bread-calc` and the golden tests in
  `crates/bread-core/tests/golden`.

## 2. Repository Map

- `crates/core` (`amino-core`) — pure KRAS/BC logic, presets, validation, TXT report.
  No UI dependency.
- `crates/bread-core` (`bread-core`) — BreadCalc engine, expression parser, model,
  recipes, reports, and storage.
- `crates/workspace-core` (`workspace-core`) — workspace folder,
  `cibaria-workspace.json`, calculation documents, safe relative paths, and atomic writes.
- `crates/app-egui` (`cibaria`) — current desktop UI; release binary `cibaria`.
- `crates/app` (`cibaria-gpui`) — legacy GPUI UI; backup only, not in the release.
- `legacy/bread-calc` — original Go BreadCalc reference; not in the build. See
  [legacy/README.md](legacy/README.md).
- `assets/fonts`, `assets/icon-256.png`, `assets/icon.ico`, `assets/icon.svg`,
  `scripts/` — bundled
  UI assets and desktop install/render scripts.
- `docs/` is currently untracked. Do not add, modify, or delete it.

## 3. Read-First Order

1. [SPEC.md](SPEC.md) — formulas, inputs, rounding, golden example.
2. [ROADMAP.md](ROADMAP.md) — stages, scenarios, direction.
3. This file.
4. The module you will change.

- UI work: `crates/app-egui/src/theme.rs`, then the screen module (`hub.rs`,
  `workspace.rs`, `amino.rs`, `bread.rs`), then `workspace.rs` for shell, tab, and
  save behavior.
- Data/format work: `crates/workspace-core` first, then app integration.
- Build, run, and feature overview: [README.md](README.md).

## 4. Commands

Run from the repository root:

```sh
cargo test --workspace
cargo check -p cibaria
cargo build --release -p cibaria
cargo run -p cibaria
cargo fmt -p cibaria
```

- Release binary: `target/release/cibaria` (`cibaria.exe` on Windows).
- `cargo fmt` may reformat untouched `crates/app-egui/src/files.rs` and `recent.rs`.
  Revert those hunks if they were not part of the task.
- GNOME shortcut: run `scripts/install-desktop.sh` after a release build.
- Windows CI: `.github/workflows/windows-release.yml` builds `cibaria.exe` and zips
  it. `crates/app-egui/build.rs` embeds `assets/icon.ico` and version info into the
  exe only for target OS Windows; on Linux/macOS it is a no-op. The runtime window
  icon still comes from `ViewportBuilder::with_icon`.

## 5. Hard Invariants / Do Not Touch

- Do not change `crates/core`, `crates/bread-core`, `crates/workspace-core`,
  JSON/folder formats, app-id `cibaria`, or hotkeys without an explicit task.
- Do not change SPEC formulas or rounding without a separate spec commit.
- Do not add heavy dependencies, runtime font/image loading, telemetry, network
  calls, or constant repaint.
- Do not add mobile, web, cloud sync, or collaboration features.
- No destructive action (delete, overwrite, move, empty trash) without explicit
  confirmation.
- Colors belong in `theme.rs`; screen modules use semantic tokens, not hardcoded colors.
- Preserve keyboard focus, Tab/Shift+Tab, Enter/Space, Escape, Ctrl+S, tooltips, and
  `reduce_motion` behavior.
- Keep the existing Russian UI copy style; do not translate user-facing strings as a
  side effect of a code task.

## 6. UI and UX Conventions

- Themes: Soft Dark (`Мягкая тёмная`), Black (`Глубокий чёрный`), Warm (`Тёплая`).
  Use `theme::Theme`, `theme::Mode`, and semantic tokens (`CANVAS`, `CARD`, `TEXT`,
  `ACCENT`, `DANGER`, `WARNING`, ...).
- Fonts are embedded: Manrope for UI, Literata for brand/headings, IBM Plex Mono for
  numbers and formulas. No runtime font loading.
- Check 1280×820 and 900×620; 100/125/166% scale; all three themes.
- Idle must not request repaint. Use short animations only, and honor `motion.rs`
  and the reduce-motion setting.
- Numeric fields accept comma and dot. Show validation errors next to the field, not
  only in a banner.
- Truncate long labels with tooltips; do not let them break layout.
- Preserve focus order: Tab/Shift+Tab, visible focus, Enter/Space activation, Escape
  to close overlays, and Ctrl+S / Ctrl+Shift+S / Ctrl+N / Ctrl+W.
- Prefer existing components in `theme.rs` (buttons, cards, fields, tabs, dialogs,
  toasts) over one-off widgets.

## 7. Package Workflow

- One package = one user-visible value = one commit. Examples: “fix recipe row
  clipping”, “add math labels”.
- Stop after the package and wait for review. Do not continue into the next package.
- Do not mix visual fixes and functional changes in one package.
- Plan first when the task is ambiguous; implement only after scope is fixed.
- Update [README.md](README.md) only when behavior, test count, or commands change.
- Use commit prefixes `feat:`, `fix:`, `test:`, `docs:`, `chore:` (see SPEC).
- Commit only files in scope. Do not commit `docs/`, screenshots, or temporary harnesses.

## 8. Definition of Done

- `cargo test --workspace` passes.
- `cargo check -p cibaria` reports 0 warnings.
- `cargo build --release -p cibaria` succeeds.
- `git status --short` shows only intended changes; no unrelated files and no
  temporary capture/debug hooks.
- UI changes have screenshots under `target/ui-review/` (ignored by git) for
  1280×820 and 900×620, all themes when relevant.
- Idle check: 0 ticks in headless Weston after animations settle. X11 CPU numbers
  may differ.
- If tests were added, update the test count in [README.md](README.md).
- Report commands run, results, screenshots, and the current test count.

## 9. Glossary

- **Workspace folder** (рабочая папка): a directory containing
  `cibaria-workspace.json`; the unit the user opens, copies, or archives.
- **Calculation / document** (расчёт): one Amino or BreadCalc document stored under
  `calculations/` and indexed by the manifest.
- **Tab** (вкладка): an open calculation in the workspace UI.
- **Pin** (пин): canvas card representing a calculation; its title is the
  calculation title, not a separate label.
- **Canvas** (полотно): visual board inside one workspace folder; pan, zoom and
  layout live in `canvas.json`.
- **Group** (группа): visual frame on the canvas, not a directory; dragging its
  header moves the pins assigned to it. Groups do not nest.
- **Edge / note** (связь-заметка): dashed line with a note between two pins; it is
  never data flow and never affects calculations.
- **Method** (метод): planned user-defined formula set.

Renaming a tab renames the calculation/document. It does not rename the workspace
folder; folder rename is a separate manifest action and does not move the directory.

## 10. Subagent Rules and Brief Template

- Subagents start with fresh context; they do not see the main conversation.
- Default to read-only; list every file they may edit explicitly.
- Never ask a subagent to change formats or core crates unless the task requires it.
- Use `explore` for codebase questions; use `general` for multi-step isolated work.
- The main agent must verify the diff, tests, and screenshots before accepting work.
- Do not let a subagent commit unless it is explicitly assigned.

```text
Goal:
Context:
Read first:
Allowed to edit:
Do not touch:
Acceptance criteria:
Commands:
Report format:
```

## 11. Known Pitfalls

- `cargo fmt --all` reformats untouched crates. Use `cargo fmt -p cibaria` and revert
  unrelated `files.rs`/`recent.rs` formatting.
- Temporary screenshot/capture harnesses must be removed before commit.
- `target/` is ignored; screenshots belong under `target/ui-review/`.
- Headless Weston is used for idle measurements; X11 CPU numbers may differ.
- Windows exe resources: `assets/icon.ico` is generated by
  `scripts/make-icon.sh` (ImageMagick, dev-time); `crates/app-egui/build.rs` embeds
  the icon and version info for target OS Windows only. Linux builds must not
  require `rc.exe`/`windres`. The file icon is verified by CI or on a Windows
  machine, not on Linux.
- [SPEC.md](SPEC.md) is the source of truth for formulas and rounding; do not infer
  coefficients from code comments or UI labels.
- BreadCalc supports custom models; do not assume the default model is always
  present. Use the workspace model (`models/current.cibaria` or the loaded default)
  and validate it.
- Search/filter state is in memory and is not persisted.
- `crates/app` (GPUI) is a backup, not the release; do not “fix” it unless asked.
- `canvas.json` is version 2: read v1 and v2, but never rewrite the file on open;
  only an explicit canvas edit (drag, resize, create, rename, note change, Ctrl+0)
  persists it.
- Groups are visual frames and edges are notes: neither may affect calculations,
  formulas, or document data.
- `docs/` is untracked; never add, modify, or delete it as part of a code task.

## 12. Current State

See [README.md](README.md) and [ROADMAP.md](ROADMAP.md) for the current stage and
shipped features.

- Package A (atmosphere/fonts/tabs) is already in the repo.
- Package B (radar/mass flow/sparkline) is already in the repo.
- Folder rename and collapsible examples are already in the repo.
- Canvas groups and note-edges are already in the repo.
- Do not redo these; build on them.
- Do not quote a test count from this guide. Run `cargo test --workspace` and report
  the current count.
