//! Harvested-data tripwire (agent-context-audit Phase 2).
//!
//! `.claude/rules/session-data-privacy.md` is a hard constraint: real
//! transcripts (`*.jsonl` outside the synthetic `tests/` fixtures) and
//! generated databases (`*.db*`, `*.sqlite*`) must never enter the
//! repository. `.gitignore` already blocks them from commits, but ignore
//! rules can be defeated with `git add -f`; this test makes a committed
//! (or merely present) violation fail `cargo test` like any broken contract.
//!
//! Scope notes, matching the rule:
//! - `tests/**/*.jsonl` are synthetic fixtures by mandate and are allowed.
//! - Scratch/export dirs live under `std::env::temp_dir()`, never in the
//!   tree, so anything generated-looking inside the manifest dir is a leak.
//! - History dirs (`docs/pr`, `docs/exploration`, `pbi/`) hold prose, never
//!   harvested records; the walk covers them too, so a misplaced export
//!   there still fails.

use std::path::{Path, PathBuf};

fn is_tests_fixture(root: &Path, file: &Path) -> bool {
    file.strip_prefix(root.join("tests")).is_ok()
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            if path
                .file_name()
                .is_some_and(|name| name == "target" || name == ".git")
            {
                continue;
            }
            walk(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn violations(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    walk(root, &mut files);
    let mut hits = Vec::new();
    for file in files {
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let display = file
            .strip_prefix(root)
            .unwrap_or(&file)
            .display()
            .to_string();
        if name.ends_with(".jsonl") && !is_tests_fixture(root, &file) {
            hits.push(format!(
                "{display}: harvested-looking transcript outside tests/"
            ));
        }
        if name.ends_with(".db")
            || name.ends_with(".db-shm")
            || name.ends_with(".db-wal")
            || name.ends_with(".sqlite")
            || name.ends_with(".sqlite3")
        {
            hits.push(format!(
                "{display}: generated database must not live in the repo"
            ));
        }
    }
    hits.sort();
    hits
}

#[test]
fn no_harvested_transcripts_or_databases_in_tree() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let hits = violations(&root);
    assert!(
        hits.is_empty(),
        "session-data-privacy violation: real transcripts and generated databases stay out \
         of git (fixtures are synthetic and live under tests/):\n{}",
        hits.join("\n")
    );
}
