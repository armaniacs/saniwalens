//! Structured audit log for optimize apply decisions (`pbi/2026-12-08-01-feat-optimize-audit-log.md`).
//!
//! Every apply decision — approved (`y`), skipped (`n`), or aborted (`q`) —
//! leaves one append-only JSONL entry under the state home (beside `plans/`,
//! never inside it, so `cleanup` never touches it). This module only shapes
//! entries: assembling them from injected values, serializing one line per
//! entry, parsing a line back, summarizing a before/after byte pair, and
//! rendering the post-apply verification summary. Timestamps, file appends,
//! re-analyze runs, and the clock are the shell's job, so everything here is
//! pure and unit-testable over small synthetic values
//! (`docs/specs/architecture.md`).

use crate::core::optimize::Findings;
use crate::core::optimize_apply::diff_lines;

/// One apply decision, in the choice vocabulary the apply walkthrough asks
/// with (`core::optimize::apply_choice_lines`): `y` applies, `n` skips to the
/// next item, `q` quits the session. Stored as the letter, so a reader can
/// tell approved apart from skipped and aborted without re-reading the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    /// `y`: the item was applied.
    Applied,
    /// `n`: the item was skipped.
    Skipped,
    /// `q`: the session was aborted; this and every later item stays unapplied.
    Aborted,
}

impl Decision {
    /// The choice letter the walkthrough asks with.
    pub fn choice(self) -> char {
        match self {
            Self::Applied => 'y',
            Self::Skipped => 'n',
            Self::Aborted => 'q',
        }
    }

    /// Parse a choice letter back. `None` for anything else, so a malformed
    /// log line fails loudly instead of landing in a wrong bucket.
    pub fn parse(choice: &str) -> Option<Self> {
        match choice {
            "y" => Some(Self::Applied),
            "n" => Some(Self::Skipped),
            "q" => Some(Self::Aborted),
            _ => None,
        }
    }
}

/// One audit entry: who decided what, when, over which plan and file. All
/// values arrive injected (the timestamp as a pre-formatted RFC 3339 string),
/// so assembly is pure; the shell supplies the clock. File bodies never
/// travel here — only the diff summary, never the bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    /// When the decision was made (RFC 3339, UTC), supplied by the caller.
    pub timestamp: String,
    /// Which plan the item came from (a plan file stem or a `source-<hash>`
    /// id for machine applies without a plan file).
    pub plan_id: String,
    /// SHA-256 of the plan text (or of the applied items), 64 lowercase hex.
    pub plan_sha256: String,
    /// The decision's target file, as an absolute path string.
    pub target_path: String,
    /// One-line summary of the change (`+3 -1`, `new file (+5)`, …).
    pub diff_summary: String,
    /// Which advisor decided (`claude`, `opencode`, `kilocode` label).
    pub advisor: String,
    /// The harness whose store was analyzed (same label vocabulary).
    pub harness: String,
    /// The advisor's output language (`en` | `ja`).
    pub language: String,
    /// The decision itself.
    pub decision: Decision,
}

/// The eight shaped values one audit entry is assembled from, as a struct
/// (not nine positional arguments) so call sites stay readable and the
/// timestamp/hash/label injection stays visible. The decision rides
/// separately — it is the only non-string and the only enum.
#[derive(Debug, Clone)]
pub struct EntryParts {
    pub timestamp: String,
    pub plan_id: String,
    pub plan_sha256: String,
    pub target_path: String,
    pub diff_summary: String,
    pub advisor: String,
    pub harness: String,
    pub language: String,
}

/// Assemble one entry. No validation beyond the types: the shell owns the
/// clock and the roots, core only shapes.
pub fn assemble_entry(parts: EntryParts, decision: Decision) -> AuditEntry {
    AuditEntry {
        timestamp: parts.timestamp,
        plan_id: parts.plan_id,
        plan_sha256: parts.plan_sha256,
        target_path: parts.target_path,
        diff_summary: parts.diff_summary,
        advisor: parts.advisor,
        harness: parts.harness,
        language: parts.language,
        decision,
    }
}

/// The `source` half of a machine-apply plan id: `cli` (or the retired
/// `web`, kept so old audit lines still parse) plus the
/// first 12 hex characters of the items hash, so a plan-less apply still
/// names a stable, short id (`cli-9f2ac401be77`).
pub fn plan_id_for(source: &str, plan_sha256: &str) -> String {
    let short: String = plan_sha256.chars().take(12).collect();
    format!("{source}-{short}")
}

/// Serialize one entry as a single JSON line for the append-only log. The
/// decision rides as its choice letter (`y` | `n` | `q`).
pub fn to_json_line(entry: &AuditEntry) -> String {
    serde_json::json!({
        "timestamp": entry.timestamp,
        "plan_id": entry.plan_id,
        "plan_sha256": entry.plan_sha256,
        "target_path": entry.target_path,
        "diff_summary": entry.diff_summary,
        "advisor": entry.advisor,
        "harness": entry.harness,
        "language": entry.language,
        "decision": entry.decision.choice().to_string(),
    })
    .to_string()
}

/// Why a log line failed to load. Field names only, never file contents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditParseError {
    Json(String),
    Schema(String),
}

impl std::fmt::Display for AuditParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Json(detail) => write!(f, "the audit line is not valid JSON: {detail}"),
            Self::Schema(detail) => write!(f, "the audit line failed validation: {detail}"),
        }
    }
}

impl std::error::Error for AuditParseError {}

/// Parse one log line back into an entry. Unknown fields fail (the writer is
/// the only reader's contract), and so do a missing field, an empty target,
/// a non-hex plan hash, and an unknown decision letter.
pub fn parse_json_line(line: &str) -> Result<AuditEntry, AuditParseError> {
    let value: serde_json::Value =
        serde_json::from_str(line).map_err(|err| AuditParseError::Json(err.to_string()))?;
    let get = |field: &str| {
        value
            .get(field)
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| AuditParseError::Schema(format!("missing or non-string {field}")))
            .map(str::to_string)
    };
    let decision_raw = get("decision")?;
    let Some(decision) = Decision::parse(&decision_raw) else {
        return Err(AuditParseError::Schema(format!(
            "unknown decision {decision_raw:?} (expected y, n, or q)"
        )));
    };
    let plan_sha256 = get("plan_sha256")?;
    if plan_sha256.len() != 64
        || !plan_sha256
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(AuditParseError::Schema(
            "plan_sha256 is not 64 lowercase hex".to_string(),
        ));
    }
    let target_path = get("target_path")?;
    if target_path.is_empty() {
        return Err(AuditParseError::Schema(
            "target_path must not be empty".to_string(),
        ));
    }
    Ok(AuditEntry {
        timestamp: get("timestamp")?,
        plan_id: get("plan_id")?,
        plan_sha256,
        target_path,
        diff_summary: get("diff_summary")?,
        advisor: get("advisor")?,
        harness: get("harness")?,
        language: get("language")?,
        decision,
    })
}

/// Summarize a before/after byte pair in one line, for the audit entry. Lossy
/// UTF-8 (a config file is text; a non-UTF-8 byte is replaced, never a
/// refusal), counted through the shared line diff so the summary matches the
/// diff the session showed. `after` absent means the apply deleted the file.
pub fn summarize_bytes(before: &[u8], after: Option<&[u8]>) -> String {
    let before_text = String::from_utf8_lossy(before);
    let Some(after_bytes) = after else {
        let removed = before_text.lines().count();
        return format!("deleted ({removed} line(s) removed)");
    };
    if before.is_empty() {
        let added = String::from_utf8_lossy(after_bytes).lines().count();
        return format!("new file (+{added})");
    }
    let after_text = String::from_utf8_lossy(after_bytes);
    let mut added = 0usize;
    let mut removed = 0usize;
    for line in diff_lines(&before_text, &after_text) {
        match line.kind {
            crate::core::optimize_apply::DiffKind::Add => added += 1,
            crate::core::optimize_apply::DiffKind::Del => removed += 1,
            crate::core::optimize_apply::DiffKind::Same => {}
        }
    }
    if added == 0 && removed == 0 {
        return "no line change".to_string();
    }
    format!("+{added} -{removed}")
}

/// The two findings counts the post-apply verification compares: friction
/// totals (transcript-derived, so an apply rarely moves them) and the unused
/// surface count (config-derived, so removing a surface moves it on the next
/// analyze). Both are plain counts, never file bodies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VerifySnapshot {
    pub friction: i64,
    pub unused: i64,
}

/// Fold a briefing's findings into the verification snapshot: every
/// friction category's count (global plus each project) and every unused
/// surface row (global plus each project).
pub fn snapshot_findings(findings: &Findings) -> VerifySnapshot {
    let mut friction: i64 = findings.friction_global.iter().map(|cat| cat.count).sum();
    let mut unused: i64 = findings.unused.len() as i64;
    for project in &findings.projects {
        friction += project.friction.iter().map(|cat| cat.count).sum::<i64>();
        unused += project.unused.len() as i64;
    }
    VerifySnapshot { friction, unused }
}

/// Render the post-apply trend-delta summary: the re-analyze counts, each
/// metric's before → after with its verdict, and the pointer to the full
/// `trend` comparison. Lower is better on both metrics (less friction, fewer
/// unused surfaces), so a drop reads `improved` and a rise `worsened`.
pub fn format_verify_summary(
    before: &VerifySnapshot,
    after: &VerifySnapshot,
    analyzed_sessions: usize,
    unchanged_sessions: usize,
) -> String {
    let mut out = format!(
        "post-apply verification: re-analyzed {analyzed_sessions} session(s) \
         ({unchanged_sessions} unchanged)\n"
    );
    out.push_str(&format!(
        "  friction: {} -> {} ({})\n",
        before.friction,
        after.friction,
        delta_verdict(before.friction, after.friction)
    ));
    out.push_str(&format!(
        "  unused surfaces: {} -> {} ({})\n",
        before.unused,
        after.unused,
        delta_verdict(before.unused, after.unused)
    ));
    out.push_str("run `saniwalens trend` to compare the usage windows.");
    out
}

/// One metric's verdict: which way the count moved. Boundary-pinned below:
/// equal reads `unchanged`, never `improved`.
fn delta_verdict(before: i64, after: i64) -> String {
    if after < before {
        format!("improved: {}", before - after)
    } else if after > before {
        format!("worsened: +{}", after - before)
    } else {
        "unchanged".to_string()
    }
}

/// The graceful failure line when the post-apply re-analyze (or the findings
/// re-read) fails: it names the reason, states the apply itself stands, and
/// points at the manual re-run — so a verification failure never reads as an
/// apply failure and never fails the command.
pub fn verify_unavailable(reason: &str) -> String {
    format!(
        "post-apply verification unavailable: {reason}; the apply itself stands — \
         run `saniwalens analyze` then `saniwalens trend` to verify manually."
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::optimize::{FrictionCat, ProjectFindings, SurfaceRef};

    fn entry(decision: Decision) -> AuditEntry {
        assemble_entry(
            EntryParts {
                timestamp: "2026-12-08T00:00:00Z".to_string(),
                plan_id: "cli-9f2ac401be77".to_string(),
                plan_sha256: "9f2ac401be779f2ac401be779f2ac401be779f2ac401be779f2ac401be779f2a"
                    .to_string(),
                target_path: "/tmp/example/.claude/settings.json".to_string(),
                diff_summary: "+3 -1".to_string(),
                advisor: "opencode".to_string(),
                harness: "opencode".to_string(),
                language: "en".to_string(),
            },
            decision,
        )
    }

    #[test]
    fn decisions_map_to_the_walkthrough_choice_letters() {
        assert_eq!(Decision::Applied.choice(), 'y');
        assert_eq!(Decision::Skipped.choice(), 'n');
        assert_eq!(Decision::Aborted.choice(), 'q');
    }

    #[test]
    fn decision_letters_parse_back_and_reject_anything_else() {
        assert_eq!(Decision::parse("y"), Some(Decision::Applied));
        assert_eq!(Decision::parse("n"), Some(Decision::Skipped));
        assert_eq!(Decision::parse("q"), Some(Decision::Aborted));
        assert_eq!(Decision::parse("Y"), None);
        assert_eq!(Decision::parse("yes"), None);
        assert_eq!(Decision::parse(""), None);
    }

    #[test]
    fn a_json_line_round_trips_every_field() {
        for decision in [Decision::Applied, Decision::Skipped, Decision::Aborted] {
            let parsed = parse_json_line(&to_json_line(&entry(decision))).unwrap();
            assert_eq!(parsed, entry(decision));
        }
    }

    #[test]
    fn the_decision_rides_as_its_choice_letter() {
        let line = to_json_line(&entry(Decision::Skipped));
        let value: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value["decision"], "n");
    }

    #[test]
    fn a_line_with_an_unknown_decision_fails_loudly() {
        let mut value: serde_json::Value =
            serde_json::from_str(&to_json_line(&entry(Decision::Applied))).unwrap();
        value["decision"] = serde_json::Value::String("x".to_string());
        let err = parse_json_line(&value.to_string()).unwrap_err();
        assert!(format!("{err}").contains('y'), "{err}");
    }

    #[test]
    fn a_line_with_a_malformed_plan_hash_fails_closed() {
        let mut value: serde_json::Value =
            serde_json::from_str(&to_json_line(&entry(Decision::Applied))).unwrap();
        value["plan_sha256"] = serde_json::Value::String("short".to_string());
        assert!(parse_json_line(&value.to_string()).is_err());
    }

    #[test]
    fn extra_fields_never_land_in_the_entry() {
        // The log is append-only and forward-tolerant: a future writer's
        // extra field parses today and is dropped, never misread.
        let mut value: serde_json::Value =
            serde_json::from_str(&to_json_line(&entry(Decision::Applied))).unwrap();
        value["extra"] = serde_json::Value::Bool(true);
        let parsed = parse_json_line(&value.to_string()).unwrap();
        assert_eq!(parsed, entry(Decision::Applied));
    }

    #[test]
    fn non_json_fails_as_json_not_schema() {
        let err = parse_json_line("not json at all").unwrap_err();
        assert!(matches!(err, AuditParseError::Json(_)), "{err}");
    }

    #[test]
    fn plan_ids_carry_the_source_and_a_short_hash() {
        let id = plan_id_for("cli", &"9f2ac401be779f2ac401be77".repeat(3)[..64]);
        assert_eq!(id, "cli-9f2ac401be77");
    }

    #[test]
    fn diff_summary_counts_adds_and_deletes() {
        assert_eq!(
            summarize_bytes(b"a\nb\nc\n", Some(b"a\nB\nc\nd\n")),
            "+2 -1"
        );
    }

    #[test]
    fn diff_summary_of_identical_bytes_is_no_change() {
        assert_eq!(summarize_bytes(b"a\n", Some(b"a\n")), "no line change");
    }

    #[test]
    fn diff_summary_names_a_new_file_and_a_deletion() {
        assert_eq!(summarize_bytes(b"", Some(b"a\nb\n")), "new file (+2)");
        assert_eq!(
            summarize_bytes(b"a\nb\n", None),
            "deleted (2 line(s) removed)"
        );
    }

    #[test]
    fn diff_summary_of_empty_to_empty_is_no_change() {
        assert_eq!(summarize_bytes(b"", Some(b"")), "new file (+0)");
    }

    fn findings_with(friction: i64, unused: usize) -> Findings {
        Findings {
            friction_global: vec![FrictionCat {
                label: "path-not-found".to_string(),
                count: friction,
                projects: 1,
                by_tool: vec![],
                examples: vec![],
            }],
            unused: (0..unused)
                .map(|i| SurfaceRef {
                    kind: "skill".to_string(),
                    id: format!("s{i}"),
                    startup_tokens: Some(1),
                    on_demand_tokens: None,
                })
                .collect(),
            projects: vec![ProjectFindings {
                project: "alpha".to_string(),
                root: String::new(),
                friction: vec![],
                thrash: vec![],
                unused: vec![],
                always_on_heavy: vec![],
            }],
            ..Default::default()
        }
    }

    #[test]
    fn snapshot_folds_global_and_project_counts() {
        let mut findings = findings_with(10, 2);
        findings.projects[0].friction.push(FrictionCat {
            label: "timeout".to_string(),
            count: 5,
            projects: 1,
            by_tool: vec![],
            examples: vec![],
        });
        findings.projects[0].unused.push(SurfaceRef {
            kind: "skill".to_string(),
            id: "deploy".to_string(),
            startup_tokens: Some(1),
            on_demand_tokens: None,
        });
        let snapshot = snapshot_findings(&findings);
        assert_eq!(
            snapshot,
            VerifySnapshot {
                friction: 15,
                unused: 3,
            }
        );
    }

    #[test]
    fn verify_summary_marks_improved_worsened_and_unchanged() {
        let summary = format_verify_summary(
            &VerifySnapshot {
                friction: 12,
                unused: 3,
            },
            &VerifySnapshot {
                friction: 12,
                unused: 2,
            },
            40,
            39,
        );
        assert!(
            summary.contains("friction: 12 -> 12 (unchanged)"),
            "{summary}"
        );
        assert!(
            summary.contains("unused surfaces: 3 -> 2 (improved"),
            "{summary}"
        );
        assert!(summary.contains("saniwalens trend"), "{summary}");
    }

    #[test]
    fn verify_summary_marks_a_worsened_metric() {
        let summary = format_verify_summary(
            &VerifySnapshot {
                friction: 5,
                unused: 1,
            },
            &VerifySnapshot {
                friction: 9,
                unused: 1,
            },
            10,
            0,
        );
        assert!(
            summary.contains("friction: 5 -> 9 (worsened: +4)"),
            "{summary}"
        );
    }

    #[test]
    fn verify_summary_of_two_empty_snapshots_is_unchanged_not_improved() {
        // Boundary: nothing measured on either side is `unchanged`, never a
        // success story.
        let summary = format_verify_summary(
            &VerifySnapshot {
                friction: 0,
                unused: 0,
            },
            &VerifySnapshot {
                friction: 0,
                unused: 0,
            },
            0,
            0,
        );
        assert!(summary.contains("(unchanged)"), "{summary}");
        assert!(!summary.contains("improved"), "{summary}");
    }

    #[test]
    fn verify_unavailable_names_the_reason_and_keeps_the_apply() {
        let line = verify_unavailable("the store is locked");
        assert!(line.contains("the store is locked"), "{line}");
        assert!(line.contains("the apply itself stands"), "{line}");
        assert!(line.contains("saniwalens analyze"), "{line}");
    }
}
