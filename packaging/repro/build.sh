#!/usr/bin/env bash
# Build the release asset in the pinned container from packaging/repro/Dockerfile: the stripped
# binary and its bare-digest sidecar, in the shape 0.1.0 and 0.2.0 shipped.
#
# Sources are mounted under /src and the paths they are compiled from are rewritten to match, so
# the bytes do not depend on where the checkout lives: a tag build on CI, a build in a different
# directory, and `make repro` on a developer machine all produce the same file from a clean target
# directory.
#
# The container supplies rustc, gcc, binutils and glibc, so the host toolchain is never used and no
# local rustup or pacman state can change the result. It is Debian bookworm, which is also what sets
# the asset's glibc floor: the binary asks for the symbol versions of the glibc it was linked
# against, so building on a newer distribution would quietly stop it from starting on older ones.
# The floor is read back off the finished binary and the build fails if it rose above the ceiling
# below, which is what keeps the asset runnable on the distributions it claims.
#
# Usage: build.sh [--clean] [--max-glibc X.Y]
#   IMAGEBEAR_DIR   ImageBear checkout to build against (default: ../ImageBear)
#   REPRO_OUT       where the assets are written (default: ./release)
#   REPRO_IMAGE     image tag to build and run (default: inkbear-repro:1.100.1)
set -euo pipefail

# The oldest glibc the asset may ask for, which is also the oldest distribution it is promised to
# start on: 2.35 is Ubuntu 22.04, and Debian 12, Ubuntu 24.04 and Fedora 39 are all newer. Bookworm
# itself links 2.36, so this is a real check rather than a restatement: a dependency that starts
# using a 2.36 symbol fails the build instead of quietly dropping 22.04.
max_glibc=2.35

usage() {
	cat <<'EOF'
usage: build.sh [--clean] [--max-glibc X.Y]

  --clean         discard the cached build before compiling
  --max-glibc X.Y fail if the binary asks for a newer glibc than this (default 2.35)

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

clean=0
while [ $# -gt 0 ]; do
	case $1 in
	--clean) clean=1 ;;
	--max-glibc)
		shift
		[ $# -gt 0 ] || die "--max-glibc needs a version"
		max_glibc=$1
		;;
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
src=/src/inkbear
engine_in=/src/ImageBear
cargo=/cargo
rustflags="--remap-path-prefix=$root=$src --remap-path-prefix=$engine=$engine_in"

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

asset=$out/inkbear-linux-x86_64

# The remap is the reason two machines agree on the bytes, so check it held: a build-machine path
# left in the binary means the rewrite missed a crate and the asset is not portable.
if strings -a "$asset" | grep -qE "^($root|$engine)/"; then
	printf 'build.sh: %s still names a source path from this machine\n' "$asset" >&2
	exit 1
fi

# The floor is a property of the finished file, not of the image, so read it back and refuse to call
# a build good when it silently raised what the asset needs.
floor=$(readelf --version-info "$asset" | grep -o 'GLIBC_[0-9.]*' | sed 's/^GLIBC_//' | sort -Vu | tail -n 1)
[ -n "$floor" ] || die "no glibc requirement found in $asset"
newest=$(printf '%s\n%s\n' "$max_glibc" "$floor" | sort -V | tail -n 1)
if [ "$newest" != "$max_glibc" ]; then
	die "the binary needs glibc $floor, above the $max_glibc ceiling: the image is built on too new a distribution"
fi

file "$asset"
printf 'glibc floor %s\n' "$floor"
printf 'sha256 %s\n' "$(cat "$out/inkbear-linux-x86_64.sha256")"
