//! Line-budget tripwire for `src/cli/mod.rs`.
//!
//! The shell must not re-grow a shared file: a new view lands as one file under
//! `src/cli/views/` instead (`docs/specs/architecture.md`, the view-landing
//! rule). Growing `mod.rs` past its measured size fails here with a message
//! pointing at `cli/views/`, so the "wait for the next view" decision is
//! enforced by structure, not prose.
//!
//! The test lives in `tests/`, not in `mod.rs`'s own test module, so the
//! tripwire does not grow the very file it guards.

/// The measured size of `src/cli/mod.rs` at the latest budget change (the
/// web final removal of 2026-12-09 (PBI 17): 1,228 lines, for deleting the
/// `Web` variant and its dispatch arm (the shared transaction lives in
/// `cli/optimize_transact.rs`, the shared query parsing in `cli/query.rs`,
/// not in the shell). The doctor-ja handoff of 2026-12-08 (PBI 03): 1,241
/// lines, for the `language`
/// handoff into the `doctor` arm (all wording lives in
/// `cli/views/doctor.rs`'s `DoctorText`, never the shell). The web-EOL note of 2026-12-08: 1,240 lines, one line over the PBI-12
/// briefing-edit baseline for the two-line `Web` end-of-life doc comment.
/// The briefing edit commands of 2026-12-08 (PBI 12): 1,239 lines, for the
/// `Apply` and `Rollback` variants and their two dispatch arms (all
/// validation, roots resolution, and rendering lives in `cli/briefing.rs`,
/// beside the shared transaction in `cli/optimize_transact.rs`, not in the
/// shell). The export command of 2026-12-06 (PBI 11): 1,150 lines, for the `Export`
/// variant and its one dispatch arm (all assembly and scrubbing lives in
/// `cli/export.rs`, beside the shared builders in `cli/views/`, not in the
/// shell). The config command of 2026-12-06 (PBI 10): 1,133 lines, for the
/// `Config` variant and its one dispatch arm (all validation and persistence
/// lives in `cli/config.rs` and `adapter/config_file.rs`, not the shell).
/// The verbose language-decision line of 2026-11-14: 1,135 lines, for the
/// `sess.language_source` handoff and the one `eprint_language_decision`
/// call in the `optimize` arm (the line itself lives in `session.rs`, not
/// the shell). The advisor language flag of 2026-11-10: 1,132 lines, for the `--language`
/// global flag, its `resolve_cli_with_language` wiring, and the resolved
/// language handoff into the `optimize` session (all language logic lives in
/// `core::optimize`, `adapter::config_file`, and `session.rs`, not the shell).
/// The plans/backups cleanup command of 2026-11-10: 1,117 lines, for the
/// `Cleanup` variant and its one dispatch arm (all selection, scoping, and
/// rendering lives in `cli/cleanup.rs`, beside the handoff seam in
/// `cli/handoff.rs`, not in the shell). The --apply handoff of 2026-11-09: 1,097 lines, for the Optimize flag, the
/// arm-top pre-check, and the handoff branch (all handoff logic lives in
/// `cli/handoff.rs`, beside the delivery seam in `cli/deliver.rs`, not in the
/// shell; the `run_analyze` reflow is `cargo fmt`'s. The PBI C6 split of
/// 2026-11-09: 1,039 lines, the six remaining views and the
/// delivery seam moved to `cli/views/` and `cli/deliver.rs`, with 41 lines of
/// slack for one view's dispatch wiring; the formatter-canonical
/// re-measurement of 2026-11-06: 3,037 lines, for the `cargo fmt` +
/// `cargo fmt` + `collapsible_if` let-chain form of the guided-entry wiring;
/// the guided-entry measurement of 2026-11-06 was 3,034 lines, for the `Tui` dispatch
/// arm and the no-args TTY branch, with view logic kept out under the
/// view-landing rule; the PBI 58 measurement of 2026-11-02 was 3,016 lines,
/// for the `--timeout` flag and its delivery plumbing; the PBI 52 measurement
/// was 2,999, the PBI 49 measurement 3,089, the PBI 42 measurement 3,100, the
/// PBI 40 measurement 3,110, the PBI 38 measurement 3,322 and the PBI 34
/// landing measured 3,383), with no slack — raising this constant is a review
/// point, done in the same PR as the spec update it forces
/// (`docs/specs/architecture.md`).
const MOD_RS_LINE_BUDGET: usize = 1228;

/// The remedy half of the tripwire's failure message, pinned here so its
/// wording cannot drift away from what it prescribes.
const OVER_BUDGET_REMEDY: &str = "Do not grow the shell: add the view as one \
     file under `src/cli/views/` (docs/specs/architecture.md, the view-landing \
     rule).";

/// The full failure message, assembled in one place so the pin below can
/// assert it without tripping the tripwire itself.
fn over_budget_message(lines: usize, budget: usize) -> String {
    format!("src/cli/mod.rs is {lines} lines, over the {budget}-line budget. {OVER_BUDGET_REMEDY}")
}

#[test]
fn cli_mod_rs_line_count_matches_wc_l() {
    let source = include_str!("../src/cli/mod.rs");
    // The budget is a newline count — the unit `wc -l src/cli/mod.rs` reports.
    // The file ends with a newline, so the string's line count agrees with it;
    // this pins the two counting methods to the same number.
    assert_eq!(source.matches('\n').count(), source.lines().count());
}

#[test]
fn cli_mod_rs_stays_within_its_line_budget() {
    let source = include_str!("../src/cli/mod.rs");
    let lines = source.lines().count();
    assert!(
        lines <= MOD_RS_LINE_BUDGET,
        "{}",
        over_budget_message(lines, MOD_RS_LINE_BUDGET)
    );
}

#[test]
fn the_over_budget_message_points_at_cli_views() {
    // The message is pinned (PBI 34: the wording is unit-tested, not left to
    // the failure path) — it must name the guarded file, the constraint, and
    // the remedy, which is `src/cli/views/` and never an addition to the shell.
    let message = over_budget_message(3400, MOD_RS_LINE_BUDGET);
    assert!(
        message.contains("src/cli/mod.rs"),
        "the message must name the file it guards: {message}"
    );
    assert!(
        message.contains("line budget"),
        "the message must name the constraint it enforces: {message}"
    );
    assert!(
        message.contains("`src/cli/views/`"),
        "the message must point at src/cli/views/ as the remedy: {message}"
    );
    assert!(
        message.contains("view-landing"),
        "the message must name the rule that owns the remedy: {message}"
    );
}
