# Desktop GUI Specification (`saniwalens-gui`, Tauri)

`saniwalens-gui` adds a native desktop window on top of the existing SQLite
store (`architecture.md`) and the typed view payloads it feeds. Where the
CLI/TUI excels at terminal triage and the retired `saniwalens web`
(`archived/web.md`) once served a browser dashboard over localhost, the
desktop GUI is the same lens as a
double-clickable app: a dock icon, a real window, no port to bind, and no
browser tab to keep open.

The GUI is a **third consumer of the same store**, built with Tauri v2. It
renders the same typed payload structs the CLI JSON output and the retired
web API derived from, so a finding can never say one thing in the terminal
and another in the window.

This specification defines the design intent and contract for the desktop GUI.
Code lands in vertical slices (Slices 1-2 are landed; see the roadmap below);
existing specs (`architecture.md`, `cli.md`; the retired web contract lives
at `archived/web.md`) are updated alongside
each slice's implementation PR per `.claude/rules/spec-sync.md`.

## Design Goals & Non-Goals

### Goals

- **Native window, zero ceremony.** The app opens from Finder/Explorer or the
  dock with no server process, no port, and no browser dependency. Quitting
  the window quits the app; nothing keeps listening.
- **Single source of truth for view data.** The GUI backend (`gui/src-tauri`)
  is a thin IPC translation layer over the library crate. It calls the same
  typed `Serialize` payload builders (`build_*_payload` in `src/cli/views/*`)
  the retired web API called (`archived/web.md`); it must never re-implement a metric, parse
  terminal tables, or shell out to the CLI binary.
- **Zero-build frontend.** `gui/dist/` holds plain `index.html`, `styles.css`,
  and `app.js` (ES modules). `cargo build -p saniwalens-gui` must succeed with
  no `npm install`, no bundler, and no external CDN request (the Tauri CSP
  blocks them anyway) ― the same discipline the retired web applied to its assets (`archived/web.md`).
  `style-src 'unsafe-inline'` in `tauri.conf.json` is a
  practical compromise (the WebView and future dynamic styling may need inline
  styles); `script-src` stays `'self'` with no remote origins, so no script
  can be injected.
- **Privacy and local-only operation.** The GUI reads the store at rest and
  refreshes on explicit action. It opens no network socket at all ― one step
  stricter than the retired web GUI's loopback-only server. Nothing leaves the machine.
- **Language parity (`en` | `ja`).** The initial UI language follows the
  existing `language` resolution order (`cli.md`) via the meta payload, with
  live in-page switching. Japanese display strings stay inside CP932 and are
  walked by the shared GUI checker
  (`scripts/cp932-check.mjs`, run via `just gui-check`).

### Non-Goals

- **Not a second analysis engine.** All domain logic stays in `core` and
  `store`; the GUI layer only translates IPC parameters into library calls.
- **Not a replacement for browser access.** `saniwalens web` is retired (removed in PBI 17; the design record lives at `archived/web.md`); the desktop GUI is the resident-window answer.
- **Not a hosted or multi-tenant surface.** The window serves the single local
  user and their own stores.
- **Not a chart engine yet.** Slice 1 shipped tables and numeric cards; Slice 2
  (landed) added the one ported chart so far, the trend previous-vs-current
  bar chart as inline SVG (`renderTrendChart` in `gui/dist/app.js`,
  `createElementNS` + `textContent` only). Further charts, if any, arrive
  through the same design-port idiom.

## Architecture & Layer Placement

The desktop GUI is a peer presentation consumer of the store alongside `cli`
(the `web` layer below is retired ― PBI 17 ― and kept in the diagram only
for orientation):

```mermaid
flowchart LR
    raw["transcripts + config"] -->|analyze| db[("SQLite<br/>sessions ・ surfaces ・ events")]
    db --> core["pure core + typed view payloads<br/>(core::* ・ cli/views/* ・ WindowMeta)"]
    core --> cli["cli / tui<br/>(tables ・ markdown ・ json)"]
    core --> web["web core (retired)<br/>(src/web/{mod,api,auth,http,jobs,query,assets}.rs)"]
    core --> gui["gui backend<br/>(gui/src-tauri/src/lib.rs, thin IPC)"]
    gui <--> window["native window<br/>(gui/dist ES modules + Tauri IPC)"]
    web <--> http["thin HTTP adapter (retired)<br/>(src/web/server.rs / tiny_http)"]
    http <--> browser["local browser (retired)<br/>(src/web/assets/* ES modules + SVG)"]
```

### Single Source of Truth for View Data

CLI `--format json` and the GUI's `get_view` IPC command MUST derive from the same **typed `Serialize` payload structs** in `src/cli/views/*`. (`archived/web.md` is the retired, frozen record; new readers use the CLI and GUI pair.) Builders that are
`pub(crate)` today are lifted to `pub` only additively (the `cargo
semver-checks` gate proves no breaking change), and the retired web layer kept its own
HTTP-shaped response wrappers (`DoctorViewResponse`, …) ― the GUI defines its
own IPC-shaped equivalents in `lib.rs` rather than importing transport types.

### Workspace Layout

The root `Cargo.toml` becomes a workspace root:

- `members = [".", "gui/src-tauri"]`, `resolver = "2"`; one `Cargo.lock` for
  the CLI and the GUI.
- The root package stays the published crates.io crate (the release workflow
  publishes the root package only; the GUI crate carries `publish = false`).
- The GUI crate name is `saniwalens-gui`; its manifest version keeps the same
  `0.0.0` placeholder convention as the root (the tags are the record), and
  `tauri.conf.json` omits `version` so the bundle falls back to the package
  version. The `.app` assembly script (`scripts/build-macos-app.sh`) writes the
  real version (from `git describe`) into `Info.plist` at packaging time.
- `package.homepage` is never set equal to `package.repository` (Cargo/Clippy
  warn on the redundancy).
- `cargo fmt` and `cargo deny check` see the whole workspace by default, so the
  GUI's Rust is formatted by the existing gate and its dependency graph is
  covered by the existing policy file. `deny.toml` records any new
  duplicate-version skips with a reason comment, the same way past splits were
  recorded and later collapsed.

### Library Seams the GUI Consumes

| Need | Seam | Notes |
| --- | --- | --- |
| Version badge | `saniwalens::version()` | Reads the same `SANIWALENS_VERSION` stamp the root `build.rs` produces (`git describe`); one `pub` fn instead of a duplicated build script. |
| Harness list, store path, language | harness registry + `language` resolution (`cli.md` order) | The same pieces `GET /api/meta` assembled (`archived/web.md`); the GUI's meta payload mirrors the fields it needs. |
| Analyze | the `Harness::analyze` seam (`harness.md`) | The same entry the retired web jobs called; the GUI runs it inside `tauri::async_runtime::spawn_blocking`. |
| View payloads | `build_*_payload` in `src/cli/views/*` | Lifted additively to `pub` where the GUI consumes them; pure joins stay in `core` (`.claude/rules/pure-join-placement.md`). |
| Typed errors | the library's `thiserror` enums | Mapped into user-facing messages in one `format_gui_error` helper; never stringly re-invented per command. |

## Tauri Backend Contract (`gui/src-tauri/src/lib.rs`, thin `main.rs`)

The backend is deliberately thin: parameter parsing, library calls, and
event emission. Invariants:

1. **`#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` at
   line 2** so a released Windows build never opens a console window behind
   the GUI.
2. **Never block the UI thread.** Every store open, analyze, and payload build
   runs inside `tauri::async_runtime::spawn_blocking`; the async commands
   return after joining the blocking task.
3. **Progress events.** Long work emits `saniwalens://progress` with a small
   serialized event (stage + message, `&'static str` stages) so the window can
   show started / per-stage / finished states without polling.
4. **OS-specific behavior behind `#[cfg(target_os = ...)]`.** `reveal_store`
   uses `open -R` on macOS and `explorer /select,` on Windows and returns an
   error string on other targets.
5. **Backend unit tests live in the `gui` crate's `lib.rs`** (the thin
   `main.rs` stays attribute-only) covering the IPC DTO → core translation
   (window parsing, scope parsing, error mapping) with `.expect`
   on the failure paths, so the translation layer is tested without a window.

### IPC API (Slice 1)

| Command | Signature (shape) | Notes |
| --- | --- | --- |
| `get_app_version` | `() -> String` | From `saniwalens::version()`. |
| `get_meta` | `() -> MetaPayload` | Harness options, default harness, store path, `store_exists`, `analyzed_at`, session/project counts, resolved language. GUI-shaped counterpart of the retired `GET /api/meta` (`archived/web.md`). |
| `run_analyze` | `(harness, projects_root?) -> AnalyzeOutcome` | Blocking-work inside `spawn_blocking`; emits `saniwalens://progress`. `projects_root` (Slice 3a) is the Analyze-time one-shot transcript-root override: `Some` replaces the store's recorded root for this run through the same `Harness::validate_projects_dir` gate the CLI `--projects` inputs run (empty / missing / not-a-directory fail with `parse projects root: …` wording the window maps to en/ja notices); `None` (the arg omitted) keeps the recorded-or-default resolution. The backend holds no root state — the window keeps the picked root until the user clears it. A downstream CLI refusal under an override (for example `no opencode database at …`) rides the normal `outcome.error` notice path with the picked root kept. |
| `get_view` | `(view, harness, scope, window…) -> ViewPayload` | `view` ∈ {doctor, waste, inventory, usage} in Slice 1, extended to all ten read views (plus failures, stuck, trend, models, sessions, prompts) in Slice 2 (landed); parameters follow the same semantics as the retired `/api/views/*` query parameters (`archived/web.md`). |
| `list_projects` | `(harness) -> [{project, root, sessions}]` | Scope-picker candidates from the harness store's `project_list` (busiest `(project, root)` first; empty before the first Analyze). `project` is the normalized value `project:<project>` matches on (the session directory for opencode, the folded projects slug for Claude Code); `root` is the real directory project config is read from. Read-only, so allowed under `--frozen`. The rail scope `<select>` rebuilds from this on boot, harness switch, language switch (labels only), and after Analyze, preserving the current value when it survives. |
| `reveal_store` | `(path) -> Result` | Finder/Explorer reveal, per the cfg rule above. |
| `run_optimize_plan` | `(harness, scope?, directives?, timeout?) -> OptimizePlanOutcome` | Slice 3b: builds the plan through the CLI's optimize path (library call, never a re-implementation); emits `optimize-plan` progress stages; takes the optimize guard slot. `timeout` is the optional advisor deadline in the CLI `--timeout` vocabulary (`30s`, `2m`, `500ms`, bare seconds; `0` disables the deadline; absent/empty means the default 15 minutes), parsed through the shared `resolve_optimize_timeout` choke point. |
| `apply_optimize` | `(harness, items, confirmed, dry_run) -> OptimizeApplyOutcome` | Slice 3b: `dry_run` previews the would-apply list into the inline confirm dialog, the real apply runs only on confirm; refuses while `frozen` and while the optimize slot is held (RAII guard, analyze-style). |
| `get_cleanup` | `() -> CleanupPayload` | Slice 3b: lists the CLI `--apply` handoff's saved plans and backup generations (newest first, with sizes) through the same `cli::cleanup` seam the CLI `cleanup` command lists. Read-only: no guard, no progress. |
| `run_cleanup_keep` | `(keep) -> CleanupSweepOutcome` | Slice 3b: sweeps both areas down to the newest `keep` entries each through the CLI sweep. Takes the optimize slot (the sweep deletes under the same `plans/`/`backups/` an apply writes to); victims that vanished since the listing are ignored, never reported removed. |

A missing store is a **clean empty state, not the retired web's `store_not_found`
error**: the retired web answered 404 because its config-`db` rule guards against
read-write store materialization, while the GUI is read-only and has nothing
to materialize. `get_meta` / `get_view` therefore answer with the retired web
handlers' `store_exists: false` payloads and the window guides to Analyze
instead of surfacing an error (Task 2, 2026-12-04).

### IPC API (SQL panel)

The SQL panel issues read-only queries through the same bounds the CLI shares (`DEFAULT_SQL_LIMIT`, `MAX_SQL_LIMIT`, `SQL_QUERY_TIMEOUT` in `src/store/mod.rs`, which are `pub` and shared with the GUI). Writes are rejected with the same message path as the CLI.

### IPC API (config editor, PBI 15)

| Command | Signature (shape) | Notes |
| --- | --- | --- |
| `get_config` | `() -> ConfigPayload` | The live `config.toml` plus the resolved effective defaults through the shared `read_config_data` the CLI serves (`ConfigUpdate`/`validate_config_update`/`apply_config_update`/`read_config_data` are `pub` for this). Read-only: allowed under `--frozen`, like the retired web `GET`. |
| `save_config` | `(default_harness?, language?, profiles?) -> ConfigPayload` | Validates first (the CLI's values-before-location order) then persists through the shared `apply_config_update` — same refusal wording, same line-preserving upsert — and re-reads. Absent and blank args alike leave the file alone. Refuses while `frozen`, mirroring the retired web `POST`'s 409. |

### IPC API (export, PBI 14)

| Command | Signature (shape) | Notes |
| --- | --- | --- |
| `save_export_bundle` | `(harness?, path?) -> ExportBundlePayload` | Writes the PBI-11 redacted shareable bundle to the window-chosen file as the same pretty JSON `saniwalens export --format json` prints — one builder (`cli::export::build_export_bundle`, `pub` for this), two surfaces. The window picks the destination through the native save dialog (`dialog:allow-save`); cancel never reaches the IPC. Read-only throughout (a missing store refuses instead of materializing), so allowed under `--frozen`, like the retired web snapshot this replaces. |

### IPC API (rollback, PBI 16)

| Command | Signature (shape) | Notes |
| --- | --- | --- |
| `rollback_optimize` | `(harness, generation, confirm_external?, confirmed, dry_run) -> RollbackOutcome` | Restores one backup generation through the PBI-12 lib path (`cli::optimize_transact::rollback_generation`, never a reimplementation): `dry_run` previews the manifest's entries into the inline confirm dialog, the real restore runs only on `confirmed`, and files changed since the apply need the explicit `confirm_external` flag — the CLI `--yes` / `--dry-run` / `--confirm-external` vocabulary, one for one. Cancel folds before the slot, the store, and the boundary (`Aborted`: the generation stays, nothing changes). Refuses while `frozen` (the same bit doubles into the transaction) and while the optimize slot is held (shared with plan/apply/sweep); a missing store refuses instead of materializing. Emits the `optimize-rollback` stage frame plus the terminal `done` / `failed` frame on the shared progress event. |

## Frontend Contract (`gui/dist/`)

Zero-build, ES modules, talking to Tauri v2's global bridge
(`window.__TAURI__`, enabled by `"withGlobalTauri": true`):

- **`[hidden] { display: none !important; }`** sits near the top of
  `styles.css`; without the `!important` guard, flex/grid display rules
  override the attribute and hidden panels stack visibly.
- **Theme tokens** in `:root` with `prefers-color-scheme` (and
  `light-dark()` where supported) so the window follows the OS theme without
  flicker; hairline dividers, no nested-card stacking, `tabular-nums` for
  numeric readouts.
- **Layout**: a flat two-pane workspace ― a compact left control rail
  (harness, window, scope, language, analyze button, store status) and a
  generous right stage with tabs for the views.
- **DOM hygiene**: everything the backend returns (paths, error strings,
  surface names) reaches the DOM through `textContent`, never `innerHTML`.
- **Race safety**: async renders carry a monotonic request counter so a slower
  older response can never overwrite a newer one.
- **i18n (`en` | `ja`)**: a small in-page dictionary; initial language from the
  meta payload, live switching after. Japanese strings stay CP932-safe and are
  checked by the same walk the retired web assets used, extended to `gui/dist/`.
- **Version badge**: filled from `get_app_version` at boot; non-fatal if it
  fails.
- **Transcript-root picker** (Slice 3a): a rail group with the current root
  (localized `Default` when no override is set), a folder-picker button (the
  dialog plugin's `open` with `{ directory: true, multiple: false }`,
  array-shaped answer, cancel leaves all root state untouched), a drop zone
  fed only by the `tauri://drag-drop` window event (`dragDropEnabled` stays
  on; no raw DOM drop handlers compete with it), a clear-override button,
  and a re-Analyze nudge while the picked root differs from the last root an
  Analyze accepted. The override rides `run_analyze` as `projectsRoot`;
  progress, `analyzed_at`, and count refresh reuse the Analyze completion
  path. A refused override reverts to the previous root with an en/ja notice
  mapped from the backend's `parse projects root: …` wording (the three
  refusals never surface in backend English); a downstream CLI refusal (for
  example `no opencode database at …`) keeps the picked root and shows
  through the normal notice path.

Native drag-and-drop and file dialogs were **not** in Slice 1 (see the
roadmap); `tauri-plugin-dialog` was deliberately not a dependency yet, which
kept the deny-checked graph smaller. Slice 3a adds exactly the one dialog
command the root picker needs (`dialog:allow-open`, folder `open` only);
PBI 14 adds exactly the one the export download needs (`dialog:allow-save`,
file `save` only) — message/ask/confirm stay unwired — plus the
window-level `tauri://drag-drop` path.
- **Scope picker**: the rail scope control is a `<select>` fed by the
  `list_projects` IPC (busiest project first with its session count; the
  static `All` / `Global only` / `All projects` options always stay). Values
  are the shared machine vocabulary (`""`, `global`, `project`,
  `project:<project>`) so `get_view` and `run_optimize_plan` need no
  translation; only the option labels are localized. The hint names what each
  layer is: global is the machine-wide config, a project is one directory you
  ran in.
- **Inventory filters and sort (目録)**: the inventory table's column headers
  are sort buttons (click asc/desc, missing values stay last in both
  directions, ties keep input order) and a filter input sits under every
  column. Text columns match a case-insensitive substring; numeric columns
  take comparisons (`>=100`, `>0`, `<5`, `=0` or a bare number). A toolbar
  shows `Showing X / Y` with a Clear filters button; the view keeps its
  filter/sort state across re-renders (language switch, window change) for
  the session. The pure transform is `applyInventoryView` in `app.js`,
  pinned by the smoke script.
- **Live run indicator**: a CSS-only spinner plus an elapsed-seconds counter
  in the progress panel, driven by a frontend busy counter bracketing every
  long flow (analyze, plan, apply, sweep, rollback) — no backend strings
  involved. During the advisor phase each backend `Advisor` tally also ticks
  the plan button's own label (`Planning... N`, counts-only, never bodies),
  so a minutes-long run shows movement instead of a frozen line. File names
  never ride the progress event (the counts-only contract): the count is the
  liveness signal. The optimize panel also carries an inline feed of the
  last four stage lines (with the same spinner/elapsed row): consecutive
  frames of one stage update the last line in place, so a ticking count
  never floods the list, and a failed run leaves the stage trace visible
  above the error notice.
- **Optimize workflow** (Slice 3b): a rail `Optimize...` button opens the
  plan → review flow in a `[hidden]` panel — directives textarea, an optional
  advisor-timeout field (`15m` placeholder; empty means the default 15
  minutes, `0` disables the deadline), `Run plan`
  through `run_optimize_plan` (harness/scope ride the shared rail controls),
  an applicable / proposal-only preview split, an inline confirm dialog
  (never an OS dialog; Escape cancels, focus lands on cancel, cancel keeps
  the plan and changes nothing), and the result with the per-generation
  backup display. The preview opens with explanatory notes (what applying
  does, the backup/restore path, and what each section means) and starts
  with **no boxes checked**; each applicable change is a card with its
  checkbox, path, added/removed line counts, and a collapsible colored diff
  (`change.diff`, capped at 200 lines with a remainder note; the saved plan
  keeps the rest). Checked applicable rows feed `buildApplyItems`;
  proposal-only rows reuse the table with a reason and plan line number and
  never offer a checkbox. Readable advisor text with no change blocks is a
  valid empty plan (`applicable` and `proposalOnly` both empty), not a
  `plan_format` failure: the preview shows a "no changes were proposed"
  note pointing at the saved plan, and the run ends `done`. A
  headless-harness refusal routes to a CLI copy notice instead of the error
  panel. The apply button goes inert while `frozen` (the backend refuses at
  its own entry too).
- **Cleanup screen** (Slice 3b): a rail `Cleanup...` button opens a second
  `[hidden]` panel listing the saved plans and backup generations newest
  first with sizes (`get_cleanup`), plus a keep-count input (default 3,
  non-negative integers only) and one explicit `Delete older` sweep button
  (`run_cleanup_keep`). PBI 16 adds a per-generation `Restore` button to the
  backups list: the click previews through `rollback_optimize` (`dry_run`)
  into an inline dialog with the would-restore list and an explicit
  external-drift checkbox, and only the dialog's confirm runs the real
  restore (`confirmed`, `confirm_external`) — the CLI `--yes` / `--dry-run` /
  `--confirm-external` vocabulary, through the same transaction. Cancel keeps
  the generation and changes nothing. Loading the list never deletes; the
  sweep button is the only deletion path and goes inert while `frozen` or
  while an optimize/cleanup run holds the slot, and the restore buttons go
  inert under the same bit. The window never names victims — it passes
  `keep` and the backend keeps the newest per area (the Task A pin).

## Icons & Bundling

- Icons are generated by `scripts/generate-icon.py` using **only the Python
  standard library** (`zlib` + `struct`): `icon.png` (1024×1024), `icon.icns`
  (`ic07`-`ic10`), and `icon.ico` (16-256 px PNG-in-ICO). No `iconutil`
  (which rejects programmatically generated iconsets), no Pillow.
- Generated icons are **committed** under `gui/src-tauri/icons/` because
  `tauri::generate_context!()` and Windows `tauri-build` need them at compile
  time on every OS.
- `scripts/build-macos-app.sh` assembles `dist/saniwalens.app` (Info.plist with
  the real version + icon) from the built binary; `scripts/e2e-gui.sh` is the
  verification script (frontend files exist, `node --check gui/dist/app.js`,
  `cargo test -p saniwalens-gui`, `.app` assembly, `plutil -lint`, Mach-O
  check, icon format check).

## Distribution & CI

- **CI shape** (per the 3-OS gate): Linux checks the core crate only (the GUI
  needs WebKitGTK to compile there; keeping Linux CI on the core keeps it
  fast). macOS supplements the nix gate with a workspace clippy
  (`cargo clippy --workspace --all-targets -- -D warnings`) plus the static
  frontend gates (`node --check gui/dist/app.js`, `bash -n` on the scripts),
  and macOS and Windows both run `cargo test --workspace` (Windows swaps its
  root-scope test for the workspace one; its clippy stays root-scoped).
  `cargo fmt` and `cargo deny check` already cover the workspace on every OS.
- **Release**: the GUI ships as `saniwalens-gui-<tag>-<triple>.zip` archives
  (macOS `.app` zipped with `ditto`, Windows exe renamed friendly inside the
  zip) attached to the same GitHub Release as the CLI archives, covered by the
  same `SHA256SUMS.txt` and `actions/attest-build-provenance` provenance. The
  crates.io publish and the Homebrew tap are untouched (CLI-only by design).
- **Unsigned first-launch honesty**: the README documents the OS matrix and
  the exact first-launch steps (macOS Gatekeeper: System Settings → Privacy &
  Security → Open Anyway, or `xattr -dr com.apple.quarantine` if macOS calls
  the app damaged; Windows SmartScreen: More info → Run anyway), plus optional
  `shasum -a 256 -c` and `gh attestation verify` commands.
- **Code signing / notarization is ON HOLD**: paid signing (Apple Developer
  Program, Azure Trusted Signing) is recorded as backlog PBIs, never half-
  configured silently.
- **Retired with the web**: the SQL-result CSV/JSON downloads (retired web
  Slice 2) stay retired with the web, with no GUI roadmap entry; revisit only
  if the owner explicitly asks. (The read-only SQL explorer, the config.toml editor,
  the backup-generation restore, and — per IPC API (export, PBI 14) — the
  redacted shareable bundle have been
  ported to the GUI; the retired web's settings editor, HTML snapshot, and rollback
  route retired in
  the same changes. `archived/web.md` is the retired, frozen record.)

## Roadmap

- **Slice 1 (landed)**: workspace conversion; `saniwalens-gui` crate; meta +
  analyze + doctor / waste / inventory / usage views; progress events; en/ja;
  icons, `.app` assembly, e2e script; Makefile targets; CI + release wiring;
  README + CHANGELOG.
- **Slice 2 (landed)**: remaining read views (failures, stuck, trend, models,
  sessions, prompts) as tables through the same seam/IPC/tab idiom as
  Slice 1, so all ten views now match the retired `web` typed payloads; the trend
  previous-vs-current bar chart ported from the retired web assets' design as
  inline SVG (`renderTrendChart`, no library / CDN / build step; hover
  tooltips, reason text, and ja direction labels deliberately cut).
- **Slice 3a (landed)**: the transcript-root override — `tauri-plugin-dialog`
  (capability `dialog:allow-open`, folder `open` only) and the window-level
  `tauri://drag-drop` path feeding one rail picker (choose / drop / current
  root / clear / re-Analyze nudge); `run_analyze` takes the optional
  `projects_root` through the CLI `--projects` validation gate, with the
  picked root owned by the window and the backend stateless. The en/ja
  dictionary holds 144 keys per language at landing with key symmetry
  enforced by the `just gui-check` gate (plus a boot-time console check); the
  CP932 gate's `gui` family floor has since moved with the copy (241 after
  the PBI 16 rollback rail).
- **Slice 3b (landed)**: the optimize workflow (plan preview → inline
  confirm → apply with per-generation backups, plus the cleanup screen for
  saved plans and backups, plus the per-generation restore (PBI 16)), wired
  through the five change IPC
  (`run_optimize_plan` / `apply_optimize` / `rollback_optimize` /
  `get_cleanup` / `run_cleanup_keep`) with the optimize guard slot shared by
  apply, restore, and sweep. The browser translation held: no retired-web-only state (session storage,
  SSE jobs) crossed over — the window reuses the progress event, the rail
  controls, and the `cli::cleanup` seam instead.
- **PBI 15 (landed)**: the config.toml editor as the twelfth rail tab,
  wired through the two config IPC (`get_config` / `save_config`) reusing
  the PBI-10 shared lib path (validation wording and line-preserving
  upsert identical to `saniwalens config --set`); refusals classify into
  en/ja dictionary copy while the form and its draft survive in a panel
  notice. The retired web's config route, settings panel, and config e2e retired
  in the same change.
- **PBI 14 (landed)**: the redacted bundle export as a thirteenth rail
  control, wired through one export IPC (`save_export_bundle`) reusing the
  PBI-11 shared builder (the file is the CLI's own pretty-JSON value, so
  the two surfaces can never drift). The window picks the destination
  through the native save dialog (`dialog:allow-save`); cancel leaves all
  state untouched and a missing store guides to Analyze. The retired web's HTML
  snapshot builder, its redaction policy, the dashboard export button, and
  the export e2e retired in the same change.
- **PBI 16 (landed)**: the backup-generation restore as per-row `Restore`
  buttons in the cleanup panel, wired through one rollback IPC
  (`rollback_optimize`) reusing the PBI-12 shared transaction
  (`rollback_generation`; preview, confirm, and external-drift flag match the
  CLI `--dry-run` / `--yes` / `--confirm-external` vocabulary, refusals pin
  the same wording). The retired web's `POST /api/optimize/rollback` route, its
  history-card restore UI, and its endpoint tests retired in the same change;
  the web apply route and the briefing text editor (plan input) retired with
  PBI 17.
- **ON HOLD**: code signing / notarization (paid; skip unless the owner
  explicitly triggers it).
