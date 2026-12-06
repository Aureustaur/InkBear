# The pinned build environment for InkBear release assets.
#
# A release asset has to be the bytes a developer can rebuild on their own machine, so everything
# `cargo build --release` would otherwise take from the host is fixed here: rustc (which also
# supplies the linker, rust-lld), gcc (whose crtbeginS/crtendS objects are linked into the binary),
# binutils (strip) and glibc. Nothing is installed from a rolling mirror.
#
# Two pins, and both are needed. The base image digest fixes the starting filesystem, and the
# snapshot date fixes every package installed on top of it, because a mirror would otherwise hand
# back whatever rustc and gcc happen to be current that day. Bump them together, rebuild with
# `packaging/repro/build.sh --match-0.2.0` to see what the change does to the bytes, and record the
# new digest in CHANGELOG.md.
FROM archlinux@sha256:2c5ac1ad1892a11f26b77c0de62d15556ab4b11e97c166db9706f13e35ab77a7

# Arch keeps a date-stamped copy of every repository, so a snapshot resolves for good.
ARG SNAPSHOT=2026/12/05

RUN printf '%s\n' \
      '[options]' \
      'Architecture = x86_64' \
      'SigLevel = Required DatabaseOptional' \
      'LocalFileSigLevel = Optional' \
      '[core]' \
      "Server = https://archive.archlinux.org/repos/${SNAPSHOT}/\$repo/os/\$arch" \
      '[extra]' \
      "Server = https://archive.archlinux.org/repos/${SNAPSHOT}/\$repo/os/\$arch" \
      > /etc/pacman.conf

# -uu, so a base image built after the snapshot is walked back to it instead of being left ahead of
# it. The window libraries are winit's link inputs, not something InkBear uses at runtime here.
RUN pacman -Syuu --noconfirm --needed \
      rust gcc binutils \
      pkgconf ca-certificates file \
      libxkbcommon wayland libx11 libxcursor libxrandr libxi mesa libglvnd \
 && pacman -Scc --noconfirm

# The toolchain is the whole point of the image, so let a wrong snapshot fail the build rather than
# quietly produce a binary that is nobody's.
RUN set -eu; \
    rustc -V; cc --version | head -n 1; strip --version | head -n 1; \
    test "$(rustc -V | cut -d' ' -f2)" = 1.100.1
