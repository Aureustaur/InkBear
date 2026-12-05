# InkBear quality gate. `make gate` is the check every change must pass.
.PHONY: gate clippy test fmt run release install

gate: fmt clippy test

fmt:
	cargo fmt --all -- --check

clippy:
	cargo clippy --offline --all-targets -- -D warnings

test:
	cargo test --offline

run:
	cargo run --offline

release:
	cargo build --offline --release

# Linux desktop install. Override PREFIX or DESTDIR for packaging.
PREFIX ?= /usr/local
DESTDIR ?=

install: release
	install -Dm755 target/release/inkbear $(DESTDIR)$(PREFIX)/bin/inkbear
	install -Dm644 packaging/inkbear.desktop $(DESTDIR)$(PREFIX)/share/applications/inkbear.desktop
	install -Dm644 assets/inkbear-icon.png $(DESTDIR)$(PREFIX)/share/icons/hicolor/256x256/apps/inkbear.png
	install -Dm644 assets/inkbear-icon.svg $(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/inkbear.svg
	-update-desktop-database $(DESTDIR)$(PREFIX)/share/applications 2>/dev/null
