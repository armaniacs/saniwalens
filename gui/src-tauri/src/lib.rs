//! saniwalens GUI backend: a thin Tauri IPC translation layer over the
//! `saniwalens` library crate (`docs/specs/gui.md`). The window-facing logic
//! lives here so unit tests can run without a display; `main.rs` is a shell
//! that only calls [`run`].
//!
//! Invariants (the backend contract): every blocking piece — store opens,
//! the analyze run, payload builds — runs inside
//! `tauri::async_runtime::spawn_blocking` and the async command only joins
//! it; long work emits `saniwalens://progress` frames with `&'static str`
//! stages; all errors become user-facing strings through the one
//! [`format_gui_error`] helper; OS-specific behavior sits behind
//! `#[cfg(target_os = ...)]`.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use saniwalens::adapter::harness::{AnalyzeStats, Harness};
use saniwalens::cli::config::config_db_for_harness;
use saniwalens::cli::optimize_transact::PendingWrite;
use saniwalens::cli::query::{parse_pair_window, parse_scope_param, parse_window_params_at};
use saniwalens::cli::run_analyze_with_progress;
use saniwalens::cli::views::doctor::{DoctorPayload, GlobalFindingsPayload, build_doctor_payload};
use saniwalens::cli::views::failures::{
    FailuresPayload, UnknownLabelsPayload, build_failures_payload,
};
use saniwalens::cli::views::inventory::{InventoryPayload, build_inventory_payload};
use saniwalens::cli::views::models::{ModelsPayload, build_models_payload};
use saniwalens::cli::views::prompts::{PromptsPayload, build_prompts_payload};
use saniwalens::cli::views::sessions::{SessionsPayload, build_sessions_payload, parse_sort};
use saniwalens::cli::views::stuck::{StuckPayload, build_stuck_payload};
use saniwalens::cli::views::trend::{build_trend_payload, empty_trend_payload};
use saniwalens::cli::views::usage::{UsagePayload, UsageTokensPayload, build_usage_payload};
use saniwalens::cli::views::waste::{UnknownLoadModesPayload, WastePayload, build_waste_payload};
use saniwalens::cli::window::window_meta;
use saniwalens::core::optimize::AdvisorLanguage;
use saniwalens::core::optimize::{
    DIRECTIVE_MAX_CHARS, DIRECTIVES_MAX_COUNT, RunMode, collapse_directive,
};
use saniwalens::core::optimize_apply::{AllowRoots, DiffKind, ParsedPlan};
use saniwalens::core::period::{TimeRange, WindowPair};
use saniwalens::core::progress::{ProgressSink, ProgressUpdate};
use saniwalens::core::scope::ScopeFilter;
use saniwalens::core::subagent::SplitCoverage;
use saniwalens::session::{Session, guard_harness};
use saniwalens::session_env::{
    EnvRoots, SessionEnv, env_roots, home_dir, process_locale_language, resolve_cli_with_language,
};
use saniwalens::store::{
    DEFAULT_SQL_LIMIT, MAX_SQL_LIMIT, OpenMode, SQL_QUERY_TIMEOUT, SchemaObject, SqlQueryError,
    Store,
};
use saniwalens::time::now_epoch_secs;
use serde::Serialize;
use tauri::Emitter;

mod redact;

// The commands import the library directly, and this re-export keeps the
// dependency consumed as a deliberate public surface (Task 1's shape).
pub use saniwalens;

/// The event channel the window subscribes to for analyze progress.
const PROGRESS_EVENT: &str = "saniwalens://progress";

/// The one place a library error becomes a user-facing GUI message. Every
/// command's `Err(String)` flows through here — never a per-command
/// re-wording — so the context label and the error chain render uniformly.
fn format_gui_error(context: &str, err: impl std::fmt::Display) -> String {
    format!("{context}: {err:#}")
}

/// One-analyze-at-a-time: the same spirit as the CLI's analyze guard,
/// held in [`GuiState`] and flipped by the `run_analyze` command. A plain
/// [`AtomicBool`]: `try_begin` wins for exactly one caller until `end`,
/// with [`AnalyzeSlot`] owning the release on drop.
#[derive(Debug, Default)]
pub struct AnalyzeGuard(AtomicBool);

impl AnalyzeGuard {
    /// Claim the single analyze slot; `true` means this caller owns it.
    fn try_begin(&self) -> bool {
        !self.0.swap(true, Ordering::AcqRel)
    }

    /// Release the slot.
    fn end(&self) {
        self.0.store(false, Ordering::Release);
    }

    /// Claim the slot as an RAII owner, released on drop; `None` when
    /// another analyze still holds it. The drop is the point: a panicking
    /// blocking task unrolls through it and the slot never leaks.
    fn try_slot(&self) -> Option<AnalyzeSlot<'_>> {
        self.try_begin().then_some(AnalyzeSlot { flag: self })
    }
}

/// RAII owner of the analyze slot: whatever happens between
/// [`AnalyzeGuard::try_slot`] and the end of its scope — a result or a
/// panic unwinding through the blocking task — the `Drop` calls
/// [`AnalyzeGuard::end`], so a stranded flag can never answer every later
/// analyze with a stale busy.
struct AnalyzeSlot<'a> {
    flag: &'a AnalyzeGuard,
}

impl Drop for AnalyzeSlot<'_> {
    fn drop(&mut self) {
        self.flag.end();
    }
}

/// One optimize run at a time: the same shape as the analyze guard, on its
/// own slot. Plan creation and apply serialize on this one slot (Slice 3b):
/// an apply racing a plan run would read a half-saved plan, and two applies
/// would interleave their backup generations. A plain [`AtomicBool`] like
/// the analyze side: `try_begin` wins for exactly one caller until `end`,
/// with [`OptimizeSlot`] owning the release on drop.
#[derive(Debug, Default)]
pub struct OptimizeGuard(AtomicBool);

impl OptimizeGuard {
    /// Claim the single optimize slot; `true` means this caller owns it.
    fn try_begin(&self) -> bool {
        !self.0.swap(true, Ordering::AcqRel)
    }

    /// Release the slot.
    fn end(&self) {
        self.0.store(false, Ordering::Release);
    }

    /// Claim the slot as an RAII owner, released on drop; `None` when
    /// another optimize run still holds it. The drop is the point: a
    /// panicking blocking task unrolls through it and the slot never leaks.
    fn try_slot(&self) -> Option<OptimizeSlot<'_>> {
        self.try_begin().then_some(OptimizeSlot { flag: self })
    }
}

/// RAII owner of the optimize slot: whatever happens between
/// [`OptimizeGuard::try_slot`] and the end of its scope — a result or a
/// panic unwinding through the blocking task — the `Drop` calls
/// [`OptimizeGuard::end`], so a stranded flag can never answer every later
/// plan or apply with a stale busy.
struct OptimizeSlot<'a> {
    flag: &'a OptimizeGuard,
}

impl Drop for OptimizeSlot<'_> {
    fn drop(&mut self) {
        self.flag.end();
    }
}

/// State shared with the commands. Managed behind an `Arc` so the blocking
/// task reaches the guards while the command's `State` borrow ends.
#[derive(Debug, Default)]
pub struct GuiState {
    analyze_running: AnalyzeGuard,
    optimize_running: OptimizeGuard,
    /// The GUI's frozen mode: while set, mutations are disabled (the apply
    /// IPC refuses) and plan runs skip the store refresh, mirroring the
    /// CLI's `--frozen` refresh skip. Default
    /// false; the toggle IPC is Task B scope — Task A only reads it.
    frozen: AtomicBool,
}

/// One frame of analyze progress on `saniwalens://progress`. `stage` is a
/// fixed `&'static str` from the library's own wire vocabulary
/// (`Stage::wire_name`) plus the terminal `done` / `failed` markers, so the
/// window's i18n keys never depend on message strings.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub stage: &'static str,
    pub done: Option<usize>,
    pub total: Option<usize>,
    pub message: Option<String>,
}

impl ProgressEvent {
    /// The frame a library report becomes: the stage's wire name plus the
    /// counted numbers when the stage counts.
    fn from_update(update: &ProgressUpdate) -> Self {
        Self {
            stage: update.stage.wire_name(),
            done: update.done,
            total: update.total,
            message: update.detail.clone(),
        }
    }

    /// The terminal frame the command emits after joining the blocking task.
    fn terminal(stage: &'static str) -> Self {
        Self {
            stage,
            done: None,
            total: None,
            message: None,
        }
    }
}

/// Forward library progress reports to the window. Lives inside the blocking
/// task; a failed emit is dropped — progress is best-effort, the returned
/// [`AnalyzeOutcome`] is authoritative.
struct EmitProgress {
    app: tauri::AppHandle,
}

impl ProgressSink for EmitProgress {
    fn report(&self, update: ProgressUpdate) {
        let _ = self
            .app
            .emit(PROGRESS_EVENT, ProgressEvent::from_update(&update));
    }
}

/// Which view `get_view` serves — the same vocabulary as the CLI views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ViewName {
    Doctor,
    Waste,
    Inventory,
    Usage,
    Failures,
    Stuck,
    Trend,
    Models,
    Sessions,
    Prompts,
}

impl ViewName {
    /// Lowercase names only, exactly the view vocabulary; anything else
    /// fails naming the vocabulary, as every parse error does.
    fn parse(value: &str) -> Result<Self, String> {
        match value {
            "doctor" => Ok(Self::Doctor),
            "waste" => Ok(Self::Waste),
            "inventory" => Ok(Self::Inventory),
            "usage" => Ok(Self::Usage),
            "failures" => Ok(Self::Failures),
            "stuck" => Ok(Self::Stuck),
            "trend" => Ok(Self::Trend),
            "models" => Ok(Self::Models),
            "sessions" => Ok(Self::Sessions),
            "prompts" => Ok(Self::Prompts),
            other => Err(format_gui_error(
                "parse view",
                format!(
                    "unknown view '{other}' (doctor | waste | inventory | usage | failures | stuck | trend | models | sessions | prompts)"
                ),
            )),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Doctor => "doctor",
            Self::Waste => "waste",
            Self::Inventory => "inventory",
            Self::Usage => "usage",
            Self::Failures => "failures",
            Self::Stuck => "stuck",
            Self::Trend => "trend",
            Self::Models => "models",
            Self::Sessions => "sessions",
            Self::Prompts => "prompts",
        }
    }
}

/// Treat absent and empty-string IPC args alike — the shared query-parser
/// rule for absent-or-empty values.
fn non_empty(value: Option<&str>) -> Option<&str> {
    value.filter(|v| !v.is_empty())
}

/// The discrete IPC window args as the shared query map, skipping absent and
/// empty values — the one map both the single-window and the trend-pair
/// parsers read, so the window vocabulary has exactly one definition.
fn window_param_map(
    last: Option<&str>,
    since: Option<&str>,
    until: Option<&str>,
) -> BTreeMap<String, String> {
    let mut params = BTreeMap::new();
    for (key, value) in [("last", last), ("since", since), ("until", until)] {
        if let Some(value) = non_empty(value) {
            params.insert(key.to_string(), value.to_string());
        }
    }
    params
}

/// `last` / `since` / `until` at an explicit clock: the same
/// [`parse_window_params_at`] the CLI windows share, fed from the discrete
/// IPC args so the window vocabulary has exactly one definition.
fn window_from_parts(
    last: Option<&str>,
    since: Option<&str>,
    until: Option<&str>,
    now_epoch_secs: i64,
) -> Result<TimeRange, String> {
    parse_window_params_at(&window_param_map(last, since, until), now_epoch_secs)
        .map_err(|err| format_gui_error("parse window", err))
}

/// `scope` at the shared vocabulary: absent/empty is `All`, anything else
/// must parse as `global | project | project:<slug>`.
fn scope_from_parts(scope: Option<&str>) -> Result<ScopeFilter, String> {
    let mut params = BTreeMap::new();
    if let Some(value) = non_empty(scope) {
        params.insert("scope".to_string(), value.to_string());
    }
    parse_scope_param(&params).map_err(|err| format_gui_error("parse scope", err))
}

/// `harness` arg: absent/empty means the resolved default; otherwise the
/// value must name a harness, with the registry's own hint vocabulary.
fn harness_from_parts(value: Option<&str>, default: Harness) -> Result<Harness, String> {
    match non_empty(value) {
        None => Ok(default),
        Some(v) => Harness::parse(v).ok_or_else(|| {
            format_gui_error(
                "parse harness",
                format!("unknown harness '{v}' ({})", Harness::label_list()),
            )
        }),
    }
}

/// The `run_analyze` IPC args parsed together: the harness vocabulary plus
/// the optional transcript-root override (Slice 3a). `None` is the default
/// root; `Some` must name an existing directory through the same
/// [`Harness::validate_projects_dir`] gate the CLI's `--projects` directory
/// inputs run — never a reimplementation. An empty string is a bug, not a
/// silent default: the frontend clears the root by omitting the arg
/// (Task B), so the backend must fail loudly here instead of analyzing the
/// default over a root the user thought they had set.
fn resolve_analyze_inputs(
    harness: Option<&str>,
    projects_root: Option<&str>,
    default: Harness,
) -> Result<(Harness, Option<PathBuf>), String> {
    let harness = harness_from_parts(harness, default)?;
    let root = match projects_root {
        None => None,
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err(format_gui_error("parse projects root", "path is empty"));
            }
            Some(
                Harness::validate_projects_dir(Path::new(trimmed))
                    .map_err(|err| format_gui_error("parse projects root", err))?,
            )
        }
    };
    Ok((harness, root))
}

/// The parsed `get_view` request, owning its strings so it can cross into
/// the blocking task. `pair` is the trend comparison the shared parser resolves
/// from the same args, so every view parses the window vocabulary once.
#[derive(Debug)]
struct ViewParams {
    view: ViewName,
    harness: Option<String>,
    scope: ScopeFilter,
    window: TimeRange,
    pair: WindowPair,
}

/// Pure translation of the discrete IPC args into the shared query vocabulary:
/// the same parsers the CLI windows run, so an unknown value fails with the
/// shared message shape.
fn parse_view_params(
    view: &str,
    harness: Option<&str>,
    scope: Option<&str>,
    last: Option<&str>,
    since: Option<&str>,
    until: Option<&str>,
    now_epoch_secs: i64,
) -> Result<ViewParams, String> {
    // The pair parse runs on the same discrete args through the shared
    // `parse_pair_window`, so trend's comparison windows fail exactly like
    // the CLI trend command does on a bad window.
    let pair = parse_pair_window(&window_param_map(last, since, until), now_epoch_secs)
        .map_err(|err| format_gui_error("parse window", err))?;
    Ok(ViewParams {
        view: ViewName::parse(view)?,
        harness: non_empty(harness).map(str::to_string),
        scope: scope_from_parts(scope)?,
        window: window_from_parts(last, since, until, now_epoch_secs)?,
        pair,
    })
}

/// Harness options in canonical order.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HarnessOptionPayload {
    pub id: &'static str,
    pub display_name: &'static str,
}

/// The registry, in canonical order — the same list the CLI serves.
fn harness_options() -> Vec<HarnessOptionPayload> {
    Harness::ALL
        .iter()
        .map(|h| HarnessOptionPayload {
            id: h.label(),
            display_name: h.display_name(),
        })
        .collect()
}

/// The GUI-shaped meta response: the same harness list,
/// default harness, store path and counters, resolved language — without
/// the retired web-only fields (profiles, capabilities, health, running jobs).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaPayload {
    pub harness: &'static str,
    pub available_harnesses: Vec<HarnessOptionPayload>,
    pub store_path: String,
    pub store_exists: bool,
    pub analyzed_at: Option<String>,
    pub session_count: i64,
    pub project_count: i64,
    pub language: &'static str,
    /// Whether this GUI runs frozen: the apply IPC refuses while set. The
    /// only field Slice 3b brings in from the shared session state (no
    /// briefing editing, no session tokens) — Task B reads it to disable the
    /// apply button before the backend ever refuses.
    pub frozen: bool,
}

/// The hermetic [`SessionEnv`] for the live roots — the same build site the
/// CLI prologue uses, so a `HOME`/XDG override behaves
/// identically everywhere.
fn session_env_of(roots: &EnvRoots) -> SessionEnv<'_> {
    SessionEnv {
        state_home: roots.state_home.as_deref(),
        home: home_dir(),
        config_home: roots.config_home.as_deref(),
    }
}

/// Open the resolved store read-only when it exists; a missing store is the
/// clean empty state — never an error, never a materialization. The GUI only
/// reads, so the shared `config_db_for_harness` guard (which prevents a switched
/// harness from materializing a surprising store under a configured `db`)
/// has no write here to prevent.
fn open_store_readonly(harness: &Harness, db_path: &Path) -> Result<Option<Store>, String> {
    if !db_path.exists() {
        return Ok(None);
    }
    let store = Store::open(db_path, OpenMode::ReadOnly)
        .map_err(|err| format_gui_error("open store", err))?;
    guard_harness(&store, harness, db_path).map_err(|err| format_gui_error("open store", err))?;
    Ok(Some(store))
}

/// Assemble [`MetaPayload`] from the same parts as the CLI meta, at the
/// caller's environment and locale vote (tests pass synthetic ones). `frozen`
/// rides along untouched — the caller reads `GuiState.frozen`, so tests pin
/// the field hermetically without touching shared state.
fn meta_payload(
    env: &SessionEnv,
    locale: Option<AdvisorLanguage>,
    frozen: bool,
) -> Result<MetaPayload, String> {
    let resolved = resolve_cli_with_language(None, None, None, locale, env)
        .map_err(|err| format_gui_error("resolve config", err))?;
    let harness = resolved.harness;
    // The config file's `db` names one harness's store file; a switched
    // harness resolves its own default file, exactly as the CLI does.
    let config_db = config_db_for_harness(harness, harness, resolved.config_db.as_deref());
    let db_path = Session::resolve_frozen_path(&harness, None, config_db, env)
        .map_err(|err| format_gui_error("resolve store path", err))?;
    let store = open_store_readonly(&harness, &db_path)?;
    let (store_exists, analyzed_at, session_count, project_count) = match &store {
        Some(store) => {
            let analyzed_at = store
                .meta("analyzed_at")
                .map_err(|err| format_gui_error("read store meta", err))?;
            let (session_count, project_count) = store
                .session_stats(TimeRange::ALL)
                .map_err(|err| format_gui_error("read store stats", err))?;
            (true, analyzed_at, session_count, project_count)
        }
        None => (false, None, 0, 0),
    };
    Ok(MetaPayload {
        harness: harness.label(),
        available_harnesses: harness_options(),
        store_path: db_path.display().to_string(),
        store_exists,
        analyzed_at,
        session_count,
        project_count,
        language: resolved.language.label(),
        frozen,
    })
}

/// The GUI-shaped view response: the shared envelope fields around
/// the exact payload `build_*_payload` assembles, serialized to JSON for
/// the IPC bridge.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewPayload {
    pub view: &'static str,
    pub harness: &'static str,
    pub store_exists: bool,
    pub empty: bool,
    pub session_count: i64,
    pub project_count: i64,
    pub payload: serde_json::Value,
}

/// Serialize one typed payload, mapped through [`format_gui_error`].
fn to_json<T: Serialize>(value: &T) -> Result<serde_json::Value, String> {
    serde_json::to_value(value).map_err(|err| format_gui_error("serialize view", err))
}

/// Build one view's payload JSON plus its `empty` flag, on the same builder
/// calls the CLI views run. Doctor's emptiness is the session count
/// (its payload is scope-shaped, not row-shaped); every other arm mirrors
/// the CLI's `empty` expression, including
/// prompts' harness-capability gate.
fn build_view(
    view: ViewName,
    harness: &Harness,
    store: &Store,
    filter: &ScopeFilter,
    window: TimeRange,
    pair: WindowPair,
    session_count: i64,
) -> Result<(serde_json::Value, bool), String> {
    Ok(match view {
        ViewName::Doctor => {
            let payload = build_doctor_payload(store, filter, window)
                .map_err(|err| format_gui_error("build view", err))?;
            (to_json(&payload)?, session_count == 0)
        }
        ViewName::Waste => {
            let assembly = build_waste_payload(store, filter, window)
                .map_err(|err| format_gui_error("build view", err))?;
            (
                to_json(&assembly.payload)?,
                assembly.payload.wedges.is_empty(),
            )
        }
        ViewName::Inventory => {
            let assembly = build_inventory_payload(store, filter, window)
                .map_err(|err| format_gui_error("build view", err))?;
            (to_json(&assembly.payload)?, assembly.is_empty)
        }
        ViewName::Usage => {
            let payload = build_usage_payload(store, window)
                .map_err(|err| format_gui_error("build view", err))?;
            (
                to_json(&payload)?,
                payload.skills.is_empty()
                    && payload.agents.is_empty()
                    && payload.tokens.sub_tokens == 0,
            )
        }
        ViewName::Failures => {
            let payload = build_failures_payload(store, harness, filter, window)
                .map_err(|err| format_gui_error("build view", err))?;
            (to_json(&payload)?, payload.total == 0)
        }
        ViewName::Stuck => {
            let payload = build_stuck_payload(store, window)
                .map_err(|err| format_gui_error("build view", err))?;
            (to_json(&payload)?, payload.episodes.is_empty())
        }
        ViewName::Trend => {
            let payload = build_trend_payload(store, pair)
                .map_err(|err| format_gui_error("build view", err))?;
            (to_json(&payload)?, payload.is_empty())
        }
        ViewName::Models => {
            let payload = build_models_payload(store, window)
                .map_err(|err| format_gui_error("build view", err))?;
            (
                to_json(&payload)?,
                payload.main.is_empty() && payload.subagents.is_empty(),
            )
        }
        ViewName::Sessions => {
            // No sort rail yet (Task B): the CLI default, through the shared
            // `parse_sort` vocabulary.
            let sort = parse_sort(None).map_err(|err| format_gui_error("parse sort", err))?;
            let payload = build_sessions_payload(store, sort, window)
                .map_err(|err| format_gui_error("build view", err))?;
            (to_json(&payload)?, payload.sessions.is_empty())
        }
        ViewName::Prompts => {
            let supported = harness.capabilities().supports_prompts;
            let payload = build_prompts_payload(store, window)
                .map_err(|err| format_gui_error("build view", err))?;
            (to_json(&payload)?, !supported || payload.total == 0)
        }
    })
}

/// The store-less default payloads, mirroring each view's store-less arm:
/// `store_exists: false` never invents rows, and the `window` object still
/// reflects the requested window. Trend's arm takes the comparison pair, as
/// the CLI builds `empty_trend_payload` from it.
fn empty_view_json(
    view: ViewName,
    filter: &ScopeFilter,
    window: TimeRange,
    pair: WindowPair,
) -> serde_json::Value {
    let value = match view {
        ViewName::Doctor => serde_json::to_value(DoctorPayload {
            global: filter
                .includes_global()
                .then(GlobalFindingsPayload::default),
            projects: Vec::new(),
            window: window_meta(window),
        }),
        ViewName::Waste => serde_json::to_value(WastePayload {
            wedges: Vec::new(),
            unknown_load_modes: UnknownLoadModesPayload {
                count: 0,
                labels: Vec::new(),
            },
            unresolved_rules: Vec::new(),
            window: window_meta(window),
        }),
        ViewName::Inventory => serde_json::to_value(InventoryPayload {
            surfaces: Vec::new(),
            window: window_meta(window),
        }),
        ViewName::Usage => serde_json::to_value(UsagePayload {
            tokens: UsageTokensPayload {
                main_out: 0,
                sub_tokens: 0,
                sub_agents: 0,
            },
            agent_split: SplitCoverage::default(),
            agents: Vec::new(),
            skills: Vec::new(),
            window: window_meta(window),
        }),
        ViewName::Failures => serde_json::to_value(FailuresPayload {
            total: 0,
            failures: Vec::new(),
            unknown_labels: UnknownLabelsPayload {
                count: 0,
                labels: Vec::new(),
            },
            window: window_meta(window),
        }),
        ViewName::Stuck => serde_json::to_value(StuckPayload {
            episodes: Vec::new(),
            window: window_meta(window),
        }),
        ViewName::Trend => serde_json::to_value(empty_trend_payload(pair)),
        ViewName::Models => serde_json::to_value(ModelsPayload {
            main: Vec::new(),
            subagents: Vec::new(),
            window: window_meta(window),
        }),
        ViewName::Sessions => serde_json::to_value(SessionsPayload {
            sessions: Vec::new(),
            window: window_meta(window),
        }),
        ViewName::Prompts => serde_json::to_value(PromptsPayload {
            total: 0,
            behaviors: Vec::new(),
            candidates: Vec::new(),
            pruned_prompts: 0,
            window: window_meta(window),
        }),
    };
    value.unwrap_or(serde_json::Value::Null)
}

/// Assemble one view response with or without a store, shipping JSON
/// instead of a per-view typed envelope.
fn view_payload(
    view: ViewName,
    harness: Harness,
    filter: &ScopeFilter,
    window: TimeRange,
    pair: WindowPair,
    store: Option<&Store>,
) -> Result<ViewPayload, String> {
    match store {
        Some(store) => {
            let (session_count, project_count) = store
                .session_stats(window)
                .map_err(|err| format_gui_error("read store stats", err))?;
            let (payload, empty) =
                build_view(view, &harness, store, filter, window, pair, session_count)?;
            Ok(ViewPayload {
                view: view.label(),
                harness: harness.label(),
                store_exists: true,
                empty,
                session_count,
                project_count,
                payload,
            })
        }
        None => Ok(ViewPayload {
            view: view.label(),
            harness: harness.label(),
            store_exists: false,
            empty: true,
            session_count: 0,
            project_count: 0,
            payload: empty_view_json(view, filter, window, pair),
        }),
    }
}

/// The `run_analyze` result: the IPC surface always answers (the window is
/// already open when it runs), so a failure is a `false` outcome carrying
/// the [`format_gui_error`] wording, not a rejected command.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyzeOutcome {
    pub ok: bool,
    pub already_running: bool,
    pub harness: &'static str,
    pub store_path: String,
    pub stats: Option<AnalyzeStats>,
    pub error: Option<String>,
}

/// Map the analyze result into the outcome — pure so the shape is pinned
/// without a window (generic over the error's `Display`; the live caller
/// passes the library's `anyhow::Error`).
fn analyze_outcome<E: std::fmt::Display>(
    harness: Harness,
    store_path: &Path,
    result: &Result<AnalyzeStats, E>,
) -> AnalyzeOutcome {
    let (ok, stats, error) = match result {
        Ok(stats) => (true, Some(*stats), None),
        Err(err) => (false, None, Some(format_gui_error("run analyze", err))),
    };
    AnalyzeOutcome {
        ok,
        already_running: false,
        harness: harness.label(),
        store_path: store_path.display().to_string(),
        stats,
        error,
    }
}

/// The busy outcome when the guard is already held. `store_path` stays
/// empty: nothing was resolved and nothing ran.
fn analyze_outcome_busy(harness: Harness) -> AnalyzeOutcome {
    AnalyzeOutcome {
        ok: false,
        already_running: true,
        harness: harness.label(),
        store_path: String::new(),
        stats: None,
        error: Some("analyze is already running".to_string()),
    }
}

/// The store's recorded input root, best-effort — the same lookup the CLI
/// makes, so a re-analyze reads the same transcripts the store was
/// built from. `None` lets the harness fall back to its default root.
fn projects_dir_best_effort(db_path: &Path) -> Option<PathBuf> {
    if !db_path.exists() {
        return None;
    }
    let store = Store::open(db_path, OpenMode::ReadOnly).ok()?;
    store.meta("projects_dir").ok()?.map(PathBuf::from)
}

/// The version badge, from the same stamp the CLI prints.
#[tauri::command]
fn get_app_version() -> String {
    saniwalens::version().to_string()
}

/// The meta payload, assembled on the blocking pool: the config file and
/// the store reads are I/O, so they never touch the UI thread. The frozen
/// bit rides from shared state (default false; the toggle is Task B scope).
#[tauri::command]
async fn get_meta(state: tauri::State<'_, Arc<GuiState>>) -> Result<MetaPayload, String> {
    let frozen = state.frozen.load(Ordering::Relaxed);
    tauri::async_runtime::spawn_blocking(move || {
        let roots = env_roots();
        let env = session_env_of(&roots);
        meta_payload(&env, process_locale_language(), frozen)
    })
    .await
    .map_err(|err| format_gui_error("load meta", err))?
}

/// Run one analyze for the requested (or resolved default) harness on the
/// blocking pool, forwarding the library's stage reports as
/// `saniwalens://progress` frames and one terminal frame after joining.
/// `projects_root` is the Analyze-time one-shot override from the root
/// picker (Slice 3a): `Some` replaces the store's recorded root for this
/// run, `None` keeps the recorded-or-default resolution. The backend holds
/// no root state — the frontend keeps the picked root until the user
/// clears it (Task B), so nothing here ever reverts to the default.
#[tauri::command]
async fn run_analyze(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<GuiState>>,
    harness: Option<String>,
    projects_root: Option<String>,
) -> Result<AnalyzeOutcome, String> {
    let gui = state.inner().clone();
    let emitter = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let roots = env_roots();
        let env = session_env_of(&roots);
        let resolved = resolve_cli_with_language(None, None, None, process_locale_language(), &env)
            .map_err(|err| format_gui_error("resolve config", err))?;
        let (harness, root_override) = resolve_analyze_inputs(
            harness.as_deref(),
            projects_root.as_deref(),
            resolved.harness,
        )?;
        let config_db =
            config_db_for_harness(harness, resolved.harness, resolved.config_db.as_deref());
        let db_path = Session::resolve_frozen_path(&harness, None, config_db, &env)
            .map_err(|err| format_gui_error("resolve store path", err))?;
        let Some(slot) = gui.analyze_running.try_slot() else {
            return Ok(analyze_outcome_busy(harness));
        };
        let sink = EmitProgress {
            app: emitter.clone(),
        };
        // The same guard-then-analyze entry the CLI runs, with the
        // explicit picker override winning over the store's recorded root.
        // The slot releases on drop, so a panic in the library call cannot
        // strand the flag.
        let projects = match root_override {
            Some(root) => Some(root),
            None => projects_dir_best_effort(&db_path),
        };
        let result = run_analyze_with_progress(&harness, projects, &db_path, &sink);
        drop(slot);
        let outcome = analyze_outcome(harness, &db_path, &result);
        let terminal = if outcome.ok { "done" } else { "failed" };
        let _ = emitter.emit(PROGRESS_EVENT, ProgressEvent::terminal(terminal));
        Ok(outcome)
    })
    .await
    .map_err(|err| format_gui_error("run analyze", err))?
}

/// One scope-picker candidate: the normalized `project` value the
/// `--scope project:<project>` filter matches on, the real `root` directory
/// project config is read from, and how many sessions were seen there.
/// For opencode `project` is the session directory itself (so `project` and
/// `root` agree); for Claude Code `project` is the folded
/// `~/.claude/projects` slug while `root` is the session cwd.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectEntry {
    pub project: String,
    pub root: String,
    pub sessions: i64,
}

/// Scope-picker candidates for one harness store: busiest `(project, root)`
/// first, empty when no store was analyzed yet. Read-only, so allowed under
/// `--frozen` like every other read.
#[tauri::command]
async fn list_projects(harness: Option<String>) -> Result<Vec<ProjectEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let roots = env_roots();
        let env = session_env_of(&roots);
        let resolved = resolve_cli_with_language(None, None, None, process_locale_language(), &env)
            .map_err(|err| format_gui_error("resolve config", err))?;
        let target = harness_from_parts(harness.as_deref(), resolved.harness)?;
        let config_db =
            config_db_for_harness(target, resolved.harness, resolved.config_db.as_deref());
        let db_path = Session::resolve_frozen_path(&target, None, config_db, &env)
            .map_err(|err| format_gui_error("resolve store path", err))?;
        let Some(store) = open_store_readonly(&target, &db_path)? else {
            return Ok(Vec::new());
        };
        let rows = store
            .project_list()
            .map_err(|err| format_gui_error("read projects", err))?;
        Ok(rows
            .into_iter()
            .map(|(project, root, sessions)| ProjectEntry {
                project,
                root,
                sessions,
            })
            .collect())
    })
    .await
    .map_err(|err| format_gui_error("list projects", err))?
}

/// One view's payload, built on the blocking pool with the same parameter
/// semantics as the CLI views.
#[tauri::command]
async fn get_view(
    view: String,
    harness: Option<String>,
    scope: Option<String>,
    last: Option<String>,
    since: Option<String>,
    until: Option<String>,
) -> Result<ViewPayload, String> {
    let parsed = parse_view_params(
        &view,
        harness.as_deref(),
        scope.as_deref(),
        last.as_deref(),
        since.as_deref(),
        until.as_deref(),
        now_epoch_secs(),
    )?;
    tauri::async_runtime::spawn_blocking(move || {
        let roots = env_roots();
        let env = session_env_of(&roots);
        let resolved = resolve_cli_with_language(None, None, None, process_locale_language(), &env)
            .map_err(|err| format_gui_error("resolve config", err))?;
        let target = harness_from_parts(parsed.harness.as_deref(), resolved.harness)?;
        let config_db =
            config_db_for_harness(target, resolved.harness, resolved.config_db.as_deref());
        let db_path = Session::resolve_frozen_path(&target, None, config_db, &env)
            .map_err(|err| format_gui_error("resolve store path", err))?;
        let store = open_store_readonly(&target, &db_path)?;
        view_payload(
            parsed.view,
            target,
            &parsed.scope,
            parsed.window,
            parsed.pair,
            store.as_ref(),
        )
    })
    .await
    .map_err(|err| format_gui_error("load view", err))?
}

/// The GUI-shaped SQL schema response: the shared envelope fields
/// around the exact objects `Store::schema_objects` returns.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlSchemaPayload {
    pub harness: &'static str,
    pub store_exists: bool,
    pub session_count: i64,
    pub project_count: i64,
    pub objects: Vec<SchemaObject>,
}

/// The GUI-shaped SQL result: the shared envelope fields around one
/// bounded read-only query.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlRunPayload {
    pub harness: &'static str,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<serde_json::Value>>,
    pub row_count: usize,
    pub truncated: bool,
    pub limit: usize,
    pub elapsed_ms: u64,
}

/// Validate the SQL panel's request: a non-empty
/// query and a limit inside 1..=MAX, with the shared messages. Pure, so
/// the refusals pin without Tauri.
fn validate_sql_run(query: Option<&str>, limit: Option<usize>) -> Result<(String, usize), String> {
    let trimmed = query.unwrap_or_default().trim();
    if trimmed.is_empty() {
        return Err(format_gui_error("run query", "SQL query must not be empty"));
    }
    let limit = limit.unwrap_or(DEFAULT_SQL_LIMIT);
    if limit == 0 || limit > MAX_SQL_LIMIT {
        return Err(format_gui_error(
            "run query",
            format!("limit must be between 1 and {MAX_SQL_LIMIT}"),
        ));
    }
    Ok((trimmed.to_string(), limit))
}

/// Scrub a SQL failure before it reaches the window:
/// home and store paths become placenames, so a shared screenshot never
/// carries the local hierarchy. Same inputs as the shared scrubber, so the
/// same message comes out.
fn sanitize_sql_error_for_gui(message: &str, db_path: &Path) -> String {
    crate::redact::redact_paths(message, Some(db_path), home_dir())
}

/// Run one bounded read-only query against the harness store through the
/// shared `Store::query_json_readonly_bounded` chain, so a
/// write fails here exactly as it fails in the CLI. Takes the store mutably —
/// the hook guard owns the exclusive borrow — and never materializes a
/// missing store: without analysis there is nothing to query.
fn execute_sql_query(
    store: &mut Store,
    harness: Harness,
    query: &str,
    limit: usize,
    db_path: &Path,
) -> Result<SqlRunPayload, String> {
    let started = Instant::now();
    match store.query_json_readonly_bounded(query, limit, SQL_QUERY_TIMEOUT) {
        Ok((columns, rows, truncated)) => {
            let elapsed_ms = started.elapsed().as_millis().min(u64::MAX as u128) as u64;
            Ok(SqlRunPayload {
                harness: harness.label(),
                row_count: rows.len(),
                columns,
                rows,
                truncated,
                limit,
                elapsed_ms,
            })
        }
        Err(SqlQueryError::Timeout) => Err(format_gui_error(
            "run query",
            format!(
                "SQL query exceeded {}s timeout",
                SQL_QUERY_TIMEOUT.as_secs()
            ),
        )),
        Err(
            SqlQueryError::ReadOnlyViolation(message) | SqlQueryError::InvalidOrFailed(message),
        ) => Err(format_gui_error(
            "run query",
            sanitize_sql_error_for_gui(&message, db_path),
        )),
    }
}

/// Resolve the harness store for the SQL panel: the same resolution
/// `get_view` runs, factored so both commands share it.
fn resolve_sql_store(
    harness: Option<&str>,
    env: &SessionEnv,
) -> Result<(Harness, PathBuf, Option<Store>), String> {
    let resolved = resolve_cli_with_language(None, None, None, process_locale_language(), env)
        .map_err(|err| format_gui_error("resolve config", err))?;
    let target = harness_from_parts(harness, resolved.harness)?;
    let config_db = config_db_for_harness(target, resolved.harness, resolved.config_db.as_deref());
    let db_path = Session::resolve_frozen_path(&target, None, config_db, env)
        .map_err(|err| format_gui_error("resolve store path", err))?;
    let store = open_store_readonly(&target, &db_path)?;
    Ok((target, db_path, store))
}

/// User tables and views from `sqlite_master` for the SQL panel's schema
/// list. Read-only; an absent store is the clean empty state.
#[tauri::command]
async fn get_sql_schema(harness: Option<String>) -> Result<SqlSchemaPayload, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let roots = env_roots();
        let env = session_env_of(&roots);
        let (target, _db_path, store) = resolve_sql_store(harness.as_deref(), &env)?;
        let (session_count, project_count, objects) = match &store {
            Some(store) => {
                let (sessions, projects) = store
                    .session_stats(TimeRange::ALL)
                    .map_err(|err| format_gui_error("read schema", err))?;
                let objects = store
                    .schema_objects()
                    .map_err(|err| format_gui_error("read schema", err))?;
                (sessions, projects, objects)
            }
            None => (0, 0, Vec::new()),
        };
        Ok(SqlSchemaPayload {
            harness: target.label(),
            store_exists: store.is_some(),
            session_count,
            project_count,
            objects,
        })
    })
    .await
    .map_err(|err| format_gui_error("load schema", err))?
}

/// Execute one bounded read-only SQL query for the SQL panel. Writes are
/// refused by the read-only chain (statement gate, authorizer, `readonly`
/// check) with the shared sanitized wording; the query never runs
/// without a limit or a timeout.
#[tauri::command]
async fn run_sql_query(
    harness: Option<String>,
    query: Option<String>,
    limit: Option<usize>,
) -> Result<SqlRunPayload, String> {
    let (query, limit) = validate_sql_run(query.as_deref(), limit)?;
    tauri::async_runtime::spawn_blocking(move || {
        let roots = env_roots();
        let env = session_env_of(&roots);
        let (target, db_path, store) = resolve_sql_store(harness.as_deref(), &env)?;
        let Some(mut store) = store else {
            return Err(format_gui_error(
                "run query",
                format!("no analyzed store for harness '{}'", target.label()),
            ));
        };
        execute_sql_query(&mut store, target, &query, limit, &db_path)
    })
    .await
    .map_err(|err| format_gui_error("run query", err))?
}

/// One configured profile as the window edits it: the file's own harness,
/// plus the `db` the file names (read-only here — the GUI edits harnesses,
/// mirroring the CLI `--set profile.<name>=<harness>` vocabulary).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigProfilePayload {
    pub harness: Option<String>,
    pub db: Option<String>,
}

/// The GUI-shaped counterpart of the shared `ConfigResponse`: the file's
/// own values plus the resolved effective defaults, in the window's
/// camelCase vocabulary.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigPayload {
    pub exists: bool,
    pub path: Option<String>,
    pub default_harness: Option<String>,
    pub language: Option<String>,
    pub profiles: BTreeMap<String, ConfigProfilePayload>,
    pub resolved_default_harness: &'static str,
    pub resolved_language: &'static str,
    pub language_source: &'static str,
}

/// Pure mapping of the shared read into the window's payload — the same
/// field vocabulary the CLI `--format json` and the retired web endpoint
/// serve, so the window and the CLI agree on every field.
fn config_payload(data: &saniwalens::cli::config::ConfigResponse) -> ConfigPayload {
    ConfigPayload {
        exists: data.exists,
        path: data.path.clone(),
        default_harness: data.default_harness.clone(),
        language: data.language.clone(),
        profiles: data
            .profiles
            .iter()
            .map(|(name, profile)| {
                (
                    name.clone(),
                    ConfigProfilePayload {
                        harness: profile.harness.clone(),
                        db: profile.db.clone(),
                    },
                )
            })
            .collect(),
        resolved_default_harness: data.resolved_default_harness,
        resolved_language: data.resolved_language,
        language_source: data.language_source,
    }
}

/// Read the live `config.toml` and resolve the effective defaults through
/// the shared loader — the same `read_config_data` the CLI serves. Pure
/// over the caller's env so tests pin it hermetically.
fn read_config_payload(env: &SessionEnv) -> Result<ConfigPayload, String> {
    let data = saniwalens::cli::config::read_config_data(env)
        .map_err(|err| format_gui_error("load config", err))?;
    Ok(config_payload(&data))
}

/// Translate the discrete `save_config` IPC args into the shared update: the
/// same values-before-location order the CLI runs (validate first, locate
/// the file only when something is touched). Absent and blank args alike
/// leave the file alone — the `non_empty_param` rule the window vocabulary
/// applies, with surrounding whitespace trimmed — so an untouched field can
/// never refuse nor write.
fn build_config_update(
    default_harness: Option<&str>,
    language: Option<&str>,
    profiles: Option<BTreeMap<String, String>>,
) -> Result<saniwalens::adapter::config_file::ConfigUpdate, String> {
    let clean = |value: Option<&str>| {
        let trimmed = value.unwrap_or_default().trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    };
    let update = saniwalens::adapter::config_file::ConfigUpdate {
        default_harness: clean(default_harness),
        language: clean(language),
        profiles,
    };
    saniwalens::adapter::config_file::validate_config_update(&update)
        .map_err(|err| format_gui_error("save config", err))?;
    Ok(update)
}

/// Validate, persist, and re-read through the shared save path — the same
/// `apply_config_update` the CLI runs, so validation wording and the
/// line-preserving upsert can never drift between the surfaces. `frozen`
/// refuses first (mirroring the retired web endpoint's 409 and the apply
/// IPC's frozen outcome): mutations are disabled.
fn save_config_data(
    env: &SessionEnv,
    frozen: bool,
    default_harness: Option<&str>,
    language: Option<&str>,
    profiles: Option<BTreeMap<String, String>>,
) -> Result<ConfigPayload, String> {
    if frozen {
        return Err(format_gui_error(
            "save config",
            "mutations are disabled (frozen mode): refusing to save",
        ));
    }
    let update = build_config_update(default_harness, language, profiles)?;
    let touched =
        update.default_harness.is_some() || update.language.is_some() || update.profiles.is_some();
    if touched {
        let path = saniwalens::session_env::config_file_path(env.config_home, env.home)
            .ok_or_else(|| {
                format_gui_error(
                    "save config",
                    "no config file location (no XDG_CONFIG_HOME or HOME)",
                )
            })?;
        saniwalens::adapter::config_file::apply_config_update(&path, &update)
            .map_err(|err| format_gui_error("save config", err))?;
    }
    read_config_payload(env)
}

/// The current `config.toml` content plus the resolved effective defaults:
/// the shared read, assembled on the blocking pool. Read-only: allowed
/// under `--frozen`, exactly like the retired web endpoint this replaces.
#[tauri::command]
async fn get_config() -> Result<ConfigPayload, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let roots = env_roots();
        let env = session_env_of(&roots);
        read_config_payload(&env)
    })
    .await
    .map_err(|err| format_gui_error("load config", err))?
}

/// Validate and persist `config.toml` edits through the shared save path.
/// Every value is validated before anything is written; the write itself is
/// the byte-preserving line upsert, so existing comments and unknown keys
/// survive the round trip.
#[tauri::command]
async fn save_config(
    state: tauri::State<'_, Arc<GuiState>>,
    default_harness: Option<String>,
    language: Option<String>,
    profiles: Option<BTreeMap<String, String>>,
) -> Result<ConfigPayload, String> {
    let gui = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let roots = env_roots();
        let env = session_env_of(&roots);
        let frozen = gui.frozen.load(Ordering::Relaxed);
        save_config_data(
            &env,
            frozen,
            default_harness.as_deref(),
            language.as_deref(),
            profiles,
        )
    })
    .await
    .map_err(|err| format_gui_error("save config", err))?
}

/// The GUI-shaped counterpart of the redacted bundle `saniwalens export`
/// writes: the harness that was read, the destination file, and its byte
/// length for the result notice.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportBundlePayload {
    pub harness: &'static str,
    pub path: String,
    pub bytes: u64,
}

/// Validate the `save_export_bundle` destination: a trimmed non-empty path.
/// The window picks it through the native save dialog (cancel resolves to
/// null and never reaches the IPC), so an empty arg is a bug, not a
/// default — fail loudly instead of writing somewhere surprising.
fn validate_export_dest(path: Option<&str>) -> Result<String, String> {
    let trimmed = path.unwrap_or_default().trim();
    if trimmed.is_empty() {
        return Err(format_gui_error("save export", "path is empty"));
    }
    Ok(trimmed.to_string())
}

/// Assemble the PBI-11 redacted bundle over the harness store and write it
/// to the window-chosen destination as the same pretty JSON the CLI prints
/// (`emit_json`). Read-only throughout: the store opens read-only and a
/// missing store refuses instead of materializing — without analysis there
/// is nothing to share.
fn save_export_bundle_data(
    env: &SessionEnv,
    harness: Option<&str>,
    dest: Option<&str>,
) -> Result<ExportBundlePayload, String> {
    let dest = validate_export_dest(dest)?;
    let (target, db_path, store) = resolve_sql_store(harness, env)?;
    let Some(store) = store else {
        return Err(format_gui_error(
            "save export",
            format!("no analyzed store for harness '{}'", target.label()),
        ));
    };
    // The store is already open (read-only) and harness-guarded by the
    // shared resolution above; wrap it in the `Session` the CLI builder
    // reads so the bundle value is literally the CLI's, never a
    // reimplementation.
    let sess = Session {
        harness: target,
        db_path: db_path.clone(),
        store,
        language: AdvisorLanguage::default(),
        language_source: saniwalens::session_env::LanguageSource::Default,
    };
    let bundle = saniwalens::cli::export::build_export_bundle(&sess, &target, env)
        .map_err(|err| format_gui_error("save export", err))?;
    let text = serde_json::to_string_pretty(&bundle)
        .map_err(|err| format_gui_error("save export", err))?;
    std::fs::write(&dest, &text).map_err(|err| format_gui_error("save export", err))?;
    Ok(ExportBundlePayload {
        harness: target.label(),
        path: dest,
        bytes: text.len() as u64,
    })
}

/// Write the redacted shareable bundle to the window-chosen file: the same
/// value `saniwalens export --format json` prints, through the same builder.
#[tauri::command]
async fn save_export_bundle(
    harness: Option<String>,
    path: Option<String>,
) -> Result<ExportBundlePayload, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let roots = env_roots();
        let env = session_env_of(&roots);
        save_export_bundle_data(&env, harness.as_deref(), path.as_deref())
    })
    .await
    .map_err(|err| format_gui_error("save export", err))?
}

/// The per-OS reveal command: `open -R` on macOS, `explorer /select,` on
/// Windows, nothing elsewhere (cfg'd, per the backend contract).
fn reveal_argv(path: &str) -> Option<(&'static str, Vec<String>)> {
    #[cfg(target_os = "macos")]
    {
        Some(("open", vec!["-R".to_string(), path.to_string()]))
    }
    #[cfg(target_os = "windows")]
    {
        Some(("explorer", vec![format!("/select,{path}")]))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = path;
        None
    }
}

/// Validate and name the reveal command — pure, so the platform branches
/// are testable without spawning anything.
fn reveal_target(path: &str) -> Result<(&'static str, Vec<String>), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(format_gui_error("reveal store", "path is empty"));
    }
    reveal_argv(trimmed)
        .ok_or_else(|| format_gui_error("reveal store", "not supported on this platform"))
}

/// Reveal the store file in the platform's file manager.
#[tauri::command]
fn reveal_store(path: String) -> Result<(), String> {
    let (program, args) = reveal_target(&path)?;
    let status = std::process::Command::new(program)
        .args(&args)
        .status()
        .map_err(|err| format_gui_error("reveal store", err))?;
    if !status.success() {
        return Err(format_gui_error(
            "reveal store",
            format!("{program} exited with {status}"),
        ));
    }
    Ok(())
}

// ---- Slice 3b Task A, Subtask S2a: the plan-side pure layer ----
//
// DTOs and pure translations for the plan preview. No IPC yet (S2b), no
// progress (S2c): everything here is a pure function over owned values, so
// the pin tests run without a store, a window, or an advisor.

/// One line of a plan change's diff, in the shared change vocabulary.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizeDiffPayload {
    pub kind: &'static str,
    pub text: String,
}

/// One auto-applicable plan change, in the shared change shape.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizeChangePayload {
    pub path: String,
    pub expected_sha256: String,
    pub before_text: String,
    pub after_text: String,
    pub diff: Vec<OptimizeDiffPayload>,
}

/// One quarantined plan item, in the shared proposal shape.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizeProposalPayload {
    pub path: Option<String>,
    pub reason: String,
    pub line: usize,
}

/// The plan preview: the saved plan's path plus the strict parse split into
/// applicable changes and proposal-only items.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizePlanPayload {
    pub plan_path: String,
    pub applicable: Vec<OptimizeChangePayload>,
    pub proposal_only: Vec<OptimizeProposalPayload>,
}

/// Pure mapping of the strict parse into the preview payload — the same
/// field vocabulary the CLI briefing serves, so the window
/// and the CLI agree on every field.
fn optimize_plan_payload(plan_path: &Path, parsed: &ParsedPlan) -> OptimizePlanPayload {
    OptimizePlanPayload {
        plan_path: plan_path.display().to_string(),
        applicable: parsed
            .applicable
            .iter()
            .map(|change| OptimizeChangePayload {
                path: change.path.display().to_string(),
                expected_sha256: change.expected_sha256.clone(),
                before_text: change.before_text.clone(),
                after_text: change.after_text.clone(),
                diff: saniwalens::core::optimize_apply::diff_lines(
                    &change.before_text,
                    &change.after_text,
                )
                .into_iter()
                .map(|line| OptimizeDiffPayload {
                    kind: match line.kind {
                        DiffKind::Same => "same",
                        DiffKind::Add => "add",
                        DiffKind::Del => "del",
                    },
                    text: line.text,
                })
                .collect(),
            })
            .collect(),
        proposal_only: parsed
            .proposal_only
            .iter()
            .map(|item| OptimizeProposalPayload {
                path: item.path.as_ref().map(|path| path.display().to_string()),
                reason: item.reason.clone(),
                line: item.line,
            })
            .collect(),
    }
}

/// Validate GUI-supplied directives against the shared [`core::optimize`]
/// limits: at most
/// [`DIRECTIVES_MAX_COUNT`] notes, each at most [`DIRECTIVE_MAX_CHARS`]
/// characters. Blanks vanish (the shared rule); over-count and over-long
/// notes fail loudly with the true limit named.
fn validate_directives_gui(raw: &[String]) -> Result<Vec<String>, String> {
    if raw.len() > DIRECTIVES_MAX_COUNT {
        return Err(format_gui_error(
            "optimize plan",
            format!(
                "at most {DIRECTIVES_MAX_COUNT} directives are accepted (got {})",
                raw.len()
            ),
        ));
    }
    let mut directives = Vec::new();
    for item in raw {
        let Some(clean) = collapse_directive(item) else {
            continue;
        };
        if clean.chars().count() > DIRECTIVE_MAX_CHARS {
            return Err(format_gui_error(
                "optimize plan",
                format!(
                    "each directive must be at most {DIRECTIVE_MAX_CHARS} characters (got {})",
                    clean.chars().count()
                ),
            ));
        }
        directives.push(clean);
    }
    Ok(directives)
}

// Mirror of src/cli/handoff.rs:require_headless (canonical until Phase 17 moves it to lib).
/// Refuse interactive harnesses at the optimize IPC entries — a plan run
/// hands a headless run's text to an apply, and an already-interactive
/// session has no headless output to hand off. An exhaustive match with no
/// wildcard: a future third run mode fails to compile here instead of
/// slipping through at runtime.
fn headless_harness_labels_gui() -> String {
    Harness::ALL
        .iter()
        .filter(|harness| harness.launch_command().2 == RunMode::Headless)
        .map(|harness| harness.label())
        .collect::<Vec<_>>()
        .join(", ")
}

// Mirror of src/cli/handoff.rs:require_headless (canonical until Phase 17 moves it to lib).
fn require_headless_gui(harness: &Harness) -> Result<(), String> {
    match harness.launch_command().2 {
        RunMode::Headless => Ok(()),
        RunMode::Interactive => Err(format_gui_error(
            "optimize",
            format!(
                "`optimize` needs a headless harness ({}): the {} session is already \
                 interactive and applies its own plan",
                headless_harness_labels_gui(),
                harness.display_name(),
            ),
        )),
    }
}

/// The `run_optimize_plan` result: the IPC surface always answers, so a
/// failure is a `false` outcome carrying the [`format_gui_error`] wording,
/// not a rejected command.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizePlanOutcome {
    pub ok: bool,
    pub already_running: bool,
    pub harness: &'static str,
    pub plan: Option<OptimizePlanPayload>,
    pub error: Option<String>,
}

/// The busy outcome when the optimize slot is already held.
fn plan_outcome_busy(harness: Harness) -> OptimizePlanOutcome {
    OptimizePlanOutcome {
        ok: false,
        already_running: true,
        harness: harness.label(),
        plan: None,
        error: Some("an optimize run is already running".to_string()),
    }
}

// ---- Slice 3b Task A, Subtask S2c: the optimize progress vocabulary ----
//
// The optimize runs report on the shared `saniwalens://progress` event — no
// new event type, no new `Stage` variant: one stage name per mutation kind
// (`optimize-plan` for a plan run, `optimize-apply` for an apply), with the
// counts riding the existing `done` / `total` / `message` contract. The
// window tells a plan run from an analyze (or an apply) by the stage string
// alone, exactly as it already does for `prepare` / `read` / `done`.

/// The plan run's stage on the shared progress event.
pub const OPTIMIZE_PLAN_STAGE: &str = "optimize-plan";

/// The apply run's stage on the shared progress event (wired in S3).
pub const OPTIMIZE_APPLY_STAGE: &str = "optimize-apply";

/// The rollback run's stage on the shared progress event (wired in PBI 16):
/// one stage name per mutation kind, so the window tells a restore apart
/// from a plan run or an apply by the stage string alone.
pub const OPTIMIZE_ROLLBACK_STAGE: &str = "optimize-rollback";

/// Drop any message from a progress report before it reaches the window: the
/// optimize path's contract is counts-only. Structural — there is no channel
/// for a body, so file contents and tokens cannot ride the event even if a
/// pipeline report ever attached one.
fn strip_progress_detail(update: ProgressUpdate) -> ProgressUpdate {
    ProgressUpdate {
        detail: None,
        ..update
    }
}

/// The counts-only sink for the optimize runs: every report becomes the
/// run's own stage frame with a running count, through
/// [`strip_progress_detail`]. `Cell` because [`ProgressSink::report`] takes
/// `&self` and the blocking task owns the sink alone.
struct CountsOnlyProgress {
    app: tauri::AppHandle,
    stage: &'static str,
    seen: Cell<usize>,
}

impl ProgressSink for CountsOnlyProgress {
    fn report(&self, update: ProgressUpdate) {
        let base = strip_progress_detail(update);
        let seen = self.seen.get() + 1;
        self.seen.set(seen);
        let _ = self.app.emit(
            PROGRESS_EVENT,
            ProgressEvent {
                stage: self.stage,
                done: Some(seen),
                total: base.total,
                message: None,
            },
        );
    }
}

/// Run one optimize plan for the requested (or resolved default) harness on
/// the blocking pool: refresh the store, then run the headless pipeline
/// through the CLI's GUI seam. Interactive harnesses are refused before
/// anything runs. Progress reuses the shared `saniwalens://progress` event:
/// `optimize-plan` stage frames with running counts (never bodies) while the
/// seam reports, plus the terminal `done` / `failed` frame every run ends
/// with.
#[tauri::command]
async fn run_optimize_plan(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<GuiState>>,
    harness: Option<String>,
    scope: Option<String>,
    directives: Option<Vec<String>>,
    timeout: Option<String>,
) -> Result<OptimizePlanOutcome, String> {
    let gui = state.inner().clone();
    let emitter = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let roots = env_roots();
        let env = session_env_of(&roots);
        let resolved = resolve_cli_with_language(None, None, None, process_locale_language(), &env)
            .map_err(|err| format_gui_error("resolve config", err))?;
        let target = harness_from_parts(harness.as_deref(), resolved.harness)?;
        require_headless_gui(&target)?;
        let filter = scope_from_parts(scope.as_deref())?;
        let directives = validate_directives_gui(directives.as_deref().unwrap_or(&[]))?;
        // Absent/empty means the shared default (15m); "0" disables the
        // deadline; anything else parses through the CLI's --timeout
        // vocabulary, so the window cannot invent a different one.
        let timeout = saniwalens::cli::handoff::resolve_optimize_timeout(timeout.as_deref())
            .map_err(|err| format_gui_error("parse timeout", err))?;
        let config_db =
            config_db_for_harness(target, resolved.harness, resolved.config_db.as_deref());
        let db_path = Session::resolve_frozen_path(&target, None, config_db, &env)
            .map_err(|err| format_gui_error("resolve store path", err))?;
        let Some(slot) = gui.optimize_running.try_slot() else {
            return Ok(plan_outcome_busy(target));
        };
        let emitter = EmitProgress {
            app: emitter.clone(),
        };
        // Frozen skips the refresh and reads the store as-is (the CLI
        // `--frozen` rule); otherwise the plan builds on a just-refreshed
        // store, through the same guard-then-analyze entry the `run_analyze`
        // command uses. The seam below only ever reads.
        let frozen = gui.frozen.load(Ordering::Relaxed);
        let outcome = match if frozen {
            Ok(())
        } else {
            let projects = projects_dir_best_effort(&db_path);
            run_analyze_with_progress(&target, projects, &db_path, &emitter).map(|_| ())
        } {
            Err(err) => OptimizePlanOutcome {
                ok: false,
                already_running: false,
                harness: target.label(),
                plan: None,
                error: Some(format_gui_error("run optimize plan", err)),
            },
            Ok(_) => {
                let plans =
                    match saniwalens::cli::plans_dir(env.state_home, env.home.map(Path::new)) {
                        Ok(plans) => plans,
                        Err(err) => {
                            return Ok(OptimizePlanOutcome {
                                ok: false,
                                already_running: false,
                                harness: target.label(),
                                plan: None,
                                error: Some(format_gui_error("resolve plans dir", err)),
                            });
                        }
                    };
                let inputs = saniwalens::cli::GuiHeadlessPlanInputs {
                    harness: target,
                    scope: filter,
                    language: resolved.language,
                    directives,
                    db_path: db_path.clone(),
                    plans_dir: plans,
                };
                // Counts-only: the window sees `optimize-plan` frames with
                // running counts, never the pipeline's messages.
                let progress = CountsOnlyProgress {
                    app: emitter.app.clone(),
                    stage: OPTIMIZE_PLAN_STAGE,
                    seen: Cell::new(0),
                };
                match saniwalens::cli::handoff::run_gui_headless_plan_with_timeout(
                    &inputs, timeout, &progress,
                ) {
                    Ok(output) => OptimizePlanOutcome {
                        ok: true,
                        already_running: false,
                        harness: target.label(),
                        plan: Some(optimize_plan_payload(&output.plan_path, &output.parsed)),
                        error: None,
                    },
                    Err(err) => OptimizePlanOutcome {
                        ok: false,
                        already_running: false,
                        harness: target.label(),
                        plan: None,
                        error: Some(format_gui_error("run optimize plan", err)),
                    },
                }
            }
        };
        drop(slot);
        let terminal = if outcome.ok { "done" } else { "failed" };
        let _ = emitter
            .app
            .emit(PROGRESS_EVENT, ProgressEvent::terminal(terminal));
        Ok(outcome)
    })
    .await
    .map_err(|err| format_gui_error("run optimize plan", err))?
}

// ---- Slice 3b Task A, Subtask S3a: the apply side ----
//
// Pure translations plus the `apply_optimize` IPC. The transaction itself
// runs library-side (`optimize_transact::{dry_run_apply, apply_selected}`,
// already public); the GUI only translates inputs, folds the dialog verdict,
// and assembles the write boundary from already-owned values.

// Pure assembly of the apply's write boundary from already-owned values —
// the same rule as the CLI's: the harness's global root plus
// the adopted project roots, failing when nothing resolves (editing
// against an empty boundary would deny every path one by one instead of
// saying the roots are missing).
fn allow_roots_gui(
    harness: Harness,
    claude_config_dir: Option<PathBuf>,
    config_home: Option<&Path>,
    home: Option<&Path>,
    project_roots: Vec<PathBuf>,
) -> Result<AllowRoots, String> {
    let global = saniwalens::cli::optimize_transact::global_root_for(
        harness,
        claude_config_dir,
        config_home,
        home,
    );
    let mut projects = saniwalens::cli::optimize_transact::adopt_project_roots(project_roots);
    projects.sort();
    projects.dedup();
    if global.is_none() && projects.is_empty() {
        return Err(format_gui_error(
            "resolve config roots",
            format!("no config roots resolve for harness '{}'", harness.label()),
        ));
    }
    Ok(AllowRoots {
        global: global.into_iter().collect(),
        projects,
    })
}

/// The production boundary gather: the explicit Claude dir from the process
/// (never read in unit tests, which call
/// [`allow_roots_gui`] directly) plus the analyzed store's project roots.
fn allow_roots_live(
    harness: Harness,
    store: &Store,
    env: &SessionEnv,
) -> Result<AllowRoots, String> {
    let claude_dir = std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let projects: Vec<PathBuf> = store
        .session_roots()
        .map_err(|err| format_gui_error("read store roots", err))?
        .into_iter()
        .map(|(root, _project)| PathBuf::from(root))
        .collect();
    allow_roots_gui(
        harness,
        claude_dir,
        env.config_home,
        env.home.map(Path::new),
        projects,
    )
}

/// One IPC apply item: the preview-time hash plus the new bytes as text, or
/// `None` to delete the file.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizeApplyItem {
    pub path: String,
    pub expected_sha256: String,
    #[serde(default)]
    pub new_body: Option<String>,
}

/// Pure translation of the IPC items into the transaction's writes: every
/// path must be absolute (the shared transaction's rule), and at least one item is
/// required. `None` bodies stay `None` — a deletion, never an empty write.
fn build_pending_writes(items: &[OptimizeApplyItem]) -> Result<Vec<PendingWrite>, String> {
    if items.is_empty() {
        return Err(format_gui_error(
            "apply optimize",
            "expected at least one item to apply",
        ));
    }
    items
        .iter()
        .map(|item| {
            let path = PathBuf::from(&item.path);
            if !path.is_absolute() {
                return Err(format_gui_error(
                    "apply optimize",
                    format!("every item path must be absolute: '{}'", item.path),
                ));
            }
            Ok(PendingWrite {
                path,
                expected_sha256: item.expected_sha256.clone(),
                new_body: item.new_body.as_ref().map(|text| text.as_bytes().to_vec()),
            })
        })
        .collect()
}

/// The frontend dialog's verdict, folded without touching the filesystem:
/// `Proceed` carries the validated writes, `Aborted` keeps the plan file and
/// changes nothing. Pure over the dialog result — Task B's dialog only
/// supplies the `confirmed` bit.
#[derive(Debug)]
pub enum ApplyDecision {
    Proceed { items: Vec<PendingWrite> },
    Aborted,
}

fn decide_apply_confirmation(confirmed: bool, items: Vec<PendingWrite>) -> ApplyDecision {
    if confirmed {
        ApplyDecision::Proceed { items }
    } else {
        ApplyDecision::Aborted
    }
}

/// The `apply_optimize` result: the same always-answer shape — a refusal or
/// a failed write is a `false` outcome, not a rejected command.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizeApplyOutcome {
    pub ok: bool,
    pub already_running: bool,
    pub harness: &'static str,
    pub dry_run: bool,
    pub applied: Vec<String>,
    pub generation: String,
    pub error: Option<String>,
}

/// The busy outcome when the optimize slot is already held.
fn apply_outcome_busy(harness: Harness, dry_run: bool) -> OptimizeApplyOutcome {
    OptimizeApplyOutcome {
        ok: false,
        already_running: true,
        harness: harness.label(),
        dry_run,
        applied: Vec::new(),
        generation: String::new(),
        error: Some("an optimize run is already running".to_string()),
    }
}

/// The frozen refusal: mutations are disabled, so nothing runs. The shared
/// frozen refusal as an outcome, so the window shows it where the
/// apply button already went inert (Task B reads `MetaPayload.frozen`).
fn apply_outcome_frozen(harness: Harness, dry_run: bool) -> OptimizeApplyOutcome {
    OptimizeApplyOutcome {
        ok: false,
        already_running: false,
        harness: harness.label(),
        dry_run,
        applied: Vec::new(),
        generation: String::new(),
        error: Some(format_gui_error(
            "apply optimize",
            "mutations are disabled (frozen mode): refusing to apply",
        )),
    }
}

/// The cancelled outcome: the dialog said no, so nothing ran and nothing
/// changed — the created plan stays where it is (only an explicit cleanup
/// sweep removes plans).
fn apply_outcome_aborted(harness: Harness, dry_run: bool) -> OptimizeApplyOutcome {
    OptimizeApplyOutcome {
        ok: false,
        already_running: false,
        harness: harness.label(),
        dry_run,
        applied: Vec::new(),
        generation: String::new(),
        error: Some("apply cancelled: the plan is kept and nothing was changed".to_string()),
    }
}

/// Map an apply refusal to the user-facing wording. The typed errors carry
/// paths and hashes only — never file bodies — so the message is safe to
/// show (pinned by `apply_errors_carry_paths_never_bodies`).
fn map_apply_error_gui(err: saniwalens::cli::optimize_transact::ApplyError) -> String {
    format_gui_error("apply optimize", err)
}

/// The one `optimize-apply` frame a finished apply emits on the shared
/// event: the applied count on the existing envelope, never bodies. Pure so
/// the shape is pinned without a window.
fn apply_progress_event(applied: usize) -> ProgressEvent {
    ProgressEvent {
        stage: OPTIMIZE_APPLY_STAGE,
        done: Some(applied),
        total: None,
        message: None,
    }
}

/// Apply (or validate only, with `dry_run`) the selected plan items on the
/// blocking pool, through the shared transaction. `confirmed` is the
/// frontend dialog's verdict (Task B): `false` changes nothing and keeps the
/// plan. Frozen wiring lands in S4; this step never consults it.
#[tauri::command]
async fn apply_optimize(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<GuiState>>,
    harness: Option<String>,
    items: Vec<OptimizeApplyItem>,
    confirmed: bool,
    dry_run: bool,
) -> Result<OptimizeApplyOutcome, String> {
    let gui = state.inner().clone();
    let emitter = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let roots = env_roots();
        let env = session_env_of(&roots);
        let resolved = resolve_cli_with_language(None, None, None, process_locale_language(), &env)
            .map_err(|err| format_gui_error("resolve config", err))?;
        let target = harness_from_parts(harness.as_deref(), resolved.harness)?;
        require_headless_gui(&target)?;
        let pending = build_pending_writes(&items)?;
        // The dialog said no: nothing runs, nothing changes. This folds
        // before the slot — a cancel needs no serialization.
        let ApplyDecision::Proceed { items: pending } =
            decide_apply_confirmation(confirmed, pending)
        else {
            return Ok(apply_outcome_aborted(target, dry_run));
        };
        let config_db =
            config_db_for_harness(target, resolved.harness, resolved.config_db.as_deref());
        let db_path = Session::resolve_frozen_path(&target, None, config_db, &env)
            .map_err(|err| format_gui_error("resolve store path", err))?;
        // Frozen refuses before the slot: nothing runs, nothing changes.
        // The same bit rides into the transaction below (the shared
        // `frozen` argument) as defense in depth.
        let frozen = gui.frozen.load(Ordering::Relaxed);
        if frozen {
            return Ok(apply_outcome_frozen(target, dry_run));
        }
        let Some(slot) = gui.optimize_running.try_slot() else {
            return Ok(apply_outcome_busy(target, dry_run));
        };
        let outcome = (|| -> Result<OptimizeApplyOutcome, String> {
            let store = open_store_readonly(&target, &db_path)?;
            let Some(store) = store else {
                return Ok(OptimizeApplyOutcome {
                    ok: false,
                    already_running: false,
                    harness: target.label(),
                    dry_run,
                    applied: Vec::new(),
                    generation: String::new(),
                    error: Some(format_gui_error(
                        "apply optimize",
                        format!("no analyzed store found for harness '{}'", target.label()),
                    )),
                });
            };
            let allow_roots = allow_roots_live(target, &store, &env)?;
            let backups = saniwalens::cli::backups_dir(env.state_home, env.home.map(Path::new))
                .map_err(|err| format_gui_error("resolve backups dir", err))?;
            if dry_run {
                // Validate-only: the real apply's own refusal ladder, without
                // a generation or a target write.
                saniwalens::cli::optimize_transact::dry_run_apply(&allow_roots, &pending, frozen)
                    .map_err(map_apply_error_gui)?;
                Ok(OptimizeApplyOutcome {
                    ok: true,
                    already_running: false,
                    harness: target.label(),
                    dry_run,
                    applied: pending
                        .iter()
                        .map(|item| item.path.display().to_string())
                        .collect(),
                    generation: String::new(),
                    error: None,
                })
            } else {
                let applied = saniwalens::cli::optimize_transact::apply_selected(
                    &backups,
                    &allow_roots,
                    &pending,
                    frozen,
                )
                .map_err(map_apply_error_gui)?;
                Ok(OptimizeApplyOutcome {
                    ok: true,
                    already_running: false,
                    harness: target.label(),
                    dry_run,
                    applied: applied
                        .applied
                        .iter()
                        .map(|path| path.display().to_string())
                        .collect(),
                    generation: applied.generation.display().to_string(),
                    error: None,
                })
            }
        })();
        drop(slot);
        let outcome = match outcome {
            Ok(outcome) => outcome,
            Err(error) => OptimizeApplyOutcome {
                ok: false,
                already_running: false,
                harness: target.label(),
                dry_run,
                applied: Vec::new(),
                generation: String::new(),
                error: Some(error),
            },
        };
        if outcome.ok {
            let _ = emitter.emit(PROGRESS_EVENT, apply_progress_event(outcome.applied.len()));
        }
        let terminal = if outcome.ok { "done" } else { "failed" };
        let _ = emitter.emit(PROGRESS_EVENT, ProgressEvent::terminal(terminal));
        Ok(outcome)
    })
    .await
    .map_err(|err| format_gui_error("apply optimize", err))?
}

// ---- PBI 16 (gui-guide-edit): the rollback side ----
//
// The PBI-12 CLI `rollback` counterpart in the window: preview (dry run)
// lists the generation's entries, the real restore runs only on confirm,
// and drifted files need the explicit external flag — the CLI
// `--yes`/`--dry-run`/`--confirm-external` vocabulary, one for one. The
// transaction itself is `optimize_transact::rollback_generation` (already
// public); the GUI only translates inputs, folds the dialog verdict, and
// assembles the write boundary from already-owned values — never a second
// spelling of the checks.

/// Pure validation of the `rollback_optimize` generation arg: a trimmed
/// non-empty path. The window always names the generation it previews (the
/// cleanup listing supplies it), so an empty arg is a bug, not a default —
/// fail loudly instead of restoring somewhere surprising. Mirrors the
/// retired endpoint's `invalid_generation` wording.
fn validate_rollback_generation(generation: Option<&str>) -> Result<PathBuf, String> {
    let trimmed = generation.unwrap_or_default().trim();
    if trimmed.is_empty() {
        return Err(format_gui_error(
            "rollback",
            "expected a backup generation directory",
        ));
    }
    Ok(PathBuf::from(trimmed))
}

/// The frontend dialog's verdict, folded without touching the filesystem:
/// `Proceed` carries the generation plus the drift verdict, `Aborted` keeps
/// the generation and changes nothing. Pure over the dialog result — the
/// cleanup panel's dialog only supplies the `confirmed` bit and the drift
/// checkbox.
#[derive(Debug)]
pub enum RollbackDecision {
    Proceed {
        generation: PathBuf,
        confirm_external: bool,
    },
    Aborted,
}

fn decide_rollback_confirmation(
    confirmed: bool,
    generation: PathBuf,
    confirm_external: bool,
) -> RollbackDecision {
    if confirmed {
        RollbackDecision::Proceed {
            generation,
            confirm_external,
        }
    } else {
        RollbackDecision::Aborted
    }
}

/// The `rollback_optimize` result: the same always-answer shape — a refusal
/// or a failed restore is a `false` outcome, not a rejected command.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RollbackOutcome {
    pub ok: bool,
    pub already_running: bool,
    pub harness: &'static str,
    pub dry_run: bool,
    pub restored: Vec<String>,
    pub generation: String,
    pub error: Option<String>,
}

/// The busy outcome when the optimize slot is already held.
fn rollback_outcome_busy(harness: Harness, dry_run: bool) -> RollbackOutcome {
    RollbackOutcome {
        ok: false,
        already_running: true,
        harness: harness.label(),
        dry_run,
        restored: Vec::new(),
        generation: String::new(),
        error: Some("an optimize run is already running".to_string()),
    }
}

/// The frozen refusal: mutations are disabled, so nothing runs. The shared
/// frozen refusal as an outcome, so the window shows it where the
/// restore button already went inert (the cleanup panel reads
/// `MetaPayload.frozen`).
fn rollback_outcome_frozen(harness: Harness, dry_run: bool) -> RollbackOutcome {
    RollbackOutcome {
        ok: false,
        already_running: false,
        harness: harness.label(),
        dry_run,
        restored: Vec::new(),
        generation: String::new(),
        error: Some(format_gui_error(
            "rollback",
            "mutations are disabled (frozen mode): refusing to restore",
        )),
    }
}

/// The cancelled outcome: the dialog said no, so nothing ran and nothing
/// changed — the backup generation stays where it is (only an explicit
/// cleanup sweep removes generations).
fn rollback_outcome_aborted(harness: Harness, dry_run: bool) -> RollbackOutcome {
    RollbackOutcome {
        ok: false,
        already_running: false,
        harness: harness.label(),
        dry_run,
        restored: Vec::new(),
        generation: String::new(),
        error: Some(
            "rollback cancelled: the generation is kept and nothing was changed".to_string(),
        ),
    }
}

/// The entry paths a generation would restore, read through the shared
/// manifest parser — a preview, never a mutation. Mirrors the CLI
/// `rollback` without `--yes`, which lists the same names; only this one
/// name (`manifest.json`, the on-disk format owner's) is mirrored, the parse
/// itself is the shared one.
fn preview_rollback_entries(generation: &Path) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(generation.join("manifest.json")).map_err(|_| {
        format_gui_error(
            "rollback",
            "the backup manifest is missing or invalid; nothing was restored",
        )
    })?;
    let manifest = saniwalens::core::optimize_apply::manifest_from_json(&text).map_err(|_| {
        format_gui_error(
            "rollback",
            "the backup manifest is missing or invalid; nothing was restored",
        )
    })?;
    Ok(manifest
        .entries
        .into_iter()
        .map(|entry| entry.path.display().to_string())
        .collect())
}

/// The one `optimize-rollback` frame a finished restore emits on the shared
/// event: the restored count on the existing envelope, never bodies. Pure so
/// the shape is pinned without a window.
fn rollback_progress_event(restored: usize) -> ProgressEvent {
    ProgressEvent {
        stage: OPTIMIZE_ROLLBACK_STAGE,
        done: Some(restored),
        total: None,
        message: None,
    }
}

/// Preview (with `dry_run`) or restore (on `confirmed`) one backup
/// generation through the shared transaction. Pure over the caller's env
/// so tests pin it hermetically; the command adds the optimize slot and the
/// progress frames. Read-only until the real restore: a missing store
/// refuses instead of materializing, like the apply side.
fn restore_generation_data(
    env: &SessionEnv,
    frozen: bool,
    harness: Option<&str>,
    generation: Option<&str>,
    confirm_external: Option<bool>,
    confirmed: bool,
    dry_run: bool,
) -> Result<RollbackOutcome, String> {
    let generation = validate_rollback_generation(generation)?;
    let resolved = resolve_cli_with_language(None, None, None, process_locale_language(), env)
        .map_err(|err| format_gui_error("resolve config", err))?;
    let target = harness_from_parts(harness, resolved.harness)?;
    // The dialog said no: nothing runs, nothing changes. This folds before
    // the store open — a cancel needs no roots and no boundary.
    let RollbackDecision::Proceed {
        generation,
        confirm_external,
    } = decide_rollback_confirmation(confirmed, generation, confirm_external.unwrap_or(false))
    else {
        return Ok(rollback_outcome_aborted(target, dry_run));
    };
    let config_db = config_db_for_harness(target, resolved.harness, resolved.config_db.as_deref());
    let db_path = Session::resolve_frozen_path(&target, None, config_db, env)
        .map_err(|err| format_gui_error("resolve store path", err))?;
    // Frozen refuses before anything runs: the same bit rides into the
    // transaction below (the shared `frozen` argument) as defense in
    // depth.
    if frozen {
        return Ok(rollback_outcome_frozen(target, dry_run));
    }
    let store = open_store_readonly(&target, &db_path)?;
    let Some(store) = store else {
        return Ok(RollbackOutcome {
            ok: false,
            already_running: false,
            harness: target.label(),
            dry_run,
            restored: Vec::new(),
            generation: String::new(),
            error: Some(format_gui_error(
                "rollback",
                format!("no analyzed store found for harness '{}'", target.label()),
            )),
        });
    };
    let allow_roots = allow_roots_live(target, &store, env)?;
    let backups_root = saniwalens::cli::backups_dir(env.state_home, env.home.map(Path::new))
        .map_err(|err| format_gui_error("resolve backups dir", err))?;
    // Friendlier not-found first, like the CLI and the retired endpoint: a
    // path that is not a directory cannot be a generation, whatever it
    // names. The boundary check runs after, so a crafted outside path still
    // gets `not_allowed` before anything is read.
    if !generation.is_dir() {
        return Err(format_gui_error(
            "rollback",
            "no backup generation at that path",
        ));
    }
    if !saniwalens::cli::is_within(&backups_root, &generation) {
        return Err(format_gui_error("rollback", "not_allowed"));
    }
    if dry_run {
        // Preview-only: the manifest's entries, never a mutation — the CLI
        // `rollback` without `--yes` lists the same names.
        let restored = preview_rollback_entries(&generation)?;
        return Ok(RollbackOutcome {
            ok: true,
            already_running: false,
            harness: target.label(),
            dry_run,
            restored,
            generation: generation.display().to_string(),
            error: None,
        });
    }
    let restored = saniwalens::cli::optimize_transact::rollback_generation(
        &generation,
        &allow_roots,
        confirm_external,
        frozen,
    )
    .map_err(|err| format_gui_error("rollback", err))?;
    Ok(RollbackOutcome {
        ok: true,
        already_running: false,
        harness: target.label(),
        dry_run,
        restored: restored
            .iter()
            .map(|path| path.display().to_string())
            .collect(),
        generation: generation.display().to_string(),
        error: None,
    })
}

/// Restore (or preview only, with `dry_run`) one backup generation on the
/// blocking pool, through the shared transaction. `confirmed` is the
/// frontend dialog's verdict: `false` changes nothing and keeps the
/// generation. The drift checkbox rides `confirm_external`: without it a
/// file changed since the apply refuses instead of being overwritten.
#[tauri::command]
async fn rollback_optimize(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<GuiState>>,
    harness: Option<String>,
    generation: Option<String>,
    confirm_external: Option<bool>,
    confirmed: bool,
    dry_run: bool,
) -> Result<RollbackOutcome, String> {
    let gui = state.inner().clone();
    let emitter = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let roots = env_roots();
        let env = session_env_of(&roots);
        let frozen = gui.frozen.load(Ordering::Relaxed);
        // Resolve the harness for the busy outcome before serializing; the
        // data fn below resolves the same values again (deterministic).
        let target = {
            let resolved =
                resolve_cli_with_language(None, None, None, process_locale_language(), &env)
                    .map_err(|err| format_gui_error("resolve config", err))?;
            harness_from_parts(harness.as_deref(), resolved.harness)?
        };
        let Some(slot) = gui.optimize_running.try_slot() else {
            return Ok(rollback_outcome_busy(target, dry_run));
        };
        let outcome = match restore_generation_data(
            &env,
            frozen,
            harness.as_deref(),
            generation.as_deref(),
            confirm_external,
            confirmed,
            dry_run,
        ) {
            Ok(outcome) => outcome,
            Err(error) => RollbackOutcome {
                ok: false,
                already_running: false,
                harness: target.label(),
                dry_run,
                restored: Vec::new(),
                generation: String::new(),
                error: Some(error),
            },
        };
        drop(slot);
        if outcome.ok {
            let _ = emitter.emit(
                PROGRESS_EVENT,
                rollback_progress_event(outcome.restored.len()),
            );
        }
        let terminal = if outcome.ok { "done" } else { "failed" };
        let _ = emitter.emit(PROGRESS_EVENT, ProgressEvent::terminal(terminal));
        Ok(outcome)
    })
    .await
    .map_err(|err| format_gui_error("rollback", err))?
}

/// One listed cleanup entry: a plan file or one backup generation dir, with
/// the recursive size the CLI listing reports.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupEntryPayload {
    pub path: String,
    pub bytes: u64,
    pub modified: String,
}

/// The `get_cleanup` result: the CLI `--apply` handoff's saved plans and
/// backup generations, newest first — the same entries the CLI `cleanup`
/// listing prints. `skipped` counts entries that could not be read (the
/// listing never fails over one bad entry).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupPayload {
    pub plans: Vec<CleanupEntryPayload>,
    pub backups: Vec<CleanupEntryPayload>,
    pub skipped: usize,
}

/// Pure mapping of one area's collected entries into the payload: newest
/// first (the same order the sweep keeps in), times as RFC 3339.
fn cleanup_entries_payload(entries: Vec<saniwalens::cli::Entry>) -> Vec<CleanupEntryPayload> {
    let mut entries = entries;
    entries.sort_by(|left, right| {
        right
            .modified
            .cmp(&left.modified)
            .then_with(|| left.path.cmp(&right.path))
    });
    entries
        .into_iter()
        .map(|entry| CleanupEntryPayload {
            path: entry.path.display().to_string(),
            bytes: entry.bytes,
            modified: saniwalens::time::format_system_time_utc_rfc3339(entry.modified),
        })
        .collect()
}

/// List the saved plans and backup generations with their sizes. Read-only:
/// no guard, no progress — the same instant read as `get_view`.
#[tauri::command]
async fn get_cleanup() -> Result<CleanupPayload, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let roots = env_roots();
        let env = session_env_of(&roots);
        let home = env.home.map(Path::new);
        let plans_dir = saniwalens::cli::plans_dir(env.state_home, home)
            .map_err(|err| format_gui_error("list cleanup", err))?;
        let backups_dir = saniwalens::cli::backups_dir(env.state_home, home)
            .map_err(|err| format_gui_error("list cleanup", err))?;
        let plans = saniwalens::cli::collect_entries(&plans_dir);
        let backups = saniwalens::cli::collect_entries(&backups_dir);
        Ok(CleanupPayload {
            plans: cleanup_entries_payload(plans.entries),
            backups: cleanup_entries_payload(backups.entries),
            skipped: plans.skipped + backups.skipped,
        })
    })
    .await
    .map_err(|err| format_gui_error("list cleanup", err))?
}

/// The `run_cleanup_keep` result: per-area kept counts plus what the sweep
/// actually removed. Victims that vanished since the listing are ignored,
/// never reported removed.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupSweepOutcome {
    pub ok: bool,
    pub already_running: bool,
    pub keep: usize,
    pub kept_plans: usize,
    pub kept_backups: usize,
    pub removed: Vec<String>,
    pub removed_bytes: u64,
    pub skipped: Vec<String>,
    pub error: Option<String>,
}

/// The busy outcome when the optimize slot is already held.
fn sweep_outcome_busy(keep: usize) -> CleanupSweepOutcome {
    CleanupSweepOutcome {
        ok: false,
        already_running: true,
        keep,
        kept_plans: 0,
        kept_backups: 0,
        removed: Vec::new(),
        removed_bytes: 0,
        skipped: Vec::new(),
        error: Some("an optimize run is already running".to_string()),
    }
}

/// `frozen_mode` refusal as an outcome, mirroring the shared frozen
/// refusal: while frozen, not even
/// the plans/backups sweep runs. The window shows it where the sweep button
/// already went inert.
fn sweep_outcome_frozen(keep: usize) -> CleanupSweepOutcome {
    CleanupSweepOutcome {
        ok: false,
        already_running: false,
        keep,
        kept_plans: 0,
        kept_backups: 0,
        removed: Vec::new(),
        removed_bytes: 0,
        skipped: Vec::new(),
        error: Some(format_gui_error(
            "sweep cleanup",
            "mutations are disabled (frozen mode): refusing to sweep",
        )),
    }
}

/// Sweep both areas down to the newest `keep` entries each: snapshot, then
/// delete — the same intent shape the CLI sweep owns. Takes the optimize
/// slot: the sweep deletes under the same `plans/` and `backups/` an apply
/// writes to.
#[tauri::command]
async fn run_cleanup_keep(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<GuiState>>,
    keep: usize,
) -> Result<CleanupSweepOutcome, String> {
    let gui = state.inner().clone();
    let emitter = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let roots = env_roots();
        let env = session_env_of(&roots);
        let home = env.home.map(Path::new);
        let plans_dir = saniwalens::cli::plans_dir(env.state_home, home)
            .map_err(|err| format_gui_error("sweep cleanup", err))?;
        let backups_dir = saniwalens::cli::backups_dir(env.state_home, home)
            .map_err(|err| format_gui_error("sweep cleanup", err))?;
        // Frozen refuses before the slot: nothing runs, nothing is deleted.
        // Mirrors the shared frozen refusal.
        if gui.frozen.load(Ordering::Relaxed) {
            return Ok(sweep_outcome_frozen(keep));
        }
        let Some(slot) = gui.optimize_running.try_slot() else {
            return Ok(sweep_outcome_busy(keep));
        };
        let outcome = (|| -> Result<CleanupSweepOutcome, String> {
            let plans = saniwalens::cli::collect_entries(&plans_dir);
            let backups = saniwalens::cli::collect_entries(&backups_dir);
            let plans_report = saniwalens::cli::sweep_area(&plans_dir, plans.entries, keep)
                .map_err(|err| format_gui_error("sweep cleanup", err))?;
            let backups_report = saniwalens::cli::sweep_area(&backups_dir, backups.entries, keep)
                .map_err(|err| format_gui_error("sweep cleanup", err))?;
            let removed: Vec<(String, u64)> = plans_report
                .removed
                .iter()
                .chain(backups_report.removed.iter())
                .map(|entry| (entry.path.display().to_string(), entry.bytes))
                .collect();
            Ok(CleanupSweepOutcome {
                ok: true,
                already_running: false,
                keep,
                kept_plans: plans_report.kept,
                kept_backups: backups_report.kept,
                removed_bytes: removed.iter().map(|(_, bytes)| bytes).sum(),
                removed: removed.into_iter().map(|(path, _)| path).collect(),
                skipped: plans_report
                    .skipped
                    .iter()
                    .chain(backups_report.skipped.iter())
                    .map(|path| path.display().to_string())
                    .collect(),
                error: None,
            })
        })();
        drop(slot);
        let outcome = match outcome {
            Ok(outcome) => outcome,
            Err(error) => CleanupSweepOutcome {
                ok: false,
                already_running: false,
                keep,
                kept_plans: 0,
                kept_backups: 0,
                removed: Vec::new(),
                removed_bytes: 0,
                skipped: Vec::new(),
                error: Some(error),
            },
        };
        let terminal = if outcome.ok { "done" } else { "failed" };
        let _ = emitter.emit(PROGRESS_EVENT, ProgressEvent::terminal(terminal));
        Ok(outcome)
    })
    .await
    .map_err(|err| format_gui_error("sweep cleanup", err))?
}

/// Build the Tauri app and run its event loop: the fifteen IPC commands and
/// the shared state holding the analyze and optimize guards — the window
/// logic lives in the frontend.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(GuiState::default()))
        .invoke_handler(tauri::generate_handler![
            get_app_version,
            get_meta,
            run_analyze,
            get_view,
            list_projects,
            get_sql_schema,
            run_sql_query,
            get_config,
            save_config,
            save_export_bundle,
            reveal_store,
            run_optimize_plan,
            apply_optimize,
            rollback_optimize,
            get_cleanup,
            run_cleanup_keep,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;
    use saniwalens::core::progress::Stage;
    use saniwalens::session_env::parse_harness;

    /// A fixed clock inside the calendar, for deterministic window parsing.
    const NOW: i64 = 1_767_225_600;

    /// Task 1's deliverable pinned from the consumer side: every seam the GUI
    /// backend calls is reachable from outside the library crate, with the
    /// same parameter vocabulary the CLI serves.
    #[test]
    fn library_seams_are_reachable_from_outside_the_crate() {
        assert!(!saniwalens::version().is_empty());
        assert_ne!(saniwalens::version(), "0.0.0");

        let params =
            saniwalens::cli::query::parse_query("last=7d&scope=global").expect("query parses");
        let window = saniwalens::cli::query::parse_window_params_at(&params, 1_700_000_000)
            .expect("window parses");
        assert_eq!(window.end, Some(1_700_000_000));
        let scope = saniwalens::cli::query::parse_scope_param(&params).expect("scope parses");
        assert_eq!(scope, saniwalens::core::scope::ScopeFilter::Global);
        assert_eq!(saniwalens::adapter::harness::Harness::ALL.len(), 3);
    }

    #[test]
    fn view_name_parses_the_ten_views_and_rejects_the_rest() {
        for (value, label) in [
            ("doctor", "doctor"),
            ("waste", "waste"),
            ("inventory", "inventory"),
            ("usage", "usage"),
            ("failures", "failures"),
            ("stuck", "stuck"),
            ("trend", "trend"),
            ("models", "models"),
            ("sessions", "sessions"),
            ("prompts", "prompts"),
        ] {
            let view = ViewName::parse(value).expect("known view parses");
            assert_eq!(view.label(), label);
            // The IPC translation accepts the name end to end.
            let parsed = parse_view_params(value, None, None, None, None, None, NOW)
                .expect("known view passes parse_view_params");
            assert_eq!(parsed.view.label(), label);
        }
        // Lowercase-only, exactly the view vocabulary.
        assert!(ViewName::parse("Doctor").is_err());
        let err = ViewName::parse("settings").expect_err("unknown view fails");
        assert!(err.contains("unknown view 'settings'"), "was: {err}");
        assert!(
            err.contains(
                "doctor | waste | inventory | usage | failures | stuck | trend | models | sessions | prompts"
            ),
            "was: {err}"
        );
    }

    #[test]
    fn window_parts_default_to_all_and_bound_a_last_span() {
        let all = window_from_parts(None, None, None, NOW).expect("no args is ALL");
        assert!(all.is_all());

        let window = window_from_parts(Some("7d"), None, None, NOW).expect("last parses");
        assert!(!window.is_all());
        assert_eq!(window.end, Some(NOW));

        // `--last` is exclusive of since/until, the library's own rule.
        let err = window_from_parts(Some("7d"), Some("2026-01-01"), None, NOW)
            .expect_err("last + since fails");
        assert!(err.contains("cannot be combined"), "was: {err}");

        let err = window_from_parts(Some("bogus"), None, None, NOW).expect_err("bad span fails");
        assert!(err.starts_with("parse window: "), "was: {err}");
    }

    #[test]
    fn scope_parts_default_to_all_and_pin_the_vocabulary() {
        assert_eq!(
            scope_from_parts(None).expect("absent is All"),
            ScopeFilter::All
        );
        assert_eq!(
            scope_from_parts(Some("")).expect("empty is All"),
            ScopeFilter::All
        );
        assert_eq!(
            scope_from_parts(Some("global")).expect("global parses"),
            ScopeFilter::Global
        );
        let project = scope_from_parts(Some("project:foo")).expect("project scope parses");
        assert!(!project.includes_global());
        let err = scope_from_parts(Some("bogus")).expect_err("unknown scope fails");
        assert!(err.contains("unknown scope 'bogus'"), "was: {err}");
        assert!(
            err.contains("global | project | project:<slug>"),
            "was: {err}"
        );
    }

    #[test]
    fn harness_parts_default_and_reject_with_the_registry_hint() {
        assert_eq!(
            harness_from_parts(None, Harness::Kilocode).expect("absent is the default"),
            Harness::Kilocode
        );
        assert_eq!(
            harness_from_parts(Some(""), Harness::Claude).expect("empty is the default"),
            Harness::Claude
        );
        assert_eq!(
            harness_from_parts(Some("opencode"), Harness::Claude).expect("named harness parses"),
            Harness::Opencode
        );
        let err =
            harness_from_parts(Some("bogus"), Harness::Claude).expect_err("unknown harness fails");
        assert!(err.contains("unknown harness 'bogus'"), "was: {err}");
        assert!(err.contains("claude | opencode | kilocode"), "was: {err}");
    }

    #[test]
    fn parse_view_params_translates_the_whole_request() {
        let parsed = parse_view_params(
            "doctor",
            Some("opencode"),
            Some("global"),
            Some("7d"),
            None,
            None,
            NOW,
        )
        .expect("valid request parses");
        assert_eq!(parsed.view, ViewName::Doctor);
        assert_eq!(parsed.harness.as_deref(), Some("opencode"));
        assert_eq!(parsed.scope, ScopeFilter::Global);
        assert!(!parsed.window.is_all());

        let err = parse_view_params("settings", None, None, None, None, None, NOW)
            .expect_err("unknown view fails");
        assert!(err.contains("unknown view"), "was: {err}");
    }

    #[test]
    fn format_gui_error_joins_context_and_the_error_chain() {
        assert_eq!(
            format_gui_error("open store", "not found"),
            "open store: not found"
        );
        // The library's own error type rides through with its message.
        let err = parse_harness(Some("auto")).expect_err("unknown harness fails");
        let message = format_gui_error("resolve harness", err);
        assert!(
            message.starts_with("resolve harness: unknown --harness 'auto'"),
            "was: {message}"
        );
    }

    #[test]
    fn analyze_guard_admits_one_and_blocks_until_released() {
        let guard = AnalyzeGuard::default();
        assert!(guard.try_begin(), "the first caller wins the slot");
        assert!(!guard.try_begin(), "a second caller is refused");
        guard.end();
        assert!(guard.try_begin(), "release hands the slot back");
    }

    #[test]
    fn analyze_slot_releases_on_unwind_so_a_panic_cannot_strand_it() {
        let guard = AnalyzeGuard::default();
        let panicked = std::panic::catch_unwind(|| {
            let _slot = guard.try_slot().expect("the first caller owns the slot");
            assert!(
                guard.try_slot().is_none(),
                "a second caller is refused while the slot is held"
            );
            // The blocking task dies mid-analyze: the unwind drops `_slot`.
            panic!("analyze exploded");
        });

        assert!(panicked.is_err(), "the panic escapes to the JoinError");
        assert!(
            guard.try_slot().is_some(),
            "the unwind released the slot for the next analyze"
        );
    }

    #[test]
    fn analyze_outcome_maps_success_and_failure() {
        let stats = AnalyzeStats {
            sessions: 5,
            skipped: 1,
            spans_total: 42,
            surface_count: 7,
            denials: 0,
        };
        // The error type is pinned (not inferred) — an unresolved generic
        // error sends the trait solver through objc2's recursive blanket
        // impls and overflows the recursion limit on macOS.
        let outcome = analyze_outcome(
            Harness::Claude,
            Path::new("/tmp/store.db"),
            &Ok::<_, String>(stats),
        );
        assert!(outcome.ok);
        assert!(!outcome.already_running);
        assert_eq!(outcome.harness, "claude");
        assert_eq!(outcome.store_path, "/tmp/store.db");
        assert_eq!(outcome.stats.map(|s| s.sessions), Some(5));
        assert!(outcome.error.is_none());

        let outcome = analyze_outcome(
            Harness::Opencode,
            Path::new("/tmp/store.db"),
            &Err(String::from("boom")),
        );
        assert!(!outcome.ok);
        assert_eq!(outcome.error.as_deref(), Some("run analyze: boom"));
        assert!(outcome.stats.is_none());
        assert_eq!(outcome.harness, "opencode");
    }

    #[test]
    fn analyze_outcome_busy_marks_already_running() {
        let outcome = analyze_outcome_busy(Harness::Claude);
        assert!(!outcome.ok);
        assert!(outcome.already_running);
        assert!(outcome.store_path.is_empty());
        assert!(outcome.error.is_some());
    }

    #[test]
    fn optimize_guard_admits_one_and_blocks_until_released() {
        let guard = OptimizeGuard::default();
        assert!(guard.try_begin(), "the first caller wins the slot");
        assert!(!guard.try_begin(), "a second caller is refused");
        guard.end();
        assert!(guard.try_begin(), "release hands the slot back");
    }

    #[test]
    fn optimize_slot_releases_on_unwind_so_a_panic_cannot_strand_it() {
        let guard = OptimizeGuard::default();
        let panicked = std::panic::catch_unwind(|| {
            let _slot = guard.try_slot().expect("the first caller owns the slot");
            assert!(
                guard.try_slot().is_none(),
                "a second caller is refused while the slot is held"
            );
            // The blocking task dies mid-plan: the unwind drops `_slot`.
            panic!("optimize exploded");
        });

        assert!(panicked.is_err(), "the panic escapes to the JoinError");
        assert!(
            guard.try_slot().is_some(),
            "the unwind released the slot for the next plan or apply"
        );
    }

    #[test]
    fn plan_and_apply_share_the_one_optimize_slot() {
        // plan と apply は同一スロットで直列化する: the two entries below
        // both claim `optimize_running`, so holding the slot here refuses
        // both — pinned at the guard level, before any IPC exists.
        let state = GuiState::default();
        let _slot = state
            .optimize_running
            .try_slot()
            .expect("the first caller owns the optimize slot");
        assert!(
            state.optimize_running.try_slot().is_none(),
            "a plan run and an apply cannot overlap"
        );
    }

    #[test]
    fn progress_event_carries_the_stage_wire_name_and_counts() {
        let event = ProgressEvent::from_update(&ProgressUpdate::stage(Stage::Prepare));
        assert_eq!(event.stage, "prepare");
        assert_eq!(event.done, None);
        assert_eq!(event.total, None);

        let event = ProgressEvent::from_update(&ProgressUpdate::counted(Stage::Read, 3, 9));
        assert_eq!(event.stage, "read");
        assert_eq!(event.done, Some(3));
        assert_eq!(event.total, Some(9));

        // The wire shape the frontend subscribes to.
        let json = serde_json::to_value(&event).expect("event serializes");
        assert_eq!(json["stage"], "read");
        assert_eq!(json["done"], 3);
        assert_eq!(json["total"], 9);
        assert!(json["message"].is_null());

        assert_eq!(ProgressEvent::terminal("done").stage, "done");
        assert_eq!(ProgressEvent::terminal("failed").stage, "failed");
    }

    #[test]
    fn harness_options_list_the_registry_in_canonical_order() {
        let options = harness_options();
        assert_eq!(options.len(), 3);
        assert_eq!(options[0].id, "claude");
        assert_eq!(options[1].id, "opencode");
        assert_eq!(options[2].id, "kilocode");
        for option in &options {
            assert!(!option.display_name.is_empty());
        }
    }

    /// A throwaway root, unique per test process, cleaned by the caller.
    fn temp_root(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("saniwalens-gui-test-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp root");
        dir
    }

    #[test]
    fn meta_payload_resolves_the_defaults_in_a_hermetic_env() {
        let state = temp_root("meta-default-state");
        let config = temp_root("meta-default-config");
        let env = SessionEnv {
            state_home: Some(&state),
            home: None,
            config_home: Some(&config),
        };
        let meta = meta_payload(&env, None, false).expect("meta assembles without any store");
        assert_eq!(meta.harness, "claude");
        assert_eq!(meta.language, "en");
        assert_eq!(meta.available_harnesses.len(), 3);
        // A missing store is the clean empty state, never an error.
        assert!(!meta.store_exists);
        assert!(meta.analyzed_at.is_none());
        assert_eq!(meta.session_count, 0);
        assert_eq!(meta.project_count, 0);
        // The store resolves under the caller's state root, not the live one.
        assert!(
            meta.store_path
                .starts_with(state.display().to_string().as_str()),
            "was: {}",
            meta.store_path
        );
        assert!(meta.store_path.ends_with(".db"), "was: {}", meta.store_path);
        let _ = std::fs::remove_dir_all(&state);
        let _ = std::fs::remove_dir_all(&config);
    }

    #[test]
    fn meta_payload_reads_the_config_files_harness_and_language() {
        let state = temp_root("meta-config-state");
        let config = temp_root("meta-config-config");
        let dir = config.join("saniwalens");
        std::fs::create_dir_all(&dir).expect("create config dir");
        std::fs::write(
            dir.join("config.toml"),
            "default_harness = \"opencode\"\nlanguage = \"ja\"\n",
        )
        .expect("write config file");
        let env = SessionEnv {
            state_home: Some(&state),
            home: None,
            config_home: Some(&config),
        };
        let meta = meta_payload(&env, None, false).expect("meta assembles with a config file");
        assert_eq!(meta.harness, "opencode");
        assert_eq!(meta.language, "ja");
        let _ = std::fs::remove_dir_all(&state);
        let _ = std::fs::remove_dir_all(&config);
    }

    #[test]
    fn empty_view_json_mirrors_the_shared_store_less_arms() {
        // The trend arm needs the comparison pair the shared parser resolves
        // from the same query vocabulary; the default pair is what an
        // arg-less request carries on both sides.
        let pair =
            saniwalens::cli::query::parse_pair_window(&BTreeMap::new(), NOW).expect("pair parses");
        let doctor = empty_view_json(ViewName::Doctor, &ScopeFilter::All, TimeRange::ALL, pair);
        assert_eq!(doctor["projects"], serde_json::json!([]));
        assert!(
            doctor.get("global").is_some(),
            "All includes the global scope"
        );
        assert!(
            doctor.get("window").is_none(),
            "ALL carries no window object"
        );

        let waste = empty_view_json(ViewName::Waste, &ScopeFilter::All, TimeRange::ALL, pair);
        assert_eq!(waste["wedges"], serde_json::json!([]));
        assert_eq!(waste["unknown_load_modes"]["count"], 0);
        assert_eq!(waste["unresolved_rules"], serde_json::json!([]));

        let inventory =
            empty_view_json(ViewName::Inventory, &ScopeFilter::All, TimeRange::ALL, pair);
        assert_eq!(inventory["surfaces"], serde_json::json!([]));

        let usage = empty_view_json(ViewName::Usage, &ScopeFilter::All, TimeRange::ALL, pair);
        assert_eq!(usage["skills"], serde_json::json!([]));
        assert_eq!(usage["agents"], serde_json::json!([]));
        assert_eq!(usage["tokens"]["main_out"], 0);
        assert_eq!(usage["tokens"]["sub_tokens"], 0);

        // The six Slice 2 arms mirror each view's `None` (store-less)
        // response: the same empty payload shape, so the window's tables and
        // the CLI rows agree before any store exists.
        let failures = empty_view_json(ViewName::Failures, &ScopeFilter::All, TimeRange::ALL, pair);
        assert_eq!(failures["total"], 0);
        assert_eq!(failures["failures"], serde_json::json!([]));
        assert_eq!(failures["unknown_labels"]["count"], 0);
        assert_eq!(failures["unknown_labels"]["labels"], serde_json::json!([]));
        assert!(
            failures.get("window").is_none(),
            "ALL carries no window object"
        );

        let stuck = empty_view_json(ViewName::Stuck, &ScopeFilter::All, TimeRange::ALL, pair);
        assert_eq!(stuck["episodes"], serde_json::json!([]));
        assert!(
            stuck.get("window").is_none(),
            "ALL carries no window object"
        );

        // Trend is the odd one out: its payload always names both comparison
        // windows, so the object is present even for an arg-less request.
        let trend = empty_view_json(ViewName::Trend, &ScopeFilter::All, TimeRange::ALL, pair);
        assert_eq!(trend["kinds"], serde_json::json!([]));
        assert_eq!(trend["skills"], serde_json::json!([]));
        assert_eq!(trend["surfaces"], serde_json::json!([]));
        assert_eq!(trend["sessions"]["current"], 0);
        assert_eq!(trend["sessions"]["previous"], 0);
        assert!(
            trend["window"]["current"]["since"].is_string(),
            "was: {trend}"
        );
        assert!(
            trend["window"]["previous"]["since"].is_string(),
            "was: {trend}"
        );

        let models = empty_view_json(ViewName::Models, &ScopeFilter::All, TimeRange::ALL, pair);
        assert_eq!(models["main"], serde_json::json!([]));
        assert_eq!(models["subagents"], serde_json::json!([]));
        assert!(
            models.get("window").is_none(),
            "ALL carries no window object"
        );

        let sessions = empty_view_json(ViewName::Sessions, &ScopeFilter::All, TimeRange::ALL, pair);
        assert_eq!(sessions["sessions"], serde_json::json!([]));
        assert!(
            sessions.get("window").is_none(),
            "ALL carries no window object"
        );

        let prompts = empty_view_json(ViewName::Prompts, &ScopeFilter::All, TimeRange::ALL, pair);
        assert_eq!(prompts["total"], 0);
        assert_eq!(prompts["behaviors"], serde_json::json!([]));
        assert_eq!(prompts["candidates"], serde_json::json!([]));
        assert_eq!(prompts["pruned_prompts"], 0);
        assert!(
            prompts.get("window").is_none(),
            "ALL carries no window object"
        );

        // A bounded window still attaches the object, exactly like the shared
        // `window_meta`: the absence above is the ALL shape, not a missing
        // field.
        let bounded = window_from_parts(Some("7d"), None, None, NOW).expect("last parses");
        let failures = empty_view_json(ViewName::Failures, &ScopeFilter::All, bounded, pair);
        assert!(failures["window"]["since"].is_string(), "was: {failures}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn reveal_target_names_open_dash_r_on_macos() {
        let (program, args) = reveal_target("/tmp/store.db").expect("macOS reveals via open -R");
        assert_eq!(program, "open");
        assert_eq!(args, vec!["-R".to_string(), "/tmp/store.db".to_string()]);
        // Surrounding whitespace is trimmed, not revealed literally.
        let (_, args) = reveal_target("  /tmp/store.db  ").expect("trimmed path reveals");
        assert_eq!(args, vec!["-R".to_string(), "/tmp/store.db".to_string()]);
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    #[test]
    fn reveal_target_reports_unsupported_platforms() {
        assert!(reveal_target("/tmp/store.db").is_err());
    }

    #[test]
    fn reveal_target_rejects_blank_paths_before_touching_the_os() {
        let err = reveal_target("").expect_err("blank path fails");
        assert!(err.contains("path is empty"), "was: {err}");
        let err = reveal_target("   ").expect_err("whitespace path fails");
        assert!(err.contains("path is empty"), "was: {err}");
    }

    // ---- Slice 3a (PBI 2026-12-04-04, Task A): the transcript-root override ----
    //
    // RED: `resolve_analyze_inputs` does not exist yet — this module must
    // fail to compile until the IPC arg extension lands (GREEN).

    #[test]
    fn analyze_inputs_default_to_the_resolved_harness_without_a_root_override() {
        let (harness, root) =
            resolve_analyze_inputs(None, None, Harness::Claude).expect("no args is the default");
        assert_eq!(harness, Harness::Claude);
        assert_eq!(root, None);
    }

    #[test]
    fn analyze_inputs_accept_an_existing_directory_override() {
        let dir = temp_root("projects-override-ok");
        let (harness, root) = resolve_analyze_inputs(
            Some("opencode"),
            Some(dir.to_str().expect("temp dir is utf-8")),
            Harness::Claude,
        )
        .expect("an existing directory passes");
        assert_eq!(harness, Harness::Opencode);
        assert_eq!(root, Some(dir.clone()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn analyze_inputs_reject_missing_file_and_empty_roots_with_pinned_wording() {
        // A missing root must fail loudly: Claude's walker reads a missing
        // dir as zero sessions by design, which would silently wipe the
        // store on a typo'd drop.
        let missing = std::env::temp_dir().join("saniwalens-gui-test-no-such-root-dir");
        let _ = std::fs::remove_dir_all(&missing);
        let err = resolve_analyze_inputs(
            None,
            Some(missing.to_str().expect("temp dir is utf-8")),
            Harness::Claude,
        )
        .expect_err("a missing root fails");
        assert!(err.contains("does not exist"), "was: {err}");
        assert!(err.contains(&missing.display().to_string()), "was: {err}");

        // The picker only ever yields folders: a file is a bug, not a root.
        let dir = temp_root("projects-override-file");
        let file = dir.join("not-a-dir.jsonl");
        std::fs::write(&file, "{}").expect("write a file, not a dir");
        let err = resolve_analyze_inputs(
            None,
            Some(file.to_str().expect("temp dir is utf-8")),
            Harness::Claude,
        )
        .expect_err("a file root fails");
        assert!(err.contains("not a directory"), "was: {err}");

        // Empty/whitespace is a bug too — never a silent fall back to the
        // default (the frontend clears the root by omitting the arg, Task B).
        let err = resolve_analyze_inputs(None, Some(""), Harness::Claude)
            .expect_err("an empty root fails");
        assert!(err.contains("path is empty"), "was: {err}");
        let err = resolve_analyze_inputs(None, Some("   "), Harness::Claude)
            .expect_err("a whitespace root fails");
        assert!(err.contains("path is empty"), "was: {err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- Slice 3b (PBI 2026-12-04-05, Task A, Subtask S2a): plan pure layer ----

    #[test]
    fn require_headless_gui_accepts_only_the_headless_run() {
        // The gate's contract, pinned directly: opencode passes, the
        // interactive harnesses fail. A future third run mode must extend
        // the table — and the exhaustive match forces that at compile time.
        assert!(require_headless_gui(&Harness::Opencode).is_ok());
        for harness in [Harness::Claude, Harness::Kilocode] {
            let err = require_headless_gui(&harness).expect_err("interactive refuses");
            assert!(err.contains("headless"), "was: {err}");
            assert!(
                err.contains("opencode"),
                "the refusal names the allowed headless harness: {err}"
            );
        }
    }

    #[test]
    fn validate_directives_gui_collapses_blanks_and_pins_the_limits() {
        assert!(
            validate_directives_gui(&[])
                .expect("no directives pass")
                .is_empty()
        );
        // Blanks vanish instead of shipping an empty section.
        let cleaned = validate_directives_gui(&[
            "  keep  skills  ".to_string(),
            "   ".to_string(),
            String::new(),
        ])
        .expect("blanks collapse away");
        assert_eq!(cleaned, vec!["keep skills".to_string()]);

        // Over-count fails with the true limit named.
        let many: Vec<String> = (0..=DIRECTIVES_MAX_COUNT)
            .map(|i| format!("note {i}"))
            .collect();
        let err = validate_directives_gui(&many).expect_err("over-count fails");
        assert!(
            err.contains(&DIRECTIVES_MAX_COUNT.to_string()),
            "was: {err}"
        );

        // Over-long fails with the true limit named; exactly at it passes.
        let err = validate_directives_gui(&["x".repeat(DIRECTIVE_MAX_CHARS + 1)])
            .expect_err("over-long fails");
        assert!(err.contains(&DIRECTIVE_MAX_CHARS.to_string()), "was: {err}");
        let exact = "x".repeat(DIRECTIVE_MAX_CHARS);
        assert_eq!(
            validate_directives_gui(std::slice::from_ref(&exact)).expect("at-limit passes"),
            vec![exact]
        );
    }

    #[test]
    fn optimize_plan_payload_maps_applicable_and_proposal_only() {
        // The preview vocabulary matches the shared plan field for
        // field: paths, hashes, before/after texts, line diffs, and the
        // quarantined items with their reasons.
        let text = "### change /tmp/plan-settings.json\nsha-before: 0000000000000000000000000000000000000000000000000000000000000000\n--- before\nold line\n--- after\nnew line\n--- end\n\n### Change /tmp/near-miss.md\n";
        let parsed =
            saniwalens::core::optimize_apply::parse_plan(text).expect("the fixture parses");
        assert_eq!(parsed.applicable.len(), 1);
        assert_eq!(parsed.proposal_only.len(), 1);

        let payload = optimize_plan_payload(Path::new("/tmp/plan.md"), &parsed);
        assert_eq!(payload.plan_path, "/tmp/plan.md");
        let change = &payload.applicable[0];
        assert_eq!(change.path, "/tmp/plan-settings.json");
        assert_eq!(
            change.expected_sha256,
            "0000000000000000000000000000000000000000000000000000000000000000"
        );
        let kinds: Vec<&str> = change.diff.iter().map(|line| line.kind).collect();
        assert!(kinds.contains(&"del"), "the old line reads as a deletion");
        assert!(kinds.contains(&"add"), "the new line reads as an addition");

        // The near-miss header quarantines without a path — never silent.
        let proposal = &payload.proposal_only[0];
        assert!(proposal.path.is_none());
        assert!(!proposal.reason.is_empty());
        assert!(proposal.line > 0);
    }

    #[test]
    fn optimize_plan_payload_serializes_camel_case_for_the_window() {
        // The frontend reads the payload over IPC in camelCase; a field
        // drifting back to snake_case would make the preview render
        // `undefined` (the 2026-12 regression: `plan.proposal_only.length`).
        let text = "### change /tmp/plan-settings.json\nsha-before: 0000000000000000000000000000000000000000000000000000000000000000\n--- before\nold line\n--- after\nnew line\n--- end\n\n### Change /tmp/near-miss.md\n";
        let parsed =
            saniwalens::core::optimize_apply::parse_plan(text).expect("the fixture parses");
        let payload = optimize_plan_payload(Path::new("/tmp/plan.md"), &parsed);
        let value = serde_json::to_value(&payload).expect("payload serializes");
        let obj = value.as_object().expect("payload is an object");
        for key in ["planPath", "applicable", "proposalOnly"] {
            assert!(
                obj.contains_key(key),
                "missing camelCase key {key}: {value}"
            );
        }
        let change = obj["applicable"][0]
            .as_object()
            .expect("change is an object");
        for key in ["expectedSha256", "beforeText", "afterText", "diff"] {
            assert!(
                change.contains_key(key),
                "missing camelCase key {key}: {value}"
            );
        }
    }

    // ---- Slice 3b (PBI 2026-12-04-05, Task A, Subtask S2b): the plan IPC ----

    #[test]
    fn plan_outcome_busy_marks_already_running() {
        let outcome = plan_outcome_busy(Harness::Opencode);
        assert!(!outcome.ok);
        assert!(outcome.already_running);
        assert!(outcome.plan.is_none());
        assert_eq!(outcome.harness, "opencode");
        assert!(outcome.error.is_some());
    }
    #[test]
    fn gui_headless_plan_fails_before_any_spawn_without_a_store() {
        // The seam opens the store before spawning anything: a missing store
        // fails here, so this test never needs an advisor binary.
        use saniwalens::core::progress::NoProgress;
        let missing = std::env::temp_dir().join("saniwalens-gui-test-no-such-store.db");
        let _ = std::fs::remove_file(&missing);
        let inputs = saniwalens::cli::GuiHeadlessPlanInputs {
            harness: Harness::Opencode,
            scope: saniwalens::core::scope::ScopeFilter::All,
            language: saniwalens::core::optimize::AdvisorLanguage::En,
            directives: Vec::new(),
            db_path: missing.clone(),
            plans_dir: std::env::temp_dir().join("saniwalens-gui-test-no-such-plans"),
        };
        let Err(err) = saniwalens::cli::run_gui_headless_plan(&inputs, &NoProgress) else {
            panic!("a missing store fails before any spawn");
        };
        let rendered = format!("{err:#}");
        assert!(rendered.contains("open store"), "was: {rendered}");
        assert!(
            rendered.contains(&missing.display().to_string()),
            "was: {rendered}"
        );
    }

    // ---- Slice 3b (PBI 2026-12-04-05, Task A, Subtask S2c): progress ----

    #[test]
    fn strip_progress_detail_drops_bodies_and_keeps_counts() {
        // The counts-only contract, pinned at the pure core: a report
        // carrying a body leaves the strip without one, counts intact.
        let secret = "SECRET_BODY_9f31-never-on-the-wire";
        let stripped = strip_progress_detail(
            ProgressUpdate::counted(Stage::Advisor, 3, 9).with_detail(secret),
        );
        assert_eq!(stripped.done, Some(3));
        assert_eq!(stripped.total, Some(9));
        assert!(stripped.detail.is_none(), "the body is gone");
    }

    #[test]
    fn optimize_stage_vocabulary_is_distinct_from_analyze_stages() {
        // The window tells runs apart by stage string alone, so the optimize
        // names must collide with neither each other nor any analyze stage.
        assert_ne!(OPTIMIZE_PLAN_STAGE, OPTIMIZE_APPLY_STAGE);
        for stage in Stage::ALL {
            assert_ne!(OPTIMIZE_PLAN_STAGE, stage.wire_name());
            assert_ne!(OPTIMIZE_APPLY_STAGE, stage.wire_name());
        }
    }

    #[test]
    fn progress_event_reuse_carries_counts_without_new_types() {
        // No new event type: the existing envelope carries the optimize
        // frame — stage, counts, and a null message — with no other field
        // a body could hide in.
        let event = ProgressEvent {
            stage: OPTIMIZE_PLAN_STAGE,
            done: Some(2),
            total: None,
            message: None,
        };
        let json = serde_json::to_value(&event).expect("event serializes");
        let frame = json.as_object().expect("the frame is an object");
        assert_eq!(frame.len(), 4, "the envelope gains no field: {frame:?}");
        assert_eq!(frame["stage"], OPTIMIZE_PLAN_STAGE);
        assert_eq!(frame["done"], 2);
        assert_eq!(frame["message"], serde_json::Value::Null);
    }

    // ---- Slice 3b (PBI 2026-12-04-05, Task A, Subtask S3a): apply ----

    /// One IPC apply item over a synthetic target, for the translation tests.
    fn apply_item(path: &Path, hash: &str, body: Option<&str>) -> OptimizeApplyItem {
        OptimizeApplyItem {
            path: path.display().to_string(),
            expected_sha256: hash.to_string(),
            new_body: body.map(str::to_string),
        }
    }

    #[test]
    fn build_pending_writes_rejects_empty_batches_and_relative_paths() {
        let err = build_pending_writes(&[]).expect_err("an empty batch fails");
        assert!(err.contains("at least one"), "was: {err}");

        // The shared transaction's rule, pinned with `.expect`: every path absolute.
        let err = build_pending_writes(&[apply_item(
            Path::new("relative/settings.json"),
            "abc",
            Some("x"),
        )])
        .expect_err("a relative path fails");
        assert!(err.contains("absolute"), "was: {err}");
        assert!(err.contains("relative/settings.json"), "was: {err}");
    }

    #[test]
    fn build_pending_writes_maps_a_delete_and_a_write() {
        let dir = temp_root("pending-map");
        let target = dir.join("settings.json");
        std::fs::write(&target, "before\n").expect("write the fixture");
        let gone = dir.join("gone.md");
        std::fs::write(&gone, "stale\n").expect("write the fixture");

        let pending = build_pending_writes(&[
            apply_item(&target, "hash-target", Some("after\n")),
            apply_item(&gone, "hash-gone", None),
        ])
        .expect("absolute items translate");
        assert_eq!(pending.len(), 2);
        assert_eq!(
            pending[0].new_body.as_deref(),
            Some(b"after\n".as_slice()),
            "a body travels as bytes"
        );
        assert!(
            pending[1].new_body.is_none(),
            "a missing body is a deletion, never an empty write"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn decide_confirmation_approved_carries_the_writes() {
        let dir = temp_root("confirm-approved");
        let target = dir.join("settings.json");
        std::fs::write(&target, "before\n").expect("write the fixture");
        let pending = build_pending_writes(&[apply_item(&target, "hash", Some("after\n"))])
            .expect("items translate");

        let ApplyDecision::Proceed { items } = decide_apply_confirmation(true, pending) else {
            panic!("an approval must proceed");
        };
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].path, target);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn decide_confirmation_cancelled_keeps_the_plan_and_writes_nothing() {
        // BDD "適用の取り止め": cancel changes nothing — the plan file stays
        // and the target is byte-identical. The decision is pure over the
        // dialog result, so the test asserts the filesystem, not a mock.
        let dir = temp_root("confirm-cancelled");
        let plan = dir.join("plan-1.md");
        std::fs::write(&plan, "the saved plan").expect("write the plan");
        let target = dir.join("settings.json");
        std::fs::write(&target, "before\n").expect("write the fixture");
        let pending = build_pending_writes(&[apply_item(&target, "hash", Some("after\n"))])
            .expect("items translate");

        let decision = decide_apply_confirmation(false, pending);
        assert!(
            matches!(decision, ApplyDecision::Aborted),
            "a cancel aborts"
        );
        assert_eq!(
            std::fs::read_to_string(&plan).expect("the plan is kept"),
            "the saved plan"
        );
        assert_eq!(
            std::fs::read_to_string(&target).expect("the target is untouched"),
            "before\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn shared_adopt_roots_keeps_only_live_absolute_dirs() {
        // The shared rule, pinned directly: absolute + existing adopts,
        // everything else drops.
        let live = temp_root("adopt-live");
        let gone = live.join("no-such-dir");
        let adopted = saniwalens::cli::optimize_transact::adopt_project_roots(vec![
            live.clone(),
            PathBuf::from("relative/dir"),
            gone,
        ]);
        assert_eq!(adopted, vec![live.clone()]);
        let _ = std::fs::remove_dir_all(&live);
    }

    #[test]
    fn allow_roots_gui_assembles_global_and_projects_or_refuses_empty() {
        // Empty everywhere refuses instead of denying every path one by one.
        let err = allow_roots_gui(Harness::Opencode, None, None, None, Vec::new())
            .expect_err("no roots fail");
        assert!(err.contains("no config roots resolve"), "was: {err}");

        // A synthetic config home resolves the global root; a live project
        // dir adopts beside it.
        let config = temp_root("allowroots-config");
        let project = temp_root("allowroots-project");
        let roots = allow_roots_gui(
            Harness::Opencode,
            None,
            Some(&config),
            None,
            vec![project.clone(), PathBuf::from("relative/dir")],
        )
        .expect("a config home plus a live project resolve");
        assert_eq!(roots.global.len(), 1);
        assert!(
            roots.global[0].starts_with(&config),
            "the global root lives under the config home: {:?}",
            roots.global[0]
        );
        assert_eq!(roots.projects, vec![project.clone()]);
        let _ = std::fs::remove_dir_all(&config);
        let _ = std::fs::remove_dir_all(&project);
    }

    #[test]
    fn apply_outcomes_mark_busy_cancelled_and_failed_shapes() {
        let busy = apply_outcome_busy(Harness::Claude, false);
        assert!(!busy.ok && busy.already_running && busy.applied.is_empty());

        let aborted = apply_outcome_aborted(Harness::Opencode, true);
        assert!(!aborted.ok && !aborted.already_running && aborted.dry_run);
        assert!(aborted.error.as_deref().is_some_and(|e| e.contains("kept")));
    }

    #[test]
    fn apply_errors_carry_paths_never_bodies() {
        // The refusal wording names the path, never the bytes: bodies must
        // not leak into the IPC error strings the window shows.
        use saniwalens::cli::optimize_transact::ApplyError;
        let body = "SECRET_BODY_9f31-never-in-an-error";
        let path = PathBuf::from("/tmp/saniwalens-gui-test/settings.json");
        for err in [
            ApplyError::NotAllowed(vec![path.clone()]),
            ApplyError::ChangedSincePreview(vec![path.clone()]),
        ] {
            let message = map_apply_error_gui(err);
            assert!(
                message.contains(&path.display().to_string()),
                "was: {message}"
            );
            assert!(!message.contains(body), "was: {message}");
        }
    }

    #[test]
    fn apply_progress_event_carries_the_count_on_the_shared_envelope() {
        let event = apply_progress_event(3);
        assert_eq!(event.stage, OPTIMIZE_APPLY_STAGE);
        assert_eq!(event.done, Some(3));
        assert!(event.total.is_none());
        assert!(event.message.is_none());
        let json = serde_json::to_value(&event).expect("event serializes");
        assert_eq!(json["stage"], OPTIMIZE_APPLY_STAGE);
        assert_eq!(json["message"], serde_json::Value::Null);
    }

    // ---- Slice 3b (PBI 2026-12-04-05, Task A, Subtask S3b): cleanup ----
    #[test]
    fn cleanup_entries_payload_sorts_newest_first_with_rfc3339_times() {
        // The display order matches the sweep's keep order: newest first,
        // ties broken by path — the sweep keeps what the listing shows.
        use std::time::{Duration, SystemTime};
        let older = saniwalens::cli::Entry {
            path: PathBuf::from("/tmp/saniwalens-gui-test/plan-old.md"),
            bytes: 3,
            modified: SystemTime::UNIX_EPOCH + Duration::from_secs(100),
        };
        let newer = saniwalens::cli::Entry {
            path: PathBuf::from("/tmp/saniwalens-gui-test/plan-new.md"),
            bytes: 30,
            modified: SystemTime::UNIX_EPOCH + Duration::from_secs(300),
        };
        let payload = cleanup_entries_payload(vec![older.clone(), newer.clone()]);
        assert_eq!(payload.len(), 2);
        assert_eq!(payload[0].path, newer.path.display().to_string());
        assert_eq!(payload[0].bytes, 30);
        assert!(
            payload[0].modified.starts_with("1970-01-01T"),
            "was: {}",
            payload[0].modified
        );
        assert_eq!(payload[1].path, older.path.display().to_string());
    }

    #[test]
    fn sweep_victim_choice_keeps_the_newest_generations() {
        // The deletion-target choice the sweep IPC runs on, pinned from the
        // GUI side: newest `keep` stay, the rest go.
        use std::time::{Duration, SystemTime};
        let entry = |name: &str, secs: u64| saniwalens::cli::Entry {
            path: PathBuf::from(name),
            bytes: name.len() as u64,
            modified: SystemTime::UNIX_EPOCH + Duration::from_secs(secs),
        };
        let (kept, victims) = saniwalens::cli::select_victims(
            vec![entry("oldest", 1), entry("mid", 2), entry("newest", 3)],
            2,
        );
        assert_eq!(kept.len(), 2);
        assert_eq!(victims.len(), 1);
        assert_eq!(victims[0].path, PathBuf::from("oldest"));
    }

    #[test]
    fn plans_and_backups_share_one_state_home_between_gui_and_cli() {
        // The safety absolute: the GUI resolves the same `plans/` and
        // `backups/` the CLI `--apply` handoff owns. A CLI-side write lands
        // where the GUI-side listing reads it back.
        let state = temp_root("cleanup-share-state");
        let home = temp_root("cleanup-share-home");
        let plans = saniwalens::cli::plans_dir(Some(&state), Some(&home))
            .expect("plans resolve under the synthetic home");
        let backups = saniwalens::cli::backups_dir(Some(&state), Some(&home))
            .expect("backups resolve under the synthetic home");
        assert_eq!(plans.parent(), backups.parent());
        assert_eq!(
            plans.parent().expect("plans has a parent"),
            state.join("saniwalens").as_path()
        );

        std::fs::create_dir_all(&plans).expect("the CLI-side write lands");
        std::fs::write(plans.join("plan-x.md"), "plan text").expect("plan writes");
        let listed = saniwalens::cli::collect_entries(&plans);
        assert_eq!(listed.skipped, 0);
        assert!(
            listed
                .entries
                .iter()
                .any(|entry| entry.path.ends_with("plan-x.md")),
            "the GUI-side listing sees the CLI-side plan"
        );
        let _ = std::fs::remove_dir_all(&state);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn sweep_round_trip_removes_only_past_keep_under_a_synthetic_home() {
        // End to end on synthetic ground: real files list with sizes, and
        // the sweep removes exactly past `keep` (mtime ties break by path,
        // so the count holds either way). Real config is never touched.
        let state = temp_root("cleanup-sweep-state");
        let home = temp_root("cleanup-sweep-home");
        let plans = saniwalens::cli::plans_dir(Some(&state), Some(&home)).expect("plans resolve");
        std::fs::create_dir_all(&plans).expect("the area exists");
        std::fs::write(plans.join("plan-a.md"), "old").expect("first writes");
        std::fs::write(plans.join("plan-b.md"), "new!!").expect("second writes");

        let report = saniwalens::cli::sweep_area(
            &plans,
            saniwalens::cli::collect_entries(&plans).entries,
            1,
        )
        .expect("the sweep runs");
        assert_eq!(report.kept, 1);
        assert_eq!(report.removed.len(), 1);
        assert!(report.skipped.is_empty());
        let survivors: Vec<PathBuf> = std::fs::read_dir(&plans)
            .expect("plans list")
            .map(|entry| entry.expect("entry reads").path())
            .collect();
        assert_eq!(survivors.len(), 1, "exactly the oldest is gone");

        // Room to spare deletes nothing.
        let report = saniwalens::cli::sweep_area(
            &plans,
            saniwalens::cli::collect_entries(&plans).entries,
            5,
        )
        .expect("the second sweep runs");
        assert!(report.removed.is_empty());
        let _ = std::fs::remove_dir_all(&state);
        let _ = std::fs::remove_dir_all(&home);
    }

    // ---- Slice 3b (PBI 2026-12-04-05, Task A, Subtask S4): frozen ----

    #[test]
    fn gui_state_starts_unfrozen() {
        // Default false: the toggle IPC (Task B scope) is the only writer.
        assert!(!GuiState::default().frozen.load(Ordering::Relaxed));
    }

    #[test]
    fn meta_payload_carries_the_frozen_field_through() {
        // The one Slice 3b field: the backend threads the bit untouched, so
        // Task B can disable apply before ever calling it.
        let state = temp_root("meta-frozen-state");
        let config = temp_root("meta-frozen-config");
        let env = SessionEnv {
            state_home: Some(&state),
            home: None,
            config_home: Some(&config),
        };
        assert!(
            meta_payload(&env, None, true)
                .expect("meta assembles frozen")
                .frozen
        );
        assert!(
            !meta_payload(&env, None, false)
                .expect("meta assembles open")
                .frozen
        );
        let _ = std::fs::remove_dir_all(&state);
        let _ = std::fs::remove_dir_all(&config);
    }

    #[test]
    fn apply_outcome_frozen_refuses_mutations() {
        let outcome = apply_outcome_frozen(Harness::Opencode, false);
        assert!(!outcome.ok);
        assert!(!outcome.already_running);
        assert!(outcome.applied.is_empty());
        assert!(outcome.generation.is_empty());
        let error = outcome.error.expect("a frozen refusal names itself");
        assert!(error.contains("frozen"), "was: {error}");
        assert!(error.contains("refusing to apply"), "was: {error}");
    }

    #[test]
    fn sweep_outcome_frozen_refuses_deletes() {
        let outcome = sweep_outcome_frozen(3);
        assert!(!outcome.ok);
        assert!(!outcome.already_running);
        assert!(outcome.removed.is_empty());
        assert_eq!(outcome.removed_bytes, 0);
        let error = outcome.error.expect("a frozen refusal names itself");
        assert!(error.contains("frozen"), "was: {error}");
        assert!(error.contains("refusing to sweep"), "was: {error}");
    }

    #[test]
    fn sql_run_validates_empty_query_and_limit() {
        for query in [None, Some(""), Some("   ")] {
            let error = validate_sql_run(query, None).unwrap_err();
            assert!(
                error.contains("SQL query must not be empty"),
                "was: {error}"
            );
        }
        for limit in [Some(0), Some(MAX_SQL_LIMIT + 1)] {
            let error = validate_sql_run(Some("SELECT 1"), limit).unwrap_err();
            assert!(
                error.contains(&format!("limit must be between 1 and {MAX_SQL_LIMIT}")),
                "was: {error}"
            );
        }
        let (query, limit) = validate_sql_run(Some("  SELECT 1  "), None).unwrap();
        assert_eq!(query, "SELECT 1");
        assert_eq!(limit, DEFAULT_SQL_LIMIT);
    }

    #[test]
    fn sql_error_sanitizer_redacts_home_and_store() {
        let db = std::path::PathBuf::from("/tmp/synth/state/saniwalens.db");
        let scrubbed =
            sanitize_sql_error_for_gui("no such table: x at /tmp/synth/state/saniwalens.db", &db);
        assert!(
            !scrubbed.contains("/tmp/synth"),
            "store path leaks: {scrubbed}"
        );
        assert!(scrubbed.contains("[store]"), "was: {scrubbed}");
    }

    fn sql_test_store(tag: &str) -> (TempStoreGuard, Store) {
        let dir =
            std::env::temp_dir().join(format!("saniwalens-gui-sql-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("store.db");
        let store = Store::open(&path, OpenMode::ReadWrite).unwrap();
        (TempStoreGuard { dir }, store)
    }

    struct TempStoreGuard {
        dir: std::path::PathBuf,
    }

    impl Drop for TempStoreGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn sql_query_runs_reads_and_refuses_writes() {
        let (_guard, mut store) = sql_test_store("read-write");
        let db = std::path::PathBuf::from("/tmp/synth/state/saniwalens.db");
        let payload =
            execute_sql_query(&mut store, Harness::Claude, "SELECT 1 AS one", 200, &db).unwrap();
        assert_eq!(payload.columns, vec!["one".to_string()]);
        assert_eq!(payload.row_count, 1);
        assert!(!payload.truncated);
        let error = execute_sql_query(&mut store, Harness::Claude, "DROP TABLE sessions", 200, &db)
            .unwrap_err();
        // The read-only chain refuses: the authorizer denies the write with
        // its own wording, classified into dictionary copy by the frontend.
        assert!(error.contains("run query"), "was: {error}");
        assert!(
            error.contains("not authorized") || error.contains("read-only"),
            "a write refuses through the read-only chain: {error}"
        );
    }

    // ---- PBI 14 (gui-export): the bundle lands on disk through the PBI-11
    // lib path — RED: `save_export_bundle_data` does not exist yet, so this
    // module must fail to compile until the IPC layer lands (GREEN).

    #[test]
    fn export_bundle_refuses_an_empty_destination_before_touching_the_store() {
        let state = temp_root("export-refused-state");
        let home = temp_root("export-refused-home");
        let home_str = home.display().to_string();
        let env = SessionEnv {
            state_home: Some(&state),
            home: Some(home_str.as_str()),
            config_home: None,
        };
        for dest in [None, Some(""), Some("   ")] {
            let error = save_export_bundle_data(&env, None, dest).expect_err("empty refuses");
            assert!(error.contains("path is empty"), "was: {error}");
            assert!(error.starts_with("save export: "), "was: {error}");
        }
        let _ = std::fs::remove_dir_all(&state);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn export_bundle_without_a_store_fails_instead_of_inventing_rows() {
        let state = temp_root("export-nostore-state");
        let home = temp_root("export-nostore-home");
        let home_str = home.display().to_string();
        let env = SessionEnv {
            state_home: Some(&state),
            home: Some(home_str.as_str()),
            config_home: None,
        };
        let dest = state.join("bundle.json");
        let error = save_export_bundle_data(&env, None, Some(dest.to_str().unwrap()))
            .expect_err("a missing store refuses");
        assert!(
            error.contains("no analyzed store for harness 'claude'"),
            "was: {error}"
        );
        assert!(!dest.exists(), "a refused export creates no file");
        let _ = std::fs::remove_dir_all(&state);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn export_bundle_file_matches_the_cli_bundle_value_exactly() {
        // BDD "CLI と同じ redaction バンドル": the file the GUI writes is
        // the PBI-11 builder's own value (strict equality), so the two
        // surfaces can never drift — the redaction pin lives in
        // `src/cli/export.rs`, this test only pins the shared path.
        use saniwalens::store::IngestBatch;

        let state = temp_root("export-state");
        let home = temp_root("export-home");
        let home_str = home.display().to_string();
        let env = SessionEnv {
            state_home: Some(&state),
            home: Some(home_str.as_str()),
            config_home: None,
        };
        let db_path =
            Session::resolve_frozen_path(&Harness::Claude, None, None, &env).expect("store path");
        std::fs::create_dir_all(db_path.parent().unwrap()).expect("store parent");
        let mut store = Store::open(&db_path, OpenMode::ReadWrite).expect("open store");
        let project_dir = home.join("projects").join("synth-alpha");
        let meta = saniwalens::store::SessionMeta {
            id: "ses_alpha_1".to_string(),
            project: project_dir.display().to_string(),
            slug: "-Users-shared-projects-synth-alpha".to_string(),
            root: project_dir.display().to_string(),
            source_path: "synth".to_string(),
            sub_tokens: 0,
            sub_agent_count: 0,
            start: None,
        };
        store
            .ingest(IngestBatch::new(&meta, &[], &[]))
            .expect("ingest one session");
        drop(store);

        let dest = state.join("saniwalens-claude-bundle.json");
        let payload = save_export_bundle_data(&env, None, Some(dest.to_str().unwrap()))
            .expect("export writes the bundle");
        assert_eq!(payload.harness, "claude");
        assert_eq!(payload.path, dest.display().to_string());

        let text = std::fs::read_to_string(&dest).expect("bundle file reads");
        assert_eq!(payload.bytes, text.len() as u64);
        // The CLI prints the same pretty JSON (`emit_json`); the file is
        // that shape without the trailing newline.
        let reopened = Store::open(&db_path, OpenMode::ReadOnly).expect("reopen store");
        let sess = Session {
            harness: Harness::Claude,
            db_path: db_path.clone(),
            store: reopened,
            language: AdvisorLanguage::default(),
            language_source: saniwalens::session_env::LanguageSource::Default,
        };
        let cli_bundle =
            saniwalens::cli::export::build_export_bundle(&sess, &Harness::Claude, &env)
                .expect("the CLI builder runs");
        assert_eq!(
            text,
            serde_json::to_string_pretty(&cli_bundle).expect("pretty bundle"),
            "the file is the CLI builder's own value"
        );
        let file_value: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        assert_eq!(file_value["meta"]["redacted"], true);
        assert!(
            !text.contains(&home_str),
            "no home hierarchy leaks: {}",
            &text[..text.len().min(200)]
        );
        assert!(
            !text.contains("-Users-shared-projects-synth"),
            "no folded user slug leaks"
        );
        assert!(
            text.contains("synth-alpha"),
            "a share-safe tail survives: {}",
            &text[..text.len().min(200)]
        );
        let _ = std::fs::remove_dir_all(&state);
        let _ = std::fs::remove_dir_all(&home);
    }
    //
    // RED: `build_config_update` does not exist yet — this module must
    // fail to compile until the IPC layer lands (GREEN).

    // ---- PBI 15 (gui-config-edit): config read/write through the PBI-10 lib path ----

    #[test]
    fn config_save_refuses_unknown_harness_with_the_cli_wording() {
        // The CLI renders the same `Display` into stderr; the GUI IPC pins the same text here.
        let err = build_config_update(Some("borg"), None, None).expect_err("borg refuses");
        assert!(
            err.contains("unknown harness 'borg' (claude | opencode | kilocode)"),
            "was: {err}"
        );
        assert!(err.starts_with("save config: "), "was: {err}");
    }

    #[test]
    fn config_save_refuses_bad_language_and_profile_names_with_the_cli_wording() {
        let err = build_config_update(None, Some("fr"), None).expect_err("fr refuses");
        assert!(
            err.contains("unknown language 'fr' (en | ja)"),
            "was: {err}"
        );
        let mut profiles = BTreeMap::new();
        profiles.insert("bad name".to_string(), "claude".to_string());
        let err = build_config_update(None, None, Some(profiles)).expect_err("bad name refuses");
        assert!(
            err.contains("invalid profile name 'bad name'"),
            "was: {err}"
        );
        let mut profiles = BTreeMap::new();
        profiles.insert("work".to_string(), "borg".to_string());
        let err = build_config_update(None, None, Some(profiles)).expect_err("bad harness refuses");
        assert!(
            err.contains("unknown harness 'borg' for profile 'work'"),
            "was: {err}"
        );
    }

    #[test]
    fn config_save_treats_absent_and_empty_ipc_args_alike() {
        // The GUI's `non_empty_param` rule: an untouched field arrives as an
        // empty string and must leave the file alone, never refuse.
        let untouched =
            build_config_update(Some(""), Some("  "), None).expect("empty is untouched");
        assert!(untouched.default_harness.is_none());
        assert!(untouched.language.is_none());
    }

    #[test]
    fn config_payload_maps_the_shared_response_to_camel_case() {
        let dir = temp_root("config-payload");
        let config = dir.join("config");
        std::fs::create_dir_all(config.join("saniwalens")).unwrap();
        std::fs::write(
            config.join("saniwalens").join("config.toml"),
            "default_harness = \"opencode\"\nlanguage = \"ja\"\n",
        )
        .unwrap();
        let env = SessionEnv {
            state_home: Some(&dir),
            home: None,
            config_home: Some(&config),
        };
        let data = saniwalens::cli::config::read_config_data(&env).expect("shared read works");
        let payload = config_payload(&data);
        assert!(payload.exists);
        assert_eq!(payload.default_harness.as_deref(), Some("opencode"));
        assert_eq!(payload.language.as_deref(), Some("ja"));
        assert_eq!(payload.resolved_default_harness, "opencode");
        assert_eq!(payload.resolved_language, "ja");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_save_round_trip_writes_and_rereads_through_the_shared_path() {
        // BDD "正常な内容では永続化される": a valid save lands on disk and
        // reads back; comments and unknown keys survive the round trip.
        let dir = temp_root("config-roundtrip");
        let config = dir.join("config");
        let path = config.join("saniwalens").join("config.toml");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "# hand-kept comment\nunknown_key = true\n").unwrap();
        let env = SessionEnv {
            state_home: Some(&dir),
            home: None,
            config_home: Some(&config),
        };
        let payload =
            save_config_data(&env, false, Some("kilocode"), Some("ja"), None).expect("save works");
        assert_eq!(payload.default_harness.as_deref(), Some("kilocode"));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("# hand-kept comment"),
            "comments survive: {text:?}"
        );
        assert!(
            text.contains("unknown_key = true"),
            "unknown keys survive: {text:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_save_refuses_before_touching_the_disk_and_under_frozen() {
        // BDD "不正な内容で...拒否され": a refused write leaves no file
        // behind (the shared path validates before touching the disk).
        let dir = temp_root("config-refused");
        let config = dir.join("config");
        let env = SessionEnv {
            state_home: Some(&dir),
            home: None,
            config_home: Some(&config),
        };
        let err =
            save_config_data(&env, false, Some("borg"), None, None).expect_err("borg refuses");
        assert!(err.contains("unknown harness 'borg'"), "was: {err}");
        assert!(
            !config.join("saniwalens").join("config.toml").exists(),
            "a refused write creates no file"
        );
        // Frozen refuses even a valid save: mutations are disabled.
        let err =
            save_config_data(&env, true, Some("claude"), None, None).expect_err("frozen refuses");
        assert!(err.contains("frozen"), "was: {err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- PBI 16 (gui-guide-edit): briefing rollback through the PBI-12
    // lib path ----
    //
    // RED: `validate_rollback_generation` / `restore_generation_data` do
    // not exist yet — this module must fail to compile until the IPC layer
    // lands (GREEN).

    #[test]
    fn rollback_generation_arg_rejects_blank_before_touching_the_disk() {
        // The shared `invalid_generation` rule, pinned with the same text the
        // window will show: an empty arg is a bug, not a default — the
        // window always names the generation it previews.
        for input in [None, Some(""), Some("   ")] {
            let err = validate_rollback_generation(input).expect_err("blank refuses");
            assert!(
                err.contains("expected a backup generation directory"),
                "was: {err}"
            );
            assert!(err.starts_with("rollback: "), "was: {err}");
        }
        let dir = temp_root("rollback-arg-ok");
        let ok = validate_rollback_generation(Some(dir.to_str().unwrap())).expect("a path passes");
        assert_eq!(ok, dir);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rollback_confirm_cancelled_keeps_the_generation_and_writes_nothing() {
        // BDD "適用の取り止め" (rollback half): cancel changes nothing —
        // the generation dir stays and the target is byte-identical. The
        // decision is pure over the dialog result, so the test asserts the
        // filesystem, not a mock.
        let dir = temp_root("rollback-cancelled");
        let generation = dir.join("gen-1");
        std::fs::create_dir_all(&generation).expect("the generation exists");
        let target = dir.join("settings.json");
        std::fs::write(&target, "before\n").expect("write the fixture");

        let decision = decide_rollback_confirmation(false, generation.clone(), false);
        assert!(
            matches!(decision, RollbackDecision::Aborted),
            "a cancel aborts"
        );
        assert!(generation.is_dir(), "the generation is kept");
        assert_eq!(
            std::fs::read_to_string(&target).expect("the target is untouched"),
            "before\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rollback_confirm_approved_carries_the_generation_and_the_external_flag() {
        // The dialog's confirm hands both the generation and the drift
        // verdict through: restoring over externally modified files needs
        // the explicit flag, exactly like the CLI `--confirm-external`.
        let dir = temp_root("rollback-approved");
        let generation = dir.join("gen-1");
        for confirm_external in [false, true] {
            let RollbackDecision::Proceed {
                generation: carried,
                confirm_external: flag,
            } = decide_rollback_confirmation(true, generation.clone(), confirm_external)
            else {
                panic!("an approval must proceed");
            };
            assert_eq!(carried, generation);
            assert_eq!(flag, confirm_external);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn rollback_outcomes_mark_busy_frozen_and_cancelled_shapes() {
        let busy = rollback_outcome_busy(Harness::Claude, false);
        assert!(!busy.ok && busy.already_running && busy.restored.is_empty());
        assert!(busy.generation.is_empty());

        let frozen = rollback_outcome_frozen(Harness::Opencode, true);
        assert!(!frozen.ok && !frozen.already_running && frozen.dry_run);
        let error = frozen.error.expect("a frozen refusal names itself");
        assert!(error.contains("frozen"), "was: {error}");
        assert!(error.contains("refusing to restore"), "was: {error}");

        let aborted = rollback_outcome_aborted(Harness::Claude, false);
        assert!(!aborted.ok && !aborted.already_running && !aborted.dry_run);
        assert!(
            aborted.error.as_deref().is_some_and(|e| e.contains("kept")),
            "was: {:?}",
            aborted.error
        );
    }

    /// A hermetic briefing round trip: an empty store plus one applied item
    /// under the harness global root (the whole subtree is writable there,
    /// the same shape the CLI parity tests use), through the shared
    /// transaction — the same call the CLI `apply --yes` runs. Returns the
    /// env, the target file, the generation dir, and the temp dirs to
    /// remove when the test is done.
    fn rollback_round_trip_fixture(
        tag: &str,
    ) -> (SessionEnv<'static>, PathBuf, PathBuf, Vec<PathBuf>) {
        use saniwalens::store::OpenMode;

        let state = temp_root(&format!("{tag}-state"));
        let home = temp_root(&format!("{tag}-home"));
        let config = temp_root(&format!("{tag}-config"));
        // `SessionEnv` borrows; leak the owned roots so the env is `'static`
        // and the caller owns cleanup through the returned dirs.
        let state_leak: &'static Path = Box::leak(state.into_boxed_path());
        let home_leak: String = home.display().to_string();
        let home_leak: &'static str = Box::leak(home_leak.into_boxed_str());
        let config_leak: &'static Path = Box::leak(config.into_boxed_path());
        let env = SessionEnv {
            state_home: Some(state_leak),
            home: Some(home_leak),
            config_home: Some(config_leak),
        };
        let db_path =
            Session::resolve_frozen_path(&Harness::Opencode, None, None, &env).expect("store path");
        std::fs::create_dir_all(db_path.parent().unwrap()).expect("store parent");
        // An empty but valid store: no rows, so the harness global root
        // alone bounds the allowlist.
        drop(Store::open(&db_path, OpenMode::ReadWrite).expect("open store"));

        // The harness global root. `opencode` resolves purely from the
        // caller's config home (no live `CLAUDE_CONFIG_DIR` leaks in, the
        // way the `claude` root would), so the fixture stays hermetic.
        let global = config_leak.join("opencode");
        std::fs::create_dir_all(&global).expect("global root");
        let target = global.join("settings.json");
        std::fs::write(&target, "before\n").expect("write the target");
        let roots = saniwalens::core::optimize_apply::AllowRoots {
            global: vec![global],
            projects: Vec::new(),
        };
        let backups = saniwalens::cli::backups_dir(Some(state_leak), Some(Path::new(home_leak)))
            .expect("backups resolve");
        let pending = vec![saniwalens::cli::optimize_transact::PendingWrite {
            path: target.clone(),
            expected_sha256: saniwalens::core::optimize_apply::sha256_hex(b"before\n"),
            new_body: Some(b"after\n".to_vec()),
        }];
        let outcome =
            saniwalens::cli::optimize_transact::apply_selected(&backups, &roots, &pending, false)
                .expect("the fixture apply writes");
        assert_eq!(std::fs::read(&target).unwrap(), b"after\n");
        let cleanup = vec![
            state_leak.to_path_buf(),
            PathBuf::from(home_leak),
            config_leak.to_path_buf(),
        ];
        (env, target, outcome.generation, cleanup)
    }

    #[test]
    fn rollback_preview_lists_the_manifest_without_writing() {
        let (env, target, generation, cleanup) = rollback_round_trip_fixture("rollback-preview");
        let outcome = restore_generation_data(
            &env,
            false,
            Some("opencode"),
            Some(generation.to_str().unwrap()),
            Some(false),
            true,
            true,
        )
        .expect("the preview lists");
        assert!(outcome.ok && !outcome.already_running && outcome.dry_run);
        assert_eq!(outcome.generation, generation.display().to_string());
        assert_eq!(outcome.restored, vec![target.display().to_string()]);
        assert!(outcome.error.is_none());
        // A preview writes nothing: the applied bytes stay.
        assert_eq!(std::fs::read(&target).unwrap(), b"after\n");
        for dir in &cleanup {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn rollback_restore_round_trip_revives_the_pre_apply_bytes() {
        let (env, target, generation, cleanup) = rollback_round_trip_fixture("rollback-restore");
        let generation_arg = generation.to_str().unwrap().to_string();
        // Cancel never reaches the transaction: the generation stays and
        // the applied bytes stay.
        let aborted = restore_generation_data(
            &env,
            false,
            Some("opencode"),
            Some(&generation_arg),
            Some(false),
            false,
            false,
        )
        .expect("a cancel aborts");
        assert!(!aborted.ok && !aborted.dry_run);
        assert!(aborted.error.as_deref().is_some_and(|e| e.contains("kept")));
        assert_eq!(std::fs::read(&target).unwrap(), b"after\n");

        // The real restore revives the pre-apply bytes exactly.
        let outcome = restore_generation_data(
            &env,
            false,
            Some("opencode"),
            Some(&generation_arg),
            Some(false),
            true,
            false,
        )
        .expect("the restore runs");
        assert!(outcome.ok && !outcome.dry_run);
        assert_eq!(outcome.restored, vec![target.display().to_string()]);
        assert_eq!(std::fs::read(&target).unwrap(), b"before\n");
        for dir in &cleanup {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn rollback_restore_refuses_drift_without_the_flag_and_restores_with_it() {
        // BDD "不正な編集は拒否される": someone edits the file after the
        // apply, so the restore refuses until the explicit flag arrives —
        // the CLI `--confirm-external` wording, pinned end to end.
        let (env, target, generation, cleanup) = rollback_round_trip_fixture("rollback-drift");
        let generation_arg = generation.to_str().unwrap().to_string();
        std::fs::write(&target, "external edit\n").expect("drift the file");

        let refused = restore_generation_data(
            &env,
            false,
            Some("opencode"),
            Some(&generation_arg),
            Some(false),
            true,
            false,
        )
        .expect_err("drift refuses without the flag");
        assert!(refused.contains("pass the confirm flag"), "was: {refused}");
        assert_eq!(std::fs::read(&target).unwrap(), b"external edit\n");

        let outcome = restore_generation_data(
            &env,
            false,
            Some("opencode"),
            Some(&generation_arg),
            Some(true),
            true,
            false,
        )
        .expect("the flag restores over the drift");
        assert!(outcome.ok);
        assert_eq!(std::fs::read(&target).unwrap(), b"before\n");
        for dir in &cleanup {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn rollback_restore_refuses_missing_outside_and_frozen_before_any_write() {
        let (env, target, generation, cleanup) = rollback_round_trip_fixture("rollback-refused");
        // A path that is not a directory cannot be a generation — the CLI
        // and the retired endpoint agree on this text.
        let missing = generation.join("no-such-gen");
        let err = restore_generation_data(
            &env,
            false,
            Some("opencode"),
            Some(missing.to_str().unwrap()),
            Some(false),
            true,
            false,
        )
        .expect_err("a missing generation refuses");
        assert!(
            err.contains("no backup generation at that path"),
            "was: {err}"
        );

        // A real directory outside the backups root is denied before
        // anything is read.
        let outside = temp_root("rollback-outside-root");
        let err = restore_generation_data(
            &env,
            false,
            Some("opencode"),
            Some(outside.to_str().unwrap()),
            Some(false),
            true,
            false,
        )
        .expect_err("an outside generation refuses");
        assert!(err.contains("not_allowed"), "was: {err}");

        // Frozen refuses even a valid restore: mutations are disabled.
        let frozen_outcome = restore_generation_data(
            &env,
            true,
            Some("opencode"),
            Some(generation.to_str().unwrap()),
            Some(false),
            true,
            false,
        )
        .expect("frozen answers with a refusal outcome");
        assert!(!frozen_outcome.ok && !frozen_outcome.dry_run);
        assert!(
            frozen_outcome
                .error
                .as_deref()
                .is_some_and(|e| e.contains("frozen")),
            "was: {:?}",
            frozen_outcome.error
        );
        let _ = std::fs::remove_dir_all(&outside);
        assert_eq!(
            std::fs::read(&target).unwrap(),
            b"after\n",
            "refusals write nothing"
        );
        for dir in &cleanup {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn optimize_rollback_stage_is_distinct_from_plan_apply_and_analyze() {
        // The window tells runs apart by stage string alone: the rollback
        // name collides with neither the other optimize stages nor any
        // analyze stage.
        assert_ne!(OPTIMIZE_ROLLBACK_STAGE, OPTIMIZE_PLAN_STAGE);
        assert_ne!(OPTIMIZE_ROLLBACK_STAGE, OPTIMIZE_APPLY_STAGE);
        for stage in Stage::ALL {
            assert_ne!(OPTIMIZE_ROLLBACK_STAGE, stage.wire_name());
        }
    }

    #[test]
    fn rollback_progress_event_carries_the_count_on_the_shared_envelope() {
        let event = rollback_progress_event(2);
        assert_eq!(event.stage, OPTIMIZE_ROLLBACK_STAGE);
        assert_eq!(event.done, Some(2));
        assert!(event.total.is_none());
        assert!(event.message.is_none());
        let json = serde_json::to_value(&event).expect("event serializes");
        assert_eq!(json["stage"], OPTIMIZE_ROLLBACK_STAGE);
        assert_eq!(json["message"], serde_json::Value::Null);
    }
}
