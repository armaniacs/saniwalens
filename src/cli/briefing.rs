//! Scriptable briefing/guide edits (`docs/specs/cli.md`).
//!
//! The web optimize workflow lets a reviewed briefing apply single file
//! changes and roll a whole applied generation back (`POST
//! /api/optimize/apply`, `POST /api/optimize/rollback` in
//! `src/web/optimize.rs`); the interactive `tui` guide is the dialog route
//! to the same workflow. These two commands are the non-interactive route:
//! items arrive as JSON through an argument or stdin, so scripts can drive
//! them, and both run the very same transaction the endpoints run
//! (`web::optimize_transact::{dry_run_apply, apply_selected,
//! rollback_generation}` over the same allowlist roots) — never a second
//! spelling of the checks.
//!
//! Refusal wording mirrors the endpoints' messages verbatim (the mapping
//! below cites `src/web/optimize.rs` per arm), so the CLI stderr and the
//! endpoint body stay interchangeable; `tests/cli_briefing_edit.rs` pins
//! both arms. Success JSON mirrors the endpoint bodies too (`dry_run` /
//! `applied` + `generation`, `restored` + `generation`); the rollback
//! preview adds `dry_run` / `would_restore`, which has no endpoint
//! counterpart because the endpoint never previews a rollback.
//!
//! Both commands are safe by default: without `--yes` they only validate
//! (the apply dry run) or list (the rollback manifest) and write nothing.
//! The real apply still snapshots a backup generation first, which
//! `rollback --yes` restores; `cleanup` prunes old generations like plans.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::adapter::harness::Harness;
use crate::core::optimize_apply::{self as apply_core, AllowRoots};
use crate::core::{audit, period::TimeRange};
use crate::session::Session;
use crate::session_env::SessionEnv;
use crate::web::optimize_transact::{self as transact, ApplyError, PendingWrite, RollbackError};

use super::{Align, Format, TableSpec, emit_json};

/// The shared invocation context both edit commands resolve once: the
/// harness, the store selector, the environment, and the output format. One
/// struct keeps the two entry points at three and four arguments instead of
/// re-spelling the same seven-long tail twice.
pub(crate) struct EditCtx<'a> {
    pub harness: &'a Harness,
    pub db: Option<PathBuf>,
    pub config_db: Option<&'a Path>,
    pub env: &'a SessionEnv<'a>,
    pub format: Format,
}

impl EditCtx<'_> {
    /// Open the harness store read-only, like `sql`: no refresh, so a
    /// mutation can never smuggle an ingest into a write.
    fn session(&self) -> Result<Session> {
        Session::open_readonly(self.harness, self.db.clone(), self.config_db, self.env)
    }

    fn roots(&self, sess: &Session) -> Result<AllowRoots> {
        allow_roots(sess, self.harness, self.env)
    }

    fn backups_root(&self) -> Result<PathBuf> {
        crate::cli::handoff::backups_dir(self.env.state_home, self.env.home.map(Path::new))
    }
}
/// The manifest file inside every backup generation. Mirrors the private
/// `MANIFEST_FILE` in `web::optimize_transact` (the on-disk format owner):
/// the preview lists entries through the shared `manifest_from_json`
/// parser, so only this one name is mirrored, and the apply→preview
/// round-trip test pins it.
const MANIFEST_FILE: &str = "manifest.json";

/// The items to apply, as JSON: the same shape `POST /api/optimize/apply`
/// takes, minus `harness` (the CLI resolves that globally) and `dry_run`
/// (the CLI spells that `--yes`, below).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ApplyItemsRequest {
    items: Vec<ApplyItemRequest>,
}

/// One file mutation: the same shape as the endpoint's item. `new_body`
/// absent means delete (the "unused skill removal" case), like the endpoint.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ApplyItemRequest {
    path: String,
    expected_sha256: String,
    #[serde(default)]
    new_body: Option<String>,
}

/// The write boundary both commands enforce: the harness global root plus
/// every project root the store knows. Mirrors `allow_roots_for` in
/// `src/web/optimize.rs` (same constructors, same sort/dedup, same
/// fail-when-empty), so the allowlist cannot decide differently between the
/// two surfaces.
fn allow_roots(sess: &Session, harness: &Harness, env: &SessionEnv) -> Result<AllowRoots> {
    let claude_dir = std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let global = crate::web::optimize::global_root_for(
        *harness,
        claude_dir,
        env.config_home,
        env.home.map(Path::new),
    );
    let mut projects: Vec<PathBuf> = crate::web::optimize::adopt_project_roots(
        sess.store
            .session_roots()?
            .into_iter()
            .map(|(root, _project)| PathBuf::from(root))
            .collect(),
    );
    projects.sort();
    projects.dedup();
    if global.is_none() && projects.is_empty() {
        anyhow::bail!("no config roots resolve for this harness and store");
    }
    Ok(AllowRoots {
        global: global.into_iter().collect(),
        projects,
    })
}

/// The endpoint's refusal message for an apply failure, verbatim (see
/// `map_apply_error` in `src/web/optimize.rs`): CLI stderr carries the same
/// text the endpoint body would. `None` for the I/O failures the endpoint
/// maps to `500` — those keep their chain here, where the reader owns the
/// files and the full detail is actionable, not a leak.
fn apply_refusal(err: &ApplyError) -> Option<&'static str> {
    match err {
        ApplyError::Frozen => Some("server is running with --frozen; apply is disabled"),
        ApplyError::NotAllowed(_) => Some("not_allowed"),
        ApplyError::ChangedSincePreview(_) => {
            Some("a file changed since the preview; nothing was written")
        }
        ApplyError::DuplicateTarget(_) => Some("one path is named twice in one batch"),
        ApplyError::Unreadable(_) => {
            Some("a target cannot be read, so its preview cannot be verified")
        }
        ApplyError::SymlinkTarget(_) => Some(
            "a target is a symlink, and applying would replace the link itself \
             with a plain file; remove the link (keeping the real file) and \
             apply to it directly, or apply the change by hand",
        ),
        ApplyError::BackupFailed { .. } | ApplyError::ManifestInvalid(_) => None,
        ApplyError::WriteFailed { .. } => {
            Some("a write failed; the already-applied items were rolled back")
        }
        ApplyError::RollbackFailed { .. } => None,
    }
}

/// The endpoint's refusal message for a rollback failure, verbatim (see
/// `map_rollback_error` in `src/web/optimize.rs`); same `None` rule as
/// [`apply_refusal`] for the failures the endpoint maps to `500`.
fn rollback_refusal(err: &RollbackError) -> Option<&'static str> {
    match err {
        RollbackError::Frozen => Some("server is running with --frozen; rollback is disabled"),
        RollbackError::GenerationMissing(_) => Some("no backup generation at that path"),
        RollbackError::ManifestInvalid(_) => {
            Some("the backup manifest is missing or invalid; nothing was restored")
        }
        RollbackError::BackupMissing(_) => {
            Some("a backup copy is missing from the generation; nothing was restored")
        }
        RollbackError::NotAllowed(_) => Some("not_allowed"),
        RollbackError::ExternallyModified(_) => {
            Some("a file changed since the apply; pass the confirm flag to restore over it")
        }
        RollbackError::RestoreFailed { .. } | RollbackError::UnwindFailed { .. } => None,
    }
}

/// Read the items from the argument or, when absent, from stdin — the
/// `sql` command's contract, so scripts can pipe a generated batch.
fn read_items(arg: Option<String>) -> Result<String> {
    match arg {
        Some(text) => Ok(text),
        None => {
            use std::io::Read;
            let mut buf = String::new();
            std::io::stdin()
                .read_to_string(&mut buf)
                .context("read items from stdin")?;
            Ok(buf)
        }
    }
}

/// Validate the request shape exactly like the endpoint: well-formed JSON
/// of the documented shape, at least one item, every path absolute.
fn parse_items(text: &str) -> Result<Vec<PendingWrite>> {
    const SHAPE: &str = "expected JSON like {\"items\": [{\"path\": ..., \
         \"expected_sha256\": ..., \"new_body\": ...}]}";
    let text = text.trim();
    if text.is_empty() {
        anyhow::bail!("no items provided — pass them as an argument or on stdin");
    }
    let body: ApplyItemsRequest =
        serde_json::from_str(text).map_err(|_| anyhow::anyhow!("{SHAPE}"))?;
    if body.items.is_empty() {
        anyhow::bail!("expected at least one item to apply");
    }
    for item in &body.items {
        if item.path.is_empty() || !Path::new(&item.path).is_absolute() {
            anyhow::bail!("every item path must be absolute");
        }
    }
    Ok(body
        .items
        .into_iter()
        .map(|item| PendingWrite {
            path: PathBuf::from(item.path),
            expected_sha256: item.expected_sha256,
            new_body: item.new_body.map(|text| text.into_bytes()),
        })
        .collect())
}

/// Run `apply`: without `--yes` only validate (the shared dry run —
/// `dry_run_apply`, the same refusal ladder the real apply runs); with
/// `--yes` perform the backup-backed apply. Needs no refresh: the store
/// opens read-only, like `sql`.
///
/// A `--yes` apply leaves three traces: the mutated targets, the backup
/// generation (written before the first byte changes, restored from on
/// mid-apply failure), and one append-only audit line per applied path
/// (`core::audit`, at the state home's `apply-audit.jsonl`, beside `plans/`
/// so `cleanup` never prunes it). It then re-analyzes incrementally and
/// prints the findings-delta summary; a verification failure only prints the
/// reason (the apply itself stands), never fails the command.
pub(crate) fn run_apply(ctx: EditCtx<'_>, items: Option<String>, yes: bool) -> Result<()> {
    let raw_items = read_items(items)?;
    let pending = parse_items(&raw_items)?;
    let sess = ctx.session()?;
    let roots = ctx.roots(&sess)?;
    let format = ctx.format;
    if !yes {
        transact::dry_run_apply(&roots, &pending, false).map_err(|err| {
            match apply_refusal(&err) {
                Some(message) => anyhow::anyhow!("{message}"),
                None => anyhow::anyhow!("apply validation failed: {err}"),
            }
        })?;
        let paths: Vec<String> = pending
            .iter()
            .map(|item| item.path.display().to_string())
            .collect();
        if format == Format::Json {
            return emit_json(&serde_json::json!({
                "dry_run": true,
                "would_apply": paths,
            }));
        }
        TableSpec {
            headers: &["would_apply"],
            aligns: &[Align::Left],
            rows: paths.into_iter().map(|path| vec![path]).collect(),
        }
        .render(format);
        return Ok(());
    }
    let before = snapshot_findings_best_effort(&sess);
    let backups_root = ctx.backups_root()?;
    let outcome =
        transact::apply_selected(&backups_root, &roots, &pending, false).map_err(|err| {
            match apply_refusal(&err) {
                Some(message) => anyhow::anyhow!("{message}"),
                None => anyhow::anyhow!("apply failed: {err}"),
            }
        })?;
    let applied: Vec<String> = outcome
        .applied
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    append_apply_audit(&ctx, &sess, &raw_items, &outcome.generation);
    if format == Format::Json {
        emit_json(&serde_json::json!({
            "applied": applied,
            "generation": outcome.generation.display().to_string(),
        }))?;
    } else {
        TableSpec {
            headers: &["applied"],
            aligns: &[Align::Left],
            rows: applied.into_iter().map(|path| vec![path]).collect(),
        }
        .render(format);
        println!(
            "backup generation: {} (restore with `rollback --generation <dir>`)",
            outcome.generation.display()
        );
    }
    print_post_apply_verify(ctx.harness, &sess, before, format);
    Ok(())
}

/// The findings snapshot behind the post-apply verification, taken before
/// the apply runs. Best-effort: a store that cannot be read yields `None`
/// and the summary degrades to the unavailable line instead of failing.
fn snapshot_findings_best_effort(sess: &Session) -> Option<audit::VerifySnapshot> {
    let findings = super::collect_findings(&sess.store, TimeRange::ALL).ok()?;
    Some(audit::snapshot_findings(&findings))
}

/// Write the machine-apply audit trail for one `--yes` run: the plan hash
/// covers the raw items text (there is no plan file on this route), and the
/// entries summarize each applied diff from the backup generation. Reports
/// the log path on success; warns and moves on when the append fails.
fn append_apply_audit(ctx: &EditCtx<'_>, sess: &Session, raw_items: &str, generation: &Path) {
    let plan_sha256 = apply_core::sha256_hex(raw_items.as_bytes());
    let plan_id = audit::plan_id_for("cli", &plan_sha256);
    let timestamp = crate::time::now_rfc3339_utc();
    let advisor = ctx.harness.label();
    let language = sess.language.label();
    let entries = super::handoff::audit_entries_for_generation(
        generation,
        &timestamp,
        &plan_id,
        &plan_sha256,
        advisor,
        advisor,
        language,
    );
    let path = match super::handoff::audit_log_path(ctx.env.state_home, ctx.env.home.map(Path::new))
    {
        Ok(path) => path,
        Err(_) => {
            eprintln!("warning: cannot resolve the audit log path; skipping the audit trail");
            return;
        }
    };
    if super::handoff::append_audit_entries(&path, &entries) {
        eprintln!(
            "audit: {} decision(s) appended to {}",
            entries.len(),
            path.display()
        );
    }
}

/// Print the post-apply verification: one incremental re-analyze, then the
/// findings-delta summary against the pre-apply snapshot. Every failure —
/// the re-analyze, the findings re-read, a missing pre-apply snapshot —
/// prints the graceful unavailable line instead of failing: verification
/// must never turn a successful apply into an error. Human output rides
/// stdout beside the apply table; JSON output keeps stdout machine-clean
/// and moves the summary to stderr (the freshness-line rule).
fn print_post_apply_verify(
    harness: &Harness,
    sess: &Session,
    before: Option<audit::VerifySnapshot>,
    format: Format,
) {
    let emit = |line: &str| {
        if format == Format::Json {
            eprintln!("{line}");
        } else {
            println!("{line}");
        }
    };
    let Some(before) = before else {
        emit(&audit::verify_unavailable(
            "no pre-apply snapshot was captured",
        ));
        return;
    };
    let stats = match super::run_analyze(harness, None, &sess.db_path) {
        Ok(stats) => stats,
        Err(err) => {
            emit(&audit::verify_unavailable(&format!(
                "re-analyze failed: {err:#}"
            )));
            return;
        }
    };
    let after = match super::collect_findings(&sess.store, TimeRange::ALL) {
        Ok(findings) => audit::snapshot_findings(&findings),
        Err(err) => {
            emit(&audit::verify_unavailable(&format!(
                "the findings re-read failed: {err:#}"
            )));
            return;
        }
    };
    emit(&audit::format_verify_summary(
        &before,
        &after,
        stats.sessions,
        stats.skipped,
    ));
}

/// The entry paths a generation would restore, read through the shared
/// manifest parser — a preview, never a mutation.
fn preview_generation(generation: &Path) -> Result<Vec<String>> {
    let text = std::fs::read_to_string(generation.join(MANIFEST_FILE)).map_err(|_| {
        anyhow::anyhow!("the backup manifest is missing or invalid; nothing was restored")
    })?;
    let manifest = apply_core::manifest_from_json(&text).map_err(|_| {
        anyhow::anyhow!("the backup manifest is missing or invalid; nothing was restored")
    })?;
    Ok(manifest
        .entries
        .into_iter()
        .map(|entry| entry.path.display().to_string())
        .collect())
}

/// Run `rollback`: without `--yes` only list what the generation would
/// restore; with `--yes` restore it (refusing drifted files unless
/// `--confirm-external` says to restore over them). Like the endpoint, the
/// generation must sit inside the backups root, and a path that is not a
/// directory cannot be a generation. Needs no refresh: read-only open.
pub(crate) fn run_rollback(
    ctx: EditCtx<'_>,
    generation: &str,
    confirm_external: bool,
    yes: bool,
) -> Result<()> {
    let generation = PathBuf::from(generation);
    let sess = ctx.session()?;
    let roots = ctx.roots(&sess)?;
    let format = ctx.format;
    let backups_root = ctx.backups_root()?;
    // Friendlier not-found first, like the endpoint: a path that is not a
    // directory cannot be a generation, whatever it names.
    if !generation.is_dir() {
        anyhow::bail!("no backup generation at that path");
    }
    if !crate::cli::cleanup::is_within(&backups_root, &generation) {
        anyhow::bail!("not_allowed");
    }
    if !yes {
        let paths = preview_generation(&generation)?;
        if format == Format::Json {
            return emit_json(&serde_json::json!({
                "dry_run": true,
                "would_restore": paths,
            }));
        }
        TableSpec {
            headers: &["would_restore"],
            aligns: &[Align::Left],
            rows: paths.into_iter().map(|path| vec![path]).collect(),
        }
        .render(format);
        return Ok(());
    }
    let restored = transact::rollback_generation(&generation, &roots, confirm_external, false)
        .map_err(|err| match rollback_refusal(&err) {
            Some(message) => anyhow::anyhow!("{message}"),
            None => anyhow::anyhow!("rollback failed: {err}"),
        })?;
    let restored: Vec<String> = restored
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    if format == Format::Json {
        return emit_json(&serde_json::json!({
            "restored": restored,
            "generation": generation.display().to_string(),
        }));
    }
    TableSpec {
        headers: &["restored"],
        aligns: &[Align::Left],
        rows: restored.into_iter().map(|path| vec![path]).collect(),
    }
    .render(format);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_items_are_refused_before_anything_else() {
        let error = parse_items("{\"items\": []}").unwrap_err();
        assert_eq!(error.to_string(), "expected at least one item to apply");
    }

    #[test]
    fn relative_paths_name_the_absolute_rule() {
        let error = parse_items(
            "{\"items\": [{\"path\": \"settings.json\", \"expected_sha256\": \"abc\"}]}",
        )
        .unwrap_err();
        assert_eq!(error.to_string(), "every item path must be absolute");
    }

    #[test]
    fn unknown_fields_fail_like_the_endpoint() {
        // `deny_unknown_fields`, like the endpoint's request structs: a
        // misspelled key is a shape error, not a silently dropped item.
        let error = parse_items(
            "{\"items\": [{\"path\": \"/x\", \"expected_sha256\": \"abc\", \"bogus\": 1}]}",
        )
        .unwrap_err();
        assert!(
            error.to_string().starts_with("expected JSON like"),
            "unexpected: {error}"
        );
    }

    #[test]
    fn apply_refusals_carry_the_endpoint_wording() {
        // Pinned against `map_apply_error` in `src/web/optimize.rs`: the CLI
        // stderr and the endpoint body share these strings, so either
        // surface can change only with the other (the e2e parity tests
        // assert the CLI side end to end).
        let cases: Vec<(ApplyError, &str)> = vec![
            (ApplyError::NotAllowed(vec![]), "not_allowed"),
            (
                ApplyError::ChangedSincePreview(vec![]),
                "a file changed since the preview; nothing was written",
            ),
            (
                ApplyError::DuplicateTarget(PathBuf::from("/x")),
                "one path is named twice in one batch",
            ),
            (
                ApplyError::Unreadable(PathBuf::from("/x")),
                "a target cannot be read, so its preview cannot be verified",
            ),
            (
                ApplyError::WriteFailed {
                    path: PathBuf::from("/x"),
                    detail: "boom".to_string(),
                },
                "a write failed; the already-applied items were rolled back",
            ),
        ];
        for (error, expected) in cases {
            assert_eq!(apply_refusal(&error), Some(expected));
        }
    }

    #[test]
    fn rollback_refusals_carry_the_endpoint_wording() {
        // Pinned against `map_rollback_error` in `src/web/optimize.rs`;
        // same two-surface rule as above.
        let cases: Vec<(RollbackError, &str)> = vec![
            (
                RollbackError::GenerationMissing(PathBuf::from("/x")),
                "no backup generation at that path",
            ),
            (
                RollbackError::ManifestInvalid("bad".to_string()),
                "the backup manifest is missing or invalid; nothing was restored",
            ),
            (
                RollbackError::BackupMissing(PathBuf::from("/x")),
                "a backup copy is missing from the generation; nothing was restored",
            ),
            (
                RollbackError::NotAllowed(PathBuf::from("/x")),
                "not_allowed",
            ),
            (
                RollbackError::ExternallyModified(vec![]),
                "a file changed since the apply; pass the confirm flag to restore over it",
            ),
        ];
        for (error, expected) in cases {
            assert_eq!(rollback_refusal(&error), Some(expected));
        }
    }
}
