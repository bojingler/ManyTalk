#!/usr/bin/env bash
# The release archive of ManyTalk for macOS arm64 (ADR-021 G.1 and J.1 step 9; slice WS-H1.1),
# since slice WS-N1.2 for Windows x86_64 (ADR-024 E.1) and since 0.12 for Linux x86_64 (G.1's
# amendment of 2027-01-01):
#
#   scripts/package.sh [--out DIR] [--no-build]
#
#   --out DIR   where the archive and its SHA-256 go, and where the script stages and smoke-tests
#               (default build/release; on success only the archive and its .sha256 remain there)
#   --no-build  use target/release/manytalk as it is (after a gate that built it) instead of
#               running cargo build --release -p manytalk first
#
# The steps, each ending the script with exit status 1 when it fails:
#   1. the release binary: cargo build --release -p manytalk (unless --no-build), with the flags of
#      scripts/release-flags.sh;
#   2. the version: manytalk --version — `manytalk <version> (image format …)` — names the archive
#      manytalk-<version>-<os>-<arch>.tar.gz, manytalk-0.1.0-macos-arm64.tar.gz for 0.1;
#   3. the embedded browser tools are current: python3 web/embed.py --check (the archive carries
#      no web/: the image embeds the assets, corpus/Web-Assets);
#   4. a fresh image with sources: manytalk build corpus -o kernel.mtimage;
#   5. the contents staged under one directory of the archive's name — manytalk, kernel.mtimage,
#      corpus/, README.md, CHANGELOG.md, SECURITY.md, LICENSE, docs/, since slice WS-K7 spec/ and
#      CONTRIBUTING.md, which the README links, since slice WS-CC1 claude-code/, the Claude Code
#      plugin's marketplace (ADR-035 H.1), and since slice WS-K48 THIRD-PARTY-NOTICES.txt beside
#      LICENSE (the administrator's decision D154), and since 0.11 CREDITS.md; the sources and documents as the tracked files
#      of the checkout (git ls-files: nothing untracked travels, an eval run's results/ among it) —
#      and nothing else (no web/, no target/), checked against that list. Before them the binary and
#      the image are searched for the packer's home, its Cargo home and the checkout: a release names
#      no directory of the machine that built it. The notice comes next:
#      python3 tools/third_party_notices.py write for the staged binary and the toolchain's host
#      target — the Rust standard library, the crates built into it, compiler_builtins and core's
#      Unicode data, from the toolchain's copyright records and tools/third_party_notices.toml —,
#      generated, never tracked, and its refusal (the binary links a crate, a version or a commit the
#      notice would not cover) ends the script before an archive is written. The repository's own
#      THIRD-PARTY-NOTICES.txt beside LICENSE, every target's (D161; slice WS-K52), is no source of
#      the archive: the archive carries its target's notice under the same name;
#   6. the links (slice WS-K7): every relative link of the staged Markdown resolves inside the
#      staged directory — python3 tools/docs_check.py --root <it> with the repository's allow-list,
#      tools/docs_check_allow.txt —, so a document the archive lacks fails here, before the archive
#      is written;
#   7. the archive, a tar.gz without macOS metadata, extended attributes or the packer's ownership,
#      and its SHA-256 beside it (<archive>.sha256, shasum -a 256 format);
#   8. the smoke test of ADR-021 J.1 step 9 in a scratch directory: unpack, ./manytalk --version
#      (step 2's line), ./manytalk run --eval '3 + 4' with no --image, no $MANYTALK_IMAGE and no
#      build/ — the image found next to the executable (G.1), from the unpacked directory and from
#      an unrelated working directory, nothing built —, ./manytalk verify corpus kernel.mtimage,
#      and the notice unpacked beside LICENSE, its first line naming the version (D154).
# The summary names the commit (and warns when the working tree has uncommitted changes), the
# archive, its size, its SHA-256 and its top-level listing. Every manytalk run is under a time
# limit, so a hang ends as a failure.
#
# On Windows (Git Bash; ADR-024 C.2 item 2, E.1; MT_PLATFORM=windows takes the branch anywhere,
# tools/tests/test_package.py on the Mac): the binary is target/release/manytalk.exe and travels
# as manytalk.exe; step 1 refuses to build with RUSTFLAGS set, which would make cargo ignore
# .cargo/config.toml's static C runtime and 8 MiB main stack (A.4); the archive is
# manytalk-<version>-windows-x86_64.zip — deflated, its entries in sorted order — with its
# .sha256 in the same format, both written by tools/package_zip.py; the smoke test unpacks it with
# the same tool, runs ./manytalk.exe as above, and checks one more thing: the executable's import
# table names no C runtime DLL and its main thread's stack reserve is 8 MiB
# (tools/pe_imports.py --check); every limit runs as a Job Object (tools/proctree.py).
#
# On Linux (MT_PLATFORM=Linux takes the branch anywhere) step 1 builds with scripts/linux-build.sh,
# which links the program in an older system, and the script refuses a program, also --no-build's,
# that asks for more than glibc 2.28 and GCC's runtime library (tools/elf_needs.py --check). The
# archive is manytalk-<version>-linux-x86_64.tar.gz, made as macOS's is.
set -uo pipefail
cd "$(dirname "$0")/.."

out=build/release
build=1
while [[ $# -gt 0 ]]; do
    case $1 in
        --out) out=${2:?--out needs a directory}; shift 2 ;;
        --no-build) build=; shift ;;
        -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
        *) echo "package: unknown argument $1 (see --help)" >&2; exit 2 ;;
    esac
done

step() { printf '\n==> %s\n' "$*"; }
fail() { printf 'package: FAILED: %s\n' "$*" >&2; exit 1; }
# The platform's branch (ADR-024 C.2): uname -s, or MT_PLATFORM=windows to take the Windows
# branch anywhere. The tools by absolute path: the smoke test changes directory.
platform=${MT_PLATFORM:-$(uname -s)}
windows=
linux=
exe=
python=python3
case $platform in
    Linux) linux=1 ;;
    MINGW*|MSYS*|CYGWIN*|windows)
        windows=1
        exe=.exe
        # The interpreter by its own path: python3 may be an app execution alias there, whose
        # interpreter Windows starts outside the job of the step that runs this script.
        python=$(python3 -c 'import sys; print(sys.executable)' 2> /dev/null) || python=python3 ;;
esac
tools=$PWD/tools
# limit SECONDS COMMAND...: the command under a wall-clock limit (on Windows a Job Object, so that a
# hang ends with every process it started).
if [[ -n $windows ]]; then
    limit() { local seconds=$1; shift; "$python" -B "$tools/proctree.py" --name package --limit "$seconds" -- "$@"; }
else
    limit() { perl -e 'alarm shift; exec @ARGV' "$@"; }
fi
# list_archive ARCHIVE: its entries, one per line.
list_archive() {
    if [[ -n $windows ]]; then "$python" -B "$tools/package_zip.py" list "$1"; else tar -t -z -f "$1"; fi
}
# Nothing here depends on the packer's environment: the smoke test must find the image next to
# the executable, not through the variable (ADR-021 G.1).
unset MANYTALK_IMAGE

# ADR-021 G.1: what the archive holds, and nothing else; spec/ and CONTRIBUTING.md since slice
# WS-K7, so the README's links resolve in the unpacked archive; claude-code/ since slice WS-CC1,
# the plugin's marketplace, read in place from the unpacked release (ADR-035 H.1, H.3); the
# third-party notice since slice WS-K48, generated for the binary, not a tracked file (D154).
bin=manytalk$exe
notice=THIRD-PARTY-NOTICES.txt
contents=( "$bin" kernel.mtimage corpus README.md CHANGELOG.md SECURITY.md LICENSE "$notice" docs spec CONTRIBUTING.md CREDITS.md claude-code )
sources=( corpus docs README.md CHANGELOG.md SECURITY.md LICENSE spec CONTRIBUTING.md CREDITS.md claude-code )

git rev-parse --show-toplevel >/dev/null 2>&1 || fail "not a git checkout: the archive takes the tracked files of one"
commit=$(git rev-parse --short HEAD 2>/dev/null || echo "no commit")
dirty=$(git status --porcelain --untracked-files=no 2>/dev/null)

manytalk=./target/release/$bin
if [[ -n $build ]]; then
    if [[ -n $windows && -n ${RUSTFLAGS:-}${CARGO_ENCODED_RUSTFLAGS:-} ]]; then
        fail "RUSTFLAGS is set: cargo would ignore .cargo/config.toml's Windows flags, the C runtime linked in and the main thread's 8 MiB stack (ADR-024 A.4); unset it"
    fi
    . scripts/release-flags.sh
    release_flags || fail "no flags for the release build (above)"
    if [[ -n $linux ]]; then
        step "cargo build --release -p manytalk, linked in an older system (scripts/linux-build.sh)"
        limit 1800 scripts/linux-build.sh || fail "the release build failed"
    else
        step "cargo build --release -p manytalk"
        limit 1800 cargo build --release -p manytalk || fail "the release build failed"
    fi
fi
[[ -x $manytalk ]] || fail "$manytalk is not built (run without --no-build)"

step "the version"
version_line=$(limit 60 "$manytalk" --version) || fail "$manytalk --version failed"
echo "$version_line"
version=$(printf '%s\n' "$version_line" | sed -n 's/^manytalk \([0-9][0-9.]*\) (.*$/\1/p')
[[ -n $version ]] || fail "cannot read the version from \"$version_line\""
if [[ -n $linux ]]; then
    step "the systems it runs on (tools/elf_needs.py --check)"
    "$python" -I "$tools/elf_needs.py" --check "$manytalk" \
        || fail "$manytalk would not run on every system that the archive is for (above): build it with scripts/linux-build.sh, as this script does without --no-build"
fi

case $platform in
    Darwin) os=macos ;;
    MINGW*|MSYS*|CYGWIN*|windows) os=windows ;;
    *) os=$(printf '%s\n' "$platform" | tr '[:upper:]' '[:lower:]') ;;
esac
case $(uname -m) in arm64|aarch64) arch=arm64 ;; *) arch=$(uname -m) ;; esac
name=manytalk-$version-$os-$arch
suffix=tar.gz
if [[ -n $windows ]]; then suffix=zip; fi
echo "archive name: $name.$suffix"

if [[ -f web/embed.py ]]; then
    step "the embedded browser tools are current (web/embed.py --check)"
    limit 120 python3 web/embed.py --check || fail "corpus/Web-Assets is out of date: run python3 web/embed.py"
fi

mkdir -p "$out" || fail "cannot create $out"
out_abs=$(cd "$out" && pwd)
stage=$out_abs/stage
smoke=$out_abs/smoke
top=$stage/$name
archive=$out_abs/$name.$suffix
rm -rf "$stage" "$smoke"
mkdir -p "$top" || fail "cannot create $top"

step "the release binary"
cp -p "$manytalk" "$top/$bin" || fail "cannot copy $manytalk"
ls -l "$top/$bin"

step "a fresh image with sources (manytalk build corpus -o kernel.mtimage)"
limit 600 "$manytalk" build corpus -o "$top/kernel.mtimage" || fail "manytalk build failed"

step "neither names a directory of this machine (ADR-021 G.1)"
own=()
for path in "${HOME:-}" "${CARGO_HOME:-}" "$PWD"; do
    [[ ${#path} -gt 1 ]] || continue
    own+=( -e "${path%/}/" )
    if command -v cygpath > /dev/null 2>&1; then
        own+=( -e "$(cygpath -w "$path")\\" -e "$(cygpath -m "$path")/" )
    fi
done
for file in "$bin" kernel.mtimage; do
    found=$(LC_ALL=C grep -a -o -F "${own[@]}" "$top/$file" | sort | uniq -c)
    [[ -z $found ]] || fail "$file names directories of this machine (how often, and which): $found
build it with the flags of scripts/release-flags.sh, as this script does without --no-build, and with RUSTFLAGS unset"
done
echo "$bin, kernel.mtimage: none"

step "the third-party notice: $notice for $bin (tools/third_party_notices.py; D154)"
limit 300 "$python" -B "$tools/third_party_notices.py" write --binary "$top/$bin" --version "$version" \
    --out "$top/$notice" \
    || fail "the third-party notice would not cover what $bin links (above): no archive is written (ADR-021 G.1, D154)"

step "the sources and documents: the tracked files of ${sources[*]}"
git ls-files -z -- "${sources[@]}" > "$stage/files.z" || fail "git ls-files failed"
[[ -s $stage/files.z ]] || fail "git ls-files lists no tracked file of ${sources[*]}"
tar -c --null -T "$stage/files.z" -f - | tar -x -f - -C "$top" || fail "cannot copy the tracked files"
rm -f "$stage/files.z"
actual=$(cd "$top" && ls -1A | LC_ALL=C sort | tr '\n' ' ')
expected=$(printf '%s\n' "${contents[@]}" | LC_ALL=C sort | tr '\n' ' ')
[[ $actual == "$expected" ]] || fail "the staged contents are [$actual], not [$expected] (ADR-021 G.1)"
echo "staged: $actual"

step "the links: every relative link of the staged Markdown resolves inside it (tools/docs_check.py)"
[[ -f tools/docs_check.py ]] || fail "tools/docs_check.py is missing: the archive's links cannot be checked"
limit 120 python3 tools/docs_check.py --root "$top" --allow tools/docs_check_allow.txt \
    || fail "a relative link of the staged Markdown does not resolve inside the archive (above): ship its target or change the link"

step "the archive"
rm -f "$archive" "$archive.sha256"
if [[ -n $windows ]]; then
    # ADR-024 E.1: a zip, deflated, its entries in sorted order, and its digest in shasum's format.
    "$python" -B "$tools/package_zip.py" zip --root "$stage" --name "$name" --out "$archive" \
        || fail "cannot write $archive"
    "$python" -B "$tools/package_zip.py" sha256 "$archive" > /dev/null || fail "cannot write the SHA-256"
else
    # The packer's ownership replaced by root's: macOS's tar and GNU's say it with different options,
    # and only macOS's has metadata of its own to leave out.
    case $(tar --version) in
        *"GNU tar"*) plain=( --owner root:0 --group root:0 ) ;;
        *) plain=( --no-mac-metadata --uid 0 --gid 0 --uname root --gname root ) ;;
    esac
    COPYFILE_DISABLE=1 tar -c -z -f "$archive" --no-xattrs --no-acls "${plain[@]}" \
        -C "$stage" "$name" || fail "cannot write $archive"
    (cd "$out_abs" && shasum -a 256 "$name.tar.gz" > "$name.tar.gz.sha256") || fail "cannot write the SHA-256"
fi
size=$(wc -c < "$archive" | tr -d ' ')

step "the smoke test (ADR-021 J.1 step 9)"
mkdir -p "$smoke/elsewhere" || fail "cannot create $smoke"
if [[ -n $windows ]]; then
    "$python" -B "$tools/package_zip.py" unzip "$archive" "$smoke" > /dev/null || fail "cannot unpack $archive"
else
    tar -x -z -f "$archive" -C "$smoke" || fail "cannot unpack $archive"
fi
unpacked=$smoke/$name
[[ -x $unpacked/$bin && -f $unpacked/kernel.mtimage && -d $unpacked/corpus ]] || fail "$archive did not unpack to $name/{$bin,kernel.mtimage,corpus}"
printed=$(cd "$unpacked" && limit 60 ./$bin --version) || fail "./$bin --version failed in the unpacked archive"
[[ $printed == "$version_line" ]] || fail "./$bin --version printed \"$printed\", not \"$version_line\""
echo "./$bin --version: $printed"
result=$(cd "$unpacked" && limit 120 ./$bin run --eval '3 + 4' 2> "$smoke/run.err")
[[ $result == 7 ]] || fail "./$bin run --eval '3 + 4' printed \"$result\", not 7 ($(cat "$smoke/run.err"))"
[[ ! -s $smoke/run.err ]] || fail "./$bin run --eval '3 + 4' wrote to standard error: $(cat "$smoke/run.err")"
[[ ! -e $unpacked/build ]] || fail "run built build/ in the unpacked archive instead of finding kernel.mtimage next to the executable"
echo "./$bin run --eval '3 + 4': $result (the image found next to the executable, no build/)"
result=$(cd "$smoke/elsewhere" && limit 120 "$unpacked/$bin" run --eval '3 + 4' 2> "$smoke/run2.err")
[[ $result == 7 ]] || fail "$bin run --eval '3 + 4' from an unrelated directory printed \"$result\", not 7 ($(cat "$smoke/run2.err"))"
[[ ! -s $smoke/run2.err ]] || fail "$bin run from an unrelated directory wrote to standard error: $(cat "$smoke/run2.err")"
[[ ! -e $smoke/elsewhere/build ]] || fail "run from an unrelated directory built build/ there instead of finding kernel.mtimage next to the executable"
echo "$name/$bin run --eval '3 + 4' from an unrelated directory: $result"
verified=$(cd "$unpacked" && limit 600 ./$bin verify corpus kernel.mtimage) || fail "./$bin verify corpus kernel.mtimage failed: $verified"
echo "./$bin verify corpus kernel.mtimage: $(printf '%s\n' "$verified" | tail -1)"
# D154: the notice travels beside LICENSE, written for this release.
[[ -s $unpacked/$notice && -f $unpacked/LICENSE ]] || fail "$archive did not unpack $notice beside LICENSE"
notice_line=$(head -1 "$unpacked/$notice")
[[ $notice_line == "Third-party notices for ManyTalk $version, "* ]] \
    || fail "$notice begins \"$notice_line\", not with ManyTalk $version"
echo "$notice: $notice_line"
if [[ -n $windows ]]; then
    # ADR-024 E.1 and A.4: no C runtime DLL imported, the main thread's 8 MiB stack.
    "$python" -B "$tools/pe_imports.py" --check "$unpacked/$bin" \
        || fail "$bin imports a C runtime DLL or has a stack reserve under 8 MiB (above; ADR-024 A.4, E.1)"
fi

step "summary"
if [[ -n $dirty ]]; then
    echo "commit: $commit — WARNING: the working tree has uncommitted changes; a release is packaged from a clean checkout at its tag"
else
    echo "commit: $commit (clean working tree)"
fi
echo "archive: $archive ($size bytes, $(awk -v s="$size" 'BEGIN { printf "%.1f", s / 1048576 }') MiB)"
echo "sha256: $(cut -d' ' -f1 "$archive.sha256") ($archive.sha256)"
echo "contents ($(list_archive "$archive" | grep -vc '/$') files):"
list_archive "$archive" | grep -E "^$name/[^/]+/?$" | LC_ALL=C sort | sed 's/^/  /'
rm -rf "$stage" "$smoke"
echo "package: ok"
