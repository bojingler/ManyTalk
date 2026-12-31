#!/usr/bin/env bash
# The README quickstart verified on a clean machine (ADR-021 G.5 as amended at WS-H1.1's merge; J.1
# step 6; docs/maintain/conformance.md "The quickstart check"; slice WS-D7.2):
#
#   scripts/quickstart-check.sh [--warm] [--repo PATH|URL] [--commit REV] [--fresh-cargo-home] [--keep]
#
#   --repo PATH|URL     the repository to clone (default: this checkout's own repository)
#   --commit REV        the commit the clone checks out (default: this checkout's HEAD)
#   --warm              no clone: the block runs in this checkout itself, reusing its target/ (and
#                       writing its build/kernel.mtimage), for round 3's rehearsals and for a README
#                       edit not yet committed
#   --fresh-cargo-home  a fresh CARGO_HOME in the scratch directory with the network allowed, G.5's
#                       alternative: cargo then reads the crates.io index once (about 3.4 MB of
#                       metadata) and downloads the crates of the trust suite, which the shipped
#                       program links (crates/mt-trust; ADR-007), about 8 MB
#   --keep              keep the scratch directory and print where it is
#
# The steps:
#   1. a fresh scratch directory (mktemp), git clone REPO ManyTalk and git checkout --detach REV in
#      it; a clone that already has a target/ is refused;
#   2. the documented prerequisites asserted: rustup, cargo and python3 exist; rustc --version is
#      recorded in the clone, where rust-toolchain.toml chooses the toolchain;
#   3. the environment of the recommended form: CARGO_HOME the developer's ($CARGO_HOME or
#      ~/.cargo), read-only — CARGO_NET_OFFLINE=true, CARGO_CACHE_AUTO_CLEAN_FREQUENCY=never, so
#      that it has to hold the trust suite's crates before (cargo fetch --locked), and
#      afterwards no crate downloaded into or unpacked under it (registry/cache, registry/src, git/)
#      —; CARGO_TARGET_DIR the clone's own target/, fresh; MANYTALK_IMAGE and RUSTFLAGS unset;
#      credentials are never read;
#   4. tools/quickstart_check.py run: the one sh block between README.md's "## Quickstart" and the
#      next "## " heading, line by line in the clone, each line through bash in a process group of
#      its own under its limit — 600 s for the build, 300 s for a test line (WS-K44b), 60 s for every
#      other line — and every exit status 0; only the serve line's interaction is replaced: started with --port 0 and a pipe as
#      standard input, one code.source and one eval.evaluate round trip over the WebSocket, then a
#      stop line and exit status 0. The URL and its session token are never printed.
# Exit status 0 when every line passed, 1 otherwise, 2 for a bad argument.
#
# On Windows (Git Bash; ADR-024 C.2, slice WS-N1.2; MT_PLATFORM=windows takes the branch anywhere)
# the block's lines run through PowerShell, as the README says they run there as written (C.2,
# item 4; tools/quickstart_check.py), every line and the server as a Job Object; the paths handed
# to cargo, git and Python — the clone, CARGO_HOME, CARGO_TARGET_DIR — are written C:/…; and the
# clean clone may come from a bundle (--repo D:/…/manytalk.bundle; the owner's decision D52).
set -uo pipefail
cd "$(dirname "$0")/.."
checkout=$PWD
# The platform's branch: uname -s, or MT_PLATFORM=windows. native_path PATH: on Windows the path
# written C:/… for a native program (MSYS rewrites /c/… only at an argument's start, and an
# environment variable's value only when it looks like a path; ADR-024 C.1), elsewhere unchanged.
platform=${MT_PLATFORM:-$(uname -s)}
windows=
python=python3
case $platform in
    MINGW*|MSYS*|CYGWIN*|windows)
        windows=1
        # The interpreter by its own path: python3 may be an app execution alias there, whose
        # interpreter Windows starts outside the job of the step that runs this script.
        python=$(python3 -c 'import sys; print(sys.executable)' 2> /dev/null) || python=python3 ;;
esac
native_path() {
    if [[ -n $windows ]] && command -v cygpath > /dev/null 2>&1; then cygpath -m "$1"; else printf '%s\n' "$1"; fi
}
checkout=$(native_path "$checkout")

repo=
commit=
warm=
fresh_home=
keep=
while [[ $# -gt 0 ]]; do
    case $1 in
        --repo) repo=${2:?--repo needs a path or URL}; shift 2 ;;
        --commit) commit=${2:?--commit needs a revision}; shift 2 ;;
        --warm) warm=1; shift ;;
        --fresh-cargo-home) fresh_home=1; shift ;;
        --keep) keep=1; shift ;;
        -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
        *) echo "quickstart-check: unknown argument $1 (see --help)" >&2; exit 2 ;;
    esac
done
if [[ -n $warm && ( -n $repo || -n $commit ) ]]; then
    echo "quickstart-check: --warm runs in this checkout; --repo and --commit choose a clone" >&2
    exit 2
fi

say() { printf 'quickstart-check: %s\n' "$*"; }
fail() { printf 'quickstart-check: FAILED: %s\n' "$*"; exit 1; }

# 2. The documented prerequisites (README.md's Quickstart, ADR-021 G.5 (2)).
for tool in git rustup cargo python3; do
    command -v "$tool" > /dev/null || fail "$tool is not installed (the quickstart's prerequisites: rustup with cargo, Python 3, git)"
done

scratch=$(mktemp -d "${TMPDIR:-/tmp}/manytalk-quickstart.XXXXXX") || fail "cannot create a scratch directory"
scratch=$(native_path "$scratch")
cleanup() {
    if [[ -n $keep ]]; then
        say "the scratch directory is kept: $scratch"
    else
        rm -rf "$scratch"
    fi
}
trap cleanup EXIT
trap 'exit 143' TERM INT

# 1. The fresh clone at the commit (or, with --warm, this checkout).
if [[ -n $warm ]]; then
    root=$checkout
    say "--warm: the block runs in this checkout ($root), reusing its target/"
else
    repo=${repo:-$checkout}
    commit=${commit:-$(git -C "$checkout" rev-parse HEAD)}
    root=$scratch/ManyTalk
    say "git clone $repo into a fresh scratch directory, at $commit"
    git clone --quiet --no-checkout "$repo" "$root" || fail "git clone $repo failed"
    git -C "$root" checkout --quiet --detach "$commit" 2> "$scratch/checkout.err" \
        || fail "the clone cannot see the commit $commit ($(head -1 "$scratch/checkout.err")): commit it, or name a repository that has it (--repo)"
    [[ ! -e $root/target ]] || fail "the clone already has a target/: a clean machine builds from nothing (ADR-021 G.5)"
    say "the clone is at $(git -C "$root" log -1 --format='%h %s')"
fi
[[ -f $root/README.md ]] || fail "$root has no README.md"

# 3. The environment.
unset MANYTALK_IMAGE RUSTFLAGS CARGO_BUILD_TARGET_DIR
export CARGO_TARGET_DIR=$root/target
export CARGO_TERM_COLOR=never
if [[ -n $fresh_home ]]; then
    export CARGO_HOME=$scratch/cargo-home
    mkdir -p "$CARGO_HOME"
    unset CARGO_NET_OFFLINE
    say "CARGO_HOME fresh ($CARGO_HOME), the network allowed for the crates.io index"
else
    CARGO_HOME=$(native_path "${CARGO_HOME:-$HOME/.cargo}")
    export CARGO_HOME
    export CARGO_NET_OFFLINE=true
    export CARGO_CACHE_AUTO_CLEAN_FREQUENCY=never
    say "CARGO_HOME the developer's ($CARGO_HOME), read-only: CARGO_NET_OFFLINE=true, no automatic cache cleaning"
fi
say "CARGO_TARGET_DIR $CARGO_TARGET_DIR$([[ -n $warm ]] && echo ' (this checkout'"'"'s)' || echo ' (fresh)')"
say "toolchain: $(cd "$root" && rustup --version 2> /dev/null | head -1); $(cd "$root" && rustc --version) — $(cd "$root" && cargo --version)"
say "python: $(python3 --version 2>&1)"
stamp=$scratch/cargo-home.stamp
touch "$stamp"

# 4. The block, line by line, by this checkout's tool (the clone's README is the input).
"$python" -B "$checkout/tools/quickstart_check.py" run --root "$root" "$root/README.md"
status=$?

# The developer's CARGO_HOME was read only: nothing downloaded or unpacked into it.
if [[ -z $fresh_home ]]; then
    written=$(cd "$CARGO_HOME" 2> /dev/null && find registry/cache registry/src git -maxdepth 3 -newer "$stamp" 2> /dev/null | head -5)
    if [[ -n $written ]]; then
        say "FAILED: the run wrote into the developer's CARGO_HOME (a download or an unpacked crate): $(echo "$written" | tr '\n' ' ')"
        status=1
    else
        say "CARGO_HOME: nothing downloaded or unpacked (registry/cache, registry/src and git/ unchanged)"
    fi
fi

if [[ $status -ne 0 ]]; then
    say "FAILED"
    exit 1
fi
say "passed: the README quickstart runs on a clean machine"
