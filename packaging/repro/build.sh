#!/usr/bin/env bash
# Build the release asset in the pinned container from packaging/repro/Dockerfile: the stripped
# binary and its bare-digest sidecar, in the shape 0.1.0 and 0.2.0 shipped.
#
# Two layouts, because this has to do two opposite things.
#
#   default         Sources are mounted under /src and the paths they are compiled from are
#                   rewritten to match, so the bytes do not depend on where the checkout lives.
#                   This is the layout a release uses, on a developer machine and on CI, and two
#                   runs from a clean target directory must agree byte for byte.
#
#   --match-0.2.0   Sources are mounted at the absolute paths 0.2.0 was built at and nothing is
#                   rewritten, because that asset carries those paths in its panic locations. This
#                   is how a change to the image is judged: built this way it reproduces 0.2.0
#                   apart from gcc's crtbeginS.o, and that is the one input no public archive
#                   keeps, since 0.2.0 was cut with CachyOS's gcc rebuild rather than Arch's.
#
# The container supplies rustc, gcc, binutils and glibc in both layouts; the host toolchain is
# never used, so no local rustup or pacman state can change the result.
#
# Usage: build.sh [--match-0.2.0] [--clean]
#   IMAGEBEAR_DIR   ImageBear checkout to build against (default: ../ImageBear)
#   REPRO_OUT       where the assets are written (default: ./release)
#   REPRO_IMAGE     image tag to build and run (default: inkbear-repro:1.100.1)
set -euo pipefail

usage() {
	cat <<'EOF'
usage: build.sh [--match-0.2.0] [--clean]

  --match-0.2.0  build at the paths 0.2.0 used, without rewriting them, to compare with that asset
  --clean        discard the cached build before compiling

environment:
  IMAGEBEAR_DIR  ImageBear checkout to build against (default: ../ImageBear)
  REPRO_OUT      where the assets are written (default: ./release)
  REPRO_IMAGE    image tag to build and run (default: inkbear-repro:1.100.1)
EOF
}

die() {
	printf 'build.sh: %s\n' "$*" >&2
	exit 1
}

here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
root=$(cd -- "$here/../.." && pwd -P)
engine=$(cd -- "${IMAGEBEAR_DIR:-$root/../ImageBear}" && pwd -P)
image=${REPRO_IMAGE:-inkbear-repro:1.100.1}

match=0
clean=0
while [ $# -gt 0 ]; do
	case $1 in
	--match-0.2.0) match=1 ;;
	--clean) clean=1 ;;
	-h | --help)
		usage
		exit 0
		;;
	*) die "unknown argument: $1" ;;
	esac
	shift
done

out=${REPRO_OUT:-$root/release}
mkdir -p -- "$out"
out=$(cd -- "$out" && pwd -P)

build=$root/target/repro
cache=$build/cargo
if [ "$match" -eq 1 ]; then
	src=/home/aureus/Nextcloud/Projects/InkBear
	engine_in=/home/aureus/Nextcloud/Projects/ImageBear
	cargo=/home/aureus/.cargo
	cache=$build/cargo-0.2.0
	rustflags=
else
	src=/src/inkbear
	engine_in=/src/ImageBear
	cargo=/cargo
	rustflags="--remap-path-prefix=$root=$src --remap-path-prefix=$engine=$engine_in"
fi

if [ "$clean" -eq 1 ]; then
	rm -rf -- "$build/target"
fi
mkdir -p -- "$cache" "$build/target"

# Cached layers make this cheap when nothing changed, and it keeps the image from going stale behind
# an edited Dockerfile.
docker build --quiet -t "$image" "$here"

inner=$(
	cat <<'INNER'
set -euo pipefail
cd "$SRC"
cargo build --locked --release
install -m 0755 "$CARGO_TARGET_DIR/release/inkbear" /out/inkbear-linux-x86_64
strip --strip-all /out/inkbear-linux-x86_64
# The sidecar holds the bare digest and a newline, as it does on 0.1.0 and 0.2.0, so it reads as
# one value rather than sha256sum's path-tagged line.
sha256sum /out/inkbear-linux-x86_64 | cut -d' ' -f1 > /out/inkbear-linux-x86_64.sha256
INNER
)

# The container runs as this user, so nothing it writes into the checkout or target directory needs
# repairing afterwards.
docker run --rm \
	--user "$(id -u):$(id -g)" \
	-e HOME=/tmp \
	-e "SRC=$src" \
	-e "CARGO_HOME=$cargo" \
	-e CARGO_TARGET_DIR=/build/target \
	-e "RUSTFLAGS=$rustflags" \
	-v "$root:$src:ro" \
	-v "$engine:$engine_in:ro" \
	-v "$cache:$cargo" \
	-v "$build:/build" \
	-v "$out:/out" \
	-w "$src" \
	"$image" bash -euc "$inner"

file "$out/inkbear-linux-x86_64"
printf 'sha256 %s\n' "$(cat "$out/inkbear-linux-x86_64.sha256")"
