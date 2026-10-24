### What moved beyond noise, and what this pass did

Every row that moved was measured again over eight environment sizes (above) before it was believed;
none was decided on (E.4's rules are P1.2's).

1. **The `Plain` loop, +9.4 % against e4b4bfb** (78b3f1b: +0.8 %; M7.0: tx_costs' section 5–6 %
   slower than its base). Believed over eight sizes. The cross-check (`tx_costs --only plain` with
   this binary as both builds, its own image against one built from C8.0's corpus, 270a85f: 442
   classes and 4 294 methods against 538 and 5 830; 20:49, CPU 3.4 / 4.6, seven runs of each
   alternating) puts **the same binary 8.4 % faster over the smaller image** — 3 504 against 3 798
   ms, within 1 % of e4b4bfb's 3 480 —: the move is the image's, not the code's, M7.0's finding grown
   with round 1's corpus (the method cache indexes by the selector Symbol's address,
   `send::MethodCache::index`).
2. **A transactional read in the TM, +1.7 to 3.4 ns** (`tm_costs`: a binding 13.2 → 14.8, a stripe
   11.7 → 15.0 ns; ranges of 0.2–0.5 ns over eight sizes): the family view's lookup and the witness's
   test that every `Tx::read` makes since M6 (WS-T4.1 part 2, WS-T4.2). It accounts for
   `commit_clock`'s single-threaded commits over stripes, 8.5 % slower (eight reads a commit).
3. **A `var` class variable's and a class-side slot's read inside an attempt, +8 to 10 ns** at the
   image level (`tx_costs`' `detection`, every size quiet): the TM's 2–3 ns of item 2 and more that
   this pass did not locate.
4. **An exported failure at a transaction's boundary, +2 to 3 µs** (`tx_costs`' `failures`; also
   against M6's round 1): not located; the image's growth is the suspect (item 1).
5. **G.5's 10 µs bodies inside a transaction on one worker, +1.6 to 2.3 %** (`family_costs`'
   `scaling --workers 1` over eight sizes: window 0 1 317 ms, 1 305–1 340, against 1 287; window 16
   1 277, 1 265–1 293, against 1 257), while M4's rows are 2 % faster (1 092 against 1 117) and
   empty-bodied members unchanged (`members`): the bodies' work inside the attempt (items 2 and 3),
   not the member's bookkeeping — 0.2 to 0.4 µs a member of 10 µs. On 15 workers nothing moved
   (1.79× against 1.78×).
6. **Not moved**: the in-attempt `SharedStorage` read's 91 ns of the first run — the environment
   trap WS-F4.2 found on this row —, 20.8 ns (19.0–38.5) over eight sizes against 17.8, the TM's
   item 2. And `commit_clock`'s no-tick disjoint commits at 15 workers (25.8 against 27.7 M/s, the
   efficiency cores' spread): D.8's rule decides as before.

For P1.2 (E.4 c measures `tm_costs` and `tx_costs` under three builds, and bisects round 1's
in-attempt cost on the `rollback` rows if `#[inline]` does not recover it): items 1 to 5 are its
material; item 1 says a code-placement experiment must hold the image fixed — the method cache's
slots, not the interpreter, decide the `Plain` loop's 9 %.
