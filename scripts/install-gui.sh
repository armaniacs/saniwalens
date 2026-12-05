#!/usr/bin/env bash
# Install or remove the assembled GUI app bundle (macOS only).
#
#   scripts/install-gui.sh install     build dist/saniwalens.app, then copy
#                                      it to $DESTDIR$APPDIR/saniwalens.app
#   scripts/install-gui.sh uninstall   remove that copy (no error if absent)
#
# APPDIR defaults to ~/Applications; DESTDIR prepends a staging root exactly
# like the CLI's `make install` (e.g. DESTDIR=/tmp/pkg stages under /tmp/pkg).
# `ditto` copies the bundle with its metadata (Finder flags, xattrs), which
# `cp -R` may drop; an existing bundle is replaced so reinstalls stay clean.
# Non-Darwin platforms get an explicit skip with exit 0: the .app is a macOS
# artifact, and the same GUI runs from source on Linux (make run-gui).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

MODE="${1:-}"
case "$MODE" in
  install) ;;
  uninstall) ;;
  *)
    echo "usage: $0 install|uninstall" >&2
    exit 2
    ;;
esac

if [ "$(uname)" != "Darwin" ]; then
  echo "skip: install-gui manages the macOS .app (uname=$(uname) is not Darwin); on Linux run the GUI from source: make run-gui"
  exit 0
fi

APPDIR="${APPDIR-$HOME/Applications}"
DESTDIR="${DESTDIR:-}"
# An explicitly empty APPDIR (or "/" alone) would turn DEST into "/saniwalens.app",
# so refuse before any build or rm -rf runs. Note: ${APPDIR-...} (not :-)
# keeps an explicit empty string empty so this guard can see it.
if [ -z "$APPDIR" ] || [ "$APPDIR" = "/" ]; then
  echo "error: APPDIR must be a non-empty directory path (not empty or /)" >&2
  exit 2
fi
DEST="$DESTDIR$APPDIR/saniwalens.app"

case "$MODE" in
  install)
    ./scripts/build-macos-app.sh
    rm -rf "$DEST"
    mkdir -p "$DESTDIR$APPDIR"
    ditto dist/saniwalens.app "$DEST"
    echo "installed: $DEST"
    ;;
  uninstall)
    if [ -d "$DEST" ]; then
      rm -rf "$DEST"
      echo "removed: $DEST"
    else
      echo "not installed: $DEST (nothing to do)"
    fi
    ;;
esac
