//! Mixed-harness analyze fixture (PBI 18): one scratch root holding both a
//! synthetic claude transcript tree and a synthetic opencode session database.
//!
//! One store never mixes harnesses (`adapter::harness::Harness` labels a whole
//! run, never a row), so the "mixed" assertion reads across two stores — one
//! per harness — and checks each store's `meta.harness` attribution plus its
//! session rows. Everything built here is synthetic (privacy rule); nothing is
//! written outside the caller's scratch dir.
//!
//! Shapes mirror the per-harness fixtures in
//! `tests/analyze_template_parity.rs` (claude JSONL + skill) and
//! `tests/e2e_golden_harness.rs` (opencode sqlite), so drift in those goldens
//! stays visible here too.

use std::path::{Path, PathBuf};

/// Minimal but well-formed claude transcript: one skill invocation with usage
/// accounting, so analyze yields one session, one span, and one skill surface.
pub const CLAUDE_TRANSCRIPT: &str = concat!(
    r#"{"type":"user","cwd":"/tmp/example/proj","timestamp":"2026-01-01T00:00:00.000Z","message":{"content":"<command-name>/git-commit</command-name>"}}"#,
    "\n",
    r#"{"type":"assistant","timestamp":"2026-01-01T00:00:01.000Z","message":{"model":"claude-opus-4-7","usage":{"input_tokens":10,"cache_read_input_tokens":90,"cache_creation_input_tokens":0,"output_tokens":40}}}"#,
    "\n",
    r#"{"type":"assistant","timestamp":"2026-01-01T00:00:03.000Z","message":{"model":"claude-opus-4-7","usage":{"input_tokens":0,"cache_read_input_tokens":250,"cache_creation_input_tokens":0,"output_tokens":60}}}"#,
    "\n",
    r#"{"type":"user","timestamp":"2026-01-01T00:00:05.000Z","message":{"content":"thanks"}}"#,
);

/// Build the claude half of the fixture: a `projects/` transcript tree plus a
/// global skill so the catalog has one surface. Returns the `projects` dir to
/// hand to `adapter::claude::analyze`.
pub fn write_claude_half(root: &Path) -> PathBuf {
    let projects = root.join("projects/-tmp-example-proj");
    std::fs::create_dir_all(&projects).unwrap();
    std::fs::create_dir_all(root.join("skills/demo-skill")).unwrap();
    std::fs::write(
        projects.join("aaaaaaaa-0000-0000-0000-000000000001.jsonl"),
        CLAUDE_TRANSCRIPT,
    )
    .unwrap();
    std::fs::write(
        root.join("skills/demo-skill/SKILL.md"),
        "---\nname: demo-skill\ndescription: Demo skill for the mixed fixture\n---\n# demo\n",
    )
    .unwrap();
    root.join("projects")
}

/// Build the opencode half of the fixture: a synthetic session database with
/// one user message, one assistant message, and one skill tool part. Returns
/// the database path to hand to `adapter::opencode::analyze`.
pub fn write_opencode_half(root: &Path) -> PathBuf {
    let input = root.join("opencode.db");
    let conn = rusqlite::Connection::open(&input).unwrap();
    conn.execute_batch(
        "CREATE TABLE session (id TEXT, slug TEXT, directory TEXT, time_created INTEGER, time_updated INTEGER);
         CREATE TABLE message (id TEXT, session_id TEXT, time_created INTEGER, data TEXT);
         CREATE TABLE part (id TEXT, message_id TEXT, session_id TEXT, time_created INTEGER, data TEXT);",
    )
    .unwrap();
    conn.execute(
        "INSERT INTO session (id, slug, directory, time_created, time_updated)
         VALUES ('ses_1', 'proj', '/tmp/example/proj', 1700000000000, 1700000000000)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO message (id, session_id, time_created, data)
         VALUES ('msg_1', 'ses_1', 1700000000000, '{\"role\":\"user\"}')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO message (id, session_id, time_created, data)
         VALUES ('msg_2', 'ses_1', 1700000001000, '{\"role\":\"assistant\",\"model\":\"synthetic-model\",\"tokens\":{\"input\":100,\"output\":40,\"cache\":{\"read\":900,\"write\":10}}}')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO part (id, message_id, session_id, time_created, data)
         VALUES ('prt_1', 'msg_1', 'ses_1', 1700000000000, '{\"type\":\"text\",\"text\":\"do the thing\"}')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO part (id, message_id, session_id, time_created, data)
         VALUES ('prt_2', 'msg_2', 'ses_1', 1700000001000, '{\"type\":\"text\",\"text\":\"done\"}')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO part (id, message_id, session_id, time_created, data)
         VALUES ('prt_3', 'msg_2', 'ses_1', 1700000002000, '{\"type\":\"tool\",\"tool\":\"skill\",\"callID\":\"call_1\",\"state\":{\"status\":\"completed\",\"input\":{\"name\":\"git-commit\"}}}')",
        [],
    )
    .unwrap();
    input
}

/// Build the opencode config half: one command and one agent surface so the
/// catalog is non-empty. Returns the `XDG_CONFIG_HOME`-shaped dir to point the
/// environment at (the adapter appends `opencode/` itself).
pub fn write_opencode_config(root: &Path) -> PathBuf {
    let cfg = root.join("cfg-home");
    std::fs::create_dir_all(cfg.join("opencode/command")).unwrap();
    std::fs::create_dir_all(cfg.join("opencode/agent")).unwrap();
    std::fs::write(
        cfg.join("opencode/command/review.md"),
        "---\ndescription: review\n---\nbody",
    )
    .unwrap();
    std::fs::write(
        cfg.join("opencode/agent/scout.md"),
        "---\ndescription: scouts\n---\nbody",
    )
    .unwrap();
    cfg
}

/// Both halves at once: the claude `projects` dir, the opencode database, and
/// the opencode config dir, in one scratch root.
pub struct MixedHarnessFixture {
    pub projects: PathBuf,
    pub opencode_db: PathBuf,
    pub opencode_config: PathBuf,
}

/// Build the full mixed-harness scratch root (both harness inputs present).
pub fn build_complete(root: &Path) -> MixedHarnessFixture {
    MixedHarnessFixture {
        projects: write_claude_half(root),
        opencode_db: write_opencode_half(root),
        opencode_config: write_opencode_config(root),
    }
}
