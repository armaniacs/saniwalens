//! The redacted export bundle, outside-in
//! (`pbi/2026-12-05-11-feat-cli-export.md`).
//!
//! `saniwalens export` assembles the same typed view payloads the retired web
//! snapshot embedded and scrubs them with the snapshot's redaction policy, so
//! the bundle is shareable. Every fixture is synthetic (a scratch HOME the
//! binary resolves its store from, plus a scratch store file); no harness
//! binary is ever spawned.

use std::path::Path;

mod common;
use common::{ScratchDir, run_cli};
use saniwalens::store::{OpenMode, Store};

/// A synthetic home sandbox: `HOME`, `XDG_STATE_HOME`, and `XDG_CONFIG_HOME`
/// all point into scratch space, so the binary under test never touches the
/// real home or the real store.
fn sandbox(name: &str) -> ScratchDir {
    ScratchDir::new("saniwalens-export-e2e", name)
}

/// An empty but valid store file: schema without rows, so the export reads
/// shape without any fixture data.
fn seed_empty_db(path: &Path) {
    Store::open(path, OpenMode::ReadWrite).unwrap();
}

fn stdout_of(output: &std::process::Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn export_json_carries_the_snapshot_views_redacted() {
    let home = sandbox("empty-views");
    let db = home.join("store.db");
    seed_empty_db(&db);
    let out = run_cli(
        &home,
        &["export", "--db", db.to_str().unwrap(), "--format", "json"],
        &[],
    );
    assert!(
        out.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json: serde_json::Value = serde_json::from_str(&stdout_of(&out)).unwrap();
    assert_eq!(json["meta"]["redacted"], true);
    for view in ["sessions", "overhead", "waste", "inventory", "failures"] {
        assert!(
            json["views"][view].is_object(),
            "the bundle carries {view}: {json}"
        );
    }
}

#[test]
fn export_table_summarizes_without_the_bundle() {
    let home = sandbox("table-summary");
    let db = home.join("store.db");
    seed_empty_db(&db);
    let out = run_cli(&home, &["export", "--db", db.to_str().unwrap()], &[]);
    assert!(
        out.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("redacted"),
        "the summary names the guarantee"
    );
    assert!(!stdout.contains("\"views\""), "the table stays a summary");
}
