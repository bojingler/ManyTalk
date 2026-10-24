# Slice P1.1 at the pause (2026-10-25 00:10, the owner's machine restart)

TEMPORARY DIRECTORY: remove `crates/mt-conformance/benches/p1.1-wip/` before the final commit.

Branch `worktree-agent-a6f1cf3521c270865`; main moved to 133e599 (WS-B6.3), merged into the branch as
1c7dbcf; WS-A11.1 not merged into main yet (its branch committed "Slice A11.1 … verified on main
133e599" at 23:57).

**Done, in `RESULTS.md`** (section "The §34.4 baseline, pass 1 (M7.0 base 4ff745d)"): every category's
tables on 4ff745d (pass 1, 18:16–21:18, the branch's commits c61b78f to 170614e), the repeats of the
marked sections and the eight-environment-size checks of the moved rows; `gc_costs`' heap section
quiet on 1c7dbcf (22:02). Verified twice: `scripts/check.sh` green; suites 1484 / 1439 / 45 skipped on
4ff745d and 1499 / 1454 / 45 on 1c7dbcf under both executors; the fault-injection build one skip
(ObjectBranchesTest's A11.1 leg) on both trees. Documents drafted in the files: `CHANGELOG.md`,
`docs/roadmap.md`, ADR-021's "Implementation notes of slice P1.1" (placeholders below).

**Remaining, after WS-A11.1 merges into main**:

1. Merge main into the branch.
2. `scripts/pass2.sh` (copy `scripts/` back to the scratch directory
   `/private/tmp/claude-501/-Users-thiloschmid-dev-ManyTalk/bc4f7451-79c4-4904-b4ba-6bcd21c81139/scratchpad/p1.1/`
   first): `build` (NOQUIET), `gc2` (`gc_costs` with `RuntimeDiagnostics collections`: the heap's
   counters, `rate`'s pauses' share, `serial`), `horizon` (`sched_costs --only horizon`, the soak's
   composition), `parks` (`family_costs`, 10 000 members since A11.1), `checks` (`--only scaling
   --workers 15`), `plain-merged` (against the 4ff745d binary and image kept in the scratch's
   `base-4ff745d/`; if the restart wiped it, rebuild 4ff745d's release binary and image in scratch),
   `soak-time` (`soak_time.sh 100`), `browser` (`browser_session.sh 10`: port 8799,
   `MT_DEVTOOLS_PORT=9345`, the server stopped by its pid).
3. Fill the placeholders: `RESULTS.md` (AFTER-A11-TIMES, AFTER-A11-ROWS, HEAP-COUNTERS,
   SERIAL-GLANCE, the horizon's section), ADR-021's notes (MERGE-COMMIT, HORIZON-DEPARTURE,
   HORIZON-SUMMARY, VERIFICATION), `CHANGELOG.md` (HORIZON-CHANGELOG), `docs/roadmap.md`
   (HORIZON-ROADMAP).
4. Re-verify (`check.sh`, both suites, the fault-injection build), remove this directory, commit.

`notes.md` has every measurement with its time, readings and comparison; `logs/` the raw outputs
(`measure.log` the lock's log); `drafts/` the section's parts and `scripts/assemble.py`, which
rebuilds `drafts/full-section.md` from them; the binaries `tx_costs` compares with (the
fault-injection build, e4b4bfb's, C8.0's corpus image) are rebuilt by RESULTS.md's "Commands".
