**Machine and runs.** The M4 Max above, macOS 27 (Darwin 27.0.0), rustc 1.99.1, the `bench`
profile; 2026-10-24 from 18:16 to 21:18 on the M7.0 base (the commits c61b78f, 07033a2 and 861a476
of this branch, the benches' own changes between them; the runtime and corpus 4ff745d's
throughout), and from AFTER-A11-TIMES after main moved. The owner's monitors (`macmon`,
`powermetrics`, iStat Menus) and macOS's daemons ran throughout. Each group's quiet reading (taken
after the lock was held) and the bench's own readings before and after each section; **bold** marks
5 % or more:

| start | group | quiet reading | sections: CPU before / after, % | tables from it |
|---|---|---:|---|---|
| 18:16 | `tm_costs` | 3.3 | `ordinary` 4.0 / 4.0, `transactional` 4.0 / 3.3, `readers` **8.5** / 4.2, `false-sharing` 3.5 / 3.5, `fixtures` 4.1 / 4.0 | all but `readers` |
| 18:17 | `commit_clock` | 4.0 | cells in blocks 3.9 / 4.2, cells per attempt 4.0 / 3.5, stripes 4.0 / 4.1 | all |
| 18:19 | `tx_costs` with the fault-injection build and e4b4bfb | 3.6 | `rollback` 3.8 / 4.0, `detection` 3.6 / **8.9**, `failures` **14.5** / 3.4, `retry` 3.2 / 3.2, `plain` **5.6** / 3.1 | `rollback`, `retry` |
| 18:23 | `family_costs --runs 5 --only layers,members,reads,parks` | 3.7 | 3.8 / 3.3, 3.3 / 4.1, 4.1 / 3.5, `parks` **5.7** / 3.9 | `layers`, `members`, `reads` |
| 18:36 | `family_costs --runs 5 --only recovery,acceptor,witness,heap` | 4.4 | `recovery` **6.0** / 3.8, `acceptor` 3.0 / 3.4, `witness` **5.0** / 3.4, `heap` 3.2 / 3.3 | `acceptor`, `heap` |
| 18:38 | `family_costs --runs 3 --only scaling` | 4.2 | 4.2 / 4.2 | `scaling` |
| 18:43 | `family_costs --runs 5 --only conflict` | 4.6 | 3.8 / 3.5 | `conflict` |
| 18:44 | `sched_costs --runs 5 --only futures` | 3.9 | `futures-demo` **5.0** / 3.3, `futures-loops` 3.5 / 4.5 | `futures-loops` |
| 18:46 | `sched_costs --runs 5 --only contexts,publication` | 4.9 | `contexts` **10.2** / 4.5, `publication` 4.7 / 4.3 | `publication` |
| 18:48 | `gc_costs --runs 5 --only heap,roots,rate` | 4.5 | — | none: the 1 GB graph of 80-byte objects passed `run`'s step budget on one worker (16-slot objects since) |
| 19:00 | `tm_costs --only readers` | 4.1 | **6.0** / 3.3 | — |
| 19:00 | `tm_costs --runs 5 --only ordinary,transactional` over eight environment sizes | 4.4 | 4 of 16 sections quiet, the rest 5.0–11.7 (another agent's tests from 19:02) | agreement |
| 19:04 | `tx_costs --runs 3 --only detection,failures,plain` over eight sizes | 4.2 | `rollback` 6 of 8 quiet, `detection` 8 of 8, `failures` 4 of 8, `plain` 7 of 8 | `detection`, `plain`, `rollback`'s and `failures`' sizes' check |
| 19:22 | `family_costs --runs 5 --only recovery,witness` | 3.5 | 2.9 / 3.4, 3.4 / 3.5 | `recovery`, `witness` |
| 19:24 | `family_costs --only scaling --workers 1` over eight sizes | 4.1 | 6 of 8 quiet | the sizes' check |
| 19:34 | `sched_costs --runs 5 --only futures-demo` | 3.0 | **6.4** / 3.5 | agreement |
| 19:36 | `sched_costs --runs 5 --only contexts` | 3.3 | **5.5** / 3.5 | agreement |
| 19:37 | `gc_costs --runs 5 --only heap,roots,rate` | 4.5 | `heap` **10.6** / 3.8, `roots` 3.4 / 3.2, `rate` 3.1 / 4.4 | `roots`, `rate` |
| 19:46 | `tm_costs --only ordinary,readers` | 3.0 | **5.0** / 3.2, 3.6 / 3.2 | `readers` |
| 19:46 | `sched_costs --runs 5 --only futures-demo --image …` | 4.8 | 4.4 / 3.3 | `futures-demo` |
| 19:49 | `sched_costs --runs 5 --only contexts --image …` | 4.2 | 3.2 / 3.1 | agreement (before the plans alone) |
| 19:49 | `gc_costs --runs 5 --only heap --image …` | 3.3 | 4.5 / **5.3** | agreement |
| 19:52 | `tx_costs --only plain`, this binary over its image and C8.0's | 4.7 | **8.7** / 4.1 | agreement |
| 20:18 | `sched_costs --runs 5 --only contexts --image …`, the plans alone added | 4.2 | 4.9 / **5.6** | agreement (a debug test of another agent started in its last seconds) |
| 20:47 | `gc_costs --runs 5 --only heap --image …` | 3.9 | **8.4** / 3.6 | agreement |
| 20:49 | `tx_costs --only plain`, the cross-check | 3.5 | 3.4 / 4.6 | the cross-check |
| 20:55 | `sched_costs --runs 5 --only contexts --image …` | 4.5 | **5.4** / 4.0 | agreement |
| 21:05 | `tx_costs --only failures --image …` with the fault-injection build | 4.7 | `rollback` **5.3** / 3.6, `failures` 4.3 / 3.4 | `failures` |
| 21:06 | `sched_costs --runs 5 --only contexts --image …` | 4.5 | 3.0 / **25.6** | agreement |
| 21:12 | `tm_costs --runs 5 --only ordinary,transactional` over eight sizes, again | 4.6 | 8 of 16 sections quiet | agreement |
| 21:17 | `sched_costs --runs 5 --only contexts --image …`, the plans alone included | 4.2 | 3.8 / 4.0 | `contexts` |
| 22:02 | `gc_costs --runs 5 --only heap`, on 1c7dbcf (B6.3 merged) | 4.8 | 3.2 / 3.7 | `heap` |
AFTER-A11-ROWS
