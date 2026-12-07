//! The config read/write command, outside-in
//! (`pbi/2026-12-05-10-feat-cli-config-set.md`).
//!
//! `saniwalens config` reads the tool's own `config.toml` (no flags) or
//! rewrites it (`--default-harness` / `--language` / `--profile`), through
//! the same validation and line-preserving upsert the web `POST
//! /api/config` endpoint uses. Every fixture is synthetic (a scratch HOME
//! the binary resolves its config home from); no harness binary is ever
//! spawned and no store is ever needed.

use std::path::{Path, PathBuf};

mod common;
use common::{ScratchDir, run_cli};

/// A synthetic home sandbox: `HOME`, `XDG_STATE_HOME`, and `XDG_CONFIG_HOME`
/// all point into scratch space, so the binary under test never touches the
/// real home or the real config dir.
fn sandbox(name: &str) -> ScratchDir {
    ScratchDir::new("saniwalens-config-e2e", name)
}

fn stdout_of(output: &std::process::Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn config_path(home: &Path) -> PathBuf {
    home.join("config").join("saniwalens").join("config.toml")
}

#[test]
fn config_read_reports_missing_file_as_json() {
    let home = sandbox("read-missing");
    let out = run_cli(&home, &["config", "--format", "json"], &[]);
    assert!(
        out.status.success(),
        "config read failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json: serde_json::Value = serde_json::from_str(&stdout_of(&out)).unwrap();
    assert_eq!(json["exists"], false);
    assert!(json["default_harness"].is_null());
    assert_eq!(json["profiles"], serde_json::json!({}));
    assert_eq!(json["resolved_default_harness"], "claude");
    assert_eq!(json["resolved_language"], "en");
}

#[test]
fn config_write_persists_and_read_shows_it() {
    let home = sandbox("write-roundtrip");
    let set = run_cli(
        &home,
        &[
            "config",
            "--set",
            "default_harness=kilocode",
            "--set",
            "language=ja",
            "--format",
            "json",
        ],
        &[],
    );
    assert!(
        set.status.success(),
        "config write failed: {}",
        String::from_utf8_lossy(&set.stderr)
    );
    let written: serde_json::Value = serde_json::from_str(&stdout_of(&set)).unwrap();
    assert_eq!(written["default_harness"], "kilocode");
    assert_eq!(written["language"], "ja");

    let text = std::fs::read_to_string(config_path(&home)).unwrap();
    assert!(text.contains("default_harness = \"kilocode\""));
    assert!(text.contains("language = \"ja\""));

    let get = run_cli(&home, &["config", "--format", "json"], &[]);
    let read: serde_json::Value = serde_json::from_str(&stdout_of(&get)).unwrap();
    assert_eq!(read, written);
}

#[test]
fn config_write_rejects_unknown_harness_like_the_web_endpoint() {
    let home = sandbox("write-invalid");
    let out = run_cli(&home, &["config", "--set", "default_harness=borg"], &[]);
    assert!(!out.status.success(), "an unknown harness must fail");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("unknown harness 'borg'"),
        "the CLI rejects with the web endpoint's wording: {stderr}"
    );
    assert!(
        !config_path(&home).exists(),
        "a refused write leaves no config file behind"
    );
}
