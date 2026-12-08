//! Golden for scripts/pages-build.py md->html fixture.
use std::process::Command;

#[test]
fn md_to_html_fixture_round_trip() {
    let out = Command::new("python3")
        .args(["scripts/pages-build.py"])
        .output()
        .expect("run pages-build.py");
    assert!(out.status.success());
    let gui = std::fs::read_to_string("site/specs/gui.html").expect("gui.html exists");
    assert!(gui.contains("SQL panel"), "gui.html carries the SQL slice");
    assert!(!gui.contains("href=\"/"), "no absolute links");
}
