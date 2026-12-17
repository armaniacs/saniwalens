# saniwalens — Make wrapper around Cargo.
#
# Plain `cargo` also works (`cargo build --release`); the pinned toolchain and
# the `just` recipes live in the Nix flake / justfile. This Makefile exists so
# the familiar `make build`, `make test`, `make install` spellings work with
# nothing but a recent stable Rust and a C compiler (bundled SQLite) installed.
#
# Examples:
#   make build                          # release binary at target/release/saniwalens
#   make test                           # run the test suite
#   make install                        # install to ~/.local/bin (no sudo needed)
#   make install PREFIX=/usr/local     # install to /usr/local/bin
#   make install DESTDIR=/tmp/pkg PREFIX=/usr  # staged install for packaging
#   make install-gui                    # assemble + install dist/saniwalens.app (macOS only)
#
# Variables (all overridable on the command line):
#   PREFIX   install prefix (default: ~/.local)
#   BINDIR   binary directory (default: $(PREFIX)/bin)
#   APPDIR   .app install directory (default: $(HOME)/Applications; macOS only)
#   DESTDIR  staging root prepended to BINDIR (default: empty)
#   CARGO    cargo binary (default: cargo; extra flags via CARGOFLAGS)

PREFIX  ?= $(HOME)/.local
BINDIR  ?= $(PREFIX)/bin
APPDIR  ?= $(HOME)/Applications
DESTDIR ?=
CARGO   ?= cargo
CARGOFLAGS ?=

BIN         := saniwalens
# Cargo may redirect its target directory (user-level build.target-dir or
# CARGO_TARGET_DIR); resolve it through cargo metadata instead of assuming
# ./target so `make install` works in both layouts.
TARGET_DIR  := $(shell $(CARGO) metadata --format-version 1 --no-deps 2>/dev/null | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])' 2>/dev/null)
RELEASE_BIN := $(if $(TARGET_DIR),$(TARGET_DIR),target)/release/$(BIN)

.DEFAULT_GOAL := help

.PHONY: help build test install install-gui uninstall-gui uninstall check fmt clean gui-check deny gui run-gui app icon e2e-gui

help: ## Show this help
	@grep -E '^[a-zA-Z0-9_-]+:.*?## ' $(MAKEFILE_LIST) | sort | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-10s\033[0m %s\n", $$1, $$2}'

build: ## Build the release binary (target/release/saniwalens)
	$(CARGO) build --release $(CARGOFLAGS)

test: ## Run the test suite
	$(CARGO) test $(CARGOFLAGS)

install: build ## Install the release binary into $(DESTDIR)$(BINDIR)
	mkdir -p "$(DESTDIR)$(BINDIR)"
	install -m 755 "$(RELEASE_BIN)" "$(DESTDIR)$(BINDIR)/$(BIN)"

uninstall: ## Remove the installed binary from $(DESTDIR)$(BINDIR)
	rm -f "$(DESTDIR)$(BINDIR)/$(BIN)"

install-gui: ## Assemble dist/saniwalens.app and install into $(DESTDIR)$(APPDIR) (macOS; skips elsewhere)
	DESTDIR="$(DESTDIR)" APPDIR="$(APPDIR)" ./scripts/install-gui.sh install

uninstall-gui: ## Remove the installed GUI app from $(DESTDIR)$(APPDIR)
	DESTDIR="$(DESTDIR)" APPDIR="$(APPDIR)" ./scripts/install-gui.sh uninstall

check: ## Lint + format check (the CI gate): rustfmt --check, then clippy
	$(CARGO) fmt --check
	$(CARGO) clippy --all-targets --all-features -- -D warnings

fmt: ## Format all Rust code in place
	$(CARGO) fmt $(CARGOFLAGS)

clean: ## Remove build artifacts
	$(CARGO) clean

gui-check: ## Run the GUI dictionary gates (CP932 floor + en/ja key parity, node stdlib only)
	node --test scripts/cp932-gui.test.mjs scripts/gui-parity.test.mjs

deny: ## Run cargo-deny policy gate (advisories + licenses + bans + sources)
	cargo deny check

gui: ## Build the GUI release binary (target/release/saniwalens-gui)
	$(CARGO) build --release -p saniwalens-gui $(CARGOFLAGS)

run-gui: ## Run the Tauri GUI from source
	$(CARGO) run -p saniwalens-gui $(CARGOFLAGS)

app: ## Assemble dist/saniwalens.app (macOS: binary + icon + Info.plist)
	./scripts/build-macos-app.sh

icon: ## Regenerate the committed app icons (pure-stdlib Python)
	python3 ./scripts/generate-icon.py

e2e-gui: ## Verify the GUI build chain (frontend, JS, tests, .app, plist, Mach-O, icon)
	./scripts/e2e-gui.sh
