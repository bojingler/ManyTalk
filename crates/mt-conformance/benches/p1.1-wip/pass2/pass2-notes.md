# Pass 2 notes (2026-10-26, macOS 27.2 after the restart; branch merged with main 449d84c as 299dfb1, 1919179 as e319680)

## build 22:39 (NOQUIET): merged tree release + benches; 4ff745d rebuilt in scratch (src-4ff745d, base-4ff745d/manytalk + image)
## verify-a11 22:41-22:53 (NOQUIET) on 299dfb1: check.sh 0; 1524 tests 1480 passed 44 skipped both executors; fi 1524 passed 0 skipped both; image 541 classes 5953 methods layout 8
## smoke2 22:54-22:59 (NOQUIET): gc heap counters + serial + sched horizon --quick work. Serial at quick size: 0 collections.
## horizon 23:14:07-23:35:15, quiet 4.93 (after lock) / 2.33+2.6 in log header; section 4.5 / 3.5 (unmarked), 1217.8 s
- G.5 compute-only 10us: 0 tags (1 w 1166 ms, 15 w 110 ms)
- G.5 allocating (Array with: acc) first: 100000 issued/op; retired 99840 (1 w) / 99979 (15 w); 1 w 1308 ms 76 452.6 tags/s 15.6 h; 15 w 158 ms 632 911.4 tags/s 1.9 h
- futures demo 10us: 0 tags (1 w 1495 ms; 15 w 539 ms)
- soak composition: 37 filters, 108 classes; class 97 deadlocked in its 2nd/3rd pass (all workers idle in wait_for_runnable, deadlock_report polled; 15 min; killed by pid 46026 at 23:34) -> not counted; 875 tests per pass, 97.3 not succeeding/pass; 8350.3 issued, 6382.3 retired per pass; the passes took 60.1 s (3 passes) -> 416.9 tags/s (2862 h) -- BUT smoke's one pass took 1.5 s total -> later passes slow (state left by pass 1?). Use the soak's own s/seed as the denominator.
- remaining 4294967286
- class 97 = TaskSchedulingTest (Kernel-Tests, 9 tests). Diagnostic (ts97.sh, 23:58): pass 1 all 9 succeed; pass 2's first test (testAGrandchildInheritsAChangedPriority) spins; the test alone twice in one image hangs too: `Checkpoint await: #inheritingParentGo` returns at once in run 2 (the name was arrived at in run 1; "parks until the name has been arrived at by anyone since the script was installed (or the trace cleared)"), so `waitUntilWaiting: 'inheritingParent'` yields forever. `manytalk test` clears the trace before every test (crates/manytalk/src/test.rs: session.sched.clear_trace()) and has a per-test timeout; the composition does neither -> composition artefact, not a runtime fault. Likely also why 3 passes took 60 s against 1.5 s for one.

## Interim, 2026-10-27 00:12: no quiet window since 23:35
gc2 waited 37 min (23:35-00:12) for a reading below 5 %; pass2.sh stopped by pid (no lock held) for the interim report.
- background floor without agents (22:42-23:13, logs/busy.log): ~7-9 % total — WindowServer ~20-36 % of a core, kernel_task ~12-13 %, avconferenced ~8-12 % + coreaudiod ~8 % + VTDecoderXPCServer 2-4 % (an audio/video session; gone from the top list by ~23:50), the Claude CLI (pid 2559) 8-11 %, Little Snitch Agent ~6.5 %, Terminal ~4 %, Activity Monitor + sysmond ~3.5 %, iStat Menus ~2 %, powermetrics ~1.5 %; searchpartyd 17.7 % once (22:58). One quiet window: 23:13-23:35 (the horizon, 4.93 % after the lock; the bench's 4.5 / 3.5).
- since ~23:45: mediaanalysisd (pid 729) 230-350 % of a core (2 h of CPU since the restart), plus round 2's runs: C8.2's debug `manytalk test --parallel --timeout 120` (800 %) and `manytalk test` (100 %) over scratchpad/c8.2 images, another release `manytalk test --parallel` (110 %), a `manytalk serve` from worktree agent-ab30a982d0adcfaa4 (22 %), a `statement-*` test binary (32 %): total 50-96 %.
