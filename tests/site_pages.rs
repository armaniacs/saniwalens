//! Golden for scripts/pages-build.py md->html fixture.
use std::process::Command;

#[test]
fn md_to_html_fixture_round_trip() {
    // Hermetic: local files only (no binary -> CLI page skipped, no network).
    // In-place regen is idempotent, so the tree stays clean.
    let out = Command::new("python3")
        .args(["scripts/pages-build.py"])
        .output()
        .expect("run pages-build.py");
    assert!(out.status.success());
    let gui = std::fs::read_to_string("site/specs/gui.html").expect("gui.html exists");
    assert!(gui.contains("SQL panel"), "gui.html carries the SQL slice");
    assert!(!gui.contains("href=\"/"), "no absolute links");

    // index carries the README hero image (regression: once rendered as
    // `<p>!<a href="./site/assets/...">` instead of <img>).
    let index = std::fs::read_to_string("site/index.html").expect("index.html exists");
    assert!(
        index.contains("<img src=\"./assets/"),
        "index has hero <img>"
    );
    assert!(!index.contains("![<a"), "no unrendered image markup");
    // [`code`](url) labels render as links, not literal `[<code>…</code>](…)`.
    assert!(
        index.contains("<a href=\"https://github.com/armaniacs/saniwalens/blob/main/docs/specs/\"><code>docs/specs/</code></a>"),
        "code-in-label link renders"
    );
    assert!(!index.contains("[<code>"), "no leftover code-in-label markup");

    // JA chrome: lang + alternate/toggle point at the EN page.
    let ja = std::fs::read_to_string("site/index_ja.html").expect("index_ja.html exists");
    assert!(ja.contains("<html lang=\"ja\">"), "ja page declares lang");
    assert!(
        ja.contains("<img src=\"./assets/"),
        "ja index has hero <img>"
    );
    assert!(!ja.contains("href=\"/"), "ja: no absolute links");
}
