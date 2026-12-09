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

# zero-dependency GUI dictionary gates (PBI 17): the desktop GUI's ja
# literals stay CP932-encodable with a pinned per-family floor
# (scripts/cp932-gui.test.mjs over gui/dist/app.js) and its en/ja
# dictionaries stay key-symmetric (scripts/gui-parity.test.mjs). No browser,
# no npm install, seconds.
gui-check:
    node --test scripts/cp932-gui.test.mjs scripts/gui-parity.test.mjs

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
