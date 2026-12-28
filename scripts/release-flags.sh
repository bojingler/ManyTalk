# Sourced by scripts/package.sh and scripts/release-gate.sh, not run: the flags of a release build
# (ADR-021 G.1, the amendment of 2026-12-28).
#
# A panic in a crate of the registry names its source file by the full path in the Cargo home of the
# machine that builds, so a release would name its builder's account. The flags write /cargo for that
# directory; the crate and its version stay readable, and tools/third_party_notices.py finds them. The
# workspace's own files are named relative to it already.
#
# They go into the host target's variable, which cargo joins with .cargo/config.toml's flags for the
# target (ADR-024 A.4); RUSTFLAGS would replace those, and while it is set cargo reads neither. The gate
# sets them for all of its steps: scripts/check.sh builds target/release too, and step 9 packages it.
release_flags() {
    local home host name
    home=${CARGO_HOME:-$HOME/.cargo}
    if command -v cygpath > /dev/null 2>&1; then home=$(cygpath -w "$home"); fi
    case $home in
        *[[:space:]]*)
            echo "release-flags: $home has white space in it, at which cargo would part the flag: set CARGO_HOME" >&2
            return 1 ;;
    esac
    host=$(rustc -vV 2> /dev/null | sed -n 's/^host: //p')
    if [[ -z $host ]]; then
        echo "release-flags: rustc -vV names no host" >&2
        return 1
    fi
    name=CARGO_TARGET_$(printf '%s' "$host" | tr 'a-z-' 'A-Z_')_RUSTFLAGS
    case " ${!name:-} " in
        *" --remap-path-prefix=$home=/cargo "*) ;;
        *) export "$name=${!name:+${!name} }--remap-path-prefix=$home=/cargo" ;;
    esac
}
