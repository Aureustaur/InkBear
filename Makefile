# InkBear quality gate. `make gate` is the check every change must pass.
.PHONY: gate clippy test fmt run release repro install install-user asset-check sync sync-enable sync-disable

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
	@$(MAKE) --no-print-directory install PREFIX="$(HOME)/.local" SYNC_SOURCE=$(SYNC_SOURCE)

# Keep the installed copy in step with whatever SYNC_SOURCE names: a systemd user path unit runs
# install-user whenever that file is replaced, so `cargo build --release` is all it takes to try a
# change from the desktop launcher, and `./packaging/repro/build.sh` is all it takes to try the
# bytes a release would ship.
SYSTEMD_USER ?= $(HOME)/.config/systemd/user

sync: sync-enable

sync-enable:
	@mkdir -p "$(SYSTEMD_USER)"
	@sed -e 's|@PROJECT@|$(CURDIR)|g' -e 's|@WATCH@|$(BINARY)|g' -e 's|@SOURCE@|$(SYNC_SOURCE)|g' \
		packaging/systemd/inkbear-sync.path.in > "$(SYSTEMD_USER)/inkbear-sync.path"
	@sed -e 's|@PROJECT@|$(CURDIR)|g' -e 's|@WATCH@|$(BINARY)|g' -e 's|@SOURCE@|$(SYNC_SOURCE)|g' \
		packaging/systemd/inkbear-sync.service.in > "$(SYSTEMD_USER)/inkbear-sync.service"
	systemctl --user daemon-reload
	systemctl --user enable inkbear-sync.path
	# restart, not --now: switching source rewrites the watched path, and an active path unit keeps
	# watching the old one until it is restarted.
	systemctl --user restart inkbear-sync.path
	@$(MAKE) --no-print-directory install-user SYNC_SOURCE=$(SYNC_SOURCE)
	@echo "sync: watching $(BINARY)"

sync-disable:
	-systemctl --user disable --now inkbear-sync.path
	rm -f "$(SYSTEMD_USER)/inkbear-sync.path" "$(SYSTEMD_USER)/inkbear-sync.service"
	-systemctl --user daemon-reload

# Linux desktop install. Override PREFIX or DESTDIR for packaging.
PREFIX ?= /usr/local
DESTDIR ?=

# Which binary is installed. `host` is the local release build, which is what a code change needs,
# and it stays the default. `asset` is release/inkbear-linux-x86_64: the exact bytes the pinned
# container produces for a release, so the launcher can be tried against what a tag would attach.
# The asset is never rebuilt here; make it with ./packaging/repro/build.sh first.
SYNC_SOURCE ?= host

ifeq ($(filter $(SYNC_SOURCE),host asset),)
$(error SYNC_SOURCE must be host or asset, not '$(SYNC_SOURCE)')
endif

ifeq ($(SYNC_SOURCE),asset)
BINARY := release/inkbear-linux-x86_64
INSTALL_DEPS := asset-check
else
BINARY := target/release/inkbear
INSTALL_DEPS := release
endif

# The asset is installed as shipped, so refuse it when it no longer matches the digest beside it:
# otherwise the launcher could be running bytes no release ever produced.
asset-check:
	@test -f $(BINARY) || { echo "no container asset: run ./packaging/repro/build.sh" >&2; exit 1; }
	@if [ -f $(BINARY).sha256 ]; then \
		want=$$(cat $(BINARY).sha256); \
		have=$$(sha256sum $(BINARY) | cut -d' ' -f1); \
		[ "$$want" = "$$have" ] || { echo "$(BINARY) does not match its sidecar" >&2; exit 1; }; \
	fi

install: $(INSTALL_DEPS)
	install -Dm755 $(BINARY) $(DESTDIR)$(PREFIX)/bin/inkbear
	install -Dm644 packaging/inkbear.desktop $(DESTDIR)$(PREFIX)/share/applications/inkbear.desktop
	install -Dm644 assets/inkbear-icon.png $(DESTDIR)$(PREFIX)/share/icons/hicolor/256x256/apps/inkbear.png
	install -Dm644 assets/inkbear-icon.svg $(DESTDIR)$(PREFIX)/share/icons/hicolor/scalable/apps/inkbear.svg
	-update-desktop-database $(DESTDIR)$(PREFIX)/share/applications 2>/dev/null
