//! Regression: the GUI plan seam must keep the advisor run log on success
//! until it has read the plan text out of it. The run-log guard removes the
//! log on success for callers that never read it (plain delivery); the GUI
//! seam reads it right after the child exits, so passing the keep-flag
//! through as `false` made every successful plan look like `empty_plan`
//! (ENOENT on the deleted log). A fake `opencode` on PATH pins the whole
//! seam without touching a real API.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::Duration;

use saniwalens::adapter::harness::Harness;
use saniwalens::cli::GuiHeadlessPlanInputs;
use saniwalens::cli::handoff::run_gui_headless_plan_with_timeout;
use saniwalens::core::optimize::AdvisorLanguage;
use saniwalens::core::progress::NoProgress;
use saniwalens::core::scope::ScopeFilter;
use saniwalens::store::{OpenMode, Store};

fn test_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "saniwalens-gui-plan-{name}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_successful_gui_plan_reads_the_kept_run_log() {
    let dir = test_dir("kept");
    let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
    // A fake advisor on PATH: one text event carrying a valid plan block,
    // exit 0. This is what the real `opencode run --format json` success
    // looks like to the renderer, without network or API keys.
    let bin_dir = dir.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let fake = bin_dir.join("opencode");
    let text = concat!(
        "### change /tmp/example/AGENTS.md\\n",
        "sha-before: 0000000000000000000000000000000000000000000000000000000000000000\\n",
        "--- before\\nold\\n--- after\\nnew\\n--- end"
    );
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' '{{\"type\":\"text\",\"timestamp\":1,\"part\":{{\"type\":\"text\",\"text\":\"{text}\"}}}}'\nexit 0\n"
    );
    fs::write(&fake, script).unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o755)).unwrap();
    // Dedicated integration-test process: no parallel reader of PATH.
    unsafe {
        std::env::set_var(
            "PATH",
            format!("{}:/usr/bin:/bin:/usr/sbin:/sbin", bin_dir.display()),
        );
    }

    let db = dir.join("store.db");
    {
        let mut store = Store::open(&db, OpenMode::ReadWrite).unwrap();
        store.set_meta("harness", "opencode").unwrap();
    }
    let inputs = GuiHeadlessPlanInputs {
        harness: Harness::Opencode,
        scope: ScopeFilter::All,
        language: AdvisorLanguage::En,
        directives: Vec::new(),
        db_path: db,
        plans_dir: dir.join("plans"),
    };

    let output =
        run_gui_headless_plan_with_timeout(&inputs, Some(Duration::from_secs(10)), &NoProgress)
            .expect("a successful advisor run must yield a plan, not empty_plan");
    assert!(
        output
            .plan_text
            .contains("### change /tmp/example/AGENTS.md"),
        "plan text: {:?}",
        output.plan_text
    );
    assert_eq!(output.parsed.applicable.len(), 1);
    assert!(output.plan_path.exists());

    // A readable "nothing to change" verdict (no ### change blocks) is a
    // valid empty plan, not a plan_format failure: the advice is still saved.
    let prose = "## Findings\\n\\nNo configuration change is needed for this scope.";
    let script = format!(
        "#!/bin/sh\nprintf '%s\\n' '{{\"type\":\"text\",\"timestamp\":1,\"part\":{{\"type\":\"text\",\"text\":\"{prose}\"}}}}'\nexit 0\n"
    );
    fs::write(&fake, script).unwrap();
    let empty =
        run_gui_headless_plan_with_timeout(&inputs, Some(Duration::from_secs(10)), &NoProgress)
            .expect("readable advice with no change blocks is a valid empty plan");
    assert!(empty.parsed.applicable.is_empty());
    assert!(empty.parsed.proposal_only.is_empty());
    assert!(
        empty
            .plan_text
            .contains("No configuration change is needed")
    );
    assert!(empty.plan_path.exists());

    let _ = fs::remove_dir_all(&dir);
}
