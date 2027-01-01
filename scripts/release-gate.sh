#!/usr/bin/env bash
# The release gate (ADR-021 J.1, ADR-022 K.4 and M; docs/maintain/conformance.md "The release gate") as one
# command — M7's exit for ManyTalk 0.1, extended by slice WS-D8.2 for M8's release, 0.2.0 (D47),
# the gate of the platform levers' release, 0.2.1 (ADR-026 D (a), D62), of the levers' follow-ups'
# release, 0.2.2 (ADR-027 E (a), D69), extended by slice WS-D9.3, of M9's release, 0.3.0 (ADR-028
# N.4, P.1, D76), extended by slice WS-H6.2, of the collector's release, 0.4.0 (ADR-032 G.4, H;
# the administrator's decision D94, question 11), of the sliding compaction's release, 0.5.0
# (ADR-034 E.4, F.3; slices WS-RC1 and WS-RCH), of stage C's release, 0.6.0 (ADR-033 G.8, H.3;
# the administrator's decisions D136 and D148; slices WS-FC4 and WS-FCH), of MCP's own release,
# 0.7.0 (ADR-035 I; the administrator's decisions D136, question 4, and D153; slice WS-MCH), of
# the JIT's release, 0.8.0 (ADR-036 F; the administrator's decision D164 (2); slice WS-J5a), of the
# 0.8 series' patch releases, 0.8.1 (the administrator's decision D181; slice WS-R081) and 0.8.2
# (the administrator's decision D198; slice WS-R082), of the release of image format 2, 0.9.0
# (D198 (2), D201 and D204; slice WS-R090), of the 0.9 series' patch releases, 0.9.1 (the
# administrator's decision D213), 0.9.2 (D215) and 0.9.3 (D217), of the changes to the
# Foundation, 0.10.0 (D221, D241), and of the 0.10 series' patch releases 0.10.1 (D258) and 0.10.2 (D260), and of
# 0.11.0 (D262) —,
# derived from scripts/stage6-gate.sh:
#
#   scripts/release-gate.sh [--seeds N] [--out DIR] [--dry-run] [--no-build] [--no-browser] [--with-benches]
#                           [--test-threads N]
#
#   --seeds N         the stage gates' seeds, 1..N (default 1000, the gate and a milestone's exit; a
#                     rehearsal runs fewer, and then the stage gates write no matrix)
#   --out DIR         where the fresh image, the stage gates' directories, the results files, the
#                     browser checks' screenshots and summaries, the archive and one log per step go
#                     (default build/release-gate)
#   --dry-run         list the thirteen steps with their commands and limits, in the order the
#                     phases run them; run nothing
#   --no-build        use the binaries in target/release, target/fi/release, target/l0t/release,
#                     target/oracle/release and target/barrier-verify/release as they are
#   --no-browser      skip step 4, the browser checks, and report it "skipped"
#   --with-benches    step 5 reruns the regression rows of the baseline on a quiet machine, under
#                     the measuring lock ($MT_MEASURING_LOCK), unbracketed (--brackets off)
#   --test-threads N  the test threads the stage gates give the Rust rows and the exit tests, which
#                     take about 4 GB each (ADR-024 G.3, the owner's decision D52); by default the
#                     machine's choice, tools/machine.py test-threads — none on a machine where
#                     cargo's own fit in three quarters of the memory, 47 on the owner's Windows
#                     machine —, passed to steps 1, 1b, 1c and 1d's cargo test
#
# The steps, numbered as ADR-021 J.1 numbers them, each in a process group of its own under a
# wall-clock limit so that a hang ends as a failure, with its log, wall time and peak resident size
# in the summary, which lists them in this order. Since slice WS-K22 (the review of the checks, R1
# and R2) they run in five phases, the same commands with the same flags, seeds and files:
#   A. the short steps first, so that a gate that fails on one says so within minutes: step 0's
#      check of the third-party notice's list (since slice WS-K48), its five builds side by side
#      (each in a target directory of its own), the image, 8, 3's six statement runs, since slice
#      WS-J5a its seventh with --jit off and its check of the JIT's default, 5 (without
#      --with-benches), 2 with its run with --jit off, 6 and 4;
#   B. five lanes side by side: the stage-6, stage-7 and stage-8 gates' runs (--part runs: every
#      step that writes a results file or a log, each stage's in its order), step 1d and, since
#      slice WS-J5a, step 1's soaks of the interpreter (stage6-soak-jit-off,
#      stage6-soak-fi-jit-off); every step among them that runs cargo — the Rust rows, the exit tests, the model checks, the heap's
#      tests: 16 to 71 GiB resident each on the release machine — holds the memory token, a
#      directory DIR/memory-token that one step at a time makes, so that no two run at once;
#   C. the judging in order: the stage-6, stage-7 and stage-8 gates' differential checks, stage
#      plans, matrix checks and ingestion over their runs' files (--part judge), then 3's matrix;
#   D. 7, after the matrix (its tools' tests read it) and alone, then 9, whose documents a run
#      over 1000 seeds has just brought up to date;
#   E. with --with-benches, 5's rerun of the regression rows, alone on a quiet machine.
#   0. first, since slice WS-K48 (D154), the third-party notice's list against the toolchain,
#      python3 -B tools/third_party_notices.py check for the host target, so that a toolchain the
#      list is not for (rust-toolchain.toml follows stable) fails within seconds and not at step
#      9's package; then the release binaries — plain, with the cargo feature fault-injection
#      (target/fi), with the never-shipped recorder level0-trace (target/l0t, ADR-028 K.2), which
#      step 1c's trace check runs, with the never-shipped oracle and record copier-oracle,gc-log
#      (target/oracle, ADR-032 A.2), which step 1d's comparisons run, and since slice WS-FC4 with
#      the never-shipped verifiers barrier-verify,heap-verify,frozen-verify (target/barrier-verify,
#      the verifying binary scripts/check.sh builds; ADR-033 B.8, G.8, ADR-034 E.4), which step
#      1d's verifier runs run — and a fresh image built from corpus/ into DIR, never a stale
#      build/kernel.mtimage;
#   1. the conformance gate: scripts/stage6-gate.sh --seeds N --out DIR/stage6 --no-build — every
#      row of stages 1 to 6 over N seeds under both executors, the exit tests, the model check —;
#      it records conformance/matrix.toml and docs/maintain/coverage.md only in a run over at least 1000
#      seeds, the gate's count, and runs with --dry-run below that; its runs (--part runs
#      --memory-token DIR/memory-token) in phase B, its judging (--part judge) in phase C; since
#      slice WS-J5a beside it, in a lane of its own, the stage-6 soak's selection under the
#      interpreter (--parallel --jit off) over seeds 1..min(N, 100) at --test-budget 100
#      (stage6-soak-jit-off) and, since its review, the fault-injection soak's selection in the
#      fault-injection build under the interpreter over the same seeds (stage6-soak-fi-jit-off),
#      the gate's own soaks running with the JIT, the default;
#   1b. restricted Level 0 (ADR-022 K.4; slice WS-D8.2): scripts/stage7-gate.sh --seeds N --out
#      DIR/stage7 --no-build --skip-stage6 --stage6-out DIR/stage6 — the suite and the stage-6
#      soak's selection under --level0 on both executors, the two stage-7 rows, the differential
#      check tools/level0_diff.py against step 1's runs without the flag, the exit tests and the
#      model check of the slot protocol —, a dry run below 1000 seeds as step 1 is, in two parts
#      as step 1; should ADR-022 G.5's rule remove the flag, the step goes with it (A.4);
#   1c. broader Level 0 (ADR-028 N.4; slice WS-D9.3): scripts/stage8-gate.sh --seeds N --out
#      DIR/stage8 --no-build --skip-stage7 --stage7-out DIR/stage7 --stage6-out DIR/stage6 — the
#      suite and the stage-6 soak's selection under --level0=broad on both executors, the eight
#      stage-8 rows, the differential check against step 1's runs without the flag, the trace
#      check of the recorder's logs, the exit tests and the model check of the chain's protocol,
#      every row of stages 1 to 8 over steps 1 to 1c's files —, a dry run below 1000 seeds as
#      step 1 is, in two parts as step 1; should ADR-028 L.5's rule remove broad, the step goes
#      with it (A.5);
#   1d. the collector's correctness checks (ADR-032 G.4; slice WS-H6.2) that steps 1 to 1c and 7
#      do not run, at the machine's counts — tools/gc_checks.py counts: the copy threads 1, 4, 8,
#      the cores less one and, where that is more, the logical processors less one (1, 4, 8, 15
#      on the release machine; 1, 4, 8, 63, 127 on the owner's Windows machine), never a
#      constant —, each part under a limit of its own: cargo test -p mt-heap at those counts
#      (MT_COPY_COUNTS: the copy against its oracle and the property tests, the restore test
#      among them), the three tests of the shadows' run chain left out and run alone after the
#      lanes (gc-heap-run-chain; slice WS-K84's reviews: each holds a slide that had its threads
#      side by side to its bound and needs a slide within it in 10 s, which a machine busy with
#      the lanes may not grant at 15 threads); the image suite under the reference and the
#      parallel executor at --gc-threads per count; GC stress (MANYTALK_GC_STRESS=2000) under both at the cores less
#      one; tools/gc_checks.py aligned, the oracle build's Copier against the parallel copy at
#      every count under MANYTALK_GC_STRESS=10000, collection by collection, over the suite (less
#      the tests whose allocation depends on time or settings) and the fixpoint; tools/gc_checks.py
#      determinism, C.3's test over the interleaving rows' reference seeds 1..300 at one thread
#      twice, at the cores less one and under the count-up, under the heap rule (with
#      MANYTALK_GC_STRESS=1000) and under a fixed heap 3 MiB above the image (--heap-fixed in
#      KiB, 21722K for 0.8.1's; 16M until slice WS-FC2b); and an oversubscription soak, the
#      stage-6 soak's selection under the parallel executor and GC stress at twice the logical
#      processors' copy threads over seeds 1..min(N, 100). Every copy count of 1d has its copy
#      threads with the heap (MANYTALK_GC_EAGER=1). The model check of the copy (copy_model.rs)
#      runs whole in step 7's cargo test, the stage gates at 1000 seeds in steps 1 to 1c. Since
#      slice WS-RC1 (ADR-034 E.4) also the sliding compaction's, every collection compacting
#      (--gc-compact always): GC stress under both executors; tools/gc_checks.py aligned against
#      the same oracle's copy over the suite and the fixpoint; determinism under the heap rule
#      and under that fixed heap, each seed also copied at one thread (the same collection
#      points, A.8), and under both Level 0 forms over Conformance-LevelZero, whose compactions
#      take the cores less one (question 7); compact_model.rs runs in step 7's cargo test. Since
#      slice WS-FC4 (ADR-033 G.8, H.3) the frozen code region's: every aligned comparison and every
#      determinism test, copying and compacting, runs with the region formed (tools/gc_checks.py
#      --gc-frozen-code on, the default that ships, D136), the oracle's runs too, and beside it the
#      same check without the region (--gc-frozen-code off, the opt-out, its step named -off); and
#      the verifying binary runs the image suite under GC stress (MANYTALK_GC_STRESS=10000) with the
#      region formed, its write guard and checks after every collection with the heap verifier's
#      and barrier-verify's — under the reference executor, at the cores less one workers and
#      under --gc-compact always there —, and once under --gc-compact always without it, check.sh's
#      runs at the machine's counts, each copy at the cores less one threads;
#   2. the fixpoint (ADR-021 B.4): manytalk verify corpus DIR/kernel.mtimage --fixpoint --parallel,
#      the whole corpus recompiled in the image, 0 differences — since slice WS-J5a with the JIT, the
#      default, and again with --jit off (fixpoint-jit-off);
#   3. the statement (A.2; ADR-022 A.3, K.4; ADR-028 N.4): manytalk test --filter
#      Conformance-Statement under the reference and the parallel executor, each without the flag,
#      with --level0 and with --level0=broad, since slice WS-J5a under the parallel executor with
#      --jit off too (the run without it has the JIT, the default), and python3
#      tools/spec_matrix.py --check (the statement's rows); and since slice WS-J5a jit-default, the
#      JIT's default as it ships: manytalk run without an option (D269) and with --parallel
#      counts, under MANYTALK_JIT_STATS, methods compiled, entries and entries into attempts' code
#      where the JIT compiles (rustc's host aarch64-apple-darwin, x86_64-pc-windows-msvc or
#      x86_64-unknown-linux-gnu;
#      elsewhere none, and no notice), with --reference and with --jit off none;
#   4. the browser checks (D.9): python3 tools/browser_legs.py runs every leg of
#      tools/browser_check.py — (none), --two-tabs, --actor-cycle, --regions, --attempts, --edit,
#      --inspect, WS-E9.0's durable sessions' --reload, --busy, --cancel-evaluation and
#      --takeover, WS-E9.2's --cancel (D37, question 6) and --workers (D43), WS-E10.1's
#      --menus (the browser's pane menus), WS-E10.2's --system (the System reporter), WS-MV5's
#      --disk (a file changed on disk, Load from disk…; a scratch sources directory), --wait (an
#      evaluation that waits at its error, D243), --restart (a page that outlives its server),
#      --agent (an agent beside the page, a read-only second server), --localhost (a page opened at
#      localhost is at 127.0.0.1), and --removing and --renaming
#      (the questions before the variables of a class change, D274) — each against a
#      throw-away manytalk serve --port 0 of its own (the release binary over DIR's image), with
#      MT_DEVTOOLS_PORT passed through, the URL read from the serving line and never printed,
#      every log line's token=… redacted, the verdict of each leg read from its summary, a leg
#      browser_check.py does not offer yet "not built yet" and failed, each server stopped after
#      its leg; --no-browser skips the step;
#   5. the baseline (E.6): python3 tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md
#      — the §34.4 baseline section with every category of E.1 filled, measured on an ancestor of
#      HEAD with no change since to *.rs, Cargo.*, corpus/ or web/ (else "re-measure"), the two
#      ratified numbers and the owner's target row (at least 5×, D38; 2.5× for 0.8, D172, for 0.9,
#      D208, for 0.10, D242, and for 0.11, D263, 5× an open target) as checks, binding with the JIT on
#      from 0.9 on (D206; off in the 0.8 series, D172) —;
#      --with-benches reruns the regression rows (family_costs --only scaling --runs 3 --brackets
#      off: the brackets nearly doubled the step, ADR-027's kit finding 7, ADR-028 M row 4d) on a
#      quiet machine under the measuring lock, with MANYTALK_JIT=on, the arm that binds the tree's
#      release (and none of the caller's MANYTALK_JIT*, MANYTALK_GC_STRESS, MANYTALK_GC_FROZEN_CODE
#      or MANYTALK_METHOD_CACHE_SETS), which baseline_check.py sets for the bench; the summary's
#      lines say which arm the recorded section and which the rerun was read in.
#      The 0.8 series' patches keep 0.8.0's baseline (the administrator's decisions D182 and D198),
#      and so do 0.9.0 to 0.9.3 (D207, D213, D215, D217); 0.10.0 has one of its own (D207), and 0.10.1 (D258)
#      and 0.10.2 (D260) keep that; 0.11.0 has one of its own again (D262).
#      Where a release keeps an earlier one, the commit item
#      says "re-measure" and fails, the step's expected failure, and the release accepts it when it
#      is the only one and the rerun on the candidate holds every check in the arm that binds;
#   6. the clean-machine quickstart (G.5 as amended): scripts/quickstart-check.sh — README.md's
#      Quickstart block in a fresh clone at HEAD, the developer's CARGO_HOME read-only and
#      offline, a fresh target/, 600 s for the build, 300 s for each of the two test lines (since
#      WS-K44b: the suite is some 140 s on Windows) and 60 s for every other line, the serve
#      line's round trips over the WebSocket;
#   7. scripts/check.sh (fmt, build, test, clippy, doc, lint, the matrix with the statement's
#      check, docs_check.py, cli_doc_check.py, architecture_check.py, web/embed.py --check, the
#      tools' tests);
#   8. the version: the release's version, 0.11.0 — remote objects and loans of parts (the
#      integrator's decision D262; before it 0.10.2, D260, and 0.10.1, D258, the 0.10 series' patch releases, 0.10.0, the changes to the Foundation, D241, 0.9.3, D217, 0.9.2, D215, and 0.9.1, D213; 0.9.0,
#      the release of image format 2, D198 (2), D201
#      and D204, 0.8.2, the 0.8 series' second patch release, D198, 0.8.1, the first, D181, 0.8.0, the JIT's release, ADR-036 F and D164 (2),
#      0.7.0, ADR-035 I, 0.6.0, ADR-033 H.3, and 0.5.0, ADR-034 F.3) —, is the workspace version of
#      Cargo.toml, manytalk --version prints it with the three format versions, and CHANGELOG.md has
#      its "## [0.11.0]" heading — failing until the round sets the version and cuts the section
#      (ADR-021 G.6; D262), as J.1 intends;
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
#
# The JIT (since slice WS-J5a; ADR-036 F, D164 (2)): the gate runs as the release ships, the JIT on
# by default under the parallel executor, so every run under --parallel or --workers without --jit
# — stage 6's soak and fault-injection soak over N seeds, step 1d's parallel runs at every count,
# its verifying binary at the cores less one and its oversubscription soak, step 2's fixpoint, step
# 3's statement-parallel, step 4's --workers leg, step 6's test --parallel line and step 7's
# check.sh — runs compiled code where the JIT compiles; the stage-7 and stage-8 gates' parallel
# runs are Level 0's, interpreted whatever the setting (D.4 (b)). Beside them four runs state
# --jit off (1 stage6-soak-jit-off, 1 stage6-soak-fi-jit-off — since the slice's review, so that
# fault injection still runs under the parallel interpreter somewhere: check.sh builds no
# fault-injection binary —, 2 fixpoint-jit-off, 3 statement-parallel-jit-off), and 3 jit-default
# checks that the default ran. The gate unsets the JIT's settings at its start, and the method
# cache's (MANYTALK_METHOD_CACHE_SETS, ADR-039 I), so that no setting of the caller's shell
# decides a run, the stage gates' included. Step 5's rerun reads the shipped arm too since 0.9: the
# §34.4 checks bind with the JIT on (D206), and baseline_check.py runs the bench with
# MANYTALK_JIT=on stated, so that its header names the arm (in the 0.8 series they bound with the
# JIT off, D172).
set -uo pipefail
cd "$(dirname "$0")/.."
unset MANYTALK_JIT MANYTALK_JIT_STRESS MANYTALK_JIT_CODE_BUDGET MANYTALK_JIT_CODE_LIMIT MANYTALK_JIT_STATS \
    MANYTALK_JIT_CENSUS MANYTALK_METHOD_CACHE_SETS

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
    # What the steps write goes into a temporary directory of the gate's own.
    . scripts/own-tmp.sh
    own_tmp release-gate || exit 1
    rm -f "$out"/statement.json "$out"/statement-parallel.json "$out"/statement-level0.json \
        "$out"/statement-parallel-level0.json "$out"/statement-broad.json "$out"/statement-parallel-broad.json \
        "$out"/statement-parallel-jit-off.json "$out"/stage6-soak-jit-off.json \
        "$out"/stage6-soak-fi-jit-off.json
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
# C.3's determinism test under a fixed heap (step 1d; slice WS-FC2b): the image's bytes in KiB and
# 3 MiB above, so that every run collects whatever the corpus's size — one or two collections a
# seed of the interleaving rows (two at 20M on 0.6.0's kernel image of 17 509 344 bytes, as 16M
# gave on 0.5.0's; one at 21722K on 0.8.1's of 19 098 512). Until 0.8.1 the bytes were rounded up
# to a MiB first, which put the heap 3 to 4 MiB above the image: at 0.8.1's, 22M, 3.79 MiB above,
# no collection fell in any seed (the release gate's run on the candidate), at 21M one. A constant
# falls behind the corpus (16M is below 0.6.0's image, every run refused at its load) or, larger,
# lets no collection fall (24M and 32M on 0.6.0's: none in seeds 1..10), which tools/gc_checks.py
# refuses as an empty comparison. Read when step 1d runs, after step 0 built the image. Where the
# image cannot be read the size falls back, silently, to a 17 MiB image's, 20480K: a dry run,
# which builds nothing, always lists that fallback.
gc_fixed_heap() {
    local bytes
    if [[ -f $image ]]; then bytes=$(wc -c < "$image"); else bytes=$((17 * 1048576)); fi
    echo "$(( bytes / 1024 + 3072 ))K"
}
release=./target/release/manytalk
fi_release=./target/fi/release/manytalk
oracle_release=./target/oracle/release/manytalk
# The verifying binary (slice WS-FC4): scripts/check.sh's, in its target directory.
verify_release=./target/barrier-verify/release/manytalk
# The release this gate admits: 0.11.0 (ADR-026 Found 7;
# the integrator's decision D262); step 8 expects it of Cargo.toml, the binary and the CHANGELOG.
release_version=0.11.0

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
    --filter SharedStorageLocalLoanTest
    --filter FamilyDiagnosticsTest
    --filter 'ToolSessionTest>>testShowsAFamilyAsATreeAndItsLocalGrantOnlyAsDiagnostics'
    --filter 'ToolSessionTest>>testOrdersTheAttemptsAsTheirFamiliesTree'
    --filter SharedCacheTest --filter WriteOnceTest --filter PackageManagerTest
    --filter CleanupCancellationTest --filter AuthorityReturnTest
)
# The aligned comparison's suite leaves out the tests whose allocation depends on time, so that the
# oracle repeats every collection and every count is compared with all of them (slice WS-H6.2:
# with them the oracle's runs and the counts' parted at collections 501 and 957 of about 1 150 on
# the release machine, where slices WS-R1P.1 and WS-R1P.2 compared up to the parting): two tests
# that time themselves by the wall clock less the collections' pauses (bestOf:large:small: and
# millisecondsWithoutPausesToRun:), and two classes that serve over sockets and drive the web
# tools' sessions in real time. Since slice WS-K26 also the test whose allocation depends on the
# run's own settings: InspectorPrimitivesTest's test of the collector's run-time settings (slice
# WS-E10.2) sets the copy threads and collects only where the run copies with threads, and sets
# the compaction to always and collects only where the run does not start under never — in the
# counts' runs, never in the oracle's (Copier, never) —, so with it every count parted from the
# oracle at that test's first collection, in both forms. Since 0.5.0's release gate also the class
# Mcp-Server.McpEndpointTest (slice WS-MC1a), whose helpers serve the endpoint slice by slice,
# parking a millisecond after an idle slice and looping on the monotonic clock: with it the
# oracle's two runs parted at collection 991 of 1 172 and agreed again after 1 104. Since slice
# WS-FC2b (0.6.0's gate on Windows, gc-aligned-suite at 127 copy threads, from collection 1159)
# also the class Mcp-Server.McpHttpTest, whose allocations depend on wall time:
# testALegacyCancelEndsItsExchangeWithoutAWord polls serveSlice with a 10 ms sleep (proved), and
# testALegacySessionAnswersTheEndpointsElicitationByAPost, placed there by the collection counts
# (not proved); without the class every run agreed over every collection on the release machine
# (the oracle, 1 and 15 threads, the region on and off). Since 0.8.1's gate also
# Kernel-Tests.RandomTest>>testNewDrawsFromTheSystemsEntropy (slice WS-L1a): Random new seeds from
# 8 bytes of the operating system's entropy, so what it allocates differs from run to run — with
# it the oracle's two runs parted at collection 1117 of 1 509 (8 words) in three of the four
# aligned suites; without it every run agreed over every collection, three times (the oracle, 1
# and 15 threads, the region on). For the same reason, since 0.10.0's rehearsal on Windows, the
# example Example55RuleWithAnEffect, which draws from the entropy on purpose. Since 0.11's rehearsal
# on a busy Mac the classes NetConnectTest, whose connections are ready at once or after a wait, and
# NetSecureTest, whose handshakes draw random keys: alone and with a collection every 300 steps they
# parted from themselves in some of 60 runs, and their neighbours in Web-Server in none.
# Since 2027-01-01 the class EvaluationWaitTest, whose evaluations wait at an error by the clock: with it
# the oracle's two runs parted at collection 2793 of 2941, without it they agreed over every one.
gc_aligned_excluded=(
    --exclude 'Kernel-Compiler-Tests.MethodCompilerTest>>testLongLiteralsCompileAsTheRustCompilerCompilesThemInLinearTime'
    --exclude 'Kernel-Compiler-Tests.ParserTest>>testLongLiteralsParseInTimeLinearInTheirLength'
    --exclude Web-Server.HttpServerTest --exclude Web-Tools.ToolSessionTest
    --exclude Web-Tools.EvaluationWaitTest
    --exclude Mcp-Server.McpEndpointTest --exclude Mcp-Server.McpHttpTest
    --exclude 'Kernel-Tests.InspectorPrimitivesTest>>testTheCollectorSettingsChangeAtRunTimeAndRefuseBeforeAnyChange'
    --exclude 'Kernel-Tests.RandomTest>>testNewDrawsFromTheSystemsEntropy'
    --exclude Examples-ProgrammingModel.Example55RuleWithAnEffect
    --exclude Web-Server.NetConnectTest --exclude Web-Server.NetSecureTest
)
# The oversubscription soak's seeds: the stage gates' N up to 100 (a rehearsal's N below it).
gc_soak_seeds=$(( seeds < 100 ? seeds : 100 ))
# Since slice WS-J5a's review: the stage-6 gate's fault-injection soak's selection, its
# fi_soak_filters verbatim (tools/tests keep the two equal), for step 1's stage6-soak-fi-jit-off.
jit_off_fi_soak_filters=(
    --filter Conformance-Exhaustion --filter ExportProjectionTest --filter ActorTest
    --filter Example29 --filter TransactionFailureTest --filter TaskScopeTest
    --filter ParallelCollectionTest --filter StructuredPlanTest --filter NestedTransactionTest
    --filter ChildFailureExportTest --filter FailedChildrenTest --filter TransactionalCollectionTest
    --filter ProjectionAtFurtherBoundariesTest
)

# The browser checks of step 4, every flag of tools/browser_check.py the gate runs, '' the default
# leg (ADR-021 D.9; the --cancel leg, cut by D37, question 6, for 0.1, since slice WS-E9.2; a
# flag browser_check.py does not offer is reported "not built yet" with a failure, as --inspect was
# until WS-E8.3 merged), the durable sessions' four legs of slice WS-E9.0 (the administrator's
# decision D42): a reload, a busy workspace, an evaluation cancelled from the Processes view, a
# takeover; since slice WS-E10.1 the browser's pane menus (--menus); and since slice WS-E10.2 the
# System reporter's leg (its GC buttons and its tunables, --system); and since slice WS-MV5 a file
# changed on disk and Load from disk… (--disk, ADR-035 K.8); and an evaluation that waits at its error
# (--wait, D243); and a page that outlives its server (--restart), and an agent beside the page with a
# read-only second server (--agent), which start servers of their own; a page that is opened at
# localhost (--localhost); and the questions before values of a variable go and about a variable's
# new name (--removing, --renaming; D274).
browser_flags=(
    '' --two-tabs --actor-cycle --regions --attempts --edit --inspect
    --reload --busy --cancel-evaluation --takeover
    --cancel --workers --menus --system --disk --wait
    --restart --agent --localhost --removing --renaming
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
summary_re='^[0-9]+ tests: |^leftover turns: |stage-[678] gate (passed|FAILED)|stage gate|soak gate|mode gate|level0_diff: (differential check|DISAGREEMENT|trace check)|spec_matrix: |docs_check: |all gates passed|version line|workspace version|CHANGELOG.md has|differences|^browser leg [^:]*: (passed|FAILED)|^browser checks: [0-9]+ (of|throw-away)|^baseline_check: (commit|machine|category [^:]*: (no row|the row)|categories: |checks: |(recorded|bench) check|bench data|bench: (the|could)|.* has no level-2 section|FAILED|the §34)|^quickstart(-check)?: (line [0-9]+: |FAILED|passed)|^(archive|sha256): |^package: |^gc_checks: |^jit-default: |^release-gate: jit-default: '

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

# record NUMBER NAME VERDICT SECONDS RSS: one summary line, printed and kept — in the summary's
# directory too, where the lanes' subshells leave theirs (slice WS-K22): a file per line, named by
# the step's place in J.1's order (STEP_ORDER) and the time it started (run_step's step_started_at,
# to the millisecond), so that the summary lists the steps in J.1's order, each number's in the
# order they started, whatever order the phases and lanes ran them in.
record() {
    local line
    line=$(printf '%-2s %-26s %-36s %6d s  %s' "$1" "$2" "$3" "$4" "$5")
    summary+=("$line")
    printf '    %s\n' "$line"
    if [[ -n ${summary_dir:-} ]]; then
        local rank=0 number
        for number in "${STEP_ORDER[@]}"; do
            [[ $number == "$1" ]] && break
            rank=$((rank + 1))
        done
        local at=${step_started_at:-$(( $(date +%s) - $4 ))}
        # LC_ALL=C: %f reads "$at" (a dot decimal) as a number under any locale; a locale whose
        # decimal separator is a comma, as Windows' German one, printed "invalid number" here.
        printf '%s\n' "$line" > "$summary_dir/$(LC_ALL=C printf '%02d-%016.3f' "$rank" "$at")-$2"
        if [[ $3 == FAILED* ]]; then
            : > "$summary_dir/FAILED"
        fi
    fi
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
    # In a lane beside the stage gates' runs, a step that runs cargo takes the memory token first
    # (slice WS-K22, R1; the stage gates' --memory-token).
    local token_held=
    if [[ -z $dry_run && -n ${memory_token:-} ]] && uses_token "$name"; then
        if ! take_token "$name" "$limit"; then
            record "$number" "$name" "FAILED (no memory token)" 0 ""
            failed=1
            return 0
        fi
    fi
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
    local started=$SECONDS status rss="" step_started_at
    step_started_at=$(perl -MTime::HiRes=time -e 'printf "%.3f", time')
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
    if [[ -n $token_held ]]; then release_token; fi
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
    echo "workspace version $workspace in Cargo.toml is the release version (ADR-021 G.2, D262)"
else
    echo "release-gate: the workspace version in Cargo.toml is $workspace, not the release version $expected (the round sets it, ADR-021 G.2, D262)" >&2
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
    echo "release-gate: CHANGELOG.md has no ## [$expected] heading (the round cuts the section, ADR-021 G.6; D262)" >&2
    exit 1
fi
'

# Step 3's check of the JIT's default (slice WS-J5a; ADR-036 F, D164 (2)), run under the limit as a
# shell of its own: a loop and a loop inside an attempt through manytalk run, each run's counts in a
# MANYTALK_JIT_STATS file in DIR — without an option, run's default on all cores (D269), and with
# --parallel (methods compiled, entries and entries into attempts' code above 0 where the JIT
# compiles, by rustc's host as scripts/check.sh decides, elsewhere 0), under the reference executor
# and with --jit off (0) —,
# each answering the loops' sums with exit status 0 and no notice that the JIT is off.
jit_default_sh='
release=$1; image=$2; dir=$3
host=$(rustc -vV 2> /dev/null | sed -n "s/^host: //p" | tr -d "\r")
case $host in
    aarch64-apple-darwin | x86_64-pc-windows-msvc | x86_64-unknown-linux-gnu) built=1 ;;
    *) built= ;;
esac
doit="| var s | s := 0. 1 to: 3000 do: [ :i | s := s + i ]. { s. Transaction atomic: [ | var t | t := 0. 1 to: 3000 do: [ :i | t := t + i ]. t ] }"
want="#(4501500 4501500)"
failed=0
count() { sed -n "s/.*[[:space:]]$1=\([0-9][0-9]*\).*/\1/p" "$2" | head -n 1; }
probe() {
    local name=$1 expect=$2
    shift 2
    local stats=$dir/jit-default-$name.stats err=$dir/jit-default-$name.err answer status
    rm -f "$stats"
    answer=$(MANYTALK_JIT_STATS="$stats" "$release" run --image "$image" "$@" --eval "$doit" 2> "$err")
    status=$?
    answer=$(printf "%s" "$answer" | tr -d "\r")
    local compiled entries attempts
    compiled=$(count compiled "$stats"); entries=$(count entries "$stats"); attempts=$(count attempt_entries "$stats")
    echo "jit-default: $name (run${*:+ $*}): exit $status, answer $answer, compiled=${compiled:-none} entries=${entries:-none} attempt_entries=${attempts:-none}"
    if [[ $status -ne 0 || $answer != "$want" ]]; then
        echo "release-gate: jit-default: $name did not answer $want with exit status 0" >&2; cat "$err" >&2; failed=1
    fi
    if grep -q "the JIT is off" "$err"; then
        echo "release-gate: jit-default: $name printed the notice that the JIT is off" >&2; cat "$err" >&2; failed=1
    fi
    if [[ $expect == compiled ]]; then
        if ! [[ ${compiled:-0} -gt 0 && ${entries:-0} -gt 0 && ${attempts:-0} -gt 0 ]]; then
            echo "release-gate: jit-default: $name ran no compiled code on $host, where the JIT compiles (ADR-036 F, D164 (2))" >&2; failed=1
        fi
    elif [[ ${compiled:-} != 0 || ${entries:-} != 0 ]]; then
        echo "release-gate: jit-default: $name counted compiled code, or no counts (B.8; --jit off)" >&2; failed=1
    fi
}
default=interpreted
if [[ -n $built ]]; then default=compiled; fi
probe plain "$default"
probe parallel "$default" --parallel
probe reference interpreted --reference
probe parallel-jit-off interpreted --parallel --jit off
if [[ $failed -eq 0 ]]; then
    echo "jit-default: the JIT is on by default for run and under the parallel executor${built:+ and compiles on $host}, off under the reference executor and with --jit off (ADR-036 F, D269)"
fi
exit $failed
'

# Step 1d's guard, run under the limit as a shell of its own: the counts could not be read.
gc_counts_sh='
echo "release-gate: tools/gc_checks.py counts gave no counts; step 1d cannot run (ADR-032 G.4)" >&2
python3 -B tools/gc_checks.py counts --explain
exit 1
'

# The steps in J.1's order, the summary's (record above); the phases below run them in another.
STEP_ORDER=(0 1 1b 1c 1d 2 3 4 5 6 7 8 9)

# The memory token (slice WS-K22, R1): one step at a time among those that run cargo beside the
# stage gates' runs — the stage gates' Rust rows, exit tests and model checks (their
# --memory-token), and step 1d's heap tests. On the release machine those take 16 to 71 GiB
# resident each (the 0.4.0 gate: the exit tests 61 to 64 GiB, the heap's tests 71 GiB), of which two
# do not fit in three quarters of its 128 GiB; on the owner's Windows machine D52's rule gives the
# exit tests 47 test threads of about 4 GB each, so one at a time there too. The lanes' other steps
# take under 1.5 GiB each. The token is a directory, made by its holder and removed after.
memory_token_dir=$out_abs/memory-token
uses_token() {
    case $1 in
        gc-heap-tests) return 0 ;;
        *) return 1 ;;
    esac
}
take_token() {
    local name=$1 limit=$2 since=$SECONDS
    until mkdir "$memory_token" 2> /dev/null; do
        if (( SECONDS - since > limit )); then
            return 1
        fi
        sleep 1
    done
    token_held=$memory_token
    if (( SECONDS - since > 0 )); then
        printf '    (%s waited %d s for the memory token)\n' "$name" $((SECONDS - since))
    fi
}
release_token() {
    rmdir "$token_held" 2> /dev/null || rm -rf "$token_held"
    token_held=
}

# The lanes (slice WS-K22): each a function run in a subshell of its own, side by side; in a dry
# run each runs here in turn, so that the listing names every step in the order the phases take.
lane_pids=()
start_lane() {
    if [[ -n $dry_run ]]; then
        "$1"
        return 0
    fi
    "$1" &
    lane_pids+=("$!")
}
wait_lanes() {
    local pid
    for pid in ${lane_pids[@]+"${lane_pids[@]}"}; do
        wait "$pid" || true
    done
    lane_pids=()
}
if [[ -z $dry_run ]]; then
    summary_dir=$out/summary
    rm -rf "$summary_dir" "$memory_token_dir"
    mkdir -p "$summary_dir"
fi

# Phase A, the short steps first, so that a gate that is going to fail on one of them says so
# within minutes (the review's R2; 0.3.0's step 4 failed 4 h 20 min into its gate): step 0's four
# builds side by side, each in a target directory of its own, then the image, the version, the
# statement, the baseline (with --with-benches its rerun waits for phase E's quiet machine), the
# fixpoint, the quickstart and the browser checks.

# 0. The third-party notice's list against the toolchain first (slice WS-K48; D154): step 9's
#    package refuses a binary of another toolchain than the list's, so the gate says so at once.
#    Then the release binaries and a fresh image. Every build of the gate has the flags of a release
#    build, check.sh's in step 7 too, which builds the target/release that step 9 packages.
. scripts/release-flags.sh
release_flags || exit 1
run_step 0 notices 120 python3 -B tools/third_party_notices.py check
build_release() {
    if [[ $(uname -s) == Linux ]]; then
        # Linked in an older system, as the archive's program is: the gate tests that one, which
        # cargo takes for its own in step 7 too.
        run_step 0 build-release 3600 scripts/linux-build.sh
    else
        run_step 0 build-release 3600 cargo build --release -p manytalk
    fi
}
build_fi() {
    run_step 0 build-fi 3600 cargo build --release --features fault-injection -p manytalk --target-dir target/fi
}
build_trace() {
    run_step 0 build-trace 3600 cargo build --release --features level0-trace -p manytalk --target-dir target/l0t
}
build_oracle() {
    run_step 0 build-oracle 3600 cargo build --release --features copier-oracle,gc-log -p manytalk \
        --target-dir target/oracle
}
# The verifying binary of step 1d's verifier runs (slice WS-FC4), check.sh's features and target
# directory, so that step 7 finds it built; with the debug assertions since slice WS-DV.
build_verify() {
    run_step 0 build-verify 3600 cargo build --release --features barrier-verify,heap-verify,frozen-verify \
        --config profile.release.debug-assertions=true -p manytalk --target-dir target/barrier-verify
}
if [[ -n $build ]]; then
    start_lane build_release
    start_lane build_fi
    start_lane build_trace
    start_lane build_oracle
    start_lane build_verify
    wait_lanes
fi
run_step 0 image 600 "$release" build corpus -o "$image"

# 8. The release's version: Cargo.toml's, the version line's, the CHANGELOG heading's (ADR-021 G.2,
#    G.6; D262).
run_step 8 version 60 bash -c "$version_sh" release-gate-version "$release" "$release_version"

# 3. The statement under both executors, each without the flag and with either form (ADR-022 A.3,
#    K.4; ADR-028 N.4); the matrix with the statement's check follows the stage gates' judging
#    (phase C), which writes the matrix in a run over 1000 seeds.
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
# Since slice WS-J5a (ADR-036 F): the statement under the interpreter beside the run above with the
# JIT (the default), and the check that the default ran.
run_step 3 statement-parallel-jit-off 600 "$release" test --image "$image" --parallel --jit off \
    --filter Conformance-Statement --coverage -o "$out_abs/statement-parallel-jit-off.json"
run_step 3 jit-default 120 bash -c "$jit_default_sh" release-gate-jit-default "$release" "$image" "$out_abs"

# 5. The baseline present and measured on this tree (its rerun with --with-benches in phase E).
if [[ -z $benches ]]; then
    run_step 5 baseline 120 python3 -B tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md
fi

# 2. The fixpoint over the whole corpus (WS-B6.3): 0 differences, about 20 s on 15 workers.
run_step 2 fixpoint 1800 "$release" verify corpus "$image" --fixpoint --parallel
# Since slice WS-J5a: the run above has the JIT (the default), this one the interpreter.
run_step 2 fixpoint-jit-off 1800 "$release" verify corpus "$image" --fixpoint --parallel --jit off

# 6. The clean-machine quickstart: README.md's block on a fresh clone at HEAD.
run_step 6 quickstart 1800 scripts/quickstart-check.sh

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

# Phase B, the runs side by side (the review's R1): five lanes — the stage-6, stage-7 and stage-8
# gates' runs (--part runs: every step that writes a results file or a log), each with its stage's
# steps in their order, step 1d and, since slice WS-J5a, step 1's soak of the interpreter —, every
# step that runs cargo holding the memory token. Each
# stage gate writes the same files and logs into its directory as when it runs whole; the stage-7
# and stage-8 gates' runs read nothing of stage 6's (their differential checks are the judges').

# 1. The conformance gate's runs: the stage-6 gate with the binaries built above (and the test
#    threads chosen above, where the machine's memory bounds them).
lane_stage6() {
    run_step 1 stage6-runs $((3600 + 24 * seeds)) scripts/stage6-gate.sh --seeds "$seeds" --out "$out_abs/stage6" \
        --no-build ${stage_threads[@]+"${stage_threads[@]}"} $gate_dry_run --part runs \
        --memory-token "$memory_token_dir"
}
# 1b. Restricted Level 0's runs (ADR-022 K.4): the stage-7 gate without its own stage-6 gate.
lane_stage7() {
    run_step 1b stage7-runs $((3600 + 32 * seeds)) scripts/stage7-gate.sh --seeds "$seeds" --out "$out_abs/stage7" \
        --no-build --skip-stage6 --stage6-out "$out_abs/stage6" ${stage_threads[@]+"${stage_threads[@]}"} \
        $gate_dry_run --part runs --memory-token "$memory_token_dir"
}
# 1c. Broader Level 0's runs (ADR-028 N.4): the stage-8 gate without its own stage-7 gate.
lane_stage8() {
    run_step 1c stage8-runs $((3600 + 32 * seeds)) scripts/stage8-gate.sh --seeds "$seeds" --out "$out_abs/stage8" \
        --no-build --skip-stage7 --stage7-out "$out_abs/stage7" --stage6-out "$out_abs/stage6" \
        ${stage_threads[@]+"${stage_threads[@]}"} $gate_dry_run --part runs --memory-token "$memory_token_dir"
}
# 1d. The collector's correctness checks (ADR-032 G.4; slice WS-H6.2) at the machine's counts, each
#     part under a limit of its own: 13 minutes on the release machine and 25 on the owner's Windows
#     machine in the slice's rehearsals, about 44 minutes on the release machine at 0.5.0's gate
#     with the compaction's parts (its 24 parts, 2 636 s); since slice WS-FC4 with the frozen
#     region's (H.3). Should the counts not be read, the step fails with tools/gc_checks.py's
#     own answer.
lane_gc() {
    local memory_token=$memory_token_dir
    gc_out=$out_abs/gc
    if [[ ${#gc_count_list[@]} -eq 0 ]]; then
        run_step 1d gc-counts 60 bash -c "$gc_counts_sh" release-gate-gc-counts
        return 0
    fi
    # cargo test -p mt-heap at every count (MT_COPY_COUNTS), on the stage gates' test threads, the
    # run chain's tests left out: they run alone after the lanes (gc-heap-run-chain).
    run_step 1d gc-heap-tests 1800 python3 -B tools/gc_checks.py heap-tests --counts "$gc_counts" \
        --run-chain skip ${stage_threads[@]+"${stage_threads[@]}"}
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
    # Since slice WS-FC4 (ADR-033 G.8, H.3) every aligned comparison and determinism test below
    # runs with the frozen code region formed (`on`, the default that ships, D136) and beside it
    # without (`off`, its step named -off), the setting stated on every run, the oracle's too.
    local frozen tail
    # The aligned comparison against the oracle, Copier in the oracle build (A.2).
    for frozen in on off; do
        tail=${frozen/#on/}; tail=${tail:+-$tail}
        run_step 1d "gc-aligned-suite$tail" 1800 python3 -B tools/gc_checks.py aligned --manytalk "$oracle_release" \
            --image "$image" --out "$gc_out/aligned$tail" --counts "$gc_counts" --program suite \
            --gc-frozen-code "$frozen" "${gc_aligned_excluded[@]}"
        run_step 1d "gc-aligned-fixpoint$tail" 1800 python3 -B tools/gc_checks.py aligned \
            --manytalk "$oracle_release" --image "$image" --out "$gc_out/aligned$tail" --counts "$gc_counts" \
            --program fixpoint --gc-frozen-code "$frozen"
    done
    # C.3's determinism test under the heap rule and under a fixed heap (its size the image's and
    # 3 MiB, `gc_fixed_heap`).
    local gc_fixed
    gc_fixed=$(gc_fixed_heap)
    for frozen in on off; do
        tail=${frozen/#on/}; tail=${tail:+-$tail}
        run_step 1d "gc-determinism-rule$tail" 1800 python3 -B tools/gc_checks.py determinism \
            --manytalk "$oracle_release" --image "$image" --out "$gc_out/determinism-rule$tail" \
            --threads "$gc_cores_less_one" --seeds 1..300 --stress 1000 --gc-frozen-code "$frozen" \
            -- "${gc_interleaving_filters[@]}"
        run_step 1d "gc-determinism-fixed$tail" 1800 python3 -B tools/gc_checks.py determinism \
            --manytalk "$oracle_release" --image "$image" --out "$gc_out/determinism-fixed$tail" \
            --threads "$gc_cores_less_one" --seeds 1..300 --heap-fixed "$gc_fixed" \
            --gc-frozen-code "$frozen" -- "${gc_interleaving_filters[@]}"
    done
    # ADR-034 E.4 (slice WS-RC1): the sliding compaction's checks, every collection compacting
    # (--gc-compact always): GC stress under both executors, the aligned comparison against the
    # oracle's copy, and C.3's determinism under the rule and a fixed heap — each seed also copied
    # at one thread, the same collection points (A.8) — and under both Level 0 forms.
    run_step 1d gc-stress-reference-compact 1200 env MANYTALK_GC_STRESS=2000 MANYTALK_GC_EAGER=1 "$release" \
        test --image "$image" --gc-threads "$gc_cores_less_one" --gc-compact always
    run_step 1d gc-stress-parallel-compact 1200 env MANYTALK_GC_STRESS=2000 MANYTALK_GC_EAGER=1 "$release" \
        test --image "$image" --parallel --gc-threads "$gc_cores_less_one" --gc-compact always
    for frozen in on off; do
        tail=${frozen/#on/}; tail=${tail:+-$tail}
        run_step 1d "gc-aligned-suite-compact$tail" 1800 python3 -B tools/gc_checks.py aligned \
            --manytalk "$oracle_release" --image "$image" --out "$gc_out/aligned-compact$tail" --counts "$gc_counts" \
            --program suite --gc-compact always --gc-frozen-code "$frozen" "${gc_aligned_excluded[@]}"
        run_step 1d "gc-aligned-fixpoint-compact$tail" 1800 python3 -B tools/gc_checks.py aligned \
            --manytalk "$oracle_release" --image "$image" --out "$gc_out/aligned-compact$tail" --counts "$gc_counts" \
            --program fixpoint --gc-compact always --gc-frozen-code "$frozen"
    done
    for frozen in on off; do
        tail=${frozen/#on/}; tail=${tail:+-$tail}
        run_step 1d "gc-determinism-rule-compact$tail" 1800 python3 -B tools/gc_checks.py determinism \
            --manytalk "$oracle_release" --image "$image" --out "$gc_out/determinism-rule-compact$tail" \
            --threads "$gc_cores_less_one" --seeds 1..300 --stress 1000 --gc-compact always \
            --gc-frozen-code "$frozen" -- "${gc_interleaving_filters[@]}"
        run_step 1d "gc-determinism-fixed-compact$tail" 1800 python3 -B tools/gc_checks.py determinism \
            --manytalk "$oracle_release" --image "$image" --out "$gc_out/determinism-fixed-compact$tail" \
            --threads "$gc_cores_less_one" --seeds 1..300 --heap-fixed "$gc_fixed" \
            --gc-compact always \
            --gc-frozen-code "$frozen" -- "${gc_interleaving_filters[@]}"
        for form in restricted broad; do
            run_step 1d "gc-determinism-$form-compact$tail" 1800 python3 -B tools/gc_checks.py determinism \
                --manytalk "$oracle_release" --image "$image" --out "$gc_out/determinism-$form-compact$tail" \
                --threads "$gc_cores_less_one" --seeds 1..300 --stress 1000 --gc-compact always --level0 "$form" \
                --gc-frozen-code "$frozen" -- --filter Conformance-LevelZero
        done
    done
    # ADR-033 G.8, H.3 (slice WS-FC4): check.sh's verifier runs at the machine's counts — the
    # verifying binary (barrier-verify, heap-verify, frozen-verify) over the image suite under GC
    # stress with the frozen region formed, under the reference executor, at the cores less one
    # workers and under --gc-compact always there, and the last once without the region.
    run_step 1d gc-verify-reference 1200 env MANYTALK_GC_STRESS=10000 MANYTALK_GC_EAGER=1 "$verify_release" test \
        --image "$image" --gc-threads "$gc_cores_less_one" --gc-frozen-code on
    run_step 1d gc-verify-workers 1200 env MANYTALK_GC_STRESS=10000 MANYTALK_GC_EAGER=1 "$verify_release" test \
        --image "$image" --workers "$gc_cores_less_one" --gc-threads "$gc_cores_less_one" --gc-frozen-code on
    for frozen in on off; do
        tail=${frozen/#on/}; tail=${tail:+-$tail}
        run_step 1d "gc-verify-compact$tail" 1200 env MANYTALK_GC_STRESS=10000 MANYTALK_GC_EAGER=1 \
            "$verify_release" test --image "$image" --workers "$gc_cores_less_one" --gc-threads "$gc_cores_less_one" \
            --gc-compact always --gc-frozen-code "$frozen"
    done
    # The oversubscription soak: more copy threads than the machine has logical processors. Its limit
    # is a minute a seed since 0.10.0's rehearsal on Windows: at 256 copy threads the selection's
    # 1 902 tests (1 175 in 0.9.3) passed the 3 000 s of before with a fifth of them still to run.
    run_step 1d gc-oversubscribed $((1800 + 60 * gc_soak_seeds)) env MANYTALK_GC_STRESS=2000 MANYTALK_GC_EAGER=1 \
        "$release" test --image "$image" --parallel --gc-threads "$gc_oversubscribed" --seeds "1..$gc_soak_seeds" \
        --test-budget 100 "${gc_soak_filters[@]}"
}
# 1. Since slice WS-J5a (ADR-036 F, D164 (2)): the stage-6 soak's selection under the interpreter,
#    the stage-6 gate's own soak running with the JIT (the default), over seeds 1..min(N, 100) at
#    the soak's budget (the selection is step 1d's gc_soak_filters, the stage-6 gate's verbatim);
#    since the slice's review then the fault-injection soak's selection in the fault-injection
#    build under the interpreter over the same seeds at its limit, the stage-6 gate's soak-fi
#    running with the JIT, so that fault injection under the parallel interpreter runs somewhere
#    (check.sh builds no fault-injection binary).
lane_jit_off() {
    run_step 1 stage6-soak-jit-off $((1800 + 12 * gc_soak_seeds)) "$release" test --image "$image" --parallel \
        --jit off --seeds "1..$gc_soak_seeds" --test-budget 100 "${gc_soak_filters[@]}" \
        --coverage -o "$out_abs/stage6-soak-jit-off.json"
    run_step 1 stage6-soak-fi-jit-off $((1800 + 3 * gc_soak_seeds)) "$fi_release" test --image "$image" --parallel \
        --jit off --seeds "1..$gc_soak_seeds" "${jit_off_fi_soak_filters[@]}" \
        --coverage -o "$out_abs/stage6-soak-fi-jit-off.json"
}
start_lane lane_stage6
start_lane lane_stage7
start_lane lane_stage8
start_lane lane_gc
start_lane lane_jit_off
wait_lanes

# Step 1d's run-chain tests of the shadows, at every count, alone: each holds a slide that had its
# threads side by side to n / T + k + 64 and fails when no slide in 10 s ran within it (slice
# WS-K84's reviews), so they run with nothing beside them, as check.sh runs the heap's library in
# its quiet tail.
if [[ ${#gc_count_list[@]} -gt 0 ]]; then
    run_step 1d gc-heap-run-chain 600 python3 -B tools/gc_checks.py heap-tests --counts "$gc_counts" \
        --run-chain only
fi

# Phase C, the judging in order: each stage gate's differential check, stage plans, matrix checks
# and ingestion over its runs' files (--part judge), the stage-6 gate first — which writes the
# matrix in a run over 1000 seeds whose runs all passed —, then the stage-7 and the stage-8 gate,
# as when they ran one after another; then the matrix with the statement's check (step 3).
run_step 1 stage6-judge 600 scripts/stage6-gate.sh --seeds "$seeds" --out "$out_abs/stage6" \
    --no-build ${stage_threads[@]+"${stage_threads[@]}"} $gate_dry_run --part judge
run_step 1b stage7-judge 600 scripts/stage7-gate.sh --seeds "$seeds" --out "$out_abs/stage7" \
    --no-build --skip-stage6 --stage6-out "$out_abs/stage6" ${stage_threads[@]+"${stage_threads[@]}"} \
    $gate_dry_run --part judge
run_step 1c stage8-judge 600 scripts/stage8-gate.sh --seeds "$seeds" --out "$out_abs/stage8" \
    --no-build --skip-stage7 --stage7-out "$out_abs/stage7" --stage6-out "$out_abs/stage6" \
    ${stage_threads[@]+"${stage_threads[@]}"} $gate_dry_run --part judge
run_step 3 statement-matrix 600 python3 tools/spec_matrix.py --check

# Phase D: every gate of a slice, after the matrix (its tools' tests read it), alone (its test
# binaries take what memory the lanes leave), then the archive of step 0's binary and its smoke
# test (WS-H1.1: the smoke test is the script's), whose documents a run over 1000 seeds has just
# brought up to date.
run_step 7 check 3600 scripts/check.sh
run_step 9 package 1800 scripts/package.sh --out "$out_abs/package" --no-build

# Phase E: with --with-benches, the baseline's rerun of the regression rows, alone on a quiet
# machine under the measuring lock.
if [[ -n $benches ]]; then
    run_step 5 baseline 3600 python3 -B tools/baseline_check.py crates/mt-conformance/benches/RESULTS.md --with-benches
fi

if [[ -n $dry_run ]]; then
    printf '\nrelease-gate: dry run over %s seed(s), %d steps listed, nothing run (output would go to %s)\n' \
        "$seeds" "$listed" "$out"
    exit 0
fi
# The summary in J.1's order, from the lines the steps left (the lanes' among them).
if [[ -f $summary_dir/FAILED ]]; then
    failed=1
fi
printf '\nrelease gate over %s seed(s), results and logs in %s:\n' "$seeds" "$out"
for line_file in "$summary_dir"/[0-9]*; do
    [[ -f $line_file ]] && printf '  %s\n' "$(cat "$line_file")"
done
# The toolchain the steps built with (ADR-024 C.2, item 7, D.2: the Windows machine pins the Mac's)
# and the stage gates' test threads.
printf '  toolchain: %s; test threads of the Rust rows and the exit tests: %s\n' \
    "$(rustc --version 2> /dev/null || echo 'rustc --version failed')" "$threads_shown"
if [[ $failed -ne 0 ]]; then
    echo "release gate FAILED"
    exit 1
fi
own_tmp_end 0
echo "release gate passed"
