//! Golden for scripts/pages-build.py md->html fixture.
use std::process::Command;

/// Hermetic inline-fixture round trip: feeds small md strings (image,
/// code-in-link label, multi-line paragraph with cross-line code, wrapped
/// list item) straight into `md_to_html` and pins the exact html.
///
/// No tree writes: the generator module is loaded in-process and only the
/// pure function is called, so `site/` is never touched here (no network,
// no binary dependency either).
#[test]
fn md_to_html_inline_exact() {
    // Loads scripts/pages-build.py by path (hyphenated name needs importlib)
    // and prints each fixture's md_to_html output separated by \0.
    const PY: &str = r#"
import importlib.util, sys
spec = importlib.util.spec_from_file_location("pages_build", "scripts/pages-build.py")
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
fixtures = [
    "![saniwalens-gui doctor view](./site/assets/gui-doctor.png)",
    "The intent lives in [`docs/specs/`](docs/specs/).",
    "A lens onto usage. `saniwalens` reads your agent's session\ntranscripts and shows `where time,\ntokens` are wasted.",
    "- **Interactive** (`a` under `--flag\n  more`): done.",
]
sys.stdout.buffer.write("\0".join(mod.md_to_html(f) for f in fixtures).encode("utf-8"))
"#;
    let out = Command::new("python3")
        .args(["-c", PY])
        .output()
        .expect("run hermetic md_to_html fixtures");
    assert!(
        out.status.success(),
        "fixture driver failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout).expect("fixture output is utf-8");
    let parts: Vec<&str> = stdout.split('\0').collect();
    assert_eq!(parts.len(), 4, "four fixture outputs, got: {stdout:?}");

    // Image passes through as <img> with the ./site/assets/ -> ./assets/ rewrite.
    assert_eq!(
        parts[0],
        "<p><img src=\"./assets/gui-doctor.png\" alt=\"saniwalens-gui doctor view\"></p>"
    );
    // [`code`](url) labels stay links instead of decaying to [<code>…</code>](…).
    assert_eq!(
        parts[1],
        "<p>The intent lives in <a href=\"https://github.com/armaniacs/saniwalens/blob/main/docs/specs/\"><code>docs/specs/</code></a>.</p>"
    );
    // Soft-wrapped lines join before inline parsing: cross-line `code`
    // renders as one <code> span, no stray backticks.
    assert_eq!(
        parts[2],
        "<p>A lens onto usage. <code>saniwalens</code> reads your agent&#x27;s session transcripts and shows <code>where time, tokens</code> are wasted.</p>"
    );
    // Indented list-continuation lines join into the same <li>.
    assert_eq!(
        parts[3],
        "<ul>\n<li><strong>Interactive</strong> (<code>a</code> under <code>--flag more</code>): done.</li>\n</ul>"
    );
}

#[test]
fn md_to_html_fixture_round_trip() {
    // Tree-level: regen in place is idempotent, so the tree stays clean.
    // (Hermetic, local files only: no binary -> CLI page skipped, no network.)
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
    assert!(
        !index.contains("[<code>"),
        "no leftover code-in-label markup"
    );
    // Soft-wrapped `code` never splits across lines into stray backticks.
    assert!(
        !index.contains('`'),
        "index has no stray backticks from cross-line code spans"
    );
    // Real per-page title/desc, not the "saniwalens ― saniwalens" placeholder.
    assert!(
        index.contains("<title>saniwalens ― a lens onto your coding-agent usage</title>"),
        "index has the real en title"
    );
    assert!(
        !index.contains("<title>saniwalens ― saniwalens</title>"),
        "no placeholder title"
    );

    // JA chrome: fully Japanese shell (nav/skip-link/theme/footer) + lang.
    let ja = std::fs::read_to_string("site/index_ja.html").expect("index_ja.html exists");
    assert!(ja.contains("<html lang=\"ja\">"), "ja page declares lang");
    assert!(
        ja.contains("<img src=\"./assets/"),
        "ja index has hero <img>"
    );
    assert!(!ja.contains("href=\"/"), "ja: no absolute links");
    assert!(!ja.contains('`'), "ja index has no stray backticks");
    assert!(
        ja.contains("<title>saniwalens ― coding-agent の利用を見るレンズ</title>"),
        "ja index has the real ja title"
    );
    for needle in [
        "本文へ移動",                     // skip link
        "aria-label=\"主要\"",            // nav
        "メニュー",                       // menu button
        "ホーム",                         // nav item
        "ドキュメント",                   // nav item
        "ダークテーマに切り替え",         // theme label
        "数値は順位付け用の利用シグナル", // footer
    ] {
        assert!(ja.contains(needle), "ja chrome contains {needle:?}");
    }
    assert!(
        !ja.contains("Skip to content"),
        "ja chrome has no English skip link"
    );
}
