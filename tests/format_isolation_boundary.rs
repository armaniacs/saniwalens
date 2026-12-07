//! Format-isolation boundary tripwire (agent-context-audit Phase 2).
//!
//! `.claude/rules/format-isolation.md` requires that raw upstream wire
//! details live in the adapter layer only (`src/adapter/`): `src/core`,
//! `src/store`, `src/cli`, and the rest of `src/` operate on the internal
//! domain model and must never name a raw transcript field, tag, or path
//! convention. A format change should touch the adapter plus its owning
//! spec, never the consumers.
//!
//! This test walks every `.rs` file under `src/` except `src/adapter/` and
//! fails on the enumerated wire tokens. The list is deliberately narrow —
//! only tokens that are absent from non-adapter `src/` today — so the test
//! pins the boundary without false-firing on domain names the model
//! legitimately reuses (notably `tool_use_id` / `prompt_id`, which the
//! domain model adopted as tool-centric names; renaming those is out of
//! scope, and the rule prose should be narrowed to match).
//!
//! `tests/` fixtures are out of scope by construction: adapter and view
//! tests must embed synthetic upstream shapes to exercise parsing, so wire
//! tokens there are the fixture, not the leak.

use std::path::{Path, PathBuf};

/// Raw upstream wire tokens that must not appear outside `src/adapter`.
/// Each entry is `(token, why it is adapter-only)`.
const WIRE_TOKENS: &[(&str, &str)] = &[
    (
        "promptId",
        "camelCase transcript join key; domain uses `prompt_id`",
    ),
    (
        "isSidechain",
        "raw transcript record flag, never a domain field",
    ),
    (
        "cache_read_input_tokens",
        "raw `message.usage` field; domain carries weighed tokens",
    ),
    (
        "cache_creation_input_tokens",
        "raw `message.usage` field; domain carries weighed tokens",
    ),
    (
        "compact_boundary",
        "raw transcript marker; domain models spans, not markers",
    ),
    (
        "<command-name>",
        "raw transcript tag; adapter strips it before core sees text",
    ),
];

fn rs_files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries =
        std::fs::read_dir(dir).unwrap_or_else(|e| panic!("cannot list {}: {e}", dir.display()));
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rs_files_under(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

fn violations(root: &Path) -> Vec<String> {
    let src = root.join("src");
    let adapter = src.join("adapter");
    let mut files = Vec::new();
    rs_files_under(&src, &mut files);
    let mut hits = Vec::new();
    for file in files {
        if file.starts_with(&adapter) {
            continue;
        }
        let text = std::fs::read_to_string(&file)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", file.display()));
        for (index, line) in text.lines().enumerate() {
            for (token, why) in WIRE_TOKENS {
                if line.contains(token) {
                    hits.push(format!(
                        "{}:{}: wire token `{token}` outside src/adapter ({why})",
                        file.strip_prefix(root).unwrap_or(&file).display(),
                        index + 1
                    ));
                }
            }
        }
    }
    hits.sort();
    hits
}

#[test]
fn no_raw_wire_tokens_outside_adapter() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let hits = violations(&root);
    assert!(
        hits.is_empty(),
        "raw upstream details leaked outside src/adapter — move the parsing into \
         the adapter and map it to the domain model:\n{}",
        hits.join("\n")
    );
}
