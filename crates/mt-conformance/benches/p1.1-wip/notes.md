# P1.1 working notes (scratch, not committed)

## tm (18:16:29–18:17:46, quiet 3.3 %; readers section marked 8.5 % before → repeat `--only readers`)

ordinary vs 78b3f1b (13:21 repeat): within noise (loop 2.14→2.27, binding 9.75/9.24→8.89/9.47,
cell 19.24/26.70→19.23/25.33, stripe 8.91/9.19→9.36/9.16).

transactional vs 78b3f1b: reads with read-set entry (64/attempt) cell 23.11→24.78, binding 13.20→14.98,
stripe 11.68→15.03 (+29 %); re-read cell 22.56→24.68, binding 9.62→11.70 (+22 %), stripe 9.36→12.23
(+31 %); per further written location cell 16.62→18.78 (+13 %), binding 12.52→13.50, stripe 10.35→11.07;
extension at 64: cell 308.9→265.5, binding 242.0→273.4. Others within noise.
=> the read path gained ~2–3 ns: M6 (WS-T4.2/F4.1) added the family view to `Tx` (`with_view`):
code on the path changed. Still re-measure over env sizes (E.2) — moved rows.

## clock (18:17:51–18:19:33, quiet 4.0 %; all three sections quiet)

cells/blocks: disjoint 15 tick/no-tick 13.23/27.67 (×2.09) → 13.27/25.77 (×1.94); 1024@15 +51 % → +51 %;
disjoint 1: 2.60 → 2.51. D.8's rule unchanged: the tick stays.
per-attempt ids: disjoint 15 12.36/15.69 → 12.36/15.51; 1024@15 +44 % → +43 %.
stripes: disjoint 1 4.61→4.22 (−8.5 %), 15 13.06/36.15 → 12.74/31.83 (no-tick −12 %); 1024@4 10.40→9.81;
1024@15 7.59/9.09 → 7.62/8.95. Stripe single-threaded −8.5 % = 8 reads × ~2.5 ns more (tm_costs' stripe read +3.4 ns).

## tx (18:19:38–18:23:30, quiet 3.6 %; detection, failures, plain marked → repeat)

rollback (quiet): empty 990 ns (1 003); first write +13.34 ns (10.3); repeated +10.34 (8.3); read +9.34 (8.7).
detection (marked 8.9 % after): SharedStorage read +91.0 ns (17.8; A11.1's run 22.0) ← the env trap
  (WS-F4.2's row); write 20.5 (20.8); var cv read 16.5 (10.0); write 10.0 (5.5); slot read 19.0 (6.8);
  slot write 4.5 (−1.0).
failures (marked 14.5 % before): Error 15.51 µs (13.6); payload 0/64/1024: 18.61/20.01/36.01
  (15.8/16.4/32.4); reserved −2.2 (−2.0).
retry: unchanged (0.12 / 0.46 / 3.21 / 30.83 µs; re-entry 0.83–0.88).
plain (marked 5.6 % before): 3808 ms vs e4b4bfb 3464 → +9.9 % (78b3f1b: +0.8 %; M7.0 notes: tx_costs'
  plain 5–6 % slower from the image's placement; A11.1's run 3533 vs 9826a9f 3487).
=> repeat detection, failures, plain over 8 env sizes (pads.sh), and rollback over env sizes too.

## fam-a (18:23:35–18:35:56, quiet 3.7 %; parks marked 5.7 % before → rerun after A11.1's merge, parks is A11.1-dependent)

layers: atomicNested 925 ns over the block (905), flattened 615 (625), block 150/30 ms; logged writes 56.0 / 54.5 /
  57.5 ns per entry (57 / 54 / 54) — unchanged.
members: one worker M4 0.55 µs (0.54), w0 1.91 (1.92), w16 1.50 (1.53); reference 0.81/1.98/1.73 (0.81/1.97/1.71).
reads (8 pads × 3): ordinary 485 (480), outer 497 (490), own redo 468 (461), D 482 (475), P 481 (478), base 524 (519).
parks (marked): 1 worker 45/75/68/67 → 15.5 µs (44/74/67/67 → 15); 15 workers 56/82/80/65 → 20.5 (58/80/79/65 → 18).
  578.8 s (the quadratic registration).

## fam-b (18:36:02–18:37:58; recovery marked 6.0 % before, witness marked 5.0 % before → repeat both)

recovery: µs per re-execution 13.29 / 20.15 / 111.89 (13.8 / 20.2 / 108.6); doom costs 1/−5/3, −5/−15/2 ms (8/5/0, 16/−9/−4).
acceptor (quiet): empty 11.7 (11.9); reads 1/16/256: 24.8/210.3/2038.6 (26.1/199.8/1934.8); redo 13.9/85.6/1143.1
  (12.8/85.4/1136.2); undo 16/256: 24.1/621.9 (43.3/609.5); verdicts 23.3/257.2 (21.3/261.9); candidate 16/256:
  415.4/3985.2 (427.4/4217.4); dedup 197.1/145.9/141.5 (224.0/140.2/145.3); fold 2.25/28.17/302.5 (2.21/28.62/314.92);
  extension 9.1/289.9/257.6/4216.6/34055.4 (9.1/289.3/256.1/4329.9/33758.1).
witness (marked): 15.73/14.33/3.37/2.48/0.55/3.51 (15.6/16.0/3.3/2.5/0.5/3.5).
heap (quiet): relabel 31.4/28.7/27.8 (31.4/29.3/29.0), interleaved 39.6/36.8/36.7 (44.8/38.8/37.5); discard 23.9 (23);
  first chunk 102 words unused per member (102).

## fam-scaling (18:38:03–18:43:04, quiet 4.2/4.2 — the brief's --only scaling --runs 3)

10 µs M4 @15: 10.17× (10.23×) — E.3 check ≥ 8×: holds. 100 µs inside w16 @15: 7.86× (7.95×) — check ≥ 7×: holds.
TARGET (D37 q3): 10 µs inside @15: w16 1.79× (1.78×), w0 0.54× (0.54×) — gap to 8×: 573 ms → ≤ 128 ms, ×4.5.
1 µs M4 @15 4.68× (4.49×); w16 0.28× (0.28×); 10 µs w16 @4 2.47× (2.44×); 100 µs M4 @15 12.06× (12.00×).
per-invocation @1: M4 0.61/0.61/0.00 (0.61/0.89/2.2); w0 2.43/2.98/5.4 (2.42/2.49/1.9); w16 2.08/2.61/8.2 (2.10/2.32/4.1).
  10 µs @1 inside: 1328/1285 ms (1287/1257) +3 %, outside 1091 (1117) −2 % → env-size check (moved, small).

## fam-conflict (18:43:11–18:44:17, quiet 3.8/3.5): w0/w16 ms @1: 684/1335 (659/1301); @2 817/814 (819/802);
@4 887/996 (872/982); @8 908/1116 (909/1138); @15 968/1132 (959/1142); inline 515 (520). Unchanged.

## sched-a (18:44:22–18:46:54; futures-demo marked 5.0 % before → repeat; loops quiet 3.5/4.5)

demo: 10 µs: ref 1038/1475 0.70× 4.37 µs; 1w 1024/1430 0.72× 4.06; 2w 1.32×; 4w 2.32×; 8w 2.08×; 15w 1.97×
  (M2 exit after: ref 0.71×, 1w 0.73×, 1.36, 2.41, 2.00, 1.95; A7.3 re-run 4.04 µs/future on 1w, 2.02× on 15w).
  100 µs: 0.95/0.95/1.90/3.77/6.83/10.36× (M2: 0.94/0.94/1.86/3.69/6.62/10.25×). 1 ms: 1.00/1.00/1.99/4.00/7.68/12.05×
  (1.01/1.00/1.99/3.95/7.58/11.99×).
loops (µs per round trip added over the bare block, ref / 1w / 15w): request 4.06/3.76/6.28; Task 2.56/2.66/4.88;
  future 2.22/2.34/5.26; scope one fork+join 5.88/6.08/10.96; forks of one scope 3.38/3.28/4.13 per fork.

## sched-b (18:46:59–18:47:56; contexts marked 10.2 % before → repeat; publication quiet 4.7/4.3)

contexts (marked): future 1.95 µs; primitive 1.65; futureUnder: #() 15.90; 1 entry 28.60; 8 entries 225.80; 8 bindings
  3.35; asSafeCallable 1.20; turn 3.30; forks 3.90; forks under read-only borrow 49.70; TransferResult build: 12.95.
  apart: wrapper 0.30; empty plan 13.95; first entry 12.70; each further 28.17; binding 0.18; grant 45.80.
publication (quiet; 1 worker): value 2.35; awaitOutcome 2.35 (+0.00); value result 3.60 (+1.25); transfer + claim 17.40
  (+15.05); typed failure 10.30 (+7.95); failure as data 8.50 (+6.15); payload 64 typed 14.70 (+12.35).

## tm-readers repeat (19:00:24, quiet 4.1 after the lock; the section marked again 6.0 % before)
1/4/16/16-one: SeqCst 5.00/5.16/10.01/10.00; var 7.40/7.32/13.93/12.40; stripes 7.48/7.86/13.93/14.07;
cells 19.86/21.19/38.58/40.29. (first run 18:16, marked 8.5: 5.03/6.47/23.02/9.87; 7.00/9.16/28.41/13.36; 7.30/7.62/
14.35/13.73; 19.77/21.74/39.37/40.60). 78b3f1b: 4.99/6.42/23.44/10.02; 7.02/9.16/27.54/12.41; 7.13/7.47/14.45/14.18;
19.82/20.45/39.35/38.69. 16-thread column varies with the efficiency cores (WS-T2.0 6c''). → repeat once more.

## tm-pads (19:00:41–19:04:05; 8 env sizes, runs 5; several sizes' sections marked 5.0–11.7 %)
medians over 8 sizes (range) agree with the quiet 18:16 run: tx read (64) cell/binding/stripe 24.63 (24.31–24.81) /
14.80 (14.72–14.93) / 15.04 (14.99–15.26); re-read 24.57 / 11.42 (11.33–11.61) / 12.02 (11.90–12.32); per further
written 17.19 / 13.35 / 11.55. ordinary as before. => the moved rows hold at every environment size: believed.

## tx-pads (19:04:10–19:22:48; 8 env sizes × runs 3; detection all quiet; rollback 2/8 marked, failures 4/8, plain 1/8)

rollback, added inside ns, median (range): empty 981 (972–1012) [1003]; first write 12.02 (10.02–27.68) [10.3];
  repeated 9.67 (−0.32–13.69) [8.3]; read 13.34 (7.34–21.35) [8.7]. outside ns/op 356.3 / 345.0 / 305.8 [360/350/311].
detection (all quiet): SharedStorage read 20.75 (19.02–38.52) [17.8] ← the first run's 91 ns was the env trap
  (pad 0..3584 medians: inside 499 (498–548) ms vs 645 then); write 21.00 (13.51–27.52) [20.8]; var cv read 18.51
  (13.53–29.99) [10.0] MOVED +8.5; var cv write 15.28 (2.51–150.02) [5.5]; slot read 16.77 (15.01–23.52) [6.8]
  MOVED +10; slot write 10.52 (2.51–164.02) [−1.0]; outside 228.0/361.0/334.3/360.8/338.0/429.0 [231/366/341/368/345/426].
failures (µs): Error 15.49 (15.37–20.13) [13.6]; 0: 18.42 (18.19–24.07) [15.8]; 64: 19.62 (19.44–20.68) [16.4];
  1024: 35.72 (35.42–35.91) [32.4]; reserved −2.40 (−2.90–−1.25) [−2.0]; outside 1.85 / 3.20 [1.90 / 3.35].
  inside Error 18.33 µs vs 16.45 (78b3f1b), 16.25–16.30 (M6 round 1, 89e6034) → +2 µs since M6.
plain: this build per size 3809, 3804, 5064, 4490, 3803, 3796, 3775, 3816 (median 3806); e4b4bfb 3475, 3465, 3485,
  3475, 3521, 3484, 3484, 3473 (3480) → +9.4 % (6 sizes +9–10 %, 2 sizes +29/+45 %: slow stack offsets of this build).
  78b3f1b: +0.8 %. M7.0 notes: tx_costs' plain 5–6 % from the image's object placement (method cache by selector address).

## fam-b2 (19:23–19:24:40; recovery 2.9/3.4, witness 3.4/3.5 — quiet)
recovery: re-executions 13.64 / 20.49 / 113.64 µs (13.8 / 20.2 / 108.6); elapsed w0 285.5/422.8/2311.3 ms (281/413/2178);
  dooms −1/−9/8 and 6/−14/−2 ms (8/5/0, 16/−9/−4); the write at 69/137/205 ms, 197/392/587 ms.
witness: 15.62 / 13.78 / 3.36 / 2.47 / 0.55 / 3.49 ns (15.6 / 16.0 / 3.3 / 2.5 / 0.5 / 3.5).

## scaling-pads (19:25–19:34:12; --only scaling --workers 1 over 8 sizes, 6 quiet, 2 marked)
1 worker, elapsed median (range) ms → µs per invocation: 1 µs M4 395.5 (387–406) 0.66; w0 759 (750–766) 2.46; w16 683.5
(675–690) 2.06. 10 µs M4 1092 (1085–1108) 0.63; w0 1317 (1305–1340) 2.92 (2.71–3.12); w16 1277 (1265–1293) 2.49
(2.39–2.62). 100 µs M4 1025.5 0.80; w0 1070.5 5.15; w16 1087.5 7.50. Inline 265/1027/1016.
WS-F4.3: 1 µs 393/757/688 (0.61/2.42/2.10); 10 µs 1117/1287/1257 (0.89/2.49/2.32), inline 1040; 100 µs 1046/1038/1059.
=> 10 µs members on one worker +1.6–2.3 % elapsed (+0.2–0.4 µs per member), held over 8 sizes; M4 −2 %; empty-bodied
members (`members`) and 1 µs unchanged → the bodies' in-attempt work, not the member's bookkeeping.

## sched-demo, sched-ctx repeats (19:34–19:37; both marked AGAIN at "before" 6.4 / 5.5, after 3.5 / 3.5)
The first section after the bench's image build is marked again and again (sched-a 5.0, sched-b 10.2, fam-b 6.0,
sched-demo 6.4, sched-ctx 5.5): the build writes the image just before → repeat with --image (no build).
demo repeat: 10 µs ref 4.44 / 1w 4.19 µs, 15w 1.97×; 100 µs 10.21× @15; 1 ms 12.11× @15. Agrees with the first run.
contexts repeat: 1.90 / 1.70 / 15.95 / 28.30 / 225.00 / 3.40 / 1.20 / 3.30 / 3.90 / 48.90 / 13.05; apart 0.20 / 14.05 /
12.35 / 28.10 / 0.19 / 45.00. Agrees within 2 %.

## gc (19:37:16–19:40:04, commit 07033a2; heap marked 10.6 % before (the image build again) → repeat with --image;
## roots 3.4/3.2 and rate 3.1/4.4 quiet)
heap (marked): wall per collection 1/4/15 workers: 10 MB graph (73 000 objects of 144 B) 6.30/6.40/6.55 ms; 100 MB
  38.0/38.8/38.8; 1 GB (7.28 M objects) 354.0/360.6/362.2 → 0.35 ms per MB (≈ 2.8 GB/s), +2–4 % from 1 to 15 idle workers.
roots (n = 10 000; actors 4 000): base pause ≈ 3.0 ms (10 MB live); traces at the base: authority 0.0, world 0.0,
  scheduler 0.2, ledger 0.1–0.2 µs.
  children: scheduler 190 015 roots 423 µs, ledger 20 022 roots 43 µs; pause 4.95 ms (live 13.0 MB); after: 3.24 ms,
    traces +0.3 µs.
  endpoints: ledger 30 022 / 52.3 µs; pause 3.21; after 2.98, +0.4 µs.
  leases + grants: scheduler 190 053 / 500.8 µs, ledger 30 035 / 57.4 µs, authority 9.8 µs; pause 5.55 (14.0 MB); after
    3.19 (+0.23 ms), +0.6 µs.
  actors 4 000: authority 4 008 roots / 6.5 µs, ledger 20 025 / 31.5 µs; pause 3.33; after: ledger 1.2 µs vs 0.1 (the
    actor table's high-water mark), authority 0.3 vs 0.0; pause 3.06.
  regions 10 000: authority 10 009 / 17.4 µs; pause 3.56 (11.5 MB); after: authority 0.6 µs vs 0.0 (the regions map's
    buckets), pause 2.96.
  => peak-following roots cost 0.6–1.7 µs a collection after these bursts, against ~3 ms pauses (< 0.1 %).
rate (220 MB per operation, 16 × 144 B per body): callbacks 1w 1558 ms 9 coll 5.78/s 141 MB/s 0.041 /MB; 2w 813 9 11.07
  270 0.041; 4w 435 9 20.69 505 0.041; 8w 245 5 20.41 897 0.023; 15w 177 5 28.25 1241 0.023.
  futures 1w 1866 11 5.89 118 0.050; 2w 1009 11 10.90 218 0.050; 4w 581 14 24.10 378 0.064; 8w 545 10 18.35 403 0.046;
  15w 560 10 17.86 392 0.046.

## pass1c (19:46–19:53:14)
tm-readers2 (readers second; 3.6/3.2 quiet): SeqCst 5.01/6.36/21.90/10.36; var 7.10/9.52/27.16/13.67; stripes
  7.25/7.74/15.01/14.34; cells 20.05/21.61/40.48/39.88 → unchanged vs 78b3f1b.
sched-demo2 (--image; 4.4/3.3 quiet): 10 µs ref 0.71× 4.24 µs, 1w 0.71× 4.12 µs, 2w 1.33×, 4w 2.35×, 8w 2.00×, 15w
  1.93×; 100 µs 0.96/0.95/1.90/3.75/6.83/10.55×; 1 ms 1.01/1.00/1.98/3.93/7.61/12.10×.
sched-ctx2 (--image; 3.2/3.1 quiet): 2.00 / 1.70 / 15.90 / 27.70 / 226.30 / 3.40 / 1.20 / 3.25 / 3.90 / 48.80 / 13.65;
  apart 0.30 / 13.90 / 11.80 / 28.37 / 0.17 / 44.90.
gc-heap2 (--image; 4.5/5.3 marked after — the 1 GB process's exit): 6.30/6.40/6.50; 38.00/38.70/38.70; 353.4/361.2/361.4.
plain-cross (8.7 before marked): THE SAME BINARY: own image 3810 ms, C8.0's corpus image (442 classes, 4 294 methods)
  3506 ms → +8.7 %: the Plain loop's move is the image (corpus growth), not the code. e4b4bfb ~3480.
=> settle in the benches' header (poll until quiet, ≤ 60 s) and the heap's largest graph first.

## sched-ctx3 (20:18:54–20:20:23; 4.9 / 5.6 MARKED after: WS-A11.1 started a debug parallel `manytalk test` at ~20:20:16
## while the lock was held) — common rows agree with sched-ctx2 within 1–4 %:
plan alone: one name 22.15 µs, eight names 265.35, read-only borrow's 36.60; a future with one entry 6.00 beyond its plan;
a fork under the borrow 8.30 beyond its plan and the plain fork. → repeat contexts once more (quiet) for the plan rows.

## pass1d (20:47–20:50:51)
gc-heap3 (--image, settled 4.2 / 3.8 — then the section's own opening reading 8.4 %: MARKED again): 6.30/6.40/6.55;
  38.20/38.50/38.90; 353.6/361.8/362.8 — identical to gc-heap2 and the first run within 1 %.
plain-cross2 (quiet 3.4/4.6): this binary, own image 3798 ms (3779–3831); C8.0's corpus image 3504 (3476–3509): +8.4 %.

## pass1e (20:58–)
tx-failures (21:05; rollback marked 5.3 before; failures QUIET 4.3/3.4): Error 15.71 µs, 0: 18.76, 64: 20.01, 1024: 36.21,
  reserved −1.95; outside 1.85/3.25/3.20/3.20; inside 18.55/23.00/24.20/40.40; rollback (marked) 987.5 / 13.68 / 11.01 / 14.01.
sched-ctx5 (21:06; 3.0 / 25.6 MARKED after — someone's heavy run began): plans alone 22.20 / 262.95 / 36.30.

## verify-pre (21:23–21:35, commit 63b3cea): check.sh all gates passed; inspect layout 8, 538 classes, 5830 methods,
4 actors, 235 primitives used; suites: reference 1484 / 1439 passed / 45 skipped (22.5 s); parallel same (22.9 s);
fault-injection build 1484 / 1483 / 1 skipped under both (ObjectBranchesTest>>testDefiningAClassUnderObjectIsRefused…
"needs WS-A11.1") — the base's counts.

## 21:55 main moved to 133e599 (B6.3); merged into the branch as 1c7dbcf (no conflicts). Coordinator: name the commit
## of each table; main's suites 1499 tests (1454 passing, 45 skipped). A11.1 not merged yet.

## verify-b63 (21:49–22:01:52, commit 1c7dbcf = 4ff745d + P1.1 + B6.3): check.sh passed; inspect layout 8, 538 classes,
5906 methods, 4 actors, 236 primitives used; suites 1499 / 1454 / 45 skipped under both executors (main's, as the
coordinator states); fi build 1499 / 1498 / 1 skipped (ObjectBranchesTest's A11.1 leg) under both.
