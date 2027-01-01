#!/usr/bin/env bash
# The release program for Linux on x86-64, target/release/manytalk, linked in an older system:
# AlmaLinux 8, whose C library is glibc 2.28 (docs/maintain/development.md, "The package for Linux").
#
#   scripts/linux-build.sh                in a container: needs Docker
#   scripts/linux-build.sh --root DIR     in the files of such a system below DIR, with gcc in them:
#                                         needs bubblewrap (bwrap) and no rights
#   MT_LINUX_ROOT=DIR                     the same for scripts/package.sh and scripts/release-gate.sh
#
# A program asks for the symbols' versions of the system that links it, so one that is linked on a
# new distribution does not start on an old one, or writes a warning there at every start
# (tools/elf_needs.py). Everything else is the build of every other system: this checkout, the
# toolchain that rustup has here, the packages of its Cargo home, the flags of
# scripts/release-flags.sh, all under the paths that they have outside, so that cargo takes the
# program for its own afterwards and does not build it again. Only the linker, gcc, and the C library
# beside it are the older system's.
set -euo pipefail
cd "$(dirname "$0")/.."

# AlmaLinux 8.10, by the digest of its image; supported until 2029.
image=quay.io/almalinuxorg/almalinux@sha256:e85b75cd6ce05cd1e7616d4b2590077e0acc395e7ee73a9f887b17d1591b6ef3

root=${MT_LINUX_ROOT:-}
while [[ $# -gt 0 ]]; do
    case $1 in
        --root) root=${2:?--root needs a directory}; shift 2 ;;
        -h | --help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
        *) echo "linux-build: unknown argument $1 (see --help)" >&2; exit 2 ;;
    esac
done
fail() { printf 'linux-build: FAILED: %s\n' "$*" >&2; exit 1; }

[[ $(uname -s) == Linux && $(uname -m) == x86_64 ]] || fail "this builds on Linux on x86-64 alone"
. scripts/release-flags.sh
release_flags || fail "no flags for the release build (above)"
checkout=$PWD
toolchain=$(rustc --print sysroot)
cargo_home=${CARGO_HOME:-$HOME/.cargo}
mkdir -p "$cargo_home"
# The packages now, so that the build needs no network.
cargo fetch --locked --quiet
flags=CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS
set_inside=(
    "PATH=$toolchain/bin:/usr/bin:/bin"
    "CARGO_HOME=$cargo_home"
    "CARGO_NET_OFFLINE=true"
    "CARGO_INCREMENTAL=${CARGO_INCREMENTAL:-0}"
    "CARGO_TERM_COLOR=${CARGO_TERM_COLOR:-auto}"
    "$flags=${!flags}"
)
build='cargo build --release --locked -p manytalk'

if [[ -n $root ]]; then
    command -v bwrap > /dev/null || fail "bubblewrap (bwrap) is not installed"
    [[ -x $root/usr/bin/gcc ]] || fail "$root has no usr/bin/gcc: it is no such system, or gcc is not installed in it"
    version=$(sed -n 's/^PRETTY_NAME="\(.*\)"$/\1/p' "$root/etc/os-release")
    echo "linux-build: in ${version:-$root}, its files below $root"
    enter=(bwrap --unshare-pid --unshare-net --die-with-parent --tmpfs / --ro-bind "$root/usr" /usr
        --ro-bind "$root/etc" /etc --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64
        --dev /dev --proc /proc --dir /tmp)
    for directory in "$toolchain" "$cargo_home" "$checkout"; do
        enter+=(--bind "$directory" "$directory")
    done
    enter+=(--chdir "$checkout" --clearenv --setenv HOME /tmp)
    for setting in "${set_inside[@]}"; do
        enter+=(--setenv "${setting%%=*}" "${setting#*=}")
    done
    "${enter[@]}" /bin/bash -c "$build"
else
    command -v docker > /dev/null || fail "neither Docker nor --root DIR (see --help)"
    echo "linux-build: in a container of AlmaLinux 8"
    enter=(docker run --rm --volume "$toolchain:$toolchain:ro" --volume "$cargo_home:$cargo_home"
        --volume "$checkout:$checkout" --workdir "$checkout")
    for setting in "${set_inside[@]}"; do
        enter+=(--env "$setting")
    done
    # The container's user is root: what it wrote goes back to this one, also after a failure.
    "${enter[@]}" "$image" /bin/bash -euc "trap 'chown -R $(id -u):$(id -g) \"$checkout/target\" \"$cargo_home\"' EXIT
        mkdir -p target
        dnf -y -q install gcc > /dev/null
        $build"
fi
python3 -I tools/elf_needs.py --check target/release/manytalk
