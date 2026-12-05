#!/usr/bin/env bash
# Machine verification of the GUI build chain (macOS). The real window is
# never screenshot (privacy rule: no captured UI evidence) — this gate and
# the unit tests stand in for it. What each check guards:
#
#   1. gui/dist/{index.html,styles.css,app.js} exist and are non-empty
#      — tauri-codegen embeds gui/dist at compile time; a missing or empty
#        file would silently blank the window.
#   2. node --check gui/dist/app.js
#      — JS syntax gate with no browser, no npm install, seconds.
#   3. cargo test -p saniwalens-gui
#      — the GUI crate's unit tests (IPC DTO → core conversions, error
#        paths), the behavioral pin the static checks cannot cover.
#   4. ./scripts/build-macos-app.sh
#      — the .app actually assembles from the release binary + icon.
#   5. plutil -lint dist/saniwalens.app/Contents/Info.plist
#      — the plist parses; LaunchServices refuses to launch a broken one.
#   6. Contents/MacOS/saniwalens is executable and `file` says Mach-O
#      — the copied binary is a real Mach-O executable, not a truncated or
#        stale copy.
#   7. Contents/Resources/icon.icns is non-empty and `file` reports icns
#      — the icon is a real Apple icon file, not a placeholder.
#   8. staged install + uninstall round-trip via scripts/install-gui.sh
#      — the `make install-gui` path lands a working bundle where DESTDIR
#        says, and `make uninstall-gui` removes it (idempotent second run).
#
# On non-macOS the script prints an explicit skip line and exits 0: this
# gate belongs to macOS (plutil / Mach-O); other platforms cover the chain
# in their own CI jobs.
# Portable bash (no associative arrays: macOS ships bash 3.2).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

if [ "$(uname)" != "Darwin" ]; then
  echo "skip: e2e-gui.sh verifies the macOS .app build chain (uname=$(uname) is not Darwin) — nothing to verify here"
  exit 0
fi

fail() {
  echo "FAIL: $*" >&2
  exit 1
}

# 1. frontend present and non-empty
for f in gui/dist/index.html gui/dist/styles.css gui/dist/app.js; do
  [ -s "$f" ] || fail "gui/dist frontend file missing or empty: $f (tauri-codegen embeds it at compile time)"
done
echo "ok 1/8: gui/dist frontend files present and non-empty"

# 2. JS syntax, no browser
node --check gui/dist/app.js
echo "ok 2/8: node --check gui/dist/app.js"

# 3. GUI crate unit tests
cargo test -p saniwalens-gui
echo "ok 3/8: cargo test -p saniwalens-gui"

# 4. .app assembly
./scripts/build-macos-app.sh
echo "ok 4/8: dist/saniwalens.app assembled"

# 5. plist parses
plutil -lint dist/saniwalens.app/Contents/Info.plist
echo "ok 5/8: plutil -lint Info.plist"

# 6. binary is an executable Mach-O
app_bin="dist/saniwalens.app/Contents/MacOS/saniwalens"
[ -x "$app_bin" ] || fail "$app_bin is not executable"
bin_file="$(file -b "$app_bin")"
case "$bin_file" in
  *Mach-O*) ;;
  *) fail "$app_bin is not Mach-O (file says: $bin_file)" ;;
esac
echo "ok 6/8: $app_bin is an executable Mach-O"

# 7. icon is a real icns — file(1) names it either image/x-icns (mime) or
#    `Mac OS X icon` (description, e.g. `Mac OS X icon, ..., "ic07" type`)
app_icon="dist/saniwalens.app/Contents/Resources/icon.icns"
[ -s "$app_icon" ] || fail "$app_icon is missing or empty"
icon_mime="$(file --mime-type -b "$app_icon")"
icon_desc="$(file -b "$app_icon")"
case "$icon_mime $icon_desc" in
  *icns*|*"Mac OS X icon"*) ;;
  *) fail "$app_icon is not an icns (file says: $icon_desc / $icon_mime)" ;;
esac
echo "ok 7/8: $app_icon is a real icns"

# 8. staged install + uninstall round-trip (the `make install-gui` path).
#    APPDIR=/Applications under a throwaway DESTDIR, so nothing real is
#    touched; the reinstall rebuilds incrementally and `ditto` does the copy.
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
DESTDIR="$stage" APPDIR="/Applications" ./scripts/install-gui.sh install >/dev/null
staged_bin="$stage/Applications/saniwalens.app/Contents/MacOS/saniwalens"
[ -x "$staged_bin" ] || fail "staged install did not produce an executable bundle at $stage/Applications/saniwalens.app"
DESTDIR="$stage" APPDIR="/Applications" ./scripts/install-gui.sh uninstall >/dev/null
[ ! -e "$stage/Applications/saniwalens.app" ] || fail "uninstall left the bundle behind at $stage/Applications/saniwalens.app"
DESTDIR="$stage" APPDIR="/Applications" ./scripts/install-gui.sh uninstall | grep -q "not installed" || fail "second uninstall should report 'not installed', not error"
echo "ok 8/8: staged install + uninstall round-trip"

echo "e2e-gui: all 8 checks passed"
