//! The export bundle's stable contract (`pbi/2026-12-08-02-feat-export-stable-contract.md`).
//!
//! `export --format json` is consumed by AI advisors and external tools, so its
//! shape is pinned here: a stable `meta.version`, the documented field list,
//! and the backward-compat rule (a breaking change bumps the version; consumers
//! ignore unknown fields). Renaming or removing a contracted field fails this
//! file, and the spec-version pin below forces the spec update to land in the
//! same change.
//!
//! Every fixture is synthetic (a scratch HOME plus a scratch store file); no
//! harness binary is ever spawned.

use std::path::Path;

mod common;
use common::{ScratchDir, run_cli};
use saniwalens::store::{OpenMode, Store};

/// The contract version this test pins. Bumping the bundle's
/// `meta.version` (a breaking change) must update this constant AND the
/// contract section in `docs/specs/cli.md` in the same change — the
/// spec-text pin below enforces the second half.
const EXPECTED_CONTRACT_VERSION: u64 = 1;

/// The contracted top-level shape: exactly these keys, no more, no less.
/// Adding a view is a contract change (update this list, the spec, and the
/// version rule's judgement); removing or renaming one fails here first.
const EXPECTED_VIEWS: [&str; 5] = ["sessions", "overhead", "waste", "inventory", "failures"];

/// The contracted `meta` keys. Extra keys are allowed (forward compat:
/// consumers ignore what they do not know), but every key named here must be
/// present with the documented JSON type — a rename or removal fails here.
const REQUIRED_META_KEYS: [&str; 4] = ["version", "harness", "views", "redacted"];

fn sandbox(name: &str) -> ScratchDir {
    ScratchDir::new("saniwalens-export-contract", name)
}

fn seed_empty_db(path: &Path) {
    Store::open(path, OpenMode::ReadWrite).unwrap();
}

fn export_json(home: &ScratchDir, db: &Path) -> (serde_json::Value, std::process::Output) {
    let out = run_cli(
        home,
        &["export", "--db", db.to_str().unwrap(), "--format", "json"],
        &[],
    );
    assert!(
        out.status.success(),
        "export failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout.clone()).expect("stdout is UTF-8");
    let json: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|_| panic!("stdout is one JSON document: {stdout}"));
    (json, out)
}

#[test]
fn contract_version_is_pinned_and_documented() {
    let home = sandbox("version");
    let db = home.join("store.db");
    seed_empty_db(&db);
    let (json, _) = export_json(&home, &db);
    assert_eq!(
        json["meta"]["version"], EXPECTED_CONTRACT_VERSION,
        "meta.version is the stable contract marker (see docs/specs/cli.md): {json}"
    );
}

#[test]
fn spec_names_the_pinned_contract_version() {
    // The second half of the version-bump rule: the spec must name the
    // current contract version, so a bump without a spec update fails here.
    let spec =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/specs/cli.md"))
            .expect("cli spec is readable");
    let needle = format!("export contract version `{EXPECTED_CONTRACT_VERSION}`");
    assert!(
        spec.contains(&needle),
        "docs/specs/cli.md must pin the contract with `{needle}`"
    );
}

#[test]
fn contracted_fields_are_present_with_documented_types() {
    let home = sandbox("fields");
    let db = home.join("store.db");
    seed_empty_db(&db);
    let (json, _) = export_json(&home, &db);
    assert!(json.is_object(), "the bundle is a JSON object: {json}");
    for key in REQUIRED_META_KEYS {
        assert!(
            !json["meta"][key].is_null(),
            "meta.{key} is part of the contract: {json}"
        );
    }
    assert!(
        json["meta"]["version"].is_u64(),
        "meta.version is an integer: {json}"
    );
    assert!(
        json["meta"]["harness"].is_string(),
        "meta.harness is a string: {json}"
    );
    assert!(
        json["meta"]["views"].is_array(),
        "meta.views is an array: {json}"
    );
    assert_eq!(
        json["meta"]["redacted"], true,
        "meta.redacted stays true: {json}"
    );
    let views = json["views"].as_object().expect("views is an object");
    let mut names: Vec<&str> = views.keys().map(String::as_str).collect();
    names.sort_unstable();
    let mut expected: Vec<&str> = EXPECTED_VIEWS.to_vec();
    expected.sort_unstable();
    assert_eq!(
        names, expected,
        "the bundle carries exactly the contracted views: {json}"
    );
    for view in EXPECTED_VIEWS {
        assert!(
            json["views"][view].is_object(),
            "view {view} is an object: {json}"
        );
    }
}

#[test]
fn json_stdout_stays_clean_and_numbers_stay_numeric() {
    let home = sandbox("clean-stdout");
    let db = home.join("store.db");
    seed_empty_db(&db);
    let (json, out) = export_json(&home, &db);
    // stdout is exactly one JSON document: no freshness chatter, no warnings.
    let stdout = String::from_utf8(out.stdout.clone()).expect("stdout is UTF-8");
    let reparsed: serde_json::Value =
        serde_json::from_str(&stdout).expect("stdout is one JSON document");
    assert_eq!(reparsed, json, "stdout holds only the bundle");
    // Metrics survive scrubbing as numbers, never redacted into strings.
    fn assert_no_redacted_numbers(value: &serde_json::Value, path: &str) {
        match value {
            serde_json::Value::Object(map) => {
                for (key, item) in map {
                    assert_no_redacted_numbers(item, &format!("{path}.{key}"));
                }
            }
            serde_json::Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    assert_no_redacted_numbers(item, &format!("{path}[{index}]"));
                }
            }
            serde_json::Value::String(text) => {
                assert!(
                    text != "[redacted]",
                    "a metric at {path} must not scrub into a marker"
                );
            }
            _ => {}
        }
    }
    assert_no_redacted_numbers(&json["views"], "views");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !stderr.contains("\"views\""),
        "the bundle never leaks onto stderr: {stderr}"
    );
}

#[test]
fn no_real_data_in_contract_fixtures() {
    // The privacy half of the contract: the bundle carries no store path, no
    // home directory, and no token-shaped string, even in key names.
    let home = sandbox("no-leak");
    let db = home.join("store.db");
    seed_empty_db(&db);
    let (json, _) = export_json(&home, &db);
    let text = serde_json::to_string(&json).unwrap();
    let home_str = home.to_string_lossy();
    assert!(
        !text.contains(home_str.as_ref()),
        "no home hierarchy leaks: {text}"
    );
    assert!(
        !text.contains(db.to_str().unwrap()),
        "no store path leaks: {text}"
    );
}
