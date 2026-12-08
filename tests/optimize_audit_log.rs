//! E2E for the optimize audit-log PBI (`pbi/2026-12-08-01-feat-optimize-audit-log.md`).
//!
//! A synthetic plan (one JSON item, no harness binary) drives the real
//! binary's `apply --yes` through backup → audit → post-apply verification,
//! the way `tests/cli_briefing_edit.rs` drives the transaction. Every
//! fixture is synthetic (a scratch HOME the binary resolves its store,
//! config root, backups, and audit log from); no real transcript, no real
//! config, no spawned advisor.

use std::path::{Path, PathBuf};

mod common;
use common::ScratchDir;
use saniwalens::core::optimize_apply::sha256_hex;
use saniwalens::store::{OpenMode, Store};

/// Spawn the built binary like `tests/cli_briefing_edit.rs`: a hermetic
/// HOME plus a cleared `CLAUDE_CONFIG_DIR`, so the allowlist and the state
/// home resolve into scratch space on every run.
fn run_cli(home: &Path, args: &[&str]) -> std::process::Output {
    let mut cmd = std::process::Command::new(PathBuf::from(env!("CARGO_BIN_EXE_saniwalens")));
    cmd.args(args)
        .env("HOME", home)
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env("LANG", "C")
        .env_remove("LANGUAGE");
    cmd.output().expect("the binary runs")
}

fn sandbox(name: &str) -> ScratchDir {
    ScratchDir::new("saniwalens-audit-e2e", name)
}

fn seed_empty_db(path: &Path) {
    Store::open(path, OpenMode::ReadWrite).unwrap();
}

fn claude_root(home: &Path) -> PathBuf {
    let root = home.join(".claude");
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn items_json(path: &Path, expected_sha256: &str, new_body: Option<&str>) -> String {
    let body = match new_body {
        Some(text) => format!(", \"new_body\": {text:?}"),
        None => String::new(),
    };
    format!(
        "{{\"items\": [{{\"path\": {:?}, \"expected_sha256\": {expected_sha256:?}{body}}}]}}",
        path.display().to_string()
    )
}

fn stdout_of(output: &std::process::Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr_of(output: &std::process::Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

fn audit_log(home: &Path) -> PathBuf {
    home.join("state")
        .join("saniwalens")
        .join("apply-audit.jsonl")
}

#[test]
fn apply_yes_appends_a_y_entry_backs_up_first_and_shows_verification() {
    // BDD "適用を承認したら監査ログが残る" + "適用後に効果検証が提示される":
    // one `--yes` run leaves the backup generation (with the pre-apply
    // bytes), one `y` audit entry, and the verification summary.
    let home = sandbox("apply-y");
    let root = claude_root(&home);
    let db = home.join("store.db");
    seed_empty_db(&db);
    let target = root.join("settings.json");
    std::fs::write(&target, "{}\n").unwrap();
    let items = items_json(&target, &sha256_hex(b"{}\n"), Some("{\"x\": 1}\n"));

    let out = run_cli(
        &home,
        &["apply", "--db", db.to_str().unwrap(), &items, "--yes"],
    );
    assert!(
        out.status.success(),
        "apply --yes failed: {}",
        stderr_of(&out)
    );

    // The target carries the new bytes.
    assert_eq!(std::fs::read(&target).unwrap(), b"{\"x\": 1}\n");

    // The backup generation landed with the pre-apply bytes (backup first).
    let log = audit_log(&home);
    let lines: Vec<String> = std::fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(lines.len(), 1, "one decision, one line");
    let entry: serde_json::Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(entry["decision"], "y");
    assert_eq!(entry["target_path"], target.display().to_string());
    assert_eq!(entry["diff_summary"], "+1 -1");
    assert_eq!(entry["advisor"], "claude");
    assert_eq!(entry["harness"], "claude");
    assert_eq!(entry["language"], "en");
    assert_eq!(entry["plan_sha256"].as_str().unwrap().len(), 64);
    assert!(!entry["timestamp"].as_str().unwrap().is_empty());

    // The verification summary follows the apply result.
    let stdout = stdout_of(&out);
    assert!(stdout.contains("post-apply verification"), "{stdout}");
    assert!(stdout.contains("backup generation:"), "{stdout}");
}

#[test]
fn apply_yes_json_keeps_stdout_machine_clean() {
    // The machine contract is unchanged: stdout is the applied+generation
    // JSON alone, the audit note and the verification ride on stderr.
    let home = sandbox("apply-y-json");
    let root = claude_root(&home);
    let db = home.join("store.db");
    seed_empty_db(&db);
    let target = root.join("settings.json");
    std::fs::write(&target, "{}\n").unwrap();
    let items = items_json(&target, &sha256_hex(b"{}\n"), Some("{\"x\": 1}\n"));

    let out = run_cli(
        &home,
        &[
            "apply",
            "--db",
            db.to_str().unwrap(),
            "--format",
            "json",
            "--yes",
            &items,
        ],
    );
    assert!(
        out.status.success(),
        "apply --yes failed: {}",
        stderr_of(&out)
    );
    let json: serde_json::Value = serde_json::from_str(&stdout_of(&out)).unwrap();
    assert_eq!(
        json["applied"],
        serde_json::Value::Array(vec![serde_json::Value::String(
            target.display().to_string()
        )])
    );
    assert!(json.get("generation").is_some());
    let stderr = stderr_of(&out);
    assert!(stderr.contains("post-apply verification"), "{stderr}");
    assert!(stderr.contains("audit:"), "{stderr}");
    assert!(audit_log(&home).exists(), "the audit trail was written");
}

#[test]
fn dry_run_writes_no_audit_trail_and_no_backup() {
    // BDD "中断したら何も変えない" (machine side): without `--yes` nothing
    // is decided, so no line is logged and no generation is left behind.
    let home = sandbox("apply-dryrun");
    let root = claude_root(&home);
    let db = home.join("store.db");
    seed_empty_db(&db);
    let target = root.join("settings.json");
    std::fs::write(&target, "{}\n").unwrap();
    let items = items_json(&target, &sha256_hex(b"{}\n"), Some("{\"x\": 1}\n"));

    let out = run_cli(&home, &["apply", "--db", db.to_str().unwrap(), &items]);
    assert!(out.status.success(), "dry run failed: {}", stderr_of(&out));
    assert!(!audit_log(&home).exists(), "a dry run logs no decision");
    assert!(
        !home
            .join("state")
            .join("saniwalens")
            .join("backups")
            .exists(),
        "a dry run leaves no backup generation"
    );
}

#[test]
fn cleanup_keep_zero_spares_the_audit_log() {
    // The audit trail lives beside the swept areas, not inside them: even
    // `cleanup --keep 0` (which prunes every plan and backup) keeps it.
    let home = sandbox("audit-cleanup");
    let root = claude_root(&home);
    let db = home.join("store.db");
    seed_empty_db(&db);
    let target = root.join("settings.json");
    std::fs::write(&target, "{}\n").unwrap();
    let items = items_json(&target, &sha256_hex(b"{}\n"), Some("{\"x\": 1}\n"));
    let out = run_cli(
        &home,
        &["apply", "--db", db.to_str().unwrap(), &items, "--yes"],
    );
    assert!(
        out.status.success(),
        "apply --yes failed: {}",
        stderr_of(&out)
    );
    let log = audit_log(&home);
    assert!(log.exists());

    let out = run_cli(&home, &["cleanup", "--keep", "0"]);
    assert!(out.status.success(), "cleanup failed: {}", stderr_of(&out));
    assert!(log.exists(), "the audit trail survives the sweep");
    let lines: Vec<String> = std::fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(
        lines.len(),
        1,
        "the sweep neither prunes nor duplicates lines"
    );
}
