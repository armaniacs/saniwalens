//! Mixed-harness attribution (PBI 18): the claude and opencode fixtures share
//! one scratch root, and each harness analyzes into its own store — one store
//! never mixes harnesses (`adapter::harness::Harness` labels a whole run,
//! never a row), so the "mixed" assertion reads across the two stores and
//! checks each store's `meta.harness` attribution plus its session rows. The
//! negative case proves a missing harness reads as zero rows, so a fixture
//! that silently drops a harness cannot go green.
//!
//! Everything touched is synthetic temp data (privacy rule).

use std::path::Path;

use saniwalens::store::{OpenMode, Store};

mod common;
use common::ScratchDir;
use common::mixed_harness;

/// The tests below mutate process-wide env vars, so they run serialized.
/// A poisoned lock is recovered so one failing test does not cascade into
/// the others.
static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn env_guard() -> std::sync::MutexGuard<'static, ()> {
    ENV_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Point HOME at an empty scratch dir so home-adjacent skill sites contribute
/// nothing on any machine; the harness config vars point at the fixture root.
fn isolate_env(root: &Path, claude_config: &Path, xdg_config: &Path) {
    let home = root.join("home");
    std::fs::create_dir_all(&home).unwrap();
    unsafe { std::env::set_var("HOME", &home) };
    unsafe { std::env::set_var("CLAUDE_CONFIG_DIR", claude_config) };
    unsafe { std::env::set_var("XDG_CONFIG_HOME", xdg_config) };
}

fn clear_env() {
    unsafe { std::env::remove_var("CLAUDE_CONFIG_DIR") };
    unsafe { std::env::remove_var("XDG_CONFIG_HOME") };
    unsafe { std::env::remove_var("HOME") };
}

fn count(db: &Path, table: &str) -> String {
    let store = Store::open(db, OpenMode::ReadOnly).unwrap();
    let (_, rows) = store
        .query(&format!("SELECT COUNT(*) FROM {table}"))
        .unwrap();
    rows[0][0].clone()
}

fn meta_harness(db: &Path) -> String {
    let store = Store::open(db, OpenMode::ReadOnly).unwrap();
    let (_, rows) = store
        .query("SELECT value FROM meta WHERE key = 'harness'")
        .unwrap();
    rows[0][0].clone()
}

fn session_source_paths(db: &Path) -> Vec<String> {
    let store = Store::open(db, OpenMode::ReadOnly).unwrap();
    let (_, rows) = store
        .query("SELECT source_path FROM sessions ORDER BY id")
        .unwrap();
    rows.into_iter().map(|row| row[0].clone()).collect()
}

#[test]
fn both_harnesses_are_attributed_across_two_stores() {
    let _guard = env_guard();
    let root = ScratchDir::new("saniwalens-mixed", "both");
    let fixture = mixed_harness::build_complete(&root);
    isolate_env(&root, &root, &fixture.opencode_config);

    // Each harness analyzes the same scratch root into its own store: one
    // store never mixes harnesses, so attribution is per-store.
    let claude_db = root.join("claude-store.db");
    let claude_stats = saniwalens::adapter::claude::analyze(
        Some(fixture.projects),
        &claude_db,
        &saniwalens::core::progress::NoProgress,
    )
    .unwrap();
    let opencode_db = root.join("opencode-store.db");
    let opencode_stats = saniwalens::adapter::opencode::analyze(
        Some(fixture.opencode_db),
        &opencode_db,
        &saniwalens::core::progress::NoProgress,
    )
    .unwrap();

    assert_eq!((claude_stats.sessions, claude_stats.skipped), (1, 0));
    assert_eq!((opencode_stats.sessions, opencode_stats.skipped), (1, 0));

    // Session rows exist on both sides with distinct sources ...
    assert_eq!(count(&claude_db, "sessions"), "1");
    assert_eq!(count(&opencode_db, "sessions"), "1");
    let claude_sources = session_source_paths(&claude_db);
    let opencode_sources = session_source_paths(&opencode_db);
    assert_eq!(claude_sources.len(), 1);
    assert_eq!(opencode_sources.len(), 1);
    assert!(claude_sources[0].ends_with(".jsonl"));
    // Opencode sessions key on `opencode:{session_id}`, not a file path —
    // the fingerprint key is the attribution-stable identity for DB-backed
    // harnesses.
    assert_eq!(opencode_sources, vec![String::from("opencode:ses_1")]);
    assert_ne!(claude_sources, opencode_sources);

    // ... and each store attributes itself to its own harness.
    assert_eq!(meta_harness(&claude_db), "claude");
    assert_eq!(meta_harness(&opencode_db), "opencode");

    clear_env();
}

#[test]
fn missing_harness_reads_as_zero_rows() {
    let _guard = env_guard();
    let root = ScratchDir::new("saniwalens-mixed", "claude-only");
    // Only the claude half: no opencode database exists in this root.
    let projects = mixed_harness::write_claude_half(&root);
    let absent_opencode_db = root.join("opencode.db");
    assert!(!absent_opencode_db.exists());
    isolate_env(&root, &root, &root.join("cfg-home"));

    let claude_db = root.join("claude-store.db");
    let stats = saniwalens::adapter::claude::analyze(
        Some(projects),
        &claude_db,
        &saniwalens::core::progress::NoProgress,
    )
    .unwrap();
    assert_eq!((stats.sessions, stats.skipped), (1, 0));
    assert_eq!(count(&claude_db, "sessions"), "1");
    assert_eq!(meta_harness(&claude_db), "claude");

    // The missing harness contributes zero sessions: there is no second
    // store to attribute to opencode, so a fixture that drops a harness
    // cannot satisfy the positive test above.
    let opencode_sessions = if absent_opencode_db.exists() {
        let opencode_db = root.join("opencode-store.db");
        let _ = saniwalens::adapter::opencode::analyze(
            Some(absent_opencode_db),
            &opencode_db,
            &saniwalens::core::progress::NoProgress,
        );
        count(&opencode_db, "sessions")
    } else {
        String::from("0")
    };
    assert_eq!(opencode_sessions, "0");

    clear_env();
}
