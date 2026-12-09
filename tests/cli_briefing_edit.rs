//! The briefing/guide edit subcommands, outside-in
//! (`pbi/2026-12-05-12-feat-cli-briefing-edit.md`).
//!
//! `saniwalens apply` and `saniwalens rollback` are the scriptable,
//! non-interactive counterparts to the `tui` guide and the native GUI's
//! cleanup-screen restore (the retired web optimize workflow served the same
//! transaction; its wording is now owned by this CLI):
//! items arrive as JSON via an argument or stdin, and both commands run the
//! very same transaction the GUI runs
//! (`cli::optimize_transact::{dry_run_apply, apply_selected,
//! rollback_generation}`). Every fixture is synthetic (a scratch HOME the
//! binary resolves its store, config root, and backups from); no harness
//! binary is ever spawned.

use std::path::{Path, PathBuf};

mod common;
use common::ScratchDir;
use saniwalens::core::optimize_apply::sha256_hex;
use saniwalens::store::{OpenMode, Store};

/// Spawn the built binary like `common::run_cli`, but additionally drop
/// `CLAUDE_CONFIG_DIR` from the child's environment: the allowlist resolves
/// the harness global root from that variable when it names a non-empty
/// path (the same rule the shared transaction lives by), so an ambient setting on
/// the developer's machine would otherwise leak the real config root into
/// these hermetic fixtures.
fn run_briefing(home: &Path, args: &[&str], locale: &[(&str, &str)]) -> std::process::Output {
    let mut cmd = std::process::Command::new(PathBuf::from(env!("CARGO_BIN_EXE_saniwalens")));
    cmd.args(args)
        .env("HOME", home)
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env_remove("LANG")
        .env_remove("LANGUAGE");
    for (key, value) in locale {
        cmd.env(key, value);
    }
    cmd.output().expect("the binary runs")
}

/// `run_briefing` with the C locale the other suites pass explicitly.
fn run_cli(home: &Path, args: &[&str]) -> std::process::Output {
    run_briefing(home, args, &[("LANG", "C")])
}

/// A synthetic home sandbox: `HOME`, `XDG_STATE_HOME`, and `XDG_CONFIG_HOME`
/// all point into scratch space, so the binary under test never touches the
/// real home, the real config dir, or the real backups.
fn sandbox(name: &str) -> ScratchDir {
    ScratchDir::new("saniwalens-briefing-e2e", name)
}

/// An empty but valid store file: schema without rows, so reads resolve
/// project roots to nothing and the harness global root alone bounds the
/// allowlist — exactly the no-projects shape with no
/// projects.
fn seed_empty_db(path: &Path) {
    Store::open(path, OpenMode::ReadWrite).unwrap();
}

/// The harness global root in this sandbox (`claude` → `$HOME/.claude`),
/// created so the allowlist can resolve it.
fn claude_root(home: &Path) -> PathBuf {
    let root = home.join(".claude");
    std::fs::create_dir_all(&root).unwrap();
    root
}

fn stdout_of(output: &std::process::Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr_of(output: &std::process::Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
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

#[test]
fn apply_help_names_the_guide_role_split() {
    let home = sandbox("apply-help");
    let out = run_cli(&home, &["apply", "--help"]);
    assert!(out.status.success(), "apply --help failed");
    let help = stdout_of(&out);
    assert!(
        help.contains("--yes"),
        "the confirm vocabulary is advertised: {help}"
    );
    assert!(
        help.contains("tui"),
        "the interactive guide stays named as the other route: {help}"
    );
    assert!(
        help.contains("briefing"),
        "the workflow the items come from is named: {help}"
    );
}

#[test]
fn rollback_help_names_the_confirm_flag() {
    let home = sandbox("rollback-help");
    let out = run_cli(&home, &["rollback", "--help"]);
    assert!(out.status.success(), "rollback --help failed");
    let help = stdout_of(&out);
    assert!(
        help.contains("--yes"),
        "the confirm vocabulary is advertised: {help}"
    );
    assert!(
        help.contains("--confirm-external"),
        "the drift-confirm flag mirrors the shared vocabulary: {help}"
    );
}

#[test]
fn apply_without_yes_validates_and_writes_nothing() {
    let home = sandbox("apply-dryrun");
    let root = claude_root(&home);
    let db = home.join("store.db");
    seed_empty_db(&db);
    let target = root.join("settings.json");
    std::fs::write(&target, "{}\n").unwrap();
    let before = std::fs::read(&target).unwrap();
    let items = items_json(&target, &sha256_hex(&before), Some("{\"x\": 1}\n"));

    let out = run_cli(
        &home,
        &[
            "apply",
            "--db",
            db.to_str().unwrap(),
            "--format",
            "json",
            &items,
        ],
    );
    assert!(
        out.status.success(),
        "dry-run apply failed: {}",
        stderr_of(&out)
    );
    let json: serde_json::Value = serde_json::from_str(&stdout_of(&out)).unwrap();
    assert_eq!(json["dry_run"], true);
    assert_eq!(
        json["would_apply"],
        serde_json::json!([target.display().to_string()])
    );
    assert_eq!(
        std::fs::read(&target).unwrap(),
        before,
        "a dry run writes nothing"
    );
}

#[test]
fn apply_with_yes_writes_and_leaves_a_generation() {
    let home = sandbox("apply-exec");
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
        serde_json::json!([target.display().to_string()])
    );
    let generation = PathBuf::from(json["generation"].as_str().unwrap());
    assert!(
        generation.is_dir(),
        "the apply leaves its backup generation behind: {generation:?}"
    );
    assert_eq!(
        std::fs::read(&target).unwrap(),
        b"{\"x\": 1}\n",
        "the target carries the new bytes"
    );
}

#[test]
fn apply_round_trips_items_on_stdin() {
    let home = sandbox("apply-stdin");
    let root = claude_root(&home);
    let db = home.join("store.db");
    seed_empty_db(&db);
    let target = root.join("settings.json");
    std::fs::write(&target, "{}\n").unwrap();
    let items = items_json(&target, &sha256_hex(b"{}\n"), Some("{\"x\": 2}\n"));

    let mut cmd = std::process::Command::new(PathBuf::from(env!("CARGO_BIN_EXE_saniwalens")));
    cmd.args(["apply", "--db", db.to_str().unwrap(), "--yes"])
        .env("HOME", &*home)
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env_remove("LANG")
        .env_remove("LANGUAGE")
        .env("LANG", "C");
    use std::io::Write;
    let mut child = cmd
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("the binary runs");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(items.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "stdin apply failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(std::fs::read(&target).unwrap(), b"{\"x\": 2}\n");
}

#[test]
fn apply_rejects_outside_paths_like_the_shared_transaction() {
    let home = sandbox("apply-outside");
    let _root = claude_root(&home);
    let db = home.join("store.db");
    seed_empty_db(&db);
    // Outside every root: the binary's own temp-adjacent scratch target.
    let outside = home.join("elsewhere.json");
    std::fs::write(&outside, "{}\n").unwrap();
    let items = items_json(&outside, &sha256_hex(b"{}\n"), Some("{}\n"));

    let out = run_cli(
        &home,
        &["apply", "--db", db.to_str().unwrap(), "--yes", &items],
    );
    assert!(!out.status.success(), "an outside path must be refused");
    assert!(
        stderr_of(&out).contains("not_allowed"),
        "the refusal mirrors POST /api/optimize/apply (forbidden/not_allowed): {}",
        stderr_of(&out)
    );
    assert!(stdout_of(&out).is_empty(), "a refusal leaves stdout empty");
}

#[test]
fn apply_rejects_checksum_drift_like_the_shared_transaction() {
    let home = sandbox("apply-drift");
    let root = claude_root(&home);
    let db = home.join("store.db");
    seed_empty_db(&db);
    let target = root.join("settings.json");
    std::fs::write(&target, "{}\n").unwrap();
    let items = items_json(&target, &sha256_hex(b"stale preview"), Some("{}\n"));

    let out = run_cli(
        &home,
        &["apply", "--db", db.to_str().unwrap(), "--yes", &items],
    );
    assert!(!out.status.success(), "a stale preview must be refused");
    assert!(
        stderr_of(&out).contains("a file changed since the preview; nothing was written"),
        "the refusal mirrors POST /api/optimize/apply (file_changed_since_preview): {}",
        stderr_of(&out)
    );
    assert_eq!(std::fs::read(&target).unwrap(), b"{}\n");
}

#[test]
fn apply_rejects_empty_items_like_the_shared_transaction() {
    let home = sandbox("apply-empty");
    let _root = claude_root(&home);
    let db = home.join("store.db");
    seed_empty_db(&db);

    let out = run_cli(
        &home,
        &[
            "apply",
            "--db",
            db.to_str().unwrap(),
            "--yes",
            "{\"items\": []}",
        ],
    );
    assert!(!out.status.success(), "empty items must be refused");
    assert!(
        stderr_of(&out).contains("expected at least one item to apply"),
        "the refusal mirrors POST /api/optimize/apply (empty_items): {}",
        stderr_of(&out)
    );
}

#[test]
fn apply_rejects_relative_paths_like_the_shared_transaction() {
    let home = sandbox("apply-relative");
    let _root = claude_root(&home);
    let db = home.join("store.db");
    seed_empty_db(&db);

    let out = run_cli(
        &home,
        &[
            "apply",
            "--db",
            db.to_str().unwrap(),
            "--yes",
            "{\"items\": [{\"path\": \"settings.json\", \"expected_sha256\": \"abc\"}]}",
        ],
    );
    assert!(!out.status.success(), "a relative path must be refused");
    assert!(
        stderr_of(&out).contains("every item path must be absolute"),
        "the refusal mirrors POST /api/optimize/apply (invalid_path): {}",
        stderr_of(&out)
    );
}

#[test]
fn apply_rejects_duplicate_targets_like_the_shared_transaction() {
    let home = sandbox("apply-duplicate");
    let root = claude_root(&home);
    let db = home.join("store.db");
    seed_empty_db(&db);
    let target = root.join("settings.json");
    std::fs::write(&target, "{}\n").unwrap();
    let hash = sha256_hex(b"{}\n");
    let items = format!(
        "{{\"items\": [{{\"path\": {:?}, \"expected_sha256\": {hash:?}, \"new_body\": \"a\"}}, {{\"path\": {:?}, \"expected_sha256\": {hash:?}, \"new_body\": \"b\"}}]}}",
        target.display().to_string(),
        target.display().to_string()
    );

    let out = run_cli(
        &home,
        &["apply", "--db", db.to_str().unwrap(), "--yes", &items],
    );
    assert!(!out.status.success(), "a duplicate target must be refused");
    assert!(
        stderr_of(&out).contains("one path is named twice in one batch"),
        "the refusal mirrors POST /api/optimize/apply (duplicate_target): {}",
        stderr_of(&out)
    );
    assert_eq!(std::fs::read(&target).unwrap(), b"{}\n");
}

#[test]
fn rollback_without_yes_lists_and_writes_nothing() {
    let home = sandbox("rollback-preview");
    let root = claude_root(&home);
    let db = home.join("store.db");
    seed_empty_db(&db);
    let target = root.join("settings.json");
    std::fs::write(&target, "{}\n").unwrap();
    let items = items_json(&target, &sha256_hex(b"{}\n"), Some("{\"x\": 1}\n"));
    let applied = run_cli(
        &home,
        &[
            "apply",
            "--db",
            db.to_str().unwrap(),
            "--yes",
            "--format",
            "json",
            &items,
        ],
    );
    assert!(applied.status.success(), "setup apply failed");
    let generation =
        serde_json::from_str::<serde_json::Value>(&stdout_of(&applied)).unwrap()["generation"]
            .as_str()
            .unwrap()
            .to_string();
    std::fs::write(&target, "{\"drifted\": true}\n").unwrap();

    let out = run_cli(
        &home,
        &[
            "rollback",
            "--db",
            db.to_str().unwrap(),
            "--generation",
            &generation,
            "--format",
            "json",
        ],
    );
    assert!(
        out.status.success(),
        "rollback preview failed: {}",
        stderr_of(&out)
    );
    let json: serde_json::Value = serde_json::from_str(&stdout_of(&out)).unwrap();
    assert_eq!(
        json["would_restore"],
        serde_json::json!([target.display().to_string()])
    );
    assert_eq!(
        std::fs::read(&target).unwrap(),
        b"{\"drifted\": true}\n",
        "a preview restores nothing"
    );
}

#[test]
fn rollback_with_yes_restores_and_matches_the_shared_shape() {
    let home = sandbox("rollback-exec");
    let root = claude_root(&home);
    let db = home.join("store.db");
    seed_empty_db(&db);
    let target = root.join("settings.json");
    std::fs::write(&target, "{}\n").unwrap();
    let items = items_json(&target, &sha256_hex(b"{}\n"), Some("{\"x\": 1}\n"));
    let applied = run_cli(
        &home,
        &[
            "apply",
            "--db",
            db.to_str().unwrap(),
            "--yes",
            "--format",
            "json",
            &items,
        ],
    );
    assert!(applied.status.success(), "setup apply failed");
    let generation =
        serde_json::from_str::<serde_json::Value>(&stdout_of(&applied)).unwrap()["generation"]
            .as_str()
            .unwrap()
            .to_string();

    let out = run_cli(
        &home,
        &[
            "rollback",
            "--db",
            db.to_str().unwrap(),
            "--yes",
            "--generation",
            &generation,
            "--format",
            "json",
        ],
    );
    assert!(
        out.status.success(),
        "rollback --yes failed: {}",
        stderr_of(&out)
    );
    let json: serde_json::Value = serde_json::from_str(&stdout_of(&out)).unwrap();
    assert_eq!(
        json["restored"],
        serde_json::json!([target.display().to_string()])
    );
    assert_eq!(json["generation"], serde_json::json!(generation));
    assert_eq!(
        std::fs::read(&target).unwrap(),
        b"{}\n",
        "the target carries its pre-apply bytes again"
    );
}

#[test]
fn rollback_rejects_unknown_generations_like_the_shared_transaction() {
    let home = sandbox("rollback-missing");
    let _root = claude_root(&home);
    let db = home.join("store.db");
    seed_empty_db(&db);
    let missing = home
        .join("state")
        .join("saniwalens")
        .join("backups")
        .join("nope");
    std::fs::create_dir_all(missing.parent().unwrap()).unwrap();

    let out = run_cli(
        &home,
        &[
            "rollback",
            "--db",
            db.to_str().unwrap(),
            "--yes",
            "--generation",
            missing.to_str().unwrap(),
        ],
    );
    assert!(
        !out.status.success(),
        "a missing generation must be refused"
    );
    assert!(
        stderr_of(&out).contains("no backup generation at that path"),
        "the refusal carries the retired POST /api/optimize/rollback wording (generation_not_found): {}",
        stderr_of(&out)
    );
}

#[test]
fn rollback_rejects_external_generations_like_the_shared_transaction() {
    let home = sandbox("rollback-outside");
    let root = claude_root(&home);
    let db = home.join("store.db");
    seed_empty_db(&db);
    // A directory shaped like a generation, but outside the backups root.
    let external = root.join("external-generation");
    std::fs::create_dir_all(&external).unwrap();

    let out = run_cli(
        &home,
        &[
            "rollback",
            "--db",
            db.to_str().unwrap(),
            "--yes",
            "--generation",
            external.to_str().unwrap(),
        ],
    );
    assert!(
        !out.status.success(),
        "an external generation must be refused"
    );
    assert!(
        stderr_of(&out).contains("not_allowed"),
        "the refusal carries the retired POST /api/optimize/rollback wording (forbidden/not_allowed): {}",
        stderr_of(&out)
    );
}

#[test]
fn rollback_refuses_drift_without_confirm_like_the_shared_transaction() {
    let home = sandbox("rollback-drift");
    let root = claude_root(&home);
    let db = home.join("store.db");
    seed_empty_db(&db);
    let target = root.join("settings.json");
    std::fs::write(&target, "{}\n").unwrap();
    let items = items_json(&target, &sha256_hex(b"{}\n"), Some("{\"x\": 1}\n"));
    let applied = run_cli(
        &home,
        &[
            "apply",
            "--db",
            db.to_str().unwrap(),
            "--yes",
            "--format",
            "json",
            &items,
        ],
    );
    assert!(applied.status.success(), "setup apply failed");
    let generation =
        serde_json::from_str::<serde_json::Value>(&stdout_of(&applied)).unwrap()["generation"]
            .as_str()
            .unwrap()
            .to_string();
    std::fs::write(&target, "{\"drifted\": true}\n").unwrap();

    let refused = run_cli(
        &home,
        &[
            "rollback",
            "--db",
            db.to_str().unwrap(),
            "--yes",
            "--generation",
            &generation,
        ],
    );
    assert!(
        !refused.status.success(),
        "drift without --confirm-external must be refused"
    );
    assert!(
        stderr_of(&refused).contains("pass the confirm flag to restore over it"),
        "the refusal carries the retired POST /api/optimize/rollback wording (externally_modified): {}",
        stderr_of(&refused)
    );

    let confirmed = run_cli(
        &home,
        &[
            "rollback",
            "--db",
            db.to_str().unwrap(),
            "--yes",
            "--confirm-external",
            "--generation",
            &generation,
        ],
    );
    assert!(
        confirmed.status.success(),
        "rollback --confirm-external failed: {}",
        stderr_of(&confirmed)
    );
    assert_eq!(std::fs::read(&target).unwrap(), b"{}\n");
}
