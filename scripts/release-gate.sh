#!/usr/bin/env bash
# The release gate (ADR-021 J.1, ADR-022 K.4 and M; docs/conformance.md "The release gate") as one
# command — M7's exit for ManyTalk 0.1, extended by slice WS-D8.2 for M8's release, 0.2.0 (D47),
# the gate of the platform levers' release, 0.2.1 (ADR-026 D (a), D62), of the levers' follow-ups'
# release, 0.2.2 (ADR-027 E (a), D69), extended by slice WS-D9.3, of M9's release, 0.3.0 (ADR-028
# N.4, P.1, D76), and, extended by slice WS-H6.2, of the collector's release, 0.4.0 (ADR-032 G.4,
# H; the owner's decision D94, question 11) —, derived from scripts/stage6-gate.sh:
#
#   scripts/release-gate.sh [--seeds N] [--out DIR] [--dry-run] [--no-build] [--no-browser] [--with-benches]
#                           [--test-threads N]
#
#   --seeds N         the stage gates' seeds, 1..N (default 1000, the gate and a milestone's exit; a
#                     rehearsal runs fewer, and then the stage gates write no matrix)
#   --out DIR         where the fresh image, the stage gates' directories, the results files, the
#                     browser checks' screenshots and summaries, the archive and one log per step go
#                     (default build/release-gate)
#   --dry-run         list the thirteen steps with their commands and limits; run nothing
#   --no-build        use the binaries in target/release, target/fi/release, target/l0t/release
#                     and target/oracle/release as they are
#   --no-browser      skip step 4, the browser checks, and report it "skipped"
#   --with-benches    step 5 reruns the regression rows of the baseline on a quiet machine, under
#                     the measuring lock ($MT_MEASURING_LOCK), unbracketed (--brackets off)
#   --test-threads N  the test threads the stage gates give the Rust rows and the exit tests, which
#                     take about 4 GB each (ADR-024 G.3, the owner's decision D52); by default the
#                     machine's choice, tools/machine.py test-threads — none on a machine where
#                     cargo's own fit in three quarters of the memory, 47 on the owner's Windows
#                     machine —, passed to steps 1, 1b, 1c and 1d's cargo test
#
# The steps in the order they run, numbered as ADR-021 J.1 numbers them, each in a process group
# of its own under a wall-clock limit so that a hang ends as a failure, with its log, wall time
# and peak resident size in the summary:
#   0. the release binaries — plain, with the cargo feature fault-injection (target/fi), with
#      the never-shipped recorder level0-trace (target/l0t, ADR-028 K.2), which step 1c's trace
#      check runs, and with the never-shipped oracle and record copier-oracle,gc-log
#      (target/oracle, ADR-032 A.2), which step 1d's comparisons run — and a fresh image built
#      from corpus/ into DIR, never a stale build/kernel.mtimage;
#   1. the conformance gate: scripts/stage6-gate.sh --seeds N --out DIR/stage6 --no-build — every
#      row of stages 1 to 6 over N seeds under both executors, the exit tests, the model check —;
#      it records conformance/matrix.toml and docs/coverage.md only in a run over at least 1000
#      seeds, the gate's count, and runs with --dry-run below that;
#   1b. restricted Level 0 (ADR-022 K.4; slice WS-D8.2): scripts/stage7-gate.sh --seeds N --out
#      DIR/stage7 --no-build --skip-stage6 --stage6-out DIR/stage6 — the suite and the stage-6
#      soak's selection under --level0 on both executors, the two stage-7 rows, the differential
#      check tools/level0_diff.py against step 1's runs without the flag, the exit tests and the
#      model check of the slot protocol —, a dry run below 1000 seeds as step 1 is; should
#      ADR-022 G.5's rule remove the flag, the step goes with it (A.4);
#   1c. broader Level 0 (ADR-028 N.4; slice WS-D9.3): scripts/stage8-gate.sh --seeds N --out
#      DIR/stage8 --no-build --skip-stage7 --stage7-out DIR/stage7 --stage6-out DIR/stage6 — the
#      suite and the stage-6 soak's selection under --level0=broad on both executors, the eight
#      stage-8 rows, the differential check against step 1's runs without the flag, the trace
#      check of the recorder's logs, the exit tests and the model check of the chain's protocol,
#      every row of stages 1 to 8 over steps 1 to 1c's files —, a dry run below 1000 seeds as
#      step 1 is; should ADR-028 L.5's rule remove broad, the step goes with it (A.5);
#   1d. the collector's correctness checks (ADR-032 G.4; slice WS-H6.2) that steps 1 to 1c and 7
#      do not run, at the machine's counts — tools/gc_checks.py counts: the copy threads 1, 4, 8,
#      the cores less one and, where that is more, the logical processors less one (1, 4, 8, 15
#      on the release machine; 1, 4, 8, 63, 127 on the owner's Windows machine), never a
#      constant —, each part under a limit of its own: cargo test -p mt-heap at those counts
#      (MT_COPY_COUNTS: the copy against its oracle and the property tests, the restore test
#      among them); the image suite under the reference and the parallel executor at
#      --gc-threads per count; GC stress (MANYTALK_GC_STRESS=2000) under both at the cores less
#      one; tools/gc_checks.py aligned, the oracle build's Copier against the parallel copy at
#      every count under MANYTALK_GC_STRESS=10000, collection by collection, over the suite (less
#      three classes whose allocation depends on time) and the fixpoint; tools/gc_checks.py
#      determinism, C.3's test over the interleaving rows' reference seeds 1..300 at one thread
#      twice, at the cores less one and under the count-up, under the heap rule (with
#      MANYTALK_GC_STRESS=1000) and under --heap-fixed 16M; and an oversubscription soak, the
#      stage-6 soak's selection under the parallel executor and GC stress at twice the logical
#      processors' copy threads over seeds 1..min(N, 100). Every copy count of 1d has its copy
#      threads with the heap (MANYTALK_GC_EAGER=1). The model check of the copy (copy_model.rs)
#      runs whole in step 7's cargo test, the stage gates at 1000 seeds in steps 1 to 1c;
#   2. the fixpoint (ADR-021 B.4): manytalk verify corpus DIR/kernel.mtimage --fixpoint --parallel,
#      the whole corpus recompiled in the image, 0 differences;
#   3. the statement (A.2; ADR-022 A.3, K.4; ADR-028 N.4): manytalk test --filter
#      Conformance-Statement under the reference and the parallel executor, each without the flag,
#      with --level0 and with --level0=broad, and python3 tools/spec_matrix.py --check (the
#      statement's rows);
#   4. the browser checks (D.9): python3 tools/browser_legs.py runs every leg of
#      tools/browser_check.py — (none), --two-tabs, --actor-cycle, --regions, --attempts, --edit,
#      --inspect, WS-E9.0's durable sessions' --reload, --busy, --cancel-evaluation and
#      --takeover, and WS-E9.2's --cancel (D37, question 6) and --workers (D43) — each against a
#      throw-away manytalk serve --port 0 of its own (the release binary over DIR's image), with
#      MT_DEVTOOLS_PORT passed through, the URL read from the serving line and never printed,
#      every log line's token=… redacted, the verdict of each leg read from its summary, a leg
#      browser_check.py does not offer yet "not built yet" and failed, each server stopped after
#      its leg; --no-browser skips the step;
#   5. the baseline (E.6): python3 tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md
#      — the §34.4 baseline section with every category of E.1 filled, measured on an ancestor of
#      HEAD with no change since to *.rs, Cargo.*, corpus/ or web/ (else "re-measure"), the two
#      ratified numbers and the owner's target row (at least 5×, D38) as checks —; --with-benches
#      reruns the regression rows (family_costs --only scaling --runs 3 --brackets off: the
#      brackets nearly doubled the step, ADR-027's kit finding 7, ADR-028 M row 4d) on a quiet
#      machine under the measuring lock;
#   6. the clean-machine quickstart (G.5 as amended): scripts/quickstart-check.sh — README.md's
#      Quickstart block in a fresh clone at HEAD, the developer's CARGO_HOME read-only and
#      offline, a fresh target/, 600 s for the build and 60 s for every other line, the serve
#      line's round trips over the WebSocket;
#   7. scripts/check.sh (fmt, build, test, clippy, doc, lint, the matrix with the statement's
#      check, docs_check.py, web/embed.py --check, the tools' tests);
#   8. the version: the release's version, 0.4.0 — the collector's release (ADR-032 H, the
#      owner's decision D94, question 11) —, is the workspace version of Cargo.toml, manytalk
#      --version prints it with the three format versions, and CHANGELOG.md has its
#      "## [0.4.0]" heading — failing until the round sets the version and cuts the section
#      (ADR-021 G.6; ADR-032 H), as J.1 intends;
#   9. the archive (G.1): scripts/package.sh --out DIR/package --no-build — the archive of step 0's
#      binary, its SHA-256 beside it, and its smoke test inside the script (unpacked, ./manytalk
#      --version, ./manytalk run --eval '3 + 4' with the image found next to the executable,
#      ./manytalk verify corpus kernel.mtimage) —; the summary names its size and digest.
# Slice D7.1 laid down the frame; slice D7.2 built steps 4 to 6 and the real commands of steps 2
# and 9; slice WS-D8.2 added step 1b, step 3's legs with the flag, E9.0's four browser legs and
# step 8's release version; slice WS-D9.3 step 1c, step 3's legs under --level0=broad, step 0's
# recorder and step 5's unbracketed rerun; slice WS-H6.2 step 1d and step 0's oracle build. Every
# step runs whatever an earlier one answered; the exit status is 1
# when any step failed (a skipped step does not count). Every step's log has its token=… redacted
# after the step. The gate passed on the release candidate at 1000 seeds is a milestone's exit
# (ADR-021 J.1; ADR-022 L.6). On Windows (ADR-024 C.2) the same script runs under Git Bash: every
# step as a Job Object through tools/proctree.py, absolute paths written C:/…, and the summary names
# the toolchain (rustc --version) on every platform.
set -uo pipefail
cd "$(dirname "$0")/.."

seeds=1000
out=build/release-gate
dry_run=
build=1
browser=1
benches=
test_threads=
while [[ $# -gt 0 ]]; do
    case $1 in
        --seeds) seeds=${2:?--seeds needs a count}; shift 2 ;;
        --out) out=${2:?--out needs a directory}; shift 2 ;;
        --dry-run) dry_run=1; shift ;;
        --no-build) build=; shift ;;
        --no-browser) browser=; shift ;;
        --with-benches) benches=1; shift ;;
        --test-threads) test_threads=${2:?--test-threads needs a count}; shift 2 ;;
        -h|--help) awk 'NR > 1 && /^#/ { sub(/^# ?/, ""); print; next } NR > 1 { exit }' "$0"; exit 0 ;;
        *) echo "release-gate: unknown argument $1 (see --help)" >&2; exit 2 ;;
    esac
done
if ! [[ $seeds =~ ^[1-9][0-9]*$ ]]; then
    echo "release-gate: --seeds needs a positive count, not $seeds" >&2
    exit 2
fi
if [[ -n $test_threads ]] && ! [[ $test_threads =~ ^[1-9][0-9]*$ ]]; then
    echo "release-gate: --test-threads needs a positive count, not $test_threads" >&2
    exit 2
fi
# The platform's branches (ADR-024 C.2): uname -s, or MT_PLATFORM=windows to take the Windows
# branch anywhere (tools/tests check its command lines on the Mac); the stage gates inherit it.
platform=${MT_PLATFORM:-$(uname -s)}
windows=
case $platform in
    MINGW*|MSYS*|CYGWIN*|windows)
        # The step runner's interpreter by its own path: python3 may be an app execution alias
        # there, whose interpreter Windows starts outside the job of the step (ADR-024 C.2).
        python=$(python3 -c 'import sys; print(sys.executable)' 2> /dev/null) || python=python3
        windows=1
        if command -v cygpath > /dev/null 2>&1; then out=$(cygpath -m "$out"); fi ;;
esac
# The stage gates' test threads (D52): --test-threads, else the machine's choice, nothing where
# cargo's default fits in three quarters of its memory (tools/machine.py test-threads).
if [[ -z $test_threads ]]; then
    test_threads=$(python3 -B tools/machine.py test-threads 2> /dev/null) || test_threads=
fi
stage_threads=()
threads_shown="cargo's default"
if [[ -n $test_threads ]]; then
    threads_shown=$test_threads
    stage_threads=(--test-threads "$test_threads")
fi
# Step 1d's counts (ADR-032 G.4; slice WS-H6.2), the machine's, never a constant: the copy-thread
# counts (1, 4, 8, the cores less one and, where that is more, the logical processors less one),
# the cores less one (GC stress, the determinism test) and twice the logical processors (the
# oversubscription soak), as tools/gc_checks.py counts reads them from tools/machine.py's facts.
gc_counts=
gc_cores_less_one=
gc_oversubscribed=
gc_line=$(python3 -B tools/gc_checks.py counts 2> /dev/null) || gc_line=
read -r gc_counts gc_cores_less_one gc_oversubscribed <<< "$gc_line"
gc_count_list=()
if [[ -n $gc_counts ]]; then
    IFS=, read -r -a gc_count_list <<< "$gc_counts"
fi
# The stage gates' count (their default): below it a gate is a rehearsal that writes no matrix.
gate_seeds=1000
gate_dry_run=
if (( seeds < gate_seeds )); then
    gate_dry_run=--dry-run
fi
if [[ -z $dry_run ]]; then
    mkdir -p "$out"
    rm -f "$out"/statement.json "$out"/statement-parallel.json "$out"/statement-level0.json \
        "$out"/statement-parallel-level0.json "$out"/statement-broad.json "$out"/statement-parallel-broad.json
fi
# The stage gates change into the repository root themselves, so they need absolute directories.
case $out in
    /*) out_abs=$out ;;
    *) out_abs=$PWD/$out ;;
esac
# On Windows an absolute directory is written C:/…, which MSYS hands to a native program unchanged
# (it rewrites /c/… only at an argument's start, so the stage-7 gate's comma-joined oracle would
# keep its second /c/… path; ADR-024 C.1); a DIR given as C:\… or C:/… is absolute too.
if [[ -n $windows ]]; then
    case $out in
        [A-Za-z]:[\\/]*) out_abs=$out ;;
    esac
    if command -v cygpath > /dev/null 2>&1; then out_abs=$(cygpath -m "$out_abs"); fi
fi
image=$out_abs/kernel.mtimage
release=./target/release/manytalk
fi_release=./target/fi/release/manytalk
oracle_release=./target/oracle/release/manytalk
# The release this gate admits: the collector's release, 0.4.0 (ADR-032 H; ADR-026 Found 7; the
# owner's decision D94, question 11); step 8 expects it of Cargo.toml, the binary and the CHANGELOG.
release_version=0.4.0

# Step 1d's selections (ADR-032 G.4). The determinism test's: the stage gates' interleaving rows,
# scripts/stage6-gate.sh's interleaving_filters verbatim (C.3's test of slices WS-R1P.1, WS-R1P.3
# and WS-R1P.4). The oversubscription soak's: the stage-6 soak's selection, its soak_filters
# verbatim, as the stage-7 and stage-8 gates take it. tools/tests keep both equal to the stage-6
# gate's.
gc_interleaving_filters=(
    --filter Conformance-Transactions --filter Conformance-SharedAccess
    --filter Conformance-SafeCallables --filter Conformance-ClosedChildren
    --filter Conformance-TransactionLocal --filter Conformance-Allocation
    --filter Example24 --filter Example25
)
gc_soak_filters=(
    --filter Conformance- --filter Examples-ProgrammingModel --filter SchedulerTest
    --filter ConcurrencyFacilitiesTest --filter HandOverTest --filter SharedCellLitmusTest
    --filter TaskSchedulingTest --filter RuntimeTablesTest --filter ReferenceFreeValueTest
    --filter ExportProjectionTest --filter ActorTest --filter PrimitiveBarrierTest
    --filter TranscriptServiceTest --filter SystemChangeNotifierTest --filter BorrowTest
    --filter AllocationLeaseTest --filter TaskScopeTest --filter ParallelCollectionTest
    --filter ReductionTest --filter StructuredPlanTest --filter StructuredTurnTest
    --filter CapturePlanTest --filter TransactionTest --filter TransactionLitmusTest
    --filter SharedRegionTest --filter AwaitAccessTest --filter TransactionFailureTest
    --filter SharedDictionaryTest --filter SharedQueueTest
    --filter NestedTransactionTest --filter TransactionalCollectionTest --filter FamilyLitmusTest
    --filter ChildFailureExportTest --filter TransactionLocalGrantTest
    --filter FamilyDiagnosticsTest
    --filter 'ToolSessionTest>>testShowsAFamilyAsATreeAndItsLocalGrantOnlyAsDiagnostics'
    --filter 'ToolSessionTest>>testOrdersTheAttemptsAsTheirFamiliesTree'
    --filter SharedCacheTest --filter WriteOnceTest --filter PackageManagerTest
)
# The aligned comparison's suite leaves out the tests whose allocation depends on time, so that the
# oracle repeats every collection and every count is compared with all of them (slice WS-H6.2:
# with them the oracle's runs and the counts' parted at collections 501 and 957 of about 1 150 on
# the release machine, where slices WS-R1P.1 and WS-R1P.2 compared up to the parting): three tests
# that time themselves by the wall clock less the collections' pauses (bestOf:large:small: and
# millisecondsWithoutPausesToRun:), and two classes that serve over sockets and drive the web
# tools' sessions in real time.
gc_aligned_excluded=(
    --exclude 'Kernel-Compiler-Tests.MethodCompilerTest>>testLongLiteralsCompileAsTheRustCompilerCompilesThemInLinearTime'
    --exclude 'Kernel-Compiler-Tests.ParserTest>>testLongLiteralsParseInTimeLinearInTheirLength'
    --exclude 'Kernel-Tests.BorrowTest>>testTenThousandRangeRegistrationsAreQuick'
    --exclude Web-Server.HttpServerTest --exclude Web-Tools.ToolSessionTest
)
# The oversubscription soak's seeds: the stage gates' N up to 100 (a rehearsal's N below it).
gc_soak_seeds=$(( seeds < 100 ? seeds : 100 ))

# The browser checks of step 4, every flag of tools/browser_check.py the gate runs, '' the default
# leg (ADR-021 D.9; the --cancel leg, cut by D37, question 6, for 0.1, since slice WS-E9.2; a
# flag browser_check.py does not offer is reported "not built yet" with a failure, as --inspect was
# until WS-E8.3 merged), and the durable sessions' four legs of slice WS-E9.0 (the owner's decision
# D42): a reload, a busy workspace, an evaluation cancelled from the Processes view, a takeover.
browser_flags=(
    '' --two-tabs --actor-cycle --regions --attempts --edit --inspect
    --reload --busy --cancel-evaluation --takeover
    --cancel --workers
)
# Every step's log has its session tokens redacted once the step has ended (step 4 prints none).
redact_pl='s/token=[^\s&"\x27<>\\]+/token=\xe2\x80\xa6/g'
# The lines of a step's log the summary repeats, the ones that say why: the test counts and the
# runner's report of leftover turns (ADR-022 J row 8), the stage gates' verdicts and ingestion
# gates, the differential and trace checks' verdicts (steps 1b, 1c), the fixpoint's differences, the matrix and the
# documents, the version lines and the CHANGELOG heading, the browser legs' verdicts, the
# baseline's commit, machine (D39: on another machine a rerun is data), categories and checks, the
# quickstart's lines, the archive's name, size and digest, and step 1d's lines of
# tools/gc_checks.py (its counts, comparisons and verdicts).
summary_re='^[0-9]+ tests: |^leftover turns: |stage-[678] gate (passed|FAILED)|stage gate|soak gate|mode gate|level0_diff: (differential check|DISAGREEMENT|trace check)|spec_matrix: |docs_check: |all gates passed|version line|workspace version|CHANGELOG.md has|differences|^browser leg [^:]*: (passed|FAILED)|^browser checks: [0-9]+ (of|throw-away)|^baseline_check: (commit|machine|category [^:]*: (no row|the row)|categories: |checks: |(recorded|bench) check|bench data|bench: (the|could)|.* has no level-2 section|FAILED|the §34)|^quickstart(-check)?: (line [0-9]+: |FAILED|passed)|^(archive|sha256): |^package: |^gc_checks: '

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
    line=$(printf '%-2s %-26s %-36s %6d s  %s' "$1" "$2" "$3" "$4" "$5")
    summary+=("$line")
    printf '    %s\n' "$line"
}

# run_step NUMBER NAME LIMIT COMMAND...: COMMAND's output into $out/NUMBER-NAME.log, stopped after
# LIMIT seconds; its wall time and, where /usr/bin/time reports it, its peak resident size go to
# the summary. In a dry run the step is listed and nothing runs. On Windows (Git Bash)
# tools/proctree.py runs the step as a Job Object, which holds every descendant — Git Bash's
# process groups do not reach a native program's children —, and its log's last line gives the
# tree's peak committed memory (ADR-024 C.2, item 1); macOS keeps its perl runner.
run_step() {
    local number=$1 name=$2 limit=$3
    shift 3
    listed=$((listed + 1))
    # The command as listed: an empty argument (step 4's default leg) shown as '', and an inline
    # shell (step 8) by the name it was given, not its body.
    local shown="" arg empty="''"
    for arg in "$@"; do
        shown+="${shown:+ }${arg:-$empty}"
    done
    if [[ $1 == bash && $2 == -c ]]; then
        shown="bash -c <$4> ${*:5}"
    fi
    if [[ -n $dry_run ]]; then
        printf 'step %-2s  %-26s limit %6d s  %s\n' "$number" "$name" "$limit" "$shown"
        return 0
    fi
    local log=$out/$number-$name.log
    local started=$SECONDS status rss=""
    printf '==> step %s %s: %s\n' "$number" "$name" "$shown"
    case $platform in
        Darwin) /usr/bin/time -l perl -e "$limit_pl" "$limit" "$@" > "$log" 2>&1
                status=$?
                rss=$(awk '/maximum resident set size/ { printf "%d MB", $1 / 1048576 }' "$log") ;;
        MINGW*|MSYS*|CYGWIN*|windows)
                "${python:-python3}" -B tools/proctree.py --name release-gate --limit "$limit" --log "$log" -- "$@"
                status=$?
                rss=$(awk '/^proctree: peak memory [0-9]+ MB/ { print $4 " MB" }' "$log") ;;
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
    perl -pi -e "$redact_pl" "$log"
    record "$number" "$name" "$verdict" $((SECONDS - started)) "$rss"
    grep -E "$summary_re" "$log" | sed 's/^/    /'
    return 0
}

# skip_step NUMBER NAME REASON: a step the flags leave out; reported "skipped", not a failure.
skip_step() {
    local number=$1 name=$2 reason=$3
    listed=$((listed + 1))
    if [[ -n $dry_run ]]; then
        printf 'step %-2s  %-26s skipped: %s\n' "$number" "$name" "$reason"
        return 0
    fi
    printf '==> step %s %s: skipped (%s)\n' "$number" "$name" "$reason"
    record "$number" "$name" "skipped" 0 ""
    return 0
}

# Step 8's check, run under the limit as a shell of its own: the release's version (expected) as
# the workspace version of Cargo.toml, the version line and the CHANGELOG heading.
version_sh='
release=$1; expected=$2
workspace=$(awk -F"\"" "/^version = /{ print \$2; exit }" Cargo.toml)
if [[ $workspace == "$expected" ]]; then
    echo "workspace version $workspace in Cargo.toml is the release version (ADR-032 H, D94)"
else
    echo "release-gate: the workspace version in Cargo.toml is $workspace, not the release version $expected (the round sets it, ADR-032 H)" >&2
    exit 1
fi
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
    echo "release-gate: CHANGELOG.md has no ## [$expected] heading (the round cuts the section, ADR-021 G.6; ADR-032 H)" >&2
    exit 1
fi
'

# Step 1d's guard, run under the limit as a shell of its own: the counts could not be read.
gc_counts_sh='
echo "release-gate: tools/gc_checks.py counts gave no counts; step 1d cannot run (ADR-032 G.4)" >&2
python3 -B tools/gc_checks.py counts --explain
exit 1
'

# 0. The release binaries and a fresh image.
if [[ -n $build ]]; then
    run_step 0 build-release 3600 cargo build --release -p manytalk
    run_step 0 build-fi 3600 cargo build --release --features fault-injection -p manytalk --target-dir target/fi
    run_step 0 build-trace 3600 cargo build --release --features level0-trace -p manytalk --target-dir target/l0t
    run_step 0 build-oracle 3600 cargo build --release --features copier-oracle,gc-log -p manytalk --target-dir target/oracle
fi
run_step 0 image 600 "$release" build corpus -o "$image"

# 1. The conformance gate: the stage-6 gate as it is, with the binaries built above (and the test
#    threads chosen above, where the machine's memory bounds them).
run_step 1 stage6-gate $((3600 + 12 * seeds)) scripts/stage6-gate.sh --seeds "$seeds" --out "$out_abs/stage6" \
    --no-build ${stage_threads[@]+"${stage_threads[@]}"} $gate_dry_run

# 1b. Restricted Level 0 (ADR-022 K.4): the stage-7 gate without its own stage-6 gate, which step 1
#     ran, its results files read from step 1's directory.
run_step 1b stage7-gate $((3600 + 18 * seeds)) scripts/stage7-gate.sh --seeds "$seeds" --out "$out_abs/stage7" \
    --no-build --skip-stage6 --stage6-out "$out_abs/stage6" ${stage_threads[@]+"${stage_threads[@]}"} $gate_dry_run

# 1c. Broader Level 0 (ADR-028 N.4): the stage-8 gate without its own stage-7 gate, which steps 1
#     and 1b ran, their results files read from their directories.
run_step 1c stage8-gate $((3600 + 18 * seeds)) scripts/stage8-gate.sh --seeds "$seeds" --out "$out_abs/stage8" \
    --no-build --skip-stage7 --stage7-out "$out_abs/stage7" --stage6-out "$out_abs/stage6" \
    ${stage_threads[@]+"${stage_threads[@]}"} $gate_dry_run

# 1d. The collector's correctness checks (ADR-032 G.4; slice WS-H6.2) at the machine's counts, each
#     part under a limit of its own: 13 minutes on the release machine and 25 on the owner's Windows
#     machine in the slice's rehearsals. Should the counts not be read, the step fails with
#     tools/gc_checks.py's own answer.
gc_out=$out_abs/gc
if [[ ${#gc_count_list[@]} -eq 0 ]]; then
    run_step 1d gc-counts 60 bash -c "$gc_counts_sh" release-gate-gc-counts
else
    # cargo test -p mt-heap at every count (MT_COPY_COUNTS), on the stage gates' test threads.
    run_step 1d gc-heap-tests 1800 python3 -B tools/gc_checks.py heap-tests --counts "$gc_counts" \
        ${stage_threads[@]+"${stage_threads[@]}"}
    # The image suite under the reference and the parallel executor at each count.
    for count in "${gc_count_list[@]}"; do
        run_step 1d "gc-suite-reference-$count" 900 env MANYTALK_GC_EAGER=1 "$release" test --image "$image" \
            --gc-threads "$count"
    done
    for count in "${gc_count_list[@]}"; do
        run_step 1d "gc-suite-parallel-$count" 900 env MANYTALK_GC_EAGER=1 "$release" test --image "$image" \
            --parallel --gc-threads "$count"
    done
    # GC stress at the cores less one under both executors.
    run_step 1d gc-stress-reference 1200 env MANYTALK_GC_STRESS=2000 MANYTALK_GC_EAGER=1 "$release" test \
        --image "$image" --gc-threads "$gc_cores_less_one"
    run_step 1d gc-stress-parallel 1200 env MANYTALK_GC_STRESS=2000 MANYTALK_GC_EAGER=1 "$release" test \
        --image "$image" --parallel --gc-threads "$gc_cores_less_one"
    # The aligned comparison against the oracle, Copier in the oracle build (A.2).
    run_step 1d gc-aligned-suite 1800 python3 -B tools/gc_checks.py aligned --manytalk "$oracle_release" \
        --image "$image" --out "$gc_out/aligned" --counts "$gc_counts" --program suite "${gc_aligned_excluded[@]}"
    run_step 1d gc-aligned-fixpoint 1800 python3 -B tools/gc_checks.py aligned --manytalk "$oracle_release" \
        --image "$image" --out "$gc_out/aligned" --counts "$gc_counts" --program fixpoint
    # C.3's determinism test under the heap rule and under a fixed heap.
    run_step 1d gc-determinism-rule 1800 python3 -B tools/gc_checks.py determinism --manytalk "$oracle_release" \
        --image "$image" --out "$gc_out/determinism-rule" --threads "$gc_cores_less_one" --seeds 1..300 \
        --stress 1000 -- "${gc_interleaving_filters[@]}"
    run_step 1d gc-determinism-fixed 1800 python3 -B tools/gc_checks.py determinism --manytalk "$oracle_release" \
        --image "$image" --out "$gc_out/determinism-fixed" --threads "$gc_cores_less_one" --seeds 1..300 \
        --heap-fixed 16M -- "${gc_interleaving_filters[@]}"
    # The oversubscription soak: more copy threads than the machine has logical processors.
    run_step 1d gc-oversubscribed $((1800 + 12 * gc_soak_seeds)) env MANYTALK_GC_STRESS=2000 MANYTALK_GC_EAGER=1 \
        "$release" test --image "$image" --parallel --gc-threads "$gc_oversubscribed" --seeds "1..$gc_soak_seeds" \
        --test-budget 100 "${gc_soak_filters[@]}"
fi

# 2. The fixpoint over the whole corpus (WS-B6.3): 0 differences, about 20 s on 15 workers.
run_step 2 fixpoint 1800 "$release" verify corpus "$image" --fixpoint --parallel

# 3. The statement under both executors, each without the flag and with either form (ADR-022 A.3,
#    K.4; ADR-028 N.4), and the matrix with the statement's check.
run_step 3 statement-reference 600 "$release" test --image "$image" --filter Conformance-Statement \
    --coverage -o "$out_abs/statement.json"
run_step 3 statement-parallel 600 "$release" test --image "$image" --parallel --filter Conformance-Statement \
    --coverage -o "$out_abs/statement-parallel.json"
run_step 3 statement-reference-level0 600 "$release" test --image "$image" --level0 --filter Conformance-Statement \
    --coverage -o "$out_abs/statement-level0.json"
run_step 3 statement-parallel-level0 600 "$release" test --image "$image" --parallel --level0 \
    --filter Conformance-Statement --coverage -o "$out_abs/statement-parallel-level0.json"
run_step 3 statement-reference-broad 600 "$release" test --image "$image" --level0=broad \
    --filter Conformance-Statement --coverage -o "$out_abs/statement-broad.json"
run_step 3 statement-parallel-broad 600 "$release" test --image "$image" --parallel --level0=broad \
    --filter Conformance-Statement --coverage -o "$out_abs/statement-parallel-broad.json"
run_step 3 statement-matrix 600 python3 tools/spec_matrix.py --check

# 4. The browser checks, each leg against a throw-away server of its own (skipped with
#    --no-browser): each leg under 600 s, the servers' starts and stops beside them.
if [[ -z $browser ]]; then
    skip_step 4 browser-checks "--no-browser"
else
    run_step 4 browser-checks $((600 + 600 * ${#browser_flags[@]})) python3 -B tools/browser_legs.py \
        --manytalk "$release" --image "$image" --out "$out_abs/browser" --leg-limit 600 -- "${browser_flags[@]}"
    if [[ -n $dry_run ]]; then
        for flag in "${browser_flags[@]}"; do
            if [[ -n $flag ]] && ! python3 -B tools/browser_legs.py --offered | grep -qx -- "$flag"; then
                echo "         ($flag: not built yet in tools/browser_check.py, reported with a failure until its slice lands)"
            fi
        done
    fi
fi

# 5. The baseline present and measured on this tree; with --with-benches the regression rows rerun.
if [[ -n $benches ]]; then
    run_step 5 baseline 3600 python3 -B tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md --with-benches
else
    run_step 5 baseline 120 python3 -B tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md
fi

# 6. The clean-machine quickstart: README.md's block on a fresh clone at HEAD.
run_step 6 quickstart 1800 scripts/quickstart-check.sh

# 7. Every gate of a slice.
run_step 7 check 3600 scripts/check.sh

# 8. The release's version: Cargo.toml's, the version line's and the CHANGELOG heading's (D94).
run_step 8 version 60 bash -c "$version_sh" release-gate-version "$release" "$release_version"

# 9. The archive of step 0's binary and its smoke test (WS-H1.1: the smoke test is the script's).
run_step 9 package 1800 scripts/package.sh --out "$out_abs/package" --no-build

if [[ -n $dry_run ]]; then
    printf '\nrelease-gate: dry run over %s seed(s), %d steps listed, nothing run (output would go to %s)\n' \
        "$seeds" "$listed" "$out"
    exit 0
fi
printf '\nrelease gate over %s seed(s), results and logs in %s:\n' "$seeds" "$out"
printf '  %s\n' "${summary[@]}"
# The toolchain the steps built with (ADR-024 C.2, item 7, D.2: the Windows machine pins the Mac's)
# and the stage gates' test threads.
printf '  toolchain: %s; test threads of the Rust rows and the exit tests: %s\n' \
    "$(rustc --version 2> /dev/null || echo 'rustc --version failed')" "$threads_shown"
if [[ $failed -ne 0 ]]; then
    echo "release gate FAILED"
    exit 1
fi
echo "release gate passed"
