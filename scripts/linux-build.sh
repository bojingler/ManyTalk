#!/usr/bin/env bash
# The release program for Linux on x86-64, target/release/manytalk, linked in an older system:
# a container of AlmaLinux 8, whose C library is glibc 2.28 (docs/maintain/development.md, "The
# package for Linux"). It needs Docker.
#
#   scripts/linux-build.sh
#
# A program asks for the symbols' versions of the system that links it, so one that is linked on a
# new distribution does not start on an old one, or writes a warning there at every start
# (tools/elf_needs.py). Everything else is the build of every other system: this checkout, the
# toolchain that rustup has here, the packages of its Cargo home, the flags of
# scripts/release-flags.sh, all under the paths that they have outside, so that cargo takes the
# program for its own afterwards and does not build it again. Only the linker, gcc, and the C library
# beside it are the older system's: the image is named by its digest, which Docker checks, and dnf
# checks the signature of gcc's packages with the key in that image.
set -euo pipefail
cd "$(dirname "$0")/.."

# AlmaLinux 8.10; supported until 2029.
image=quay.io/almalinuxorg/almalinux@sha256:e85b75cd6ce05cd1e7616d4b2590077e0acc395e7ee73a9f887b17d1591b6ef3

case ${1:-} in
    "") ;;
    -h | --help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
    *) echo "linux-build: unknown argument $1 (see --help)" >&2; exit 2 ;;
esac
fail() { printf 'linux-build: FAILED: %s\n' "$*" >&2; exit 1; }

[[ $(uname -s) == Linux && $(uname -m) == x86_64 ]] || fail "this builds on Linux on x86-64 alone"
command -v docker > /dev/null || fail "there is no Docker, and it links in a container (see --help)"
. scripts/release-flags.sh
release_flags || fail "no flags for the release build (above)"
checkout=$PWD
toolchain=$(rustc --print sysroot)
cargo_home=${CARGO_HOME:-$HOME/.cargo}
mkdir -p "$cargo_home"
# The packages now, as this user.
cargo fetch --locked --quiet
flags=CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS

echo "linux-build: in a container of AlmaLinux 8"
# The container's user is root: what it wrote goes back to this one, also after a failure.
docker run --rm --volume "$toolchain:$toolchain:ro" --volume "$cargo_home:$cargo_home" \
    --volume "$checkout:$checkout" --workdir "$checkout" \
    --env "PATH=$toolchain/bin:/usr/bin:/bin" \
    --env "CARGO_HOME=$cargo_home" \
    --env "CARGO_NET_OFFLINE=true" \
    --env "CARGO_INCREMENTAL=${CARGO_INCREMENTAL:-0}" \
    --env "CARGO_TERM_COLOR=${CARGO_TERM_COLOR:-auto}" \
    --env "$flags=${!flags}" \
    "$image" /bin/bash -euc "trap 'chown -R $(id -u):$(id -g) \"$checkout/target\" \"$cargo_home\"' EXIT
        mkdir -p target
        dnf -y -q install gcc > /dev/null
        cargo build --release --locked -p manytalk"
python3 -I tools/elf_needs.py --check target/release/manytalk
