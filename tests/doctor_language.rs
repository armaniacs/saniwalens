//! Doctor's Japanese text form (PBI 2026-12-08-03): the resolved advisor
//! language (`--language` > config `language` > locale > English) drives
//! doctor's headings and descriptions; numbers, scope names, command names,
//! and `--format json` keys stay language-independent.
//!
//! Every path here is synthetic (privacy rule): the store is built in a
//! scratch dir, the binary never sees the user's real config except through
//! the test's own explicit env.

use std::path::{Path, PathBuf};

use saniwalens::core::span::{SessionStart, Source, Span};
use saniwalens::core::subagent::SubagentRun;
use saniwalens::core::surface::{LoadMode, Scope, Surface};
use saniwalens::store::{IngestBatch, OpenMode, SessionMeta, Store};

mod common;
use common::ScratchDir;

fn scratch_dir(name: &str) -> ScratchDir {
    let dir = ScratchDir::new("saniwalens-doctor-language", name);
    std::fs::create_dir_all(dir.join(".claude").join("projects")).unwrap();
    dir
}

fn run_with_env(
    dir: &Path,
    db: &Path,
    args: &[&str],
    extra_env: &[(&str, &str)],
    remove_env: &[&str],
) -> std::process::Output {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_saniwalens"));
    command
        .args(args)
        .arg("--db")
        .arg(db)
        .env("HOME", dir)
        .env("CLAUDE_CONFIG_DIR", dir.join(".claude"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("XDG_DATA_HOME")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env_remove("LANG")
        .env_remove("LANGUAGE");
    for name in remove_env {
        command.env_remove(name);
    }
    for (key, value) in extra_env {
        command.env(key, value);
    }
    command.output().expect("the binary runs")
}

/// The default environment: no language anywhere, so the English default
/// applies and output stays byte-identical to before.
fn run(dir: &Path, db: &Path, args: &[&str]) -> std::process::Output {
    run_with_env(dir, db, args, &[], &[])
}

fn stdout_text(out: &std::process::Output) -> String {
    assert!(out.status.success(), "doctor must run: {out:?}");
    String::from_utf8_lossy(&out.stdout).to_string()
}

const S1_START_MS: i64 = 1_700_000_000_000;

fn session(id: &str, project: &str, sub_tokens: i64, start_ms: i64) -> SessionMeta {
    SessionMeta {
        id: id.to_string(),
        project: project.to_string(),
        slug: project.to_string(),
        root: String::new(),
        source_path: format!("/tmp/{id}.jsonl"),
        sub_tokens,
        sub_agent_count: 0,
        start: Some(SessionStart {
            timestamp_ms: start_ms,
            ctx: 12_000,
        }),
    }
}

fn span(skill: &str, out_tokens: u64, epoch_ms: i64) -> Span {
    Span {
        skill: skill.to_string(),
        source: Source::Slash,
        started_epoch_ms: epoch_ms,
        duration_sec: 2.0,
        out_tokens,
        ctx_growth: 5,
        ctx_start: 0,
        ctx_peak: 5,
        model: None,
        is_trailing: false,
        spawns: vec![],
        sub_tokens: 0,
        sub_agent_count: 0,
        sub_tokens_estimated: false,
    }
}

fn skill_surface(id: &str) -> Surface {
    Surface {
        kind: "skill".to_string(),
        id: id.to_string(),
        scope: Scope::Global,
        config_path: format!("/tmp/skills/{id}/SKILL.md"),
        static_tokens: Some(500),
        startup_tokens: Some(100),
        load_mode: LoadMode::OnDemand,
        paths: vec![],
        description: Some(format!("{id} skill")),
    }
}

/// A store with friction, prompts, a subagent split, and an unused surface,
/// so every doctor section renders.
fn doctor_store(dir: &Path) -> PathBuf {
    let db = dir.join("store.db");
    {
        let mut store = Store::open(&db, OpenMode::ReadWrite).unwrap();
        store
            .replace_surfaces(&[skill_surface("used-skill"), skill_surface("idle-skill")])
            .unwrap();
        let usage = saniwalens::core::usage::UsageEvent {
            surface_kind: "skill".to_string(),
            surface_id: "used-skill".to_string(),
            started_epoch_ms: S1_START_MS + 100_000,
            tool_use_id: None,
        };
        let mut prompt_rows: Vec<(usize, i64, &str)> = Vec::new();
        for i in 0..5 {
            prompt_rows.push((i, S1_START_MS + (i as i64) * 100_000, "instruct"));
        }
        prompt_rows.push((5, S1_START_MS + 500_000, "steer"));
        prompt_rows.push((6, S1_START_MS + 600_000, "steer"));
        prompt_rows.push((7, S1_START_MS + 700_000, "correct"));
        store
            .ingest(
                IngestBatch::new(
                    &session("s1", "demo", 500, S1_START_MS),
                    &[span("used-skill", 300, S1_START_MS + 100_000)],
                    &[usage],
                )
                .tool_errors(&[
                    (S1_START_MS + 100_000, "timeout", "t", "Bash", "sleep 9"),
                    (S1_START_MS + 200_000, "timeout", "t", "Bash", "sleep 9"),
                ])
                .prompts(&prompt_rows)
                .subagent_runs(&[SubagentRun {
                    agent: Some("Explore".to_string()),
                    agent_id: "Explore-1".to_string(),
                    run_path: "/tmp/example/subagents/Explore-1.jsonl".to_string(),
                    tool_use_id: None,
                    parent_agent_id: None,
                    spawn_depth: 1,
                    model: Some("opus".to_string()),
                    prompt_id: None,
                    out_tokens: 400,
                    started_epoch_ms: S1_START_MS + 100_000,
                    root_tool_use_id: None,
                }]),
            )
            .unwrap();
    }
    db
}

#[test]
fn doctor_defaults_to_english_without_any_language_setting() {
    let dir = scratch_dir("default-en");
    let db = doctor_store(&dir);
    let text = stdout_text(&run(&dir, &db, &["doctor", "--frozen"]));
    assert!(
        text.contains("WHAT TO FIX FIRST"),
        "the English default keeps its headings: {text}"
    );
    assert!(
        text.contains("LOOKS HEALTHY"),
        "every English section stays: {text}"
    );
    assert!(
        !text.contains("まず直すこと"),
        "no Japanese leaks into the default: {text}"
    );
}

#[test]
fn doctor_flag_ja_renders_japanese_headings_but_keeps_machine_parts() {
    let dir = scratch_dir("flag-ja");
    let db = doctor_store(&dir);
    let text = stdout_text(&run(&dir, &db, &["--language", "ja", "doctor", "--frozen"]));
    for heading in ["まず直すこと", "コスト", "見直したい設定", "問題ありません"]
    {
        assert!(text.contains(heading), "missing {heading:?}: {text}");
    }
    for english in ["WHAT TO FIX FIRST", "LOOKS HEALTHY", "CONFIG WORTH PRUNING"] {
        assert!(
            !text.contains(english),
            "English heading {english:?} leaked into ja mode: {text}"
        );
    }
    // Machine-readable parts are unchanged: counts, scope slugs, follow-up
    // commands, and token figures.
    for machine in [
        "demo",
        "saniwalens failures --scope project:demo",
        "saniwalens prompts",
        "saniwalens waste --scope global",
        "saniwalens overhead",
        "12.0k",
    ] {
        assert!(text.contains(machine), "missing {machine:?}: {text}");
    }
}

#[test]
fn doctor_json_keys_are_identical_in_english_and_japanese() {
    let dir = scratch_dir("json-keys");
    let db = doctor_store(&dir);
    let en = stdout_text(&run(&dir, &db, &["doctor", "--format", "json", "--frozen"]));
    let ja = stdout_text(&run(
        &dir,
        &db,
        &["--language", "ja", "doctor", "--format", "json", "--frozen"],
    ));
    assert_eq!(
        ja, en,
        "ja must not move a single JSON key or value: English {en:?} vs Japanese {ja:?}"
    );
}

#[test]
fn doctor_locale_ja_resolves_through_the_existing_order() {
    let dir = scratch_dir("locale-ja");
    let db = doctor_store(&dir);
    // No flag, no config file: the locale alone votes Japanese.
    let out = run_with_env(
        &dir,
        &db,
        &["doctor", "--frozen"],
        &[("LANG", "ja_JP.UTF-8")],
        &[],
    );
    let text = stdout_text(&out);
    assert!(
        text.contains("まず直すこと"),
        "a Ja locale resolves doctor to Japanese: {text}"
    );
}

#[test]
fn doctor_config_ja_resolves_and_the_flag_beats_it() {
    let dir = scratch_dir("config-ja");
    let db = doctor_store(&dir);
    let cfg_home = dir.join("cfg");
    std::fs::create_dir_all(cfg_home.join("saniwalens")).unwrap();
    std::fs::write(
        cfg_home.join("saniwalens/config.toml"),
        "language = \"ja\"\n",
    )
    .unwrap();
    // The config file alone votes Japanese.
    let out = run_with_env(
        &dir,
        &db,
        &["doctor", "--frozen"],
        &[("XDG_CONFIG_HOME", cfg_home.to_str().unwrap())],
        &[],
    );
    let text = stdout_text(&out);
    assert!(
        text.contains("まず直すこと"),
        "config language=ja resolves doctor to Japanese: {text}"
    );
    // The explicit flag beats the file.
    let out = run_with_env(
        &dir,
        &db,
        &["--language", "en", "doctor", "--frozen"],
        &[("XDG_CONFIG_HOME", cfg_home.to_str().unwrap())],
        &[],
    );
    let text = stdout_text(&out);
    assert!(
        text.contains("WHAT TO FIX FIRST"),
        "the flag beats the config file: {text}"
    );
    assert!(
        !text.contains("まず直すこと"),
        "no Japanese leaks when the flag says en: {text}"
    );
}

#[test]
fn doctor_rejects_an_unknown_language_with_the_valid_list() {
    let dir = scratch_dir("bad-language");
    let db = doctor_store(&dir);
    let out = run(&dir, &db, &["--language", "fr", "doctor", "--frozen"]);
    assert!(!out.status.success(), "unknown language must fail: {out:?}");
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert!(
        stderr.contains("fr") && stderr.contains("en") && stderr.contains("ja"),
        "the error names the value and the valid list: {stderr}"
    );
    assert!(
        out.stdout.is_empty(),
        "a failed invocation prints no report: {out:?}"
    );
}

#[test]
fn doctor_markdown_refusal_is_identical_in_english_and_japanese() {
    // PBI 2026-12-08-03 contract box: doctor's `--format` vocabulary stays
    // `table | json` in every language — `markdown` is refused before the
    // store opens, with the same bytes whether ja resolves or not.
    let dir = scratch_dir("markdown-refusal");
    let db = doctor_store(&dir);
    let en = run(&dir, &db, &["doctor", "--format", "markdown", "--frozen"]);
    let ja = run(
        &dir,
        &db,
        &[
            "--language",
            "ja",
            "doctor",
            "--format",
            "markdown",
            "--frozen",
        ],
    );
    for out in [&en, &ja] {
        assert!(!out.status.success(), "markdown must fail: {out:?}");
        assert!(
            out.stdout.is_empty(),
            "a refused format prints no report: {out:?}"
        );
    }
    let en_err = String::from_utf8_lossy(&en.stderr).to_string();
    let ja_err = String::from_utf8_lossy(&ja.stderr).to_string();
    assert!(
        en_err.contains("unknown --format 'markdown' (table|json)"),
        "the refusal names the two accepted values: {en_err}"
    );
    assert_eq!(
        ja_err, en_err,
        "the refusal is language-independent: ja {ja_err:?} vs en {en_err:?}"
    );
}

#[test]
fn doctor_table_output_carries_no_ansi_codes_in_either_language() {
    // PBI 2026-12-08-03 `NO_COLOR`/pipe box: the Style gate takes no
    // language input, so ja text stays plain bytes under capture — pinned
    // here with `NO_COLOR` set explicitly, in both languages.
    let dir = scratch_dir("no-ansi");
    let db = doctor_store(&dir);
    for args in [
        vec!["doctor", "--frozen"],
        vec!["--language", "ja", "doctor", "--frozen"],
    ] {
        let out = run_with_env(
            &dir,
            &db,
            &args,
            &[("NO_COLOR", "1"), ("TERM", "xterm-256color")],
            &[],
        );
        let text = stdout_text(&out);
        assert!(
            !text.contains('\x1b'),
            "no ANSI escapes with NO_COLOR ({}): {text:?}",
            args.join(" ")
        );
        // A pipe is not a TTY, so even without `NO_COLOR` the captured
        // output stays plain bytes.
        let out = run_with_env(
            &dir,
            &db,
            &args,
            &[("TERM", "xterm-256color")],
            &["NO_COLOR"],
        );
        let text = stdout_text(&out);
        assert!(
            !text.contains('\x1b'),
            "no ANSI escapes on a pipe ({}): {text:?}",
            args.join(" ")
        );
    }
}
