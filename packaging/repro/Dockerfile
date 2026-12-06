# The pinned build environment for InkBear release assets.
#
# A release asset has to be the bytes a developer can rebuild on their own machine, so everything
# `cargo build --release` would otherwise take from the host is fixed here: rustc (which also
# supplies the linker, rust-lld), gcc (whose crtbeginS/crtendS objects are linked into the binary),
# binutils (strip) and glibc.
#
# The distribution also decides who can run the result. A linked binary asks for the symbol
# versions of the glibc it was built against, so building on a newer distribution raises the floor
# for everyone: the 0.2.0 asset, cut on Arch, needed glibc 2.44 and would not start on Debian 12 or
# Ubuntu 24.04. Bookworm links against 2.36, and the asset in practice asks for 2.35, which is Ubuntu
# 22.04; build.sh reads that number back off the finished binary and fails if it rises.
#
# Three pins, and all are needed. The base image digest fixes the starting filesystem, the snapshot
# date fixes every package installed on top of it (Debian keeps a date-stamped archive, so the same
# date resolves for good), and the rustc tarball digest fixes the compiler, because Debian's own
# rust is old. Bump them together, rebuild, and record the new digest in CHANGELOG.md.
FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e

# Debian's archive keeps every package version it has ever published, addressed by date, and
# debian-security is a separate archive with the same property.
ARG SNAPSHOT=20261205T000000Z

# The base image points apt at the rolling mirror; replace it before anything is installed, so no
# package can come from whatever happens to be current that day.
RUN rm -f /etc/apt/sources.list /etc/apt/sources.list.d/debian.sources \
 && printf '%s\n' \
      "deb http://snapshot.debian.org/archive/debian/${SNAPSHOT}/ bookworm main" \
      "deb http://snapshot.debian.org/archive/debian-security/${SNAPSHOT}/ bookworm-security main" \
      > /etc/apt/sources.list \
 && apt-get update \
 && apt-get install -y --no-install-recommends \
      build-essential binutils pkg-config ca-certificates curl xz-utils file \
      libwayland-dev libxkbcommon-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev \
      libgl1-mesa-dev libegl1-mesa-dev \
 && rm -rf /var/lib/apt/lists/*

# rustc 1.100.1 from the official tarball, checked against its published digest before it is
# unpacked. rustfmt and clippy are not installed: the container only builds, and `make gate` runs
# on the host and on CI.
ARG RUST_VERSION=1.100.1
ARG RUST_SHA256=cf0d1dc00dbccc0bc63ec0bdb3da8bafe3e969cb3fbfa36dc5e6205467a50fea

RUN set -eu; \
    tarball="rust-${RUST_VERSION}-x86_64-unknown-linux-gnu.tar.xz"; \
    curl -fsSLO "https://static.rust-lang.org/dist/${tarball}"; \
    echo "${RUST_SHA256}  ${tarball}" | sha256sum -c -; \
    tar -xf "${tarball}"; \
    "./rust-${RUST_VERSION}-x86_64-unknown-linux-gnu/install.sh" \
        --prefix=/usr/local --disable-ldconfig \
        --components=rustc,cargo,rust-std-x86_64-unknown-linux-gnu; \
    rm -rf "${tarball}" "rust-${RUST_VERSION}-x86_64-unknown-linux-gnu"

# The toolchain and the glibc it links against are the whole point of the image, so let a wrong
# one fail the build rather than quietly produce a binary that is nobody's, or that nobody on an
# older distribution can start.
RUN set -eu; \
    rustc -V; cargo -V; cc --version | head -n 1; strip --version | head -n 1; ldd --version | head -n 1; \
    test "$(rustc -V | cut -d' ' -f2)" = "${RUST_VERSION}"; \
    ldd --version | head -n 1 | grep -q ' 2\.36'
