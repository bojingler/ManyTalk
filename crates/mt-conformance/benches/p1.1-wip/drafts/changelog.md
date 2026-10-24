- Slice WS-P1.1 (2026-10-24): the §34.4 baseline's first pass (ADR-021 E.1–E.5, E.4 h; D37
  questions 3 and 10): every category of E.1 measured once on the M7.0 base (main 4ff745d), the
  rows reading WS-A11.1's counters after its merge; nothing decided (E.4's rules are P1.2's), no
  runtime code changed.
  - **Two benches** (`mt-conformance`, `harness = false`, compiled by `scripts/check.sh`, never run
    by it): `sched_costs` — ADR-011's futures demo, request, task, future and fork round trips,
    what the creator pays to establish a child's context (and the plans alone), a result's and a
    failure's publication, and the tags G.5's program, the futures demo and the stage-6 soak's
    selection issue (`--only horizon`) —; `gc_costs` — pauses over live heaps of 10 MB to 1 GB at
    1, 4 and 15 workers, the root set at a burst's peak and after its release, collections against
    the allocation rate, the pauses' share of G.5's run. Every bench now settles before its first
    section (`support::settle`). Numbers in `benches/RESULTS.md`, "The §34.4 baseline, pass 1".
  - **The reruns**: `tx_costs`, `tm_costs`, `commit_clock` and `family_costs` against their last
    records (78b3f1b, cf05b81), the rows that moved measured again over eight environment sizes:
    the `Plain` loop 9.4 % slower than e4b4bfb's — the image's growth, not the code: the same
    binary runs it 8.4 % faster over C8.0's corpus —; a transactional read 1.7–3.4 ns dearer since
    M6's view and witness tests; a `var` class variable's and a class-side slot's read inside an
    attempt 8–10 ns dearer and an exported failure 2–3 µs, not located (P1.2's). D.8's rule
    unchanged (the tick stays).
  - **The checks and the target** (E.3; D37, question 3): G.5's 10 µs bodies on 15 workers
    10.17× (at least 8×), 100 µs bodies inside one transaction 7.86× (at least 7×); the owner's
    target, 10 µs bodies inside one transaction at least 8×, stands at 1.79× — the gap A11.2
    closes.
  - **New numbers**: a future's scheduling overhead 4.1 µs; `childCreate` 1.7 µs, while an
    `under:` plan costs 14 µs and 28 µs per further name to build in Smalltalk at every
    establishment and a read-only borrow's plan 37 µs; a collection's pause 0.35 ms per MB live,
    nearly flat in the workers; 10 000 live obligations 0.04–2.6 ms of pause; the roots that follow
    a peak at most 1.7 µs. HORIZON-CHANGELOG
