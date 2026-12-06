# InkBear quality gate. `make gate` is the check every change must pass.
.PHONY: gate clippy test fmt run release repro install install-user sync sync-enable sync-disable

gate: fmt clippy test

# Scoped to this workspace's package: --all also pulls in the editor-core path
# dependency, whose own checkout is not InkBear's to reformat.
fmt:
	cargo fmt -p inkbear-app -- --check

clippy:
	cargo clippy --offline --all-targets -- -D warnings

test:
	cargo test --offline

run:
	cargo run --offline

release:
	cargo build --offline --release

# The release asset, built in the pinned container under packaging/repro, so a tag and a developer
# machine produce the same bytes. `make release` stays the quick local build.
repro:
	./packaging/repro/build.sh

# Install into the user's own prefix, no root: ~/.local/bin/inkbear, the desktop entry under
# ~/.local/share/applications and the icons under ~/.local/share/icons, which the desktop reads
# without a logout. ~/.local/bin is on PATH here, so the entry's `Exec=inkbear` resolves.
install-user:
	@$(MAKE) --no-print-directory install PREFIX="$(HOME)/.local"

# Keep the installed copy in step with local builds: a systemd user path unit runs install-user
# whenever target/release/inkbear is replaced, so `cargo build --release` is all it takes to try a
# change from the desktop launcher.
SYSTEMD_USER ?= $(HOME)/.config/systemd/user

sync: sync-enable

sync-enable:
	@mkdir -p "$(SYSTEMD_USER)"
	sed -e 's|@PROJECT@|$(CURDIR)|g' packaging/systemd/inkbear-sync.path.in > "$(SYSTEMD_USER)/inkbear-sync.path"
	sed -e 's|@PROJECT@|$(CURDIR)|g' packaging/systemd/inkbear-sync.service.in > "$(SYSTEMD_USER)/inkbear-sync.service"
	systemctl --user daemon-reload
	systemctl --user enable --now inkbear-sync.path
	@$(MAKE) --no-print-directory install-user

sync-disable:
	-systemctl --user disable --now inkbear-sync.path
	rm -f "$(SYSTEMD_USER)/inkbear-sync.path" "$(SYSTEMD_USER)/inkbear-sync.service"
	-systemctl --user daemon-reload

# Linux desktop install. Override PREFIX or DESTDIR for packaging.
PREFIX ?= /usr/local
DESTDIR ?=

install: release
	install -Dm755 target/release/inkbear $(DESTDIR)$(PREFIX)/bin/inkbear
	install -Dm644 packaging/inkbear.desktop $(DESTDIR)$(PREFIX)/share/applications/inkbear.desktop
	install -Dm644 assets/inkbear-icon.png $(DESTDIR)$(PREFIX)/share/icons/hicolor/256x256/apps/inkbear.png
	install -Dm644 assets/inkbear-icon.svg $(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/inkbear.svg
	-update-desktop-database $(DESTDIR)$(PREFIX)/share/applications 2>/dev/null
