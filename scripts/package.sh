#!/usr/bin/env bash
# The release archive of ManyTalk for macOS arm64 (ADR-021 G.1 and J.1 step 9; slice WS-H1.1):
#
#   scripts/package.sh [--out DIR] [--no-build]
#
#   --out DIR   where the archive and its SHA-256 go, and where the script stages and smoke-tests
#               (default build/release; on success only the archive and its .sha256 remain there)
#   --no-build  use target/release/manytalk as it is (after a gate that built it) instead of
#               running cargo build --release -p manytalk first
#
# The steps, each ending the script with exit status 1 when it fails:
#   1. the release binary: cargo build --release -p manytalk (unless --no-build);
#   2. the version: manytalk --version — `manytalk <version> (image format …)` — names the archive
#      manytalk-<version>-<os>-<arch>.tar.gz, manytalk-0.1.0-macos-arm64.tar.gz for 0.1;
#   3. the embedded browser tools are current: python3 web/embed.py --check (the archive carries
#      no web/: the image embeds the assets, corpus/Web-Assets);
#   4. a fresh image with sources: manytalk build corpus -o kernel.mtimage;
#   5. the contents staged under one directory of the archive's name — manytalk, kernel.mtimage,
#      corpus/, README.md, CHANGELOG.md, SECURITY.md, LICENSE, docs/, and since slice WS-K7 spec/
#      and CONTRIBUTING.md, which the README links; the sources and documents as the tracked files
#      of the checkout (git ls-files: nothing untracked travels) — and nothing else (no web/, no
#      target/), checked against that list;
#   6. the links (slice WS-K7): every relative link of the staged Markdown resolves inside the
#      staged directory — python3 tools/docs_check.py --root <it> with the repository's allow-list,
#      tools/docs_check_allow.txt —, so a document the archive lacks fails here, before the archive
#      is written;
#   7. the archive, a tar.gz without macOS metadata, extended attributes or the packer's ownership,
#      and its SHA-256 beside it (<archive>.sha256, shasum -a 256 format);
#   8. the smoke test of ADR-021 J.1 step 9 in a scratch directory: unpack, ./manytalk --version
#      (step 2's line), ./manytalk run --eval '3 + 4' with no --image, no $MANYTALK_IMAGE and no
#      build/ — the image found next to the executable (G.1), from the unpacked directory and from
#      an unrelated working directory, nothing built —, and ./manytalk verify corpus kernel.mtimage.
# The summary names the commit (and warns when the working tree has uncommitted changes), the
# archive, its size, its SHA-256 and its top-level listing. Every manytalk run is under a time
# limit, so a hang ends as a failure.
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
# limit SECONDS COMMAND...: the command under a wall-clock limit.
limit() { perl -e 'alarm shift; exec @ARGV' "$@"; }
# Nothing here depends on the packer's environment: the smoke test must find the image next to
# the executable, not through the variable (ADR-021 G.1).
unset MANYTALK_IMAGE

# ADR-021 G.1: what the archive holds, and nothing else; spec/ and CONTRIBUTING.md since slice
# WS-K7, so the README's links resolve in the unpacked archive.
contents=( manytalk kernel.mtimage corpus README.md CHANGELOG.md SECURITY.md LICENSE docs spec CONTRIBUTING.md )
sources=( corpus docs README.md CHANGELOG.md SECURITY.md LICENSE spec CONTRIBUTING.md )

git rev-parse --show-toplevel >/dev/null 2>&1 || fail "not a git checkout: the archive takes the tracked files of one"
commit=$(git rev-parse --short HEAD 2>/dev/null || echo "no commit")
dirty=$(git status --porcelain --untracked-files=no 2>/dev/null)

manytalk=./target/release/manytalk
if [[ -n $build ]]; then
    step "cargo build --release -p manytalk"
    limit 1800 cargo build --release -p manytalk || fail "the release build failed"
fi
[[ -x $manytalk ]] || fail "$manytalk is not built (run without --no-build)"

step "the version"
version_line=$(limit 60 "$manytalk" --version) || fail "$manytalk --version failed"
echo "$version_line"
version=$(printf '%s\n' "$version_line" | sed -n 's/^manytalk \([0-9][0-9.]*\) (.*$/\1/p')
[[ -n $version ]] || fail "cannot read the version from \"$version_line\""
case $(uname -s) in Darwin) os=macos ;; *) os=$(uname -s | tr '[:upper:]' '[:lower:]') ;; esac
case $(uname -m) in arm64|aarch64) arch=arm64 ;; *) arch=$(uname -m) ;; esac
name=manytalk-$version-$os-$arch
echo "archive name: $name.tar.gz"

if [[ -f web/embed.py ]]; then
    step "the embedded browser tools are current (web/embed.py --check)"
    limit 120 python3 web/embed.py --check || fail "corpus/Web-Assets is out of date: run python3 web/embed.py"
fi

mkdir -p "$out" || fail "cannot create $out"
out_abs=$(cd "$out" && pwd)
stage=$out_abs/stage
smoke=$out_abs/smoke
top=$stage/$name
archive=$out_abs/$name.tar.gz
rm -rf "$stage" "$smoke"
mkdir -p "$top" || fail "cannot create $top"

step "the release binary"
cp -p "$manytalk" "$top/manytalk" || fail "cannot copy $manytalk"
ls -l "$top/manytalk"

step "a fresh image with sources (manytalk build corpus -o kernel.mtimage)"
limit 600 "$manytalk" build corpus -o "$top/kernel.mtimage" || fail "manytalk build failed"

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
COPYFILE_DISABLE=1 tar -c -z -f "$archive" --no-xattrs --no-acls --no-mac-metadata \
    --uid 0 --gid 0 --uname root --gname root -C "$stage" "$name" || fail "cannot write $archive"
(cd "$out_abs" && shasum -a 256 "$name.tar.gz" > "$name.tar.gz.sha256") || fail "cannot write the SHA-256"
size=$(wc -c < "$archive" | tr -d ' ')

step "the smoke test (ADR-021 J.1 step 9)"
mkdir -p "$smoke/elsewhere" || fail "cannot create $smoke"
tar -x -z -f "$archive" -C "$smoke" || fail "cannot unpack $archive"
unpacked=$smoke/$name
[[ -x $unpacked/manytalk && -f $unpacked/kernel.mtimage && -d $unpacked/corpus ]] || fail "$archive did not unpack to $name/{manytalk,kernel.mtimage,corpus}"
printed=$(cd "$unpacked" && limit 60 ./manytalk --version) || fail "./manytalk --version failed in the unpacked archive"
[[ $printed == "$version_line" ]] || fail "./manytalk --version printed \"$printed\", not \"$version_line\""
echo "./manytalk --version: $printed"
result=$(cd "$unpacked" && limit 120 ./manytalk run --eval '3 + 4' 2> "$smoke/run.err")
[[ $result == 7 ]] || fail "./manytalk run --eval '3 + 4' printed \"$result\", not 7 ($(cat "$smoke/run.err"))"
[[ ! -s $smoke/run.err ]] || fail "./manytalk run --eval '3 + 4' wrote to standard error: $(cat "$smoke/run.err")"
[[ ! -e $unpacked/build ]] || fail "run built build/ in the unpacked archive instead of finding kernel.mtimage next to the executable"
echo "./manytalk run --eval '3 + 4': $result (the image found next to the executable, no build/)"
result=$(cd "$smoke/elsewhere" && limit 120 "$unpacked/manytalk" run --eval '3 + 4' 2> "$smoke/run2.err")
[[ $result == 7 ]] || fail "manytalk run --eval '3 + 4' from an unrelated directory printed \"$result\", not 7 ($(cat "$smoke/run2.err"))"
[[ ! -s $smoke/run2.err ]] || fail "manytalk run from an unrelated directory wrote to standard error: $(cat "$smoke/run2.err")"
[[ ! -e $smoke/elsewhere/build ]] || fail "run from an unrelated directory built build/ there instead of finding kernel.mtimage next to the executable"
echo "$name/manytalk run --eval '3 + 4' from an unrelated directory: $result"
verified=$(cd "$unpacked" && limit 600 ./manytalk verify corpus kernel.mtimage) || fail "./manytalk verify corpus kernel.mtimage failed: $verified"
echo "./manytalk verify corpus kernel.mtimage: $(printf '%s\n' "$verified" | tail -1)"

step "summary"
if [[ -n $dirty ]]; then
    echo "commit: $commit — WARNING: the working tree has uncommitted changes; a release is packaged from a clean checkout at its tag"
else
    echo "commit: $commit (clean working tree)"
fi
echo "archive: $archive ($size bytes, $(awk -v s="$size" 'BEGIN { printf "%.1f", s / 1048576 }') MiB)"
echo "sha256: $(cut -d' ' -f1 "$archive.sha256") ($archive.sha256)"
echo "contents ($(tar -t -z -f "$archive" | grep -vc '/$') files):"
tar -t -z -f "$archive" | grep -E "^$name/[^/]+/?$" | LC_ALL=C sort | sed 's/^/  /'
rm -rf "$stage" "$smoke"
echo "package: ok"
