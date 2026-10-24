### The categories at a glance

One line per category of E.1 (§34.4's nine); the parts below have the tables, their conditions and
the comparisons.

| §34.4 category | program | this pass | last recorded |
|---|---|---|---|
| explicit scheduling overhead | ADR-011's futures demo; G.5's program outside a transaction; round trips (`sched_costs`, `family_costs`) | a future 4.1 µs on one worker; 10 µs futures 1.93× on 15 workers; G.5's 10 µs bodies **10.17×** on 15, 0.61 µs an invocation; a request 3.8 µs, a scope of one fork 6.1 µs | 4.04 µs, 2.02× (A7.3); 10.23×, 0.89 µs (WS-F4.3) |
| context establishment | `sched_costs --only contexts` | `childCreate` 1.7 µs, a future 1.95; `futureUnder: #(a)` 28 µs, of it the plan 22; a fork under a read-only borrow 49 µs, of it the plan 36 | new |
| ownership checks | `tx_costs`' `Plain` loop; the owned loop; the barrier's miss rate | `Plain` +9.4 % against e4b4bfb, the image's (+8.4 % for the same binary over C8.0's corpus); an owned read 306 ns a loop iteration; the miss rate P1.2's (`barrier-stats`) | +0.8 % (78b3f1b); 311 ns |
| transaction tracking | `tx_costs`, `tm_costs` | an owned write in an attempt +12 ns, an empty transaction 0.98 µs; a transactional read +1.7–3.4 ns (14.8 ns a binding, 15.0 a stripe); a `var` class variable's read in an attempt +18.5 ns | +10.3 ns, 1.00 µs; 13.2, 11.7 ns; +10.0 ns (78b3f1b) |
| speculative bookkeeping | `family_costs` | a layer 0.93 µs over the block; a member 1.50 µs (window 16, one worker); an establishment 11.7 ns and 7.9 per read-set entry; a relabel 28–40 ns | 0.91, 1.53 µs; 11.9 and 7.5 ns; 29–45 ns (WS-F4.3) |
| conflict recovery | `tx_costs`' retry, `commit_clock`, `family_costs` | a retry 0.12 µs + 3.1 ns per undo entry; 0.357 aborts and extensions per commit on 1 024 locations at 15 workers; a re-execution 13.6 µs | unchanged (78b3f1b, WS-F4.3) |
| fallback progress | — | not applicable: Level 0 disabled (A.2) | — |
| result and failure publication | `tx_costs`' failures; `sched_costs --only publication` | a failure across a transaction's boundary 15.7 µs; a future's result 2.35 µs a round trip, its typed failure 7.95 µs more, a transfer claim 15 µs more | 13.6 µs (78b3f1b); new |
| garbage collection | `gc_costs` | 0.35 ms of pause per MB live (1 GB: 352 ms), +2–3 % from 1 to 15 workers; 10 000 live obligations 0.04–2.6 ms; peak-following roots ≤ 1.7 µs; collections per MB allocated 0.023–0.064; SERIAL-GLANCE | new |
