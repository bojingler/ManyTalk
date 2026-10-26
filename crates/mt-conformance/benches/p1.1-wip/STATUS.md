# Slice P1.1, pass 2 interim (2026-10-27 00:15: no quiet window since 23:35)

TEMPORARY DIRECTORY: remove `crates/mt-conformance/benches/p1.1-wip/` before the final commit.

Branch `worktree-agent-a6f1cf3521c270865`: main 449d84c (WS-A11.1) merged as 299dfb1, main 1919179
(test-only shared_cells fix) as e319680. The machine restarted on macOS 27.2 (pass 1 ran on 27.0).

**Done in pass 2** (`pass2/pass2-notes.md`, `pass2/logs/`):

- builds (22:39): the merged tree's release binary and benches; 4ff745d's binary and image rebuilt in
  the scratch's `base-4ff745d/` (`pass2/scripts/build_base.sh`).
- verification on 299dfb1 (22:41–22:53): `scripts/check.sh` green; 1524 tests, 1480 passed, 44
  skipped under both executors; the fault-injection build 1524 passed under both; image 541 classes,
  5 953 methods, layout 8.
- smoke runs of the A11.1-dependent sections (gc_costs heap counters and serial, sched_costs horizon).
- **horizon** (23:14–23:35, quiet 4.93 % after the lock; the bench's section 4.5 / 3.5): see the
  notes; the soak composition's class 97 (`TaskSchedulingTest`) spins in its second pass (the
  checkpoint trace is not cleared between tests, as `manytalk test` does) — stopped, not counted.
- ADR-021's departure 8 completed (HORIZON-DEPARTURE filled); RESULTS.md's "The tree" names the merges.

**Remaining** (each group under the lock from a quiet reading; `pass2/scripts/pass2.sh LABEL ...`
after copying `pass2/scripts/*` and `scripts/*` to the scratch directory
`/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1/`;
`pass2/scripts/measure.sh` waits for quiet before it takes the lock and reads again after):

1. `gc2 checks checks-base plain-merged parks soak-time browser` (in that order; `horizon` is done).
2. Fill the placeholders: `RESULTS.md` (AFTER-A11-TIMES, AFTER-A11-ROWS, HEAP-COUNTERS,
   SERIAL-GLANCE, the horizon's section; the checks table gains a column for pass 2 without the word
   "measured" in its header — D7.2's contract), ADR-021's notes (MERGE-COMMIT, HORIZON-SUMMARY,
   VERIFICATION; the D7 bullet names D7.2's contract), `CHANGELOG.md` (HORIZON-CHANGELOG),
   `docs/roadmap.md` (HORIZON-ROADMAP).
3. `scripts/check.sh` on the final tree (NOQUIET under the lock), remove this directory, commit.

D7.2's contract for the section (relayed 2026-10-26): the last level-2 heading containing "§34.4
baseline"; its commit from a `**Commit:**` line or the heading's parentheses (4ff745d); the
"§34.4 category" table with the nine categories, none empty or PENDING/TODO/TBD, fallback "not
applicable"; the "check" table with a "measured" column, the rows "10 µs bodies outside a
transaction", "100 µs bodies inside one transaction", "10 µs bodies inside one transaction".
