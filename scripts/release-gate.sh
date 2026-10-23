#!/usr/bin/env bash
# The release gate of ManyTalk 0.1 (ADR-021 J.1; docs/conformance.md "The release gate") as one
# command — M7's exit —, derived from scripts/stage6-gate.sh:
#
#   scripts/release-gate.sh [--seeds N] [--out DIR] [--dry-run] [--no-build] [--no-browser] [--with-benches]
#
#   --seeds N       the stage-6 gate's seeds, 1..N (default 1000, the gate and M7's exit; a
#                   rehearsal runs fewer, and then the stage-6 gate writes no matrix)
#   --out DIR       where the fresh image, the stage-6 gate's directory, the results files and one
#                   log per step go (default build/release-gate)
#   --dry-run       list the ten steps with their commands and limits; run nothing
#   --no-build      use the binaries in target/release and target/fi/release as they are
#   --no-browser    skip step 4, the browser checks, and report it "skipped"
#   --with-benches  step 5 reruns the two regression rows of the baseline on a quiet machine
#
# The steps in the order they run, numbered as ADR-021 J.1 numbers them, each in a process group
# of its own under a wall-clock limit so that a hang ends as a failure, with its log, wall time
# and peak resident size in the summary:
#   0. the release binaries, plain and with the cargo feature fault-injection (target/fi), and a
#      fresh image built from corpus/ into DIR — never a stale build/kernel.mtimage;
#   1. the conformance gate: scripts/stage6-gate.sh --seeds N --out DIR/stage6 --no-build — every
#      row of stages 1 to 6 over N seeds under both executors, the exit tests, the model check —;
#      it records conformance/matrix.toml and docs/coverage.md only in a run over at least 1000
#      seeds, the gate's count, and runs with --dry-run below that;
#   2. the fixpoint (ADR-021 B.4): manytalk verify corpus DIR/kernel.mtimage --fixpoint --parallel,
#      0 differences — "not built yet" with a failure while manytalk help verify offers no
#      --fixpoint (WS-B6.3);
#   3. the statement (A.2): manytalk test --filter Conformance-Statement under the reference and
#      the parallel executor, and python3 tools/spec_matrix.py --check (the statement's rows);
#   4. the browser checks (D.9) against a throw-away server on a free port, every flag — (none),
#      --two-tabs, --actor-cycle, --regions, --attempts, --edit, --inspect (no --cancel: D37,
#      question 6) —; --no-browser skips the step and reports it "skipped"; a stub until D7.2;
#   5. the baseline present: python3 tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md,
#      with --with-benches rerunning the two regression rows (family_costs --only scaling --runs 3)
#      on a quiet machine; a stub until D7.2;
#   6. the clean-machine quickstart (G.5): scripts/quickstart-check.sh; a stub until D7.2;
#   7. scripts/check.sh (fmt, build, test, clippy, doc, lint, the matrix with the statement's
#      check, docs_check.py, web/embed.py --check, the tools' tests);
#   8. the version: manytalk --version prints the workspace version of Cargo.toml with the three
#      format versions, and CHANGELOG.md has its "## [<version>]" heading — failing until round 3
#      cuts the section (G.6), as J.1 intends;
#   9. the archive: scripts/package.sh --out DIR/package, then the one manytalk-*.tar.gz it wrote
#      is unpacked into DIR/package/unpacked and smoke-tested next to its executable:
#      ./manytalk --version, ./manytalk run --eval '3 + 4' (the image found next to the executable,
#      G.1) and ./manytalk verify corpus kernel.mtimage — "not built yet" while scripts/package.sh
#      does not exist (WS-H1.1).
# Slice D7.1 laid down the frame with steps 0 to 3 and 7 to 9; steps 4, 5 and 6 are stubs that
# report "not built yet" and fail until slice D7.2 builds them. Every step runs whatever an earlier
# one answered; the exit status is 1 when any step failed (a stub counts as failed, a skipped step
# does not). The gate passed on the release candidate at 1000 seeds is M7's exit (J.1).
set -uo pipefail
cd "$(dirname "$0")/.."

seeds=1000
out=build/release-gate
dry_run=
build=1
browser=1
benches=
while [[ $# -gt 0 ]]; do
    case $1 in
        --seeds) seeds=${2:?--seeds needs a count}; shift 2 ;;
        --out) out=${2:?--out needs a directory}; shift 2 ;;
        --dry-run) dry_run=1; shift ;;
        --no-build) build=; shift ;;
        --no-browser) browser=; shift ;;
        --with-benches) benches=1; shift ;;
        -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
        *) echo "release-gate: unknown argument $1 (see --help)" >&2; exit 2 ;;
    esac
done
if ! [[ $seeds =~ ^[1-9][0-9]*$ ]]; then
    echo "release-gate: --seeds needs a positive count, not $seeds" >&2
    exit 2
fi
# The stage-6 gate's count (its default): below it the gate is a rehearsal that writes no matrix.
gate_seeds=1000
stage6_dry_run=
if (( seeds < gate_seeds )); then
    stage6_dry_run=--dry-run
fi
if [[ -z $dry_run ]]; then
    mkdir -p "$out"
    rm -f "$out"/statement.json "$out"/statement-parallel.json
fi
# The stage-6 gate changes into the repository root itself, so it needs an absolute directory.
case $out in
    /*) out_abs=$out ;;
    *) out_abs=$PWD/$out ;;
esac
image=$out_abs/kernel.mtimage
release=./target/release/manytalk
fi_release=./target/fi/release/manytalk
version=$(awk -F'"' '/^version = /{ print $2; exit }' Cargo.toml)

# The browser checks of step 4, every flag of tools/browser_check.py the gate runs (ADR-021 D.9;
# the --cancel leg was cut by D37, question 6).
browser_flags=(
    '' --two-tabs --actor-cycle --regions --attempts --edit --inspect
)

summary=()
failed=0
listed=0

# A wall-clock limit for one step: the command runs in a process group of its own, which is stopped
# whole (TERM, then KILL) when the limit passes — a cargo test's binary with cargo —, and the step
# then exits 124; otherwise with the command's status.
limit_pl='
my $limit = shift @ARGV;
my $pid = fork;
die "fork: $!\n" unless defined $pid;
if ($pid == 0) { setpgrp(0, 0); exec @ARGV or die "exec $ARGV[0]: $!\n"; }
setpgrp($pid, $pid);
my $timed_out = 0;
$SIG{ALRM} = sub {
    $timed_out = 1;
    print STDERR "release-gate: the limit of $limit s passed; stopping the step\n";
    kill "TERM", -$pid; sleep 5; kill "KILL", -$pid;
};
alarm $limit;
my $done;
do { $done = waitpid($pid, 0) } until $done == $pid || ($done == -1 && !$!{EINTR});
my $status = $?;
alarm 0;
exit 124 if $timed_out;
exit($status & 127 ? 128 + ($status & 127) : $status >> 8);
'

# record NUMBER NAME VERDICT SECONDS RSS: one summary line, printed and kept.
record() {
    local line
    line=$(printf '%-2s %-20s %-36s %6d s  %s' "$1" "$2" "$3" "$4" "$5")
    summary+=("$line")
    printf '    %s\n' "$line"
}

# run_step NUMBER NAME LIMIT COMMAND...: COMMAND's output into $out/NUMBER-NAME.log, stopped after
# LIMIT seconds; its wall time and, where /usr/bin/time reports it, its peak resident size go to
# the summary. In a dry run the step is listed and nothing runs.
run_step() {
    local number=$1 name=$2 limit=$3
    shift 3
    listed=$((listed + 1))
    local shown="$*"
    # An inline shell (steps 8 and 9) is shown by the name it was given, not its body.
    if [[ $1 == bash && $2 == -c ]]; then
        shown="bash -c <$4> ${*:5}"
    fi
    if [[ -n $dry_run ]]; then
        printf 'step %s  %-20s limit %6d s  %s\n' "$number" "$name" "$limit" "$shown"
        return 0
    fi
    local log=$out/$number-$name.log
    local started=$SECONDS status rss=""
    printf '==> step %s %s: %s\n' "$number" "$name" "$shown"
    case $(uname -s) in
        Darwin) /usr/bin/time -l perl -e "$limit_pl" "$limit" "$@" > "$log" 2>&1
                status=$?
                rss=$(awk '/maximum resident set size/ { printf "%d MB", $1 / 1048576 }' "$log") ;;
        Linux)  if [[ -x /usr/bin/time ]]; then
                    /usr/bin/time -v perl -e "$limit_pl" "$limit" "$@" > "$log" 2>&1
                    status=$?
                    rss=$(awk -F': ' '/Maximum resident set size/ { printf "%d MB", $2 / 1024 }' "$log")
                else
                    perl -e "$limit_pl" "$limit" "$@" > "$log" 2>&1
                    status=$?
                fi ;;
        *)      perl -e "$limit_pl" "$limit" "$@" > "$log" 2>&1
                status=$? ;;
    esac
    local verdict=passed
    if [[ $status -ne 0 ]]; then
        verdict="FAILED (exit $status$([[ $status -eq 124 ]] && echo ', time limit'))"
        failed=1
    fi
    record "$number" "$name" "$verdict" $((SECONDS - started)) "$rss"
    grep -E '^[0-9]+ tests: |stage-6 gate (passed|FAILED)|stage gate|soak gate|mode gate|spec_matrix: |docs_check: |all gates passed|version line|CHANGELOG|differences|archive|smoke test' "$log" \
        | sed 's/^/    /'
    return 0
}

# stub_step NUMBER NAME REASON: a step a later slice builds; reported "not built yet" and failed.
stub_step() {
    local number=$1 name=$2 reason=$3
    listed=$((listed + 1))
    if [[ -n $dry_run ]]; then
        printf 'step %s  %-20s not built yet: %s\n' "$number" "$name" "$reason"
        return 0
    fi
    printf '==> step %s %s: not built yet (%s)\n' "$number" "$name" "$reason"
    failed=1
    record "$number" "$name" "not built yet" 0 ""
    return 0
}

# skip_step NUMBER NAME REASON: a step the flags leave out; reported "skipped", not a failure.
skip_step() {
    local number=$1 name=$2 reason=$3
    listed=$((listed + 1))
    if [[ -n $dry_run ]]; then
        printf 'step %s  %-20s skipped: %s\n' "$number" "$name" "$reason"
        return 0
    fi
    printf '==> step %s %s: skipped (%s)\n' "$number" "$name" "$reason"
    record "$number" "$name" "skipped" 0 ""
    return 0
}

# Step 8's check, run under the limit as a shell of its own: the version line and the CHANGELOG
# heading of the workspace version.
version_sh='
release=$1; expected=$2
line=$("$release" --version) || exit 1
echo "$line"
if [[ $line =~ ^manytalk\ ([0-9][0-9.]*)\ \(image\ format\ [0-9]+,\ bytecode\ [0-9]+,\ runtime\ layout\ [0-9]+\)$ ]] \
   && [[ ${BASH_REMATCH[1]} == "$expected" ]]; then
    echo "version line matches $expected with the three format versions (ADR-021 G.2)"
else
    echo "release-gate: the version line is not \"manytalk $expected (image format N, bytecode N, runtime layout N)\"" >&2
    exit 1
fi
if grep -q "^## \[$expected\]" CHANGELOG.md; then
    echo "CHANGELOG.md has ## [$expected]"
else
    echo "release-gate: CHANGELOG.md has no ## [$expected] heading (round 3 cuts the section, ADR-021 G.6)" >&2
    exit 1
fi
'

# Step 9's check, run under the limit as a shell of its own: the archive and its smoke test.
package_sh='
out=$1
rm -rf "$out/package"
mkdir -p "$out/package/unpacked"
scripts/package.sh --out "$out/package" || exit 1
archive=$(ls "$out"/package/manytalk-*.tar.gz 2>/dev/null | head -1)
if [[ -z $archive ]]; then
    echo "release-gate: scripts/package.sh wrote no manytalk-*.tar.gz into $out/package" >&2
    exit 1
fi
echo "archive: $archive"
tar -xzf "$archive" -C "$out/package/unpacked" || exit 1
bin=$(find "$out/package/unpacked" -name manytalk -type f -perm -u+x | head -1)
if [[ -z $bin ]]; then
    echo "release-gate: the archive holds no manytalk executable" >&2
    exit 1
fi
cd "$(dirname "$bin")" || exit 1
./manytalk --version || exit 1
answer=$(./manytalk run --eval "3 + 4") || exit 1
if [[ $answer != 7 ]]; then
    echo "release-gate: 3 + 4 answered $answer" >&2
    exit 1
fi
./manytalk verify corpus kernel.mtimage || exit 1
echo "the archive smoke test passed"
'

# 0. The release binaries and a fresh image.
if [[ -n $build ]]; then
    run_step 0 build-release 3600 cargo build --release -p manytalk
    run_step 0 build-fi 3600 cargo build --release --features fault-injection -p manytalk --target-dir target/fi
fi
run_step 0 image 600 "$release" build corpus -o "$image"

# 1. The conformance gate: the stage-6 gate as it is, with the binaries built above.
run_step 1 stage6-gate $((3600 + 12 * seeds)) scripts/stage6-gate.sh --seeds "$seeds" --out "$out_abs/stage6" \
    --no-build $stage6_dry_run

# 2. The fixpoint, once manytalk verify knows --fixpoint (WS-B6.3).
if [[ -n $dry_run ]]; then
    run_step 2 fixpoint 1800 "$release" verify corpus "$image" --fixpoint --parallel
    echo "         (not built yet, with a failure, while manytalk help verify offers no --fixpoint: WS-B6.3, ADR-021 B.4)"
elif "$release" help verify 2>/dev/null | grep -q -- '--fixpoint'; then
    run_step 2 fixpoint 1800 "$release" verify corpus "$image" --fixpoint --parallel
else
    stub_step 2 fixpoint "manytalk verify --fixpoint is not built yet (WS-B6.3, ADR-021 B.4)"
fi

# 3. The statement under both executors, and the matrix with the statement's check.
run_step 3 statement-reference 600 "$release" test --image "$image" --filter Conformance-Statement \
    --coverage -o "$out_abs/statement.json"
run_step 3 statement-parallel 600 "$release" test --image "$image" --parallel --filter Conformance-Statement \
    --coverage -o "$out_abs/statement-parallel.json"
run_step 3 statement-matrix 600 python3 tools/spec_matrix.py --check

# 4. The browser checks (a stub until D7.2; skipped with --no-browser).
browser_legs=
for flag in "${browser_flags[@]}"; do
    browser_legs+="${browser_legs:+, }${flag:-(none)}"
done
if [[ -z $browser ]]; then
    skip_step 4 browser-checks "--no-browser"
else
    stub_step 4 browser-checks "tools/browser_check.py against a throw-away server, the legs $browser_legs (slice D7.2, ADR-021 D.9)"
fi

# 5. The baseline present (a stub until D7.2).
if [[ -n $benches ]]; then
    stub_step 5 baseline "python3 tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md and the regression rows (--with-benches: family_costs --only scaling --runs 3) (slice D7.2, ADR-021 E.6)"
else
    stub_step 5 baseline "python3 tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md (slice D7.2, ADR-021 E.6)"
fi

# 6. The clean-machine quickstart (a stub until D7.2).
stub_step 6 quickstart "scripts/quickstart-check.sh (slice D7.2, ADR-021 G.5)"

# 7. Every gate of a slice.
run_step 7 check 3600 scripts/check.sh

# 8. The version line and the CHANGELOG heading.
run_step 8 version 60 bash -c "$version_sh" release-gate-version "$release" "$version"

# 9. The archive and its smoke test, once scripts/package.sh exists (WS-H1.1).
if [[ -n $dry_run ]]; then
    run_step 9 package 1800 bash -c "$package_sh" release-gate-package "$out_abs"
    if [[ ! -x scripts/package.sh ]]; then
        echo "         (not built yet, with a failure, while scripts/package.sh does not exist: WS-H1.1, ADR-021 G.1)"
    fi
elif [[ -x scripts/package.sh ]]; then
    run_step 9 package 1800 bash -c "$package_sh" release-gate-package "$out_abs"
else
    stub_step 9 package "scripts/package.sh is not built yet (WS-H1.1, ADR-021 G.1)"
fi

if [[ -n $dry_run ]]; then
    printf '\nrelease-gate: dry run over %s seed(s), %d steps listed, nothing run (output would go to %s)\n' \
        "$seeds" "$listed" "$out"
    exit 0
fi
printf '\nrelease gate over %s seed(s), results and logs in %s:\n' "$seeds" "$out"
printf '  %s\n' "${summary[@]}"
if [[ $failed -ne 0 ]]; then
    echo "release gate FAILED"
    exit 1
fi
echo "release gate passed"
