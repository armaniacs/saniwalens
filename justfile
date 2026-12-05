# saniwalens task runner. Run inside the Nix dev shell so rustc / clippy / cargo
# resolve to the pinned versions:  nix develop -c just <recipe>
# (or `nix develop` once, then `just <recipe>`).

# default: list the recipes
default:
    @just --list

# lint + format check (the CI gate): rustfmt --check, then clippy with warnings denied
check:
    cargo fmt --check
    cargo clippy --all-targets --all-features -- -D warnings

# run the test suite
test:
    cargo test

# format all Rust in place
fmt:
    cargo fmt

# build the release binary
build:
    cargo build --release

# zero-dependency JS gate (PBI 08): syntax-check every src/web/assets/*.js and
# assert i18n en/ja key parity via node:test. No browser, no npm install, seconds.
web-check:
    npm --prefix e2e run web-check

# browser e2e (Playwright, Chromium only, optional): full suite
e2e:
    npm --prefix e2e install
    npm --prefix e2e run e2e

# browser e2e smoke only (launch + overview + language toggle)
e2e-smoke:
    npm --prefix e2e install
    npm --prefix e2e run e2e-smoke

# aggregate junit e2e results (PBI 06): per-test retry counts and duration
# p50/p95 from test-results/junit.xml (or paths given as args). Zero-dependency
# Node stdlib. p95 is only comparable within the same environment.
e2e-summary *args:
    npm --prefix e2e run junit-summary -- {{args}}

# print a CHANGELOG section draft for a git range (PBI 26):
# `just release-notes v0.5.4..HEAD`. Draft only — the maintainer pastes,
# edits, and commits by hand (CHANGELOG.md stays hand-written).
# Requires git-cliff (not in the dev shell): `cargo install git-cliff`.
release-notes range:
    git-cliff --config cliff.toml {{range}}

# build the GUI release binary (target/release/saniwalens-gui)
gui:
    cargo build --release -p saniwalens-gui

# run the Tauri GUI from source
run-gui:
    cargo run -p saniwalens-gui

# assemble dist/saniwalens.app (macOS: binary + icon + Info.plist)
app:
    ./scripts/build-macos-app.sh

# regenerate the committed app icons (pure-stdlib Python)
icon:
    python3 ./scripts/generate-icon.py

# verify the GUI build chain (frontend, JS, tests, .app, plist, Mach-O, icon)
e2e-gui:
    ./scripts/e2e-gui.sh

# assemble dist/saniwalens.app and install into $APPDIR (default ~/Applications; macOS only; APPDIR/DESTDIR come from the environment)
install-gui:
    ./scripts/install-gui.sh install

# remove the GUI app installed by install-gui
uninstall-gui:
    ./scripts/install-gui.sh uninstall
