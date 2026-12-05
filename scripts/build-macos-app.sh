#!/usr/bin/env bash
# Assemble dist/saniwalens.app by hand — no Tauri CLI, no npm, no iconutil.
#
# Slice 1 deliberately skips the Tauri bundler: the .app is only the release
# binary plus the committed icns and a small Info.plist, so a plain script
# keeps the assembly inspectable and needs nothing but cargo + git. Steps:
#   1. cargo build --release -p saniwalens-gui  (target/release/saniwalens-gui)
#   2. Contents/{MacOS,Resources}: binary -> MacOS/saniwalens, icon.icns ->
#      Resources/icon.icns
#   3. Info.plist with the real version: `git describe --tags` minus the
#      leading `v` — the same stamp the root build.rs bakes into --version;
#      0.0.0 where git cannot answer (a tarball without .git).
# Runs from the repo root regardless of the caller's cwd.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

APP="dist/saniwalens.app"
BIN="target/release/saniwalens-gui"
ICON="gui/src-tauri/icons/icon.icns"

# Safety net only: the icons are committed (tauri::generate_context! reads
# them at compile time), so this normally never fires.
if [ ! -s "$ICON" ]; then
  echo "icon.icns missing — regenerating with scripts/generate-icon.py"
  python3 scripts/generate-icon.py
fi

cargo build --release -p saniwalens-gui

# Reassemble from scratch so a previous run can never leave stale files.
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/saniwalens"
chmod 755 "$APP/Contents/MacOS/saniwalens"
cp "$ICON" "$APP/Contents/Resources/icon.icns"

# Real version, per the root build.rs convention: `git describe --tags` with
# the leading `v` off; 0.0.0 where git cannot answer.
version="0.0.0"
if described="$(git describe --tags 2>/dev/null)" && [ -n "$described" ]; then
  version="${described#v}"
fi

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleName</key>
	<string>saniwalens</string>
	<key>CFBundleIdentifier</key>
	<string>dev.armaniacs.saniwalens</string>
	<key>CFBundleShortVersionString</key>
	<string>${version}</string>
	<key>CFBundleVersion</key>
	<string>${version}</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleExecutable</key>
	<string>saniwalens</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>LSMinimumSystemVersion</key>
	<string>11.0</string>
</dict>
</plist>
EOF

echo "assembled $APP (version ${version})"
