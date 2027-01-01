#!/usr/bin/env bash
# The Linux archive tried as somebody would who has just downloaded it, on a system that has nothing
# of ManyTalk's: no Rust, no Python, no checkout. It needs bash, tar, gzip and the coreutils, which
# the smallest images of the distributions have.
#
#   try-package.sh ARCHIVE [--tessera DIR] [--whole]
#
#   ARCHIVE        manytalk-<version>-linux-x86_64.tar.gz, its .sha256 beside it
#   --tessera DIR  TESSERA's sources, for its first steps with the download (tessera/README.md)
#   --whole        the whole image suite on all cores, not the kernel's tests alone
#
# The steps: the digest; unpack; --version; run, its standard error empty; a program with processes;
# the kernel's tests; `manytalk new`, the project's run, and a class with its test written into it,
# which passes and then, changed, fails; serve, its page fetched, and stop; TESSERA's image, its first answer and its walk. Everything is written below a new directory,
# which goes at the end. Exit status 0 when every step passed, 1 otherwise, 2 for a bad argument.
#
# .github/workflows/package.yml runs it in containers of several distributions.
set -uo pipefail

archive= tessera= whole=
while [[ $# -gt 0 ]]; do
    case $1 in
        --tessera) tessera=${2:?--tessera needs a directory}; shift 2 ;;
        --whole) whole=1; shift ;;
        -h | --help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
        -*) echo "try-package: unknown argument $1 (see --help)" >&2; exit 2 ;;
        *) [[ -z $archive ]] || { echo "try-package: one archive, please" >&2; exit 2; }; archive=$1; shift ;;
    esac
done
[[ -f $archive && -f $archive.sha256 ]] || { echo "try-package: no archive with its .sha256: '$archive'" >&2; exit 2; }
archive=$(cd "$(dirname "$archive")" && pwd)/$(basename "$archive")
[[ -z $tessera ]] || tessera=$(cd "$tessera" && pwd) || exit 2

work=$(mktemp -d "${TMPDIR:-/tmp}/try-package.XXXXXX") || exit 1
server=
finish() {
    [[ -z $server ]] || kill "$server" 2> /dev/null
    rm -rf "$work"
}
trap finish EXIT
# What the program and its tests write, here too.
mkdir "$work/tmp" || exit 1
export TMPDIR=$work/tmp
step() { printf '\n==> %s\n' "$*"; }
fail() {
    printf 'try-package: FAILED: %s\n' "$*" >&2
    [[ ! -s $work/err ]] || { echo "its standard error:" >&2; tail -40 "$work/err" >&2; }
    [[ ! -s $work/out ]] || { echo "the end of its output:" >&2; tail -40 "$work/out" >&2; }
    exit 1
}
# answers EXPECTED LIMIT COMMAND...: the command's last line is EXPECTED, and standard error is empty
# but for the line that says which image a project's run has built.
answers() {
    local expected=$1 limit=$2 last
    shift 2
    timeout "$limit" "$@" > "$work/out" 2> "$work/err" || fail "$* ended with status $?"
    last=$(tail -n 1 "$work/out")
    [[ $last == "$expected" ]] || fail "$* answered '$last', not '$expected'"
    ! grep -qv '^manytalk run: built ' "$work/err" || fail "$* wrote to standard error"
    echo "$* -> $last"
}
# passes LIMIT COMMAND...: the command ends with 0, and its last line is shown.
passes() {
    local limit=$1
    shift
    timeout "$limit" "$@" > "$work/out" 2> "$work/err" || fail "$* ended with status $?"
    tail -n 1 "$work/out"
}
# tests STATUS PASSED LIMIT COMMAND...: the run of tests ends with STATUS, and at least PASSED of them
# passed: a run that found no test ends with 0 too.
tests() {
    local status=$1 passed=$2 limit=$3 ended summary
    shift 3
    timeout "$limit" "$@" > "$work/out" 2> "$work/err"
    ended=$?
    summary=$(grep -E '^[0-9]+ tests: [0-9]+ passed, ' "$work/out" | tail -n 1)
    [[ $ended -eq $status ]] || fail "$* ended with status $ended, not $status"
    [[ $summary =~ ^[0-9]+\ tests:\ ([0-9]+)\ passed ]] || fail "$* gave no summary"
    [[ ${BASH_REMATCH[1]} -ge $passed ]] || fail "$* passed ${BASH_REMATCH[1]} tests, and $passed are expected at least"
    echo "$summary"
}

step "the system"
(. /etc/os-release && echo "$PRETTY_NAME")
ldd --version 2>&1 | head -n 1
echo "$(nproc) processors"

step "the digest, and unpacking"
(cd "$(dirname "$archive")" && sha256sum -c "$(basename "$archive").sha256") || fail "the digest is another"
cd "$work" || exit 1
tar xzf "$archive" || fail "tar could not unpack it"
cd "$(basename "$archive" .tar.gz)" || fail "the archive holds no directory of its name"

step "the program runs"
./manytalk --version 2> "$work/err" || fail "./manytalk --version ended with status $?"
[[ ! -s $work/err ]] || fail "./manytalk --version wrote to standard error"
answers 7 60 ./manytalk run --eval '3 + 4'
answers 500500 60 ./manytalk run \
    --eval '((1 to: 1000) asArray parallelCollect: [ :each | each ]) inject: 0 into: [ :sum :each | sum + each ]'

step "the tests"
if [[ -n $whole ]]; then
    tests 0 4000 1800 ./manytalk test --parallel
else
    tests 0 2000 900 ./manytalk test --parallel --filter Kernel-
fi

step "a project of one's own"
passes 60 ./manytalk new "$work/greetings"
answers 7 60 ./manytalk run --project "$work/greetings"
# `manytalk new` makes no class. So one with its test, as the first steps have them (docs/learn/,
# "Your own application, with tests").
cat > "$work/greetings/src/Greetings/Greeting.class.st" << 'END'
Class {
	#name : #Greeting,
	#superclass : #IdentityObject,
	#category : 'Greetings'
}

{ #category : #greeting }
Greeting >> to: aName [
	^ 'Hello, ' , aName
]
END
greeting_test() { # EXPECTED
    cat > "$work/greetings/src/Greetings-Tests/GreetingTest.class.st" << END
Class {
	#name : #GreetingTest,
	#superclass : #TestCase,
	#category : 'Greetings-Tests'
}

{ #category : #tests }
GreetingTest >> testAName [
	self assert: '$1' equals: (Greeting new to: 'Ada')
]

{ #category : #tests }
GreetingTest >> testNobody [
	self assert: 'Hello, ' equals: (Greeting new to: '')
]
END
}
greeting_test 'Hello, Ada'
tests 0 2 120 ./manytalk test --project "$work/greetings"
greeting_test 'Goodbye, Ada'
tests 1 1 120 ./manytalk test --project "$work/greetings"

step "the browser tools"
mkfifo "$work/in" || exit 1
./manytalk serve --port 0 < "$work/in" > "$work/out" 2> "$work/err" &
server=$!
exec 3> "$work/in"
url=
for ((i = 0; i < 300 && ${#url} == 0; i++)); do
    url=$(sed -n 's/^serving \(http:[^ ]*\).*/\1/p' "$work/out")
    kill -0 "$server" 2> /dev/null || { server=; fail "the server ended"; }
    [[ -n $url ]] || sleep 0.1
done
[[ $url =~ ^http://127\.0\.0\.1:([0-9]+)(/.*)$ ]] || fail "the server printed no address within 30 seconds"
port=${BASH_REMATCH[1]} path=${BASH_REMATCH[2]}
# The page through bash's own connection: a fresh system has no curl.
page=$(exec 4<> "/dev/tcp/127.0.0.1/$port" \
    && printf 'GET %s HTTP/1.1\r\nHost: 127.0.0.1:%s\r\nConnection: close\r\n\r\n' "$path" "$port" >&4 \
    && timeout 30 cat <&4 | tr -d '\0')
[[ $page == "HTTP/1.1 200 "* && $page == *"<title>"* ]] || fail "no page at the address: ${page:0:200}"
echo "the page: $(sed -n 's/.*<title>\(.*\)<\/title>.*/\1/p' <<< "$page" | head -n 1), ${#page} characters"
echo stop >&3
exec 3>&-
wait "$server" || fail "the server ended with status $?"
server=
echo "stopped"

if [[ -n $tessera ]]; then
    step "TESSERA's first steps with the download"
    cp -R "$tessera" tessera || exit 1
    passes 120 ./manytalk build --project tessera --kernel corpus
    answers 3 60 ./manytalk run --image tessera/build/Tessera.mtimage \
        --eval '(TesseraExampleDeployment withStock: 3) stock count'
    timeout 120 ./manytalk run --image tessera/build/Tessera.mtimage --eval 'TesseraExampleDeployment walk' \
        > "$work/out" 2> "$work/err" || fail "TESSERA's walk ended with status $?"
    grep -q '^7\. Closed' "$work/out" || fail "TESSERA's walk did not reach its seventh step"
    echo "its walk: seven steps"
fi

printf '\ntry-package: ok\n'
