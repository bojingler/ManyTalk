# Spike `toy-heap` — identity hashes and lazy object IDs across a moving GC and image save/restore

Evidence for ADR-001 (object header, identity hash at allocation, lazy side-table object IDs through
a keyed 48-bit Feistel bijection) and ADR-005 (image format essentials, copying relocation on load).
Date: 2026-10-17. Standard library only (ADR-007); `#![forbid(unsafe_code)]`.

- Machine: Apple M4 Max (arm64), 128 GB, macOS 27.0; rustc/cargo 1.99.1, edition 2024, `--release`
  (`opt-level = 3`, `codegen-units = 1`).
- Run from this directory: `cargo test --release` (10 tests, ~1.5 s; ~8 s in debug) and
  `cargo run --release` (benchmark, medians of 11 runs; `--features siphash` swaps the IdTable
  hasher for std's SipHash-1-3).
- Code: `src/lib.rs` 665 lines (heap, GC, IDs, image, fuzz driver, tests), `src/main.rs` 106 lines
  (benchmark). The crate carries an empty `[workspace]` table and is not part of the parent workspace.

## What was built

| Piece | Implementation |
|---|---|
| Heap | Two `Vec<u64>` semispaces, each with its own *base* address (`base`, `base + 2^36`). A reference is the absolute address `base + 8·word_index` of the object's H0 (low 3 bits 0); SmallInteger is `(v << 1) \| 1`; `NIL` is 0. Because the semispaces have different bases, every collection relocates every reference, and a restore relocates again to a third base. |
| Header | Exactly ADR-001: H0 bits 0–2 GC mark / FORWARDED / PINNED, 3 BRANCH, 4 COMPLETED, 5 HAS_ID, 8–15 FORMAT (`0` pointers, `2` raw words), 16–39 CLASS_INDEX, 40–63 SIZE (slot count); H1 bits 0–31 IDENT_HASH, 32–63 LEAF_SUBDIVISION tag. The forwarding address overlays H0 (`H0 & !7`) during a collection. |
| Identity hash | Assigned in `alloc` from the worker's xorshift64\* stream (`Worker::next_hash`), never from an address. Copied verbatim (H1) by the collector and by the image. |
| Object IDs | `object_id()` assigns lazily: the worker takes 1024-value blocks from the global 48-bit counter (`IdGen::take_block`, last block may be short, `next >= 2^48` → `Err(IdExhausted)`), the counter value goes through `feistel48(key, c)`, the result (`< 2^48`, top 16 bits zero) is stored in `IdTable: HashMap<ObjRef, u64>` and HAS_ID is set. `peek_id()` never assigns. Abandoned block remainders are simply lost (never recorded, never reused). |
| Feistel | Four-round balanced network over the 24-bit halves `(L, R)` of the counter: `(L, R) ← (R, L ^ F(R, k_i))`. Round function `F(r, k) = mix64(r ^ k) & 0xFFFFFF`, where `mix64` is the splitmix64 finalizer (`x ^= x>>30; x *= 0xBF58476D1CE4E5B9; x ^= x>>27; x *= 0x94D049BB133111EB; x ^= x>>31`). Round keys `k_i = mix64(key ^ (i+1)·0x9E3779B97F4A7C15) & 0xFFFFFF`, i = 0..4. Any F yields a bijection; this F avalanches so consecutive counters land far apart. `feistel48_inverse` exists only for the tests. |
| Collector | Cheney semispace copy. Roots: `heap.roots` (strong) plus the `IdTable` keys as **weak** roots: a key is rewritten when its object is copied (`fwd` sees HAS_ID, looks the old address up, inserts the new one) and silently vanishes when the object is dead. Strong IdTable roots would make every ID'd object immortal and contradict "an ID is never re-issued after its object dies", so the weak reading is the only consistent one. The new table is double-buffered with the old one (no allocation per collection), mirroring the semispaces. |
| Image | Little-endian u64 words: magic `MTTOYIMG`, version\|flags, saved base, used words, ID high-water mark, Feistel key, worker hash-stream states (block remainders abandoned per ADR-005), roots, `IdTable` (addr, id) pairs, then the heap words verbatim (both header words). `Heap::load(bytes, new_base)` places the words at the saved base and runs the collector into a fresh space at `new_base`: the ADR-005 "copying relocation pass" rewrites references, rebuilds `IdTable` and drops garbage. Truncation, bad magic/version, duplicate IdTable keys, trailing bytes and out-of-heap references are rejected. |
| Fuzz driver | `Fuzz` keeps a shadow model (`MObj { h0, hash, id, words }`) mirrored 1:1 with `heap.roots`. Steps: `grow` (random graphs: 10 % raw-word objects, slots 40 % nil / 30 % SmallInteger / 30 % reference to a live root, 25 % unrooted garbage), `mutate` (random stores → cycles and back edges), `take_ids` (random subset, 0/1/10/100 %), `drop_roots` (30 %), two `collect`s, and every second round `save` → `load` at a new base and continue on the restored heap. `check` deep-compares everything reachable: header fields, hash, ID and HAS_ID, slot words, and the graph shape as a bijection between live heap objects and reachable model objects. |

## Invariants — all hold (`cargo test --release`: 10 passed)

| Property | Test | Evidence |
|---|---|---|
| Hash definitive at allocation, unchanged across N collections and across save/restore | `fuzz_10k_graphs`, `fuzz_100k_graph`, `fuzz_1m_graph`, `restore_at_a_different_base_…` | 1.16 M objects allocated over 3 fuzz tests, 2 GCs per round + restores (8–10 rounds), deep check after every step |
| Hash is address independent and per worker | `hash_stream_is_address_independent_and_per_worker` | same stream position at two different bases ⇒ same hash; two workers ⇒ different streams |
| IDs unchanged and unique; never re-issued after the object died and was collected | fuzz tests (a `HashSet` of every ID ever issued persists across the run), `ids_are_never_reissued_after_death_…` | 460 k IDs issued across the fuzz runs, 10 000 in the focused test with 10 full die-offs, zero re-issues |
| `IdTable` holds exactly the live objects with HAS_ID after a GC (weak keys) | fuzz tests, `ids_are_never_reissued_…` | `ids.len() == reachable ID'd objects` after every collection |
| Feistel is a bijection | `feistel_is_a_bijection_on_2p20_consecutive_inputs` | 2^20 consecutive inputs + the last 1000 below 2^48: no collision, inverse round-trips, key matters |
| IDs encode no allocation order | `ids_carry_no_allocation_order` | Spearman ρ(allocation order, ID) over 100 k objects = **−0.00067** (bound: \|ρ\| < 0.05) |
| Top 16 bits of every ID zero | every `object_id` call in the fuzz driver + Feistel test | asserted on all ~460 k IDs |
| Exhaustion is an error, not a wrap | `exhaustion_is_an_error_not_a_wrap` | counter started at 2^48 − 1500: exactly 1500 IDs (one full block, one short block), then `Err(IdExhausted)` for every worker, `next == 2^48`, no HAS_ID left on the failed object, existing IDs still answer |
| Restored heap at a different base is identical | `restore_at_a_different_base_…`, fuzz tests | deep model check; word-for-word equality of both heaps up to `addr − base`; same `IdGen` (hwm, key) and hash-stream states; fresh IDs after restore come from counters ≥ the saved high-water mark (checked through the inverse Feistel) |
| Header fields round-trip | `header_fields_and_tags_round_trip` | 24-bit class/size, 8-bit format, 32-bit hash/tag |

## Measurements (release, median of 11 runs; `IdTable` hasher = in-tree `MixHasher`, one `mix64` per key)

Live set: rooted objects with 3 (or 4) pointer slots, 60 % of slots referencing earlier objects,
compacted once so that every timed collection copies exactly the live set. Run-to-run spread between
two benchmark invocations was ±3–5 % on absolute times; deltas below ~30 µs (100 k) / ~400 µs (1 M)
are within noise (see the 1 % rows).

### GC throughput (no objects with IDs)

| live objects | slots/object | live MB | µs / collection | MB/s of live data copied | ns / object |
|---|---|---|---|---|---|
| 100 000 | 3 | 4.00 | **1 642** | **2 436** | 16.4 |
| 100 000 | 4 | 4.80 | 2 089 | 2 298 | 20.9 |
| 1 000 000 | 3 | 40.00 | 22 772 | 1 757 | 22.8 |
| 1 000 000 | 4 | 48.00 | 28 537 | 1 682 | 28.5 |

One extra word per object (the "inline ID slot" alternative, 3 → 4 slots) costs **4.5 ns per
object** at 100 k and **5.8 ns per object** at 1 M live objects.

### ID assignment cost (100 k objects)

| operation | MixHasher ns / call | SipHash ns / call |
|---|---|---|
| first assignment (block counter + 4-round Feistel + `IdTable` insert incl. amortised growth + HAS_ID) | **15.5** | 20.7 |
| repeated `object_id` (HAS_ID header check + `IdTable` lookup) | **3.6** | 7.5 |
| `peek_id` (`IdTable` lookup only) | 2.7 | 6.8 |

### IdTable rebuild cost per collection vs. ID density

| live objects | objects with IDs | µs / collection | Δ vs 0 % (µs) | Δ as % of GC time | ns per ID'd object |
|---|---|---|---|---|---|
| 100 000 | 0 (0 %) | 1 655 | 0 | 0 % | — |
| 100 000 | 947 (1 %) | 1 654 | −1 | 0 % | ≈ 0 (noise) |
| 100 000 | 10 113 (10 %) | 1 724 | **69** | **4 %** | 6.9 |
| 100 000 | 100 000 (100 %) | 2 362 | **707** | **43 %** | 7.1 |
| 1 000 000 | 0 (0 %) | 22 986 | 0 | 0 % | — |
| 1 000 000 | 9 983 (1 %) | 22 613 | −373 | −2 % | ≈ 0 (noise) |
| 1 000 000 | 99 992 (10 %) | 24 799 | **1 813** | **8 %** | 18.1 |
| 1 000 000 | 1 000 000 (100 %) | 44 708 | **21 722** | **95 %** | 21.7 |

Two further invocations gave 719 µs / 42 % and 696 µs / 41 % (100 k, 100 %), 1 869 µs / 8 % and
2 165 µs / 10 % (1 M, 10 %), 22 994 µs / 99 % and 22 469 µs / 99 % (1 M, 100 %).

Same table with std's SipHash-1-3 (`--features siphash`): 100 k → +134 µs (9 %) at 10 %, +1 432 µs
(92 %) at 100 %; 1 M → +3 293 µs (15 %) at 10 %, +41 206 µs (184 %, 41 ns per ID'd object) at 100 %.
The hasher alone doubles the rebuild cost, which supports ADR-007's "hashing is written in-tree".

## Analysis

- The rebuild is strictly linear in the number of *live* objects with IDs (dead entries cost
  nothing: they are never touched). Per ID'd object it costs one lookup in the old table plus one
  insert into the new one: ~7 ns while the tables fit in L2 (≤ ~100 k entries), ~22 ns once they
  don't (1 M entries, two cache misses). The copy of the object itself costs 16–23 ns, so the
  **worst case is a bounded ~2× pause**, not a cliff.
- At the densities ADR-001 anticipates (a few percent of objects ever observed by ID, as ledger
  keys or at image save) the rebuild is invisible: 0 % at 1 %, 4–10 % of pause time at 10 %.
- The inline-slot alternative (ADR-001 open question) costs 4.5–5.8 ns per object *for every
  instance of the class, ID'd or not*, versus 7–22 ns per *ID'd* object for the side table. The
  break-even density is therefore ~60 % (100 k live instances) to ~27 % (1 M live instances): the
  slot only wins for a class whose live instances are mostly ID-observed *and* number in the
  hundreds of thousands per collection. For lookups the difference (header read vs. 2.7–3.6 ns
  hash lookup) is irrelevant.
- Memory: the side table costs ~16–32 B per ID'd object (×2 while double-buffered); the inline slot
  8 B per instance of the class. Both are negligible against 16 B headers.
- A generational or mostly-non-moving old space (ADR-001 says IDs are rebuilt "when they move")
  removes most of this cost for long-lived ID-heavy objects such as `Process`: once promoted they
  stop moving and their entries stop being rebuilt. The semispace measured here is the worst case
  for the design.
- Restore is just one collection: a 40 MB image relocates in ~23 ms plus ~22 ms if every object
  carries an ID.

## Verdict

**The lazy side-table ID design (ADR-001 decision D5) is acceptable and should stay the
baseline.** All three invariants hold together across a moving collector and save/restore at a
different base; hashes and IDs are independent (hashes are free at allocation, IDs cost 15 ns on
first request and nothing afterwards except the per-collection rebuild); exhaustion is a clean
error; the 48-bit Feistel output shows no allocation order (ρ ≈ −0.0007) and keeps the top 16 bits
free.

The rebuild cost at high ID density does **not** argue for an inline ID slot now: it is a bounded
2× of pause time in the all-objects-have-IDs case, 4–10 % at 10 %, and nothing at 1 %. Recommend
recording a quantitative trigger under the open question instead of deciding it: add an extended
header with an inline ID for a class only if profiling shows that (a) more than ~30 % of its live
instances acquire IDs and (b) it contributes ≥ 10^5 live, *moving* objects per collection. Keep
the door open structurally (a FORMAT value or class flag for "extended header"), but do not build
it before M1. Independently of that choice: use an in-tree hasher for `IdTable` (SipHash doubles
the cost), double-buffer the table across collections, and let the old space be mostly
non-moving so promoted ID-heavy objects stop paying.

## Caveats

- Toy heap: single-threaded, no write barrier, no weak references, Cheney semispace only; values
  (`BRANCH` = 1, hash replaced by the semantic hash at completion) are not modelled — the spike
  only shows that H1 survives relocation and restore verbatim, which is what that rule needs.
- "Workers" are hash-stream and ID-block owners, not threads; block hand-out is a plain counter.
- Benchmarks are wall-clock medians on a laptop-class SoC with efficiency cores; absolute numbers
  move ±5 % between invocations, the ratios (Δ as % of GC, ns per ID'd object) were stable.
