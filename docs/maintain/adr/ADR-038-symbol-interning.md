# ADR-038: Symbol interning at application size — a hashed symbol table keyed by the Symbol's semantic hash, weak as today, in image format 2

Status: **Accepted** by the administrator's decision D201 (2026-12-17): option 2, image format 2,
Symbols weak, with selectors and class names collected at a full collection where that helps
(section H), no stopgap in the 0.8 series. Written by slice WS-S0, 0.9.0's design round (documents
and untimed counts only, no runtime code changed), amended the same day after the review RV-S0 (the
rehash rule, one hash function, the readers it had missed, the numbers restated, the block move
weighed) and after D201 (slice WS-S0b: the decisions, section H). S1 is built, and
S3, the weak pass split over the collection's threads (the implementation notes at the end); S2, the
hold, is read (the notes of slice WS-M3, 2026-12-22): no second table.
Date: 2026-12-17
Spec: §1.1, §1.7.5, §2.2, §28.3, §33 (decision D2: the image is a build artefact of the sources).
ADR-005 (the image format's section 4, "the weak symbol table"), ADR-019 C.6, ADR-021 C.3, ADR-023
D.3, ADR-033 G, ADR-035 B.7, ADR-039 (its companion: the method cache and hashed method
dictionaries, and the one migration story in its section G); the size-sensitivity audit's F8 and
F20 ([size-sensitivity-audit.md](../archive/size-sensitivity-audit.md), section 9, slice 7); the
administrator's decisions D45, D179, D201.

## Context

**The administrator's words.** D179 (2026-12-09): "please plan the size-audit slices as you deem
logic" — the plan put the audit's slices 7 (Symbol interning, F8) and 8 (the method cache and
hashed method dictionaries, F6) "at the 0.9 boundary, each with its ADR", both changing the image
format. 2026-12-08: test runs are not to be trusted to find size edge cases, and applications will
add many classes and methods — design for 10 000 to 30 000 classes, with forcing tests, not "the
suite passes at N". 2026-12-17: 0.8.2 first, then 0.9.0 (D198). D201 (2026-12-17, about 13:56)
answered this record's questions and ADR-039's; the words are under "Decisions".

**The table today** (ADR-005's notes of slice WS-W2.3; `mt_core::layout::symbol_table`). Special
object 5 is `{ SYMBOLS. SIZE }`: `SYMBOLS` a pointer Array sorted by the Symbols' UTF-8 bytes,
`SIZE` the entries in use, `nil` past it, the capacity doubled when full. The collector treats the
array as weak on allocations (ADR-023 D.3): every copying collection drops a Symbol nothing else
reached and compacts the array in its order (`mt_heap::gc`, the sliding compaction's own pass in
`compact.rs`). Two writers insert, both under the heap's symbol lock (`SharedHeap::symbols_lock`):

- `Interpreter::intern` (`mt-interp`'s `runtime.rs`): a binary search
  (`find_symbol_bytes`); when absent, the Symbol is allocated outside the lock (a GC point), the
  table searched again under it and the entry inserted at its place, **every later entry moved up
  by one** with a bookkeeping store each. `String >> asSymbol` (`stringAsSymbol`) and about sixty
  call sites of the runtime reach it.
- `LiveHeap::intern_symbol` (`mt-boot`'s `live.rs`): the live compiler's — `Compiler compile:…`,
  `PackageManager`'s `ClassSave` and `MethodSave`, `classDefine` (a class's name, its metaclass's,
  its category and package), and `build --project`'s load step (ADR-035 B.7) — with the same
  search and the same shift.

Lookup by name is a binary search under the same lock: O(log S) probes, each reading another
Symbol's bytes. Insertion is O(S) under the lock (F8): at application size one insertion holds the
lock for about 3 ms, and every other worker's interning and lookup by name waits behind it.

**What the audit and WS-K81 found.** F8: 121 µs per new Symbol at 13 294 Symbols, 1.4 ms at
173 294, 3.0 ms at 373 294. Since WS-K81 fixed the class-side half of F20, interning is three
quarters of a class's load at application size (75 % of the main thread's samples).

**This round's counts** (section "Evidence"; untimed, a counting build that never merges): a class
loaded through `PackageManager` with 12 methods brings 23 new Symbols and makes about 250 interning
calls; at application size those 23 insertions move **7.1 million** table entries, about 56 ms of
the class's 78 ms. Today they move 125 000 (about 1 ms of 20 ms). The doit's names sort just before
the size sweep's 300 000 `sweepPad…` selectors, so each insertion moves 83 % of the table; at an
average place (half the table) the shifts would be about 60 % of such a class's load.

## Decision

### A. The options and their costs

The sizes are the size sweep's points with today's corpus inside (`tools/size_sweep.py`; the audit,
section 7): **1×** today's image (`c0`: 673 classes, 10 185 methods, 13 655 Symbols), **Pharo size**
(`c10000m14`: 10 673 classes, 150 185 methods, 173 656 Symbols, 13× today's), **application size**
(`c30000m10`: 30 673 classes, 310 185 methods, 373 656 Symbols, 27×). An entry moved costs about
7 to 8 ns in the counting build (the evidence: 8.2 ns in `intern`'s worst case, about 7 ns in a
class's definition); a probe of the binary search reads one Symbol's header and bytes, a dependent
load that misses the cache once the table is large.

**Option 1, today's sorted array.** Kept for comparison. The moves below are made one
bookkeeping store at a time (`rt_set_bookkeeping_slot`, the store's post-write half at each).

| Operation | 1× | Pharo size | Application size |
|---|---|---|---|
| Lookup by name (`find_symbol`, an existing Symbol's `asSymbol`) | 13.4 probes | 17.0 probes | 18.1 probes |
| A new Symbol, inserted at the front (worst) | 13 655 moves, 0.26 ms | 173 656, 1.6 ms | 374 591, 3.1 ms |
| A new Symbol, average place | about 6 800 moves | about 87 000 | about 187 000 |
| A class by `classDefine` (`lc`: 2 new Symbols) | 24 900 moves; 0.74 ms the class | 345 000; 3.0 ms | 745 000; 5.6 ms |
| A class by `PackageManager` (`lp`: 12 methods, 23 new Symbols) | 125 000 moves; 19.7 ms the class | 3.39 million; 48.7 ms | 7.15 million; 78 ms |
| A method into a class of up to 2 000 (`lm`: 1 new selector) | 4 900 moves; 0.97 ms | 145 000; 2.2 ms | 305 000; 3.4 ms |
| Lock held by an insertion | about 50 µs | about 0.7 ms | about 1.5 ms, 3 ms at worst |
| Save, load | the array as it is | as at 1× | as at 1× |
| A collection (weak pass) | reads `SIZE` entries, compacts in order | the same, 173 656 | the same, 373 656 |
| Memory | 16 384 slots, 128 KiB | 262 144, 2 MiB | 524 288, 4 MiB |

Loading a 30 000-class application through `PackageManager` into an image that already has its
size costs about 30 000 × 78 ms = 39 minutes, 71 % of it in the shifts at the doit's places (about
60 % at average places); loading it into today's image grows the table from 13 655 to about 370 000
Symbols on the way, and the shifts sum to about half the application-size figure.

**Option 1b, the shift as one block move (a stopgap; closed by D201 (3)).** The sorted array kept,
the insertion's shift made as one move of the words (`copy_within` over the array's body) with the
store's post-write half applied once, for the inserted reference — the moved ones are the array's
already (a slice would have confirmed it against ADR-033's remembered set and ADR-037's escape
test). A word
moved by a block copy costs well under a nanosecond against 7 to 8 ns today, about ten times less: a
new Symbol at an average place at application size about 0.15 ms instead of 1.5, a class through
`PackageManager` about 3 ms of shifts instead of 33. Still O(S) per insertion — a 30 000-class load
at application size about 100 s of moves — and the lock still held for it, but no format change and
S in size: a candidate for the 0.8 series, not the answer at 30 000 classes, which D201 (3)
declines.

**Option 2, a hashed table in the heap (recommended).** `SYMBOLS` becomes an open-addressed table of
2^k slots: each slot `nil` (empty), the tombstone (below) or a Symbol, placed by linear probing
from `h & (2^k − 1)`, `h` the Symbol's semantic hash (§1.7.5: the image's salt and the bytes, by
`mt_values`' mixer), which its `H1` holds since its completion (ADR-001; ADR-026 Found 4) — so the
table is valid after every collection, compaction, re-form and load without rehashing. A probe
compares the slot's `H1` with `h` and, on a match, the bytes. The live entries and the tombstones
together stay at most half the slots; an insertion that would pass that rehashes first into a
table of 2^k ≥ 4 × `SIZE` slots (section B: the rule, and why not "twice").

| Operation | 1× | Pharo size | Application size |
|---|---|---|---|
| Lookup by name | about 1.5 probes (a hit), 2.5 (a miss), at a load factor of 1/2 | the same | the same |
| A new Symbol | the hash (computed once and given to the completion, which computes it today) and about 2.5 probes; no move | the same | the same |
| A class by `classDefine` | 2 insertions | the same | the same |
| A class by `PackageManager` | 23 insertions; the class's cost left is the compilation and the definition, 19 to 23 ms in this build (the evidence) | the same | the same |
| A rehash | every live entry's `H1` read once: 13 655 | 173 656 | 373 656 cold headers under the lock, 10 to 30 ms; at least a quarter of the slots' insertions or drops apart, so amortised O(1) |
| Lock held | a few probes; a rare rehash | the same | the same; a rehash 10 to 30 ms |
| Save, load | the array as it is (the hashes are the Symbols' own) | the same | the same |
| A collection | reads and writes every slot (2^k, 2 to 8 times `SIZE`): a tombstone for each dropped Symbol, the new `nil` in each empty slot | as at 1× | 2 097 152 slots |
| Memory | 65 536 slots after a rehash, 512 KiB (+384 KiB) | 1 048 576, 8 MiB (+6 MiB) | 2 097 152, 16 MiB (+12 MiB, 10 % of the 125 MB image) |

**Option 3, sorted runs merged in bulk.** The sorted array plus a second, small sorted run of the
recent insertions, merged into the main run when it passes √S entries; the live compiler collects a
class's new Symbols, sorts them and merges them in one pass. A lookup searches both runs. Costs at
application size: an insertion moves about √S (600) entries of the small run, plus the merge
amortised over √S insertions (about 600 more) — some 1 200 moves against 187 000 —; a class through
`PackageManager` pays one merge of the whole table (373 656 moves, about 1 ms with a block copy)
when the loader batches, and 23 small insertions when it does not. Lookups take two binary searches,
36 probes. The image format could stay at 1 if a save merges the runs. It cuts F8 by two orders of
magnitude but leaves an O(√S) insertion and an O(S) merge per class, so a 30 000-class load still
moves about 10^10 entries; and every reader (the collector's weak pass over two runs, the live
compiler's merge, `ImageView`) gains a form. Not recommended.

**Option 4, a runtime-only hash index beside the sorted array.** The image keeps format 1; each
session builds a Rust-side index (hash to oop) at load — 13 655 to 373 656 inserts, about 1 to 5 ms
of the open's 0.05 to 0.19 s — and keeps it with the array. The index holds oops, so the collector
must update it as a weak root at every copy, compaction and re-form, and drop the dead entries; and
the sorted array's insertion, the O(S) shift, remains unless the array is given up at run time and
rebuilt sorted only at a save (which only `build` makes, ADR-033 G.5). Two structures to keep
equal, the collector's treatment of one of them new, for a format change avoided that images do
not need (section F: images are rebuilt from the sources at every format or layout change). Not
recommended; it was the fallback had the administrator wanted no format change, which D201 (1)
does not ("A change in the image format can happen all time with reason").

Option 2 is the only one that takes the O(S) term away. Option 1b divides it by about ten for an
S-sized change and could have preceded it; D201 (3) declines any interim speed-up in the 0.8
series.

**Weak or strong Symbols (orthogonal).** Weak as today (ADR-023 D.3, Accepted): a Symbol nothing
reaches is dropped at the next copying collection. Strong Symbols would let the collector ignore
the table but keep every Symbol a program ever interned — `asSymbol` of user or network text in a
long-running `serve` session is a leak without bound — and the suite alone interns 1 735 Symbols
(1 529 + 206) beyond its image's. Kept weak, as D201 (2) decides ("Symbols shall be collected (as
we never know what an application will do with them)"); with option 2 the collector's pass writes a
tombstone where today it compacts. Which collection may drop a selector or a class name is section
H's.

### B. The design recommended (option 2)

- **Layout** (special object 5, `mt_core::layout::symbol_table`): `{ SYMBOLS. SIZE. TOMBSTONES }`,
  `SLOT_COUNT` 3 — the live Symbols and the tombstones counted apart, so that an insertion knows
  when to rehash without a walk. `SYMBOLS` a pointer Array of 2^k slots, k ≥ 3.
- **The tombstone** is the SmallInteger 0 (an immediate, never a Symbol, never moved, readable by
  every reader without a heap access). A lookup passes over it; an insertion takes the first
  tombstone of its probe sequence after it has seen that the name is absent.
- **Insertion** under the symbol lock, as today: allocate the Symbol (and, when `SIZE +
  TOMBSTONES + 1` would pass half the capacity, a table for the rehash) outside the lock, then
  under it search again and insert, or rehash into the prepared table and insert — the copy and the
  install in one critical section, as ADR-023 D.3's growth makes them today.
- **The rehash rule**: into 2^k ≥ 4 × `SIZE` slots, `SIZE` the Symbols the new table takes over
  (*amended 2026-12-22, below*), at the build and at every rehash, which
  may shrink the table after many drops. After a rehash the live entries fill at most a quarter of
  the slots, so at least a quarter of the slots' worth of insertions or drops (tombstones) comes
  before the next: amortised O(1) rehashed entries an insertion, and between 4 and 8 slots a live
  Symbol at a rehash. Both rules first written here fail under churn (RV-S0's simulation: a steady
  live set, one drop and one insertion a collection, 50 000 rounds): doubling the capacity grew a
  live set of 1 500 to 65 536 slots, since tombstones made it grow without the live set growing;
  "twice the live entries' need" (2^k ≥ 2 × (`SIZE` + 1)) rehashed at the threshold at every
  insertion for a live set of 4 095 (24 993 rehashes of 2 046 entries each). The rule above took 7
  to 13 rehashes in the same runs.
  *Amended 2026-12-22 (RV-S1's finding 5):* the rule counted the Symbol being inserted, 4 ×
  (`SIZE` + 1). A table that only grows rehashes with exactly half its slots in use, 2^(k−1)
  Symbols, so four times one more rounded up to 2^(k+2): every rehash quadrupled the table and left
  it just under 8 slots a Symbol, and the collector's pass read twice the slots it had to. Four
  times `SIZE` alone is 2^(k+1), a doubling. The bounds hold as before at every live set: a rehash
  leaves its entries at most a quarter of the slots, hence at least as many insertions as it moved
  entries before the next one, and 2 to 8 slots a live Symbol once its insertion is in. Counted on
  today's image with names interned and held at run time: 20 000 of them make a table of 131 072
  slots where the old rule made 262 144, 120 000 one of 524 288 for 1 048 576, 60 000 the same
  262 144; the images `build` writes at `c0`, `c10000m14` and `c30000m10` keep their lengths.
- **The collector's weak pass** (`gc.rs`, `compact.rs`, `slide_oracle.rs`, the re-form's
  `reform.rs`): reads every slot; a forwarded or frozen survivor's slot takes its new reference, a
  dead one the tombstone, and **every empty slot the new `nil`** — the array is copied untraced
  (`gc.rs`'s pass writes `nil` past the survivors today for the same reason), so a slot left with
  the old `nil` would hold a from-space word; `SIZE` lowered and `TOMBSTONES` raised by the dropped
  count. No hash is computed in the collector, no entry moves, so no reader ever meets a half-placed
  table. A frozen region's re-form moves Symbols, never their hashes.
- **One hash function.** The table is keyed by the Symbol's hash as its completion stored it, and
  a name is hashed for a probe by the same function: `mt_values`' mixer over the image's salt, the
  Symbol domain and the bytes, exported as a pure function of the salt and the bytes (it is
  crate-private today). The runtime's stand-ins complete Symbols with another hash today — FNV
  mixed with the class index (`mt-interp`'s `StubValues`, `traits.rs`, which `Interpreter::new`
  installs; the tests' image builder, `tests/common/mod.rs`; `mt-boot`'s `TestCompleter`,
  `values.rs`) —, and in their images a probe hashed by the mixer would miss: duplicate Symbols, an
  empty `method_at`. S1 moves every stand-in's Symbol hash to the canonical function (their other
  values' hashes may stay as they are), so that every completer, the probes and `ImageView` agree.
- **The builder** (`mt_boot::lower`, which writes the table after everything it interns): every
  Symbol is completed already, so its hash is its `H1`; the table is filled in the Symbols' byte
  order (so two builds stay byte-identical) at the rehash rule's capacity. A built image has no
  tombstone: the save's collection may make some, which a format-2 image may carry.
- **Readers**: `ImageView::symbols` answers the live entries in slot order and `find_symbol`
  becomes a probe (it is a linear scan today, below), hashing with the image header's salt.
- **The loader** validates the table as it validates the rest (ADR-005's M1a notes: "`load`
  validates everything"): the shape, **each Symbol's stored hash equal to the hash of its salt and
  bytes**, each Symbol reachable from its home slot without an empty slot between, `SIZE` and
  `TOMBSTONES` equal to the counts, the load factor; a violation refuses the image. The hash check
  reads every Symbol's bytes once, a few milliseconds at application size beside the open's
  0.19 s. *Amended 2026-12-22 (RV-S1's findings 2 and 3):* every completed Symbol is checked, in the
  table or not, for its name's hash and UTF-8; an image has a table; and the table, its array and
  the image root are the runtime's own mutable objects, never values (the notes of slice WS-S1,
  departure 4).
- **Adversarial names.** The hash is 32 bits of a 64-bit mix seeded by the image's salt, which an
  image carries in its header (the shipped kernel's is public). A program that interns names an
  attacker chooses — `asSymbol` of request text — can be fed names that share a home slot, and
  linear probing then degrades to a scan of the cluster, for insertions and for lookups alike: O(n)
  for n such names, where today's lookups stay O(log S) under any names and only the insertion is
  O(S). Correct throughout. Accepted as such; a server that interns untrusted text is built
  with its own salt (`manytalk build --salt`), and the forcing tests below hold the bound.

### C. What changes, reader by reader

| Place | Today | With option 2 |
|---|---|---|
| `mt-interp` `runtime.rs`: `find_symbol_bytes`, `search_symbols`, `intern` | binary search, sorted insertion with the shift | probe; insertion with growth and rehash; the hash computed once and handed to the completion |
| `mt-boot` `live.rs`: `symbol_table`, `search_symbol`, `intern_symbol` | the same, the live compiler's | the same change; one shared probe function with `mt-interp`'s, in `mt-heap` (both depend on it) |
| `mt-boot` `lower.rs` (the builder) | the sorted array, built last | the hashed table, filled in byte order |
| `mt-boot` `inspect.rs` (`ImageView::symbols`, `find_symbol`, `method_at`) | "in table order (byte order)"; `find_symbol` copies every entry and compares bytes, O(S) a call | the live entries; `find_symbol` a probe |
| `mt-heap` `gc.rs` (`SymbolTable::find`, the weak pass), `compact.rs`, `slide_oracle.rs` | compaction in order, `SIZE` lowered | tombstones, the new `nil` in every empty slot, `SIZE` and `TOMBSTONES` written; `SymbolTable::find` checks `SLOT_COUNT` 3 |
| `mt-heap` `reform.rs` (the re-form's mark finds the array, `:542`; the `frozen-verify` count of the region's table entries, `:807`) and `verify.rs` (`region_table_symbols`, `:969`) | iterate the entries `0..SIZE` | iterate every slot, skipping `nil` and tombstones |
| `mt-interp` `traits.rs` (`StubValues`), `tests/common/mod.rs`; `mt-boot` `values.rs` (`TestCompleter`) | a Symbol's hash by FNV with the class index | the canonical Symbol hash |
| `mt-heap` `image.rs` | format 1 | format 2 (section F); the table's validation in `load` |
| `Symbol` primitives (`stringAsSymbol`; `primitives/text.rs`) and the runtime's ~60 `intern` calls | through `intern` | unchanged callers |
| The JIT (`mt-jit`) | reads no symbol table (selectors are literal oops) | nothing |
| Tests: `mt-heap` `tests/properties.rs`, `slide_tests.rs`; `mt-interp` `tests/executor.rs` (the table's growth), `tests/common/mod.rs` (the test images' table) | build and read the sorted form | the hashed form, through the shared functions |
| `manytalk` `test.rs` (`DECIDING` through `find_symbol`), `build.rs` (the load step through `method_at`) | O(S) per call | a probe |

### D. The slices

1. **S1, the table** (L; `mt-core` layout, `mt-heap`'s shared probe and the collector's pass,
   `mt-interp`'s `intern`, `mt-boot`'s live compiler, builder and `ImageView`, the stand-ins'
   Symbol hash, the loader's validation, image format 2 with ADR-039's dictionaries — section F —,
   the re-form's rebuild of the table and the count of the weak pass's share — section H —, the
   tests): the forcing tests below; `scripts/check.sh`; the counts of this record taken again on the
   slice's build (the evidence's table, before and after), untimed.
2. **S2, the hold** (S; documents): the timed rows of section G against main, on the release Mac.
   Read on 2026-12-22 (the notes of slice WS-M3).
3. Before either, as fixes of their own that need no format change: F22 and F23 below, which slice
   WS-K94 fixed. No stopgap in the 0.8 series (D201 (3)): option 1b is closed.

### E. Forcing tests

Every test forces its condition whatever the corpus's size (the administrator, 2026-12-08):

- **Sizes.** A table driven through 2^20 insertions of fresh names by the shared probe functions on
  a test heap: every name found afterwards, `SIZE` exact, the live entries and tombstones never
  past half the slots, each rehash into at least four times the live entries (counted); and an
  insertion's probes bounded (the mean under 3 at every size, counted, not timed).
- **The collector.** 100 000 Symbols interned, half of them held, a collection: the held ones found,
  the dropped ones absent and their slots tombstones, `SIZE` and `TOMBSTONES` exact; the same
  across a sliding compaction and a frozen region's re-form; a name interned again after its
  Symbol was dropped answers a new Symbol `==` to every later one of that spelling (§1.1).
- **Tombstones.** A table filled with tombstones to its rehash point by alternating interning and
  collections: the next insertion rehashes, lookups stay correct throughout, no probe sequence
  passes the capacity.
- **Churn at the threshold.** A steady live set at every size from 1 to 2^16, one Symbol dropped
  and one interned per collection, 50 000 rounds each, the live set placed just below and just
  above each rehash point: the rehashed entries an insertion bounded (amortised under 2) and the
  slots a live entry bounded (at most 8, and at least 2 after any rehash), counted — the test that
  doubling and "twice the need" both fail.
- **One hash.** Symbols completed by each completer — the shipped values, `StubValues`,
  `TestCompleter`, the tests' image builder — found by a probe hashed from the name; an image whose
  stored Symbol hash differs from the hash of its salt and bytes refused at load.
- **Hash collisions.** Names found at test time whose semantic hashes are equal under a fixed salt
  (a search over generated names; 32 bits fall to a birthday search of about 2^16 names), and
  names that share a home slot at the table's capacity: all interned, all found, distinct Symbols;
  a cluster of 10 000 such names interned and looked up with its probes counted (linear in the
  cluster, never a hang).
- **Long names and many near-identical ones.** 100 000 names of 1 000 bytes that differ only in
  their last byte, and names of 1 MiB: the bytes compared once per probe whose hash matches
  (counted), against about 18 full-prefix comparisons a lookup today.
- **Concurrency.** Workers interning overlapping name sets at once under `--parallel` with
  collections forced (`MANYTALK_GC_STRESS`): every spelling one Symbol, none lost, as
  `Interpreter::intern`'s existing race test checks for the sorted table.
- **Images.** Two builds byte-identical; a format-2 image's table validated at load and a crafted
  one (a Symbol beyond an empty slot of its probe sequence, a wrong `SIZE`, a wrong stored hash)
  refused; a format-1 image refused with the rebuild message (section F); the empty slots hold the
  current `nil` after a collection, a compaction and a re-form.
- **Loads at size.** The size sweep's `c30000m10` point: 1 000 classes through `PackageManager`
  (this record's `lp`) with the interning moves counted — zero —, and the run's outcomes unchanged.

### F. Image format 2 and the migration

One story for this record and ADR-039:
[ADR-039 G](ADR-039-method-cache-and-hashed-method-dictionaries.md#g-image-format-2-and-the-migration-one-story-for-adr-038-and-adr-039).

### G. Holds I would take

No choice above hangs on a timed number: option 2 removes an O(S) term, and what it costs where
nothing grows — a hash in place of a binary search on every lookup by name — is read in S2's hold
against main at L0 and L1 on the release Mac: the `interp` rows of `platform_costs` (no row moves:
none interns), the reference suite's wall, and three rows written for it (`asSymbol` of an existing
name, of a new name, and a class through `PackageManager`) at today's size and at `c30000m10`,
under D55's floor, about 30 minutes. *Read on 2026-12-22*: every one of them level or faster but
two interpreter rows at 1 to 2 % (the notes of slice WS-M3).

### H. Selectors and class names at a full collection (D201 (2))

The administrator: "Symbols shall be collected (as we never know what an application will do with
them). But we may restrict the collection of method selectors and Class names to a full GC if that
helps." What a full collection is in this heap, and where the restriction helps:

- **The collections there are.** Zoning's young zone (ADR-033 stages I and T) is not built, so
  every global stop collects the whole semispace — the parallel copy (ADR-032) or, when
  `--gc-compact` says so, the sliding compaction (ADR-034): each is a full collection of the
  semispace, and each runs the table's weak pass. The process-local young space's local
  collections (ADR-037) are the only partial ones; they never read the table, and no Symbol lives
  in a local space (interning allocates for the runtime, outside every attempt, at no audited local
  site, ADR-037 B). The frozen code region (ADR-033 stage C, on by default) is collected only at a
  re-form (G.7), its own full collection: a Symbol in the region is kept by every other collection
  (`gc.rs`'s `settle_symbols`: "a Symbol in the frozen region is always kept") and dropped by a
  re-form whose mark finds nothing but the table holding it.
- **The restriction is in place already, broader.** The load lays every Symbol of the image into the
  region — the selectors and class names of every method and class it holds, its literal Symbols
  too —, and a re-form folds into it the live Symbols of code loaded since. So with the region on,
  a selector or a class name of code that was in the image or has been folded is collected only at
  a re-form; the global collections drop the Symbols interned at run time and not yet folded. With
  `--gc-frozen-code off` every Symbol is collected at every global collection, as today.
- **What more a restriction would buy.** (i) *Fewer tombstones*: a selector or a class name dies
  only after its method or class is removed, which is rare; restricting the semispace's ones to a
  re-form would need a mark on the Symbol (a header bit) for that rare case — not taken. (ii) *A
  cheaper weak pass*: the pass reads every slot at every global collection, 2^k of them; a slot
  holding a region Symbol costs an address compare and no load (as today), so the pass is a
  sequential read of the array — at application size 2 097 152 slots, 16 MiB, against a copy of a
  live heap of 125 MB and more. Only a second table would let ordinary collections skip the
  region's Symbols altogether: a region table rebuilt at each re-form and a run-time table swept at
  every global collection, a lookup probing both — two probes for every new name, the re-form
  moving entries between the tables. (iii) *Probes that never meet a selector's tombstone*: the
  re-form, which walks the region anyway inside its stop, rebuilds the table at the rehash rule's
  capacity with no tombstone, so between re-forms tombstones come only from Symbols interned at run
  time.
- **Recommended, and folded into S1:** (a) the region's rule kept — a region Symbol is kept by every
  global collection and dropped only at a re-form, which is D201 (2)'s full collection for every
  selector and class name in the region; (b) the re-form rebuilds the table without tombstones;
  (c) the weak pass tests region membership by address before any load; (d) S1 counts the weak
  pass's share of a global stop at application size (its slots and its time in the collection's
  phase log, `gc-log`): above 5 % of the stop, the second table becomes a follow-up of its own; no
  header bit for the semispace's selectors and class names.
- *Amended 2026-12-22 (slice WS-S3; the integrator's ruling on S1's counts):* the share was above
  5 % at every size, and the follow-up is another one than (d) named: **the pass is split over the
  collection's threads**, which the hashed table allows and which serves the semispace's Symbols
  too (the notes of slice WS-S3); since slice WS-S3b no thread copies the array beside it. **The
  measure is a collection's pause, not the share** (the integrator, 2026-12-22): with the array's
  cost counted the share stays above 5 % (the notes of slice WS-S3b), and it says nothing about
  whether a program waits longer than it did. The hold compared the pauses with main's before 0.9.0,
  in today's image and at 30 000 classes, by a rule fixed before it: a second table is off unless
  p99 is longer by more than 5 % at either size.
- *Read 2026-12-22 (slice WS-M3):* C's p99 is 1.032 of what it was in today's image and 0.920 at
  30 000 classes, so **no second table is built**. The median pause of today's image did grow, by
  7.5 % or 0.024 ms; at 30 000 classes it shrank by 8 %. Pooled over all its runs, today's image's
  p99 is 1.18: its cause is the number of threads planned, which counts the table's array among the
  live words, and not the pass, so no second table is needed to cure it (the notes of slice WS-M3;
  slice WS-S3c). Read again that evening with slice WS-S3c in the tree: the median 1.054, the runs'
  p99 1.004 and the pooled p99 1.060, flagged against its limit of 1.05 (the same notes).

## Consequences

- Interning and lookup by name are O(1) expected at every size; a class's load at application size
  falls from about 78 to about 23 ms in this build, and the lock is held for a few probes but for a
  rare rehash (10 to 30 ms at application size).
- The table needs 4 to 8 slots a live Symbol at a rehash (4 when it grew by insertions alone), 2 at
  the least between rehashes: about
  12 MiB more than today at application size.
- The collector's weak pass reads and writes every slot (2^k) instead of the live entries, writes
  tombstones instead of compacting and computes no hash; over a large table the collection's threads
  share it (slice WS-S3).
- One hash function for Symbols in every completer, the stand-ins included.
- The image format moves to 2 (with ADR-039's dictionaries); format-1 images are refused and
  rebuilt (ADR-039 G).
- The table's order is no longer the names' order. Nothing reads it in order but `ImageView`'s
  listing, which no tool shows sorted by the table (the tools sort their own lists).
- A hostile name set can still cost O(n) per insertion and per lookup in its cluster (section
  B): insertions no worse than today, lookups worse than today's O(log S).

## Evidence

**How the counts were taken.** A counting patch on main 86601f54, never merged (a local branch of
the slice's scratch): atomic counters in `Interpreter::intern`, `find_symbol_bytes`,
`search_symbols`, `LiveHeap::intern_symbol` and `search_symbol` (calls, Symbols found and new,
entries moved, probes, bytes compared), reported at exit; the release profile with the measuring
feature `placement` (ADR-039's simulations). Images built by that binary from main's corpus and
from the size sweep's padding (`size_sweep.py padding`). The doits ran under `manytalk run` (the
reference executor), their work in a future; wall times are untimed, read on a machine other work
shared, for scale only. Each count is the doit's minus an empty doit's.

The doits: `lc`, 1 000 classes defined, sealed and bound under `IdentityObject` (`Behavior
primDefine:`, as WS-K81's load); `lm`, 2 000 methods compiled and installed into one new class;
`lp`, a package and 200 classes through `PackageManager apply: (ClassSave …)`, each with 10
methods of their own selectors and literal Symbols, a `printOn:` and a class-side constructor;
`intern`, 2 000 new names interned before every entry (`'AAA…'`) and 2 000 after every entry
(`'zzz…'`).

| Point | Symbols | `lc`: moves a class, ms a class | `lp`: interning calls a class (runtime + live), new, moves, ms a class | `lm`: moves a method, ms a method | `intern`: front, end (ms per Symbol) | probes a lookup |
|---|---|---|---|---|---|---|
| `c0` | 13 655 | 24 887; 0.74 | 138 + 112, 23, 125 197; 19.7 | 4 892; 0.97 | 0.26, 0.051 | 13.4 |
| `c1000m4` | 19 656 | 36 889; 0.83 | 138 + 112, 23, 221 250; 21.6 | 8 897; 1.0 | 0.19, 0.017 | 13.9 |
| `c10000m14` | 173 656 | 344 889; 3.0 | 138 + 112, 23, 3 386 700; 48.7 | 145 051; 2.2 | 1.58, 0.017 | 17.0 |
| `c30000m10` | 373 656 | 744 889; 5.6 | 138 + 112, 23, 7 148 500; 78.3 | 305 251; 3.4 | 3.09, 0.015 | 18.1 |

- **The shift's share** of a class's load through `PackageManager`: about 5 % today, 8 % at
  `c1000m4`, 54 % at Pharo size, 71 % at application size (moves × 7.8 ns over the class's time);
  the class's time without it is 19 to 23 ms at every size. These are the doit's places: its names
  (`s0S0Pkg…`) sort just before the padding's `sweepPad…` selectors, so an insertion moved 83 % of
  the table at application size (310 800 of 373 656); at an average place, half the table, the
  share would be about 60 % there and about 40 % at Pharo size. `lc`'s names (`S0Load…`) sort
  before them too. `classDefine` alone (`lc`): its two new Symbols — the class's name, which the
  doit interned, and one the definition interns through the live compiler — account for the whole
  growth from 0.74 to 5.6 ms (6.8 ns a moved entry).
- **A moved entry** costs 8.2 ns in `intern`'s worst case ((3.09 ms − 0.015 ms) / 374 591 moves at
  application size), 6.8 ns in a class's definition (`lc`).
- **The reference suite** (today's image, 2 462 tests): 478 620 runtime interning calls of which
  1 529 inserted, 6 042 live ones of which 206 inserted; 491 040 searches of the table, 12.8
  probes and 3.5 bytes compared a probe on average; 17 million entries moved in all — negligible
  at this size, which is why the suite never showed F8.
- **The bootstrap fixpoint** (`verify --fixpoint`, the in-image compiler over every method; on a
  second build machine): 357 858 interning calls at 1× and 497 859 at Pharo size, one insertion
  each — lookups of existing names, 13.0 and 16.5 probes a search (44.7 million bytes compared at
  Pharo size), which option 2 takes to about 1.5 probes and one comparison of the bytes.

## Findings beside the question

Two size edges this round met on the way, outside F6 and F8; reported to the integrator for the
audit's table. Slice WS-K94 fixed both; they stay here as found.

- **F22: `build --project` cannot build an application of 4 000 classes.**
  `SystemDictionary >> kernelClassesUnder:except:into:` (ADR-035 B.7's `bootstrapExcept:`) tests
  every class it visits with `applicationClasses anySatisfy: [ :each | each == aClass ]`, a scan of
  every application class: O((K + A) × A) for K kernel and A application classes. An application
  of 1 000, 2 000 and 3 000 classes (4 methods each) boots in 0.55, 1.71 and 3.45 s, and one of
  4 000 fails the build: "Smalltalk bootstrapExcept: exhausted the step budget". The walk is the
  cause by the code and the growth (not profiled). The fix is S (an `IdentitySet`, or the classes
  marked), no format change.
- **F23: the load step's `ImageView::method_at` is O(S) per method.** `build --project`'s load step
  asks `method_at` for every application method before installing it (ADR-035 B.7's check that it
  is absent), and `ImageView::find_symbol` copies the whole symbol table and compares bytes: O(M ×
  S) for M methods. The load step took 0.71, 1.94 and 3.11 s for 4 000, 8 000 and 12 000 methods.
  Today's table is sorted, so a binary search fixes it without option 2 (S).

## Decisions (D201, 2026-12-17)

The administrator's words, at about 13:56, answering this record's questions and ADR-039's:

> "A change in the image format can happen all time with reason. The question is rather on whether
> to still suppor loading an older format. We can refrain from doing so until the first version
> 1.0 (no beta). Symbols shall be collected (as we never know what an application will do with
> them). But we may restrict the collection of method selectors and Class names to a full GC if
> that helps. No need for any interim speed-up in the 0.8 that 0.9 will fix anyway. Yes, we should
> clear only the affected cache entries on method changes, but does not necessarily have to go to
> 0.8. method cache size: Im am fine with the defaults, but this would call for another CLI
> parameter for an override."

1. **The format change** (question 1): option 2, image format 2 — "A change in the image format can
   happen all time with reason." Older formats are not loaded before 1.0 (ADR-039 G).
2. **Weak Symbols** (question 2): weak — "Symbols shall be collected" —, selectors and class names
   collected at a full collection where that helps: section H.
3. **F22 and F23** (question 3): fixed by slice WS-K94 before 0.9, outside D201.
4. **Option 1b** (question 4): no — "No need for any interim speed-up in the 0.8 that 0.9 will fix
   anyway."

## Implementation notes (slice WS-S1, 2026-12-22)

Slice WS-S1 built sections B, C, E, F and H and ADR-039 G's move of the format on main 2b46449a;
ADR-039's dictionaries, slice WS-M1's, share the two version numbers (image format 2, runtime layout
12).

**The parts.**

- **`mt_heap::symbols`** is the one module that knows the layout: `slots_for` (the rehash rule),
  `has_room` (the load factor), `places` (the builder's placing), and on the shared heap
  `symbol_hash`, `find_symbol`, `insert_symbol`, `symbols` and the loader's `validate`. The
  interpreter's `intern` and `find_symbol`, the live compiler, the builder and `ImageView` call it;
  none probes on its own. `insert_symbol` answers what the caller must do next: the Symbol interned
  (its own or the one another worker interned meanwhile), or the slots of the array to allocate —
  outside the lock — before it asks again.
- **One hash**: `mt_heap::symbol_hash(salt, bytes)`, with the mixer in `mt-heap` and re-exported by
  `mt-values`, since the loader and the probes stand below `mt-values`. `intern` computes it once
  and completes the Symbol with it. The builder of `mt-boot`, `TestCompleter` and the tests' images
  use it for Symbols; `StubValues`, which knows no classes, for every byte value.
- **The collectors.** The copy, the serial oracle and the compaction write a tombstone for a dropped
  Symbol and the new `nil` in every empty slot, and move no entry. A re-form's copy rebuilds the
  table.
- **The refusal** of an image of format 1 names the path and the remedy (ADR-039 G, ADR-005's
  notes), at `run`, `test`, `serve`, `mcp`, `verify` and `inspect`.

**Where the slice departs from the text above, or says more.**

1. *The layout is 12*, not 11, which slice WS-PF6 took for the RESIZED bit (D205).
2. *A re-form never lengthens the table.* It rebuilds it in the rule's slots for the Symbols the
   mark found live, at most the current ones: the array is copied into the semispace whose room the
   re-form has already tested. A table that stays shorter than the rule asks for is rehashed by the
   next insertion that needs it.
3. *An insertion at the threshold rehashes even where a tombstone lies on its way*, as section B
   says; reusing the tombstone there would save one rehash and add a case to the rule.
4. *The loader refuses more*: an entry that is no completed byte value of the class Symbol, and one
   spelling twice. Since the review RV-S1 (findings 2 and 3) also: a table, a `SYMBOLS` array or an
   image root that is a value — the frozen region takes every completed value (ADR-033 G.1), so such
   a table would be weak no longer and its entries left dangling —; an image root that is no
   special-objects array of its length, and a slot 5 that holds no table, both of which had skipped
   the validation (a heap saved without an image root, a test's, has none to validate); and any
   completed Symbol, in the table or not, whose name is not UTF-8 or whose stored hash is not its
   name's. No session saves such a Symbol: `mt-values` completes every one, with that hash, and
   refuses other bytes.

   *What it accepts*: a completed Symbol outside the table, whether the table holds its spelling or
   not. A program makes one with `Symbol basicNew:`, `basicAt:put:` and `complete`, so an image a
   running session saves may hold it (today `build` alone saves). It is harmless, in the image as in
   the session: Symbols are `==` by their bytes (§1.1), a probe reads the table's entries alone, and
   interning the spelling, or binding a global by the copy (slice WS-K76), answers or takes the
   table's Symbol.
5. *The weak pass takes one branch for an empty slot and a region Symbol together*. Written with a
   branch each it took twice the time at application size, the two alternating as the hashes fall.
6. *"Every size from 1 to 2^16"* (section E, churn) is run as 50 000 rounds at every live set of 2^k
   and one below and above it for k from 0 to 16, on the shared functions with the drops made by
   hand; as arithmetic over the rule at every live set between; and with real collections at small
   live sets. The cluster of 10 000 names is made of names whose home slots fall in one window of 64
   slots, since 10 000 names of one home slot take a search of hundreds of millions.
7. *`gc-log`* gains `symbol_slots` beside `symbols_ns`.

**The counts, before and after.** The evidence's doits and points, the evidence's counting patch on
2b46449a and its counterpart on the slice (neither merged), untimed. "Before" and "after" are
entries moved an operation; the slots read are the mean over the doit's searches, hits and misses
together.

| Point | a class (`lc`) | a method (`lm`) | a class through `PackageManager` (`lp`) | a new name (`intern`) | read a search: before | after |
|---|---|---|---|---|---|---|
| `c0` | 25 011 → 0 | 4 917 → 0 | 125 852 → 0 | 7 325 → 0 | 13.4 | 1.2 to 1.4 |
| `c1000m4` | 37 013 → 0 | 8 923 → 0 | 221 904 → 0 | 10 326 → 0 | 13.9 | 1.1 to 1.2 |
| `c10000m14` | 345 013 → 0 | 145 077 → 0 | 3 387 354 → 0 | 87 326 → 0 | 17.0 | 1.1 to 1.2 |
| `c30000m10` | 745 013 → 0 | 305 277 → 0 | 7 149 154 → 0 | 187 326 → 0 | 18.1 | 1.1 to 1.2 |

- **1 000 classes through `PackageManager`** at `c30000m10` (section E's load): 23 003 Symbols
  interned, 0 entries moved, 0 rehashes, 312 926 slots read by 275 098 searches; before, 7 171
  million entries moved. No other step of the load is counted here; S2 times it.
- **The reference suite** (today's image): 500 896 searches read 562 760 slots and compared 497 444
  entries' bytes, where 500 898 searches made 6.5 million comparisons. **The bootstrap fixpoint**:
  360 021 searches, 402 276 slots, 2.8 million bytes compared against 14.4 million.

**The weak pass's share of a global stop** (section H (d)). Counted with the `gc-log` build, eight
requested collections a run, the parallel executor, on a machine other work shared, two rounds:
ratios of one stop, no timed reading. The medians' range:

| Point | Slots | the region on: before | after | `--gc-frozen-code off`: before | after |
|---|---|---|---|---|---|
| `c0` | 65 536 | 6 to 11 % | 10 to 21 % | 12 to 13 % | 18 to 46 % |
| `c10000m14` | 1 048 576 | 9 to 10 % | 21 to 22 % | 31 to 32 % | 52 to 59 % |
| `c30000m10` | 2 097 152 | 7 to 8 % | 20 to 22 % | 38 to 41 % | 63 % |

It is **above 5 % at every size**, so section H (d)'s follow-up is due. It was above 5 % before the
slice too: the pass is one thread's while the copy is up to sixteen's. The slice's pass reads 2^k
slots where the old one read `SIZE` entries (about 1.8 ms against 0.6 at application size, for scale
only), and without the region it loads the Symbols' headers in the order of the hashes, where the
order of the names was nearly the builder's allocation order (about 16 ms against 5; the cause read
from the code, not profiled). The array's own copy grows as well, 16 MiB for 4. A second table, as
section H proposes, spares the pass the region's Symbols only. **The slice proposes another form
first**: a slot of the hashed table depends on no other, so the pass can be split over the
collection's threads, which the sorted table's compaction in order did not allow, and that serves
both settings (built since: the notes of slice WS-S3 below).

**The forcing tests** (`crates/mt-heap/src/symbol_tests.rs` unless named). Those of the table's
module cannot be built on the base, which has no shared functions; each was seen failing under a
seeded defect instead.

| Test | What it forces | Seen failing under |
|---|---|---|
| `a_million_names_are_interned_by_probes_that_stay_short` | 2^20 insertions: every name found, the counts exact, at most half in use, each rehash into four slots for each entry it moved, under 3 slots an insertion | twice the need, doubling, one Symbol more counted, three quarters full, bytes compared always |
| `every_collector_drops_what_nothing_holds_and_moves_no_entry` | 100 000 Symbols, half held, by the copy and the compaction: tombstones and the new `nil` in place, a dropped name interned anew | a dropped slot left `nil` (in each collector), an empty slot keeping the old `nil`, a probe that ends at a tombstone |
| `a_re_form_drops_the_regions_symbols_and_rebuilds_the_table`, `a_re_form_brings_an_emptied_table_down_to_the_least_one` | a re-form's rebuild, without tombstones | the table not shortened, made too short, a region Symbol not counted |
| `tombstones_fill_the_table_to_the_rehash_that_clears_them`, `churn_at_every_rehash_point_…`, `the_rehash_rule_is_amortised_at_every_live_set`, `churn_under_collections_…` | the threshold, under 2 entries rehashed an insertion, 2 to 8 slots a live entry | twice the need, doubling, tombstones not counted |
| `names_of_one_hash_are_distinct_symbols`, `a_cluster_of_ten_thousand_names_costs_probes_linear_in_it`, `near_identical_long_names_are_compared_once_a_lookup` | equal hashes, a cluster, names of 1 000 bytes and of 1 MiB; the comparisons counted | a hash match taken for the name (it never ends), bytes compared always |
| `an_image_with_a_table_no_probe_can_trust_is_refused`, `a_saved_table_is_loaded_as_it_was` | each fault of the loader's list crafted into an image | each of its checks removed in turn, and the call |
| `an_insertion_takes_the_first_tombstone_of_its_probe_sequence` | a probe over two tombstones, around the table's end too | no tombstone taken again; the last one taken |
| `nothing_reads_or_changes_the_table_without_the_symbol_lock`, `threads_inserting_the_same_names_get_one_symbol_a_spelling` | each operation waits while another thread holds the lock; eight threads, 3 000 names | the lock left out of the lookup, the insertion, `symbols` |
| `a_model_of_the_table_holds_over_every_collector` | names held, dropped, collected and re-formed at random, 20 configurations | a re-form's slots not bounded by the table's, or by half of them; its hash read at the Symbol's old place |
| `an_images_symbols_outside_the_table_are_loaded_when_a_completion_could_leave_them` | a program's copy of a Symbol, its spelling interned or not | the hash or the UTF-8 not checked, or in the table alone |
| `mt-boot` `image_round_trip.rs`: `the_live_compiler_interns_through_a_rehash` | the live compiler's own growth of the table, twice | its rehash refused |
| `mt-interp` `executor.rs`: the table's growth and its tombstones under concurrent interning and collector stress | one Symbol a spelling, none lost, at four workers | an insertion without the second look under the lock |
| `mt-interp` `interp.rs`, `mt-boot`'s `heap_builder` tests and `image_round_trip.rs` | one hash in every completer; the builder's placing; two builds byte-identical | FNV in `StubValues`, in `TestCompleter`; the names' order kept |
| `manytalk` `cli.rs`, `lookup.rs` | an image of format 1 refused by each command; a stale default image | the version not compared; the default image not looked at |

On the base itself fail the tests that name the format (`cli.rs`, `lookup.rs`,
`image_round_trip.rs`, `mcp.rs`): it reads format 1. `executor.rs`'s first test is the base's, on
the hashed table.

## Implementation notes (slice WS-S3, 2026-12-22)

Slice WS-S3 split the symbol table's pass over the collection's threads, in the copy and in the
compaction (section H (d) as amended).

**What it is.** One more phase of the collection's job (ADR-032 A.3), after the last one that copies
or marks: the leader cuts the array's slots into a range for each thread and opens the phase with
them; the threads take the ranges through the donation deques, settle 8 192 slots at a time, and
give half of a range away while another thread is idle; the leader adds up what they kept and dropped and
stores `SIZE` and `TOMBSTONES`. No thread and no wait is new. `mt_heap::gc::SymbolPass` holds what
the two collectors share.

**The order.** Three things have to hold, and the phases give them:

1. *Every thread sees every survivor.* A Symbol lives when its header holds a forwarding address, or
   when its bit is set. The thread that stored either did so while it was counted busy in an earlier
   phase, and lowered the busy count after it (a release); the leader read that count at zero (an
   acquire). Or the leader stored it itself between two phases, for a root or a value the weak
   policy kept. Then it published the pass's phase in the same word (a release), and a helper joins
   the phase by a compare-and-swap of that word (an acquire). The pass's own loads are relaxed.
2. *The pass cannot begin before the last copy.* Until the ephemerons' fixpoint is done a Symbol not
   yet reached looks like a dead one. The leader opens the pass's phase once the fixpoint's last
   phase has ended — no thread busy, every helper out of it —, and the pass reaches no object, so no
   copy follows it.
3. *The pass cannot end after the release.* The leader leaves the phase once no thread is busy and
   every helper that joined has left, and a thread settles and counts while it is busy; the arrays
   and headers are given up later still, when the job is retracted, which waits until no helper is
   inside it.

`copy_model.rs` checks them: its model of consecutive phases now carries what each thread has seen,
handed on by the releases and acquires alone (its properties V and T), with four seeded defects —
the pass opened beside the last copies, the phase published without a release, joined without an
acquire, the counts summed before the phase's end. (The leader's own stores between the phases, and
what slice WS-S3b's pass reads and leaves, are in it since that slice.) In RV-S3's review no run
failed with these orderings relaxed: the model alone guards them.

**When it is shared.** A table is shared where every thread of the collection has at least a piece
of it, 8 192 slots: today's 65 536 at up to 8 threads, 131 072 at up to 16. It is a count of slots
and threads, so a seed repeats. It was chosen by reading the pass both ways in one process, on
tables of 8 192 to 524 288 slots at 4, 8 and 15 threads, in both collectors (untimed `gc-log`
medians of 60 collections, for scale only): a phase costs about 4 µs a thread to open and to leave,
what one thread takes for some 5 000 slots of the region's Symbols.

| Slots | Threads | The leader alone | Shared | The rule |
|---|---|---|---|---|
| 8 192 | 4 | 6 µs | 11 µs | alone |
| 32 768 | 4 | 23 µs | 14 to 16 µs | shared |
| 32 768 | 8 | 23 µs | 29 to 32 µs | alone |
| 131 072 | 8 | 91 µs | 46 to 54 µs | shared |
| 131 072 | 15 | 91 µs | 82 to 86 µs | shared |
| 524 288 | 15 | about 450 µs | 140 µs | shared |

(The copy with the region on.) The piece's size matters little: 2 048, 4 096 and 8 192 slots read
alike. Letting only some of the threads join a small table's phase gained at 15 threads and 131 072
slots (85 to 68 µs) and nothing in today's image, and was left out: it is one more condition in the
job's protocol.

**The share of a global stop.** Counted as S1 counted it, with the `gc-log` build: 40 requested
collections a run, the parallel executor, the shipped choice of threads (mostly 8), three rounds on
a machine other work shared; ratios of one stop, no timed reading. The base is the slice's own with
S1's fixes and ADR-039's dictionaries, its images the same. The medians' range:

| Point | Slots | the region on: before | after | `--gc-frozen-code off`: before | after |
|---|---|---|---|---|---|
| `c0` | 65 536 | 11.2 to 11.4 % | 8.2 to 8.8 % | 11.5 to 12.0 % | 5.7 to 5.9 % |
| `c10000m14` | 1 048 576 | 24.7 to 24.9 % | 5.7 to 5.8 % | 37.1 to 38.3 % | 8.6 to 9.1 % |
| `c30000m10` | 2 097 152 | 23.2 to 23.6 % | 4.5 to 4.8 % | 46.4 to 46.9 % | 10.2 to 10.3 % |

*The cut moved.* S1's table above counted the helpers' end, the wait until every helper has left the
job, in the pass; `gc-log`'s field `join` was documented to hold it and holds it now, in both arms
here. With `join` (and the chunks' merge in it) added the shares are, before and after: 14.7 to 15.1
and 11.2 to 12.8 % at `c0`, 25.4 to 25.6 and 6.6 to 6.8 % at `c10000m14`, 23.5 to 24.0 and 4.9 to
5.3 % at `c30000m10`, the region on. That wait is every parallel collection's, whatever the pass
does.

*A table grown at run time* (today's image with names interned and held, 8 threads, two rounds; its
length by the amended rule of section B, half the old one's at the first and the last):

| Names more | Slots | the region on: before | after | off: before | after |
|---|---|---|---|---|---|
| 20 000 | 131 072 | 30 to 32 % | 12 to 13 % | 22 % | 7 % |
| 60 000 | 262 144 | 41 to 42 % | 13 % | 34 to 35 % | 10 % |
| 120 000 | 524 288 | 44 to 45 % | 13 % | 35 % | 9 to 10 % |

*The compaction* (`--gc-compact always`, 8 threads, two rounds): 10 to 12 % to 3.4 % at `c0`, 21 to
22 % to 2 % at `c10000m14`, 20 to 22 % to 1.5 % at `c30000m10`; with the region off 5 to 6 % to 3 %,
11 to 12 % to 2.4 % and 7 % to 1.2 %.

**What is left, and why.** The region on, the copy's pass is within section H (d)'s 5 % at
`c30000m10`, a little above it at `c10000m14` and above it at `c0` and for grown tables; the region
off it is above it at every size; the compaction's is within it everywhere. Three causes, read from
the counts beside the shares:

1. *Today's image.* The pass takes some 35 µs of a stop of 0.4 ms. Eight threads have 8 192 slots
   each, and opening and leaving the phase costs about as much as settling them.
2. *The large tables.* Eight threads take a sixth of the one thread's time at `c30000m10` and an
   eighth with the region off: they read and write 16 MiB of slots, more than a core's cache holds.
   The memory's bandwidth is the likely limit; it was not profiled.
3. *Symbols outside the region*, all of them with the region off and the grown tables' new ones. The
   pass loads each one's header, anywhere in from-space, where a region Symbol is told by its
   address.

The threads must also get a processor: in a round beside a burst of other load the shares after were
9 to 17 %. A second table (section H) would take the region's Symbols out of the pass, nearly all of
them in a built image, and leave the rows with the region off and the names interned at run time as
they are; it is not built (section H (d) as amended).

**The re-form stays serial.** A frozen region's re-form rebuilds the table, and its rebuild places
each Symbol by those placed before it: another algorithm, not this pass on more threads. Its share
of the re-form's stop is 2.9 % at `c0`, 13.6 % at `c10000m14` and 18.6 % at `c30000m10` (0.3, 4.5
and 11.9 ms of 10, 32 and 65 ms, for scale only; counted before S1's fixes and ADR-039's
dictionaries), above 5 % at application size. Only `RuntimeDiagnostics collectCodeGarbage` leads
one, by hand. **An open item** (docs/maintain/roadmap.md): a rebuild on the collection's threads.

**Beside the question: the array's own copy.** Every copy moved the table's array first, on the
leader alone, before the threads had work: 36 µs at `c0`, 570 µs at `c10000m14` and 1 165 µs at
`c30000m10` (for scale only, counted with the re-form's), about a quarter of the stop at the last
and several times the shared pass. The shares above leave it out. Slice WS-S3b took it away (the
notes below).

**The forcing tests** (`crates/mt-heap/src/symbol_tests.rs`; the model in `mt-conformance`). Every
table is shared in them through a seam of the test build (`share_symbols_here`), whatever its size.
Each was seen failing under the defects beside it, in the copy and in the compaction where both hold
the step; those marked † ended the process, at the run-time check that the pieces add up to the
table's slots or at a word that is no object's address, and were caught again with that check taken
out.

| Test | What it forces | Seeded defects it caught |
|---|---|---|
| `the_shared_pass_settles_every_table_as_the_serial_copy_does` | every slot, `SIZE`, `TOMBSTONES` and the Symbols dropped, against the serial copy's: 8 to 16 384 slots, 2 to 16 threads, pieces of 1 to 8 192 slots, the region on and off, two collections | a piece skipped †; a thread's range skipped †; a slot settled twice † (in the copy a wrong count alone since slice WS-S3b); a range's halves overlapping †; `SIZE` or `TOMBSTONES` the last piece's; `SIZE` the leader's alone; a table shorter than the threads cut into ranges of no slot †; the counts not stored |
| `a_table_is_shared_where_each_thread_has_a_piece_of_it` | the threshold, one slot size to each side, and one thread | no threshold; one thread sharing |
| `the_shared_pass_sees_what_the_ephemerons_fixpoint_reached_last` | a chain of ephemerons whose last value alone holds a Symbol | the pass before the fixpoint |
| `the_helpers_take_pieces_of_the_shared_pass` | the helpers settle pieces of a large table | their work never handed out |
| `a_re_form_drops_the_regions_symbols_and_rebuilds_the_table` | the re-form's rebuild | a re-form sharing the pass |
| `copy_model.rs` | the order above, every interleaving | the four named there |

The image suite ran with the pass shared, a stress collection every 10 000 allocations and the
three verifiers in one binary: both executors, the region on and off, compaction at every
collection, the JIT on and off, and `--low-latency`.

## Implementation notes (slice WS-S3b, 2026-12-22)

**No thread copies the table's array.** The parallel copy's first step reserves the array's place in
to-space and stores its two headers, its length word where it has one, and its forwarding header in
from-space; hash, tag, ID, label and the counts of objects and words are a copied object's. The
pass reads each slot in from-space and stores the settled word in to-space: the table is read once
instead of twice, by all the threads where they share the pass. The compaction moves its objects in
place and had no such copy; it is unchanged.

**One form, not two.** The leader's own pass (one thread, a small table) goes the same way, over
the whole range, through the same function, `settle_slots`: so there is one rule for what the
reserved slots hold and who may read them, and the leader reads the table once too. A re-form's
rebuild already read its entries in from-space and stored every slot of the new array, so it did not
change. The serial copy (`Copier`, the tests' oracle) still copies the whole array, and the pass
overwrites every slot of it: the oracle checks the reservation by not having one.

**Nothing reads the reserved slots before the pass has stored them:**

| Reader | Why it does not |
|---|---|
| the scans, donated ranges among them | the array's range is taken from the leader's work before any thread has work, as before; in a chunk with other objects the scan begins behind it, and a labelled chunk's objects are work one by one |
| whoever meets a reference to the array: the table, a grower's root, a weak slot, an ephemeron's key | it takes the address from the forwarding header, stored with the reservation |
| a walk over a chunk (the shape walk) | it reads headers and length words, which the reservation stores |
| the weak policy's settlement and the ephemerons' fixpoint | they read weak objects and ephemerons; a key's state is its header's |
| the tag census, `gc-census`, `frozen-census` | the tag comes from the second header as it is stored; the measuring builds read from-space headers after the copy |
| `heap-verify`, `barrier-verify`, `frozen-verify` | they check the old space before the copy and the new one after the collection, when every slot is settled; none runs inside it |
| `--low-latency` | a global stop's copy is this one, with the local spaces as further from-spaces; a local collection copies no shared object |
| Windows' view of to-space | the reservation covers the whole array in the leader's view; a thread that takes a range covers its end before it stores |
| a mutator, the image's writer | the space is the heap's, and a save's words are written, only once the copy has returned |

**The order.** The pass reads two things more by relaxed loads than S3's did: the array's slots in
from-space, which the mutators stored before the stop and the leader holds from the stop on, and
where the array's slots begin in to-space, which the leader stores before it publishes the phase.
Both reach a helper as the survivors' headers do. The slots it stores are the leader's once it has
left the phase, and the mutators' once the leader ends the stop. `copy_model.rs` has each of these
stores now, the leader's own copies between the phases too (RV-S3's finding), a mutator that reads
the slots after the stop (its property M), and four more seeded defects: the leader's store after
the publish, a thread leaving without a release, a piece settled after its thread left, the stop
ended without a release.

**What the slots hold until then:** what the semispace held there before, an older collection's
words or zero. In the test builds and under `heap-verify` the reservation fills them with a word
that no space covers (`UNSETTLED`), so that an early reader, or a slot never settled, fails at once
and not by chance. **If a collection fails in between,** nobody sees them: a panic ends the
process, or, where the leader is alone in the stop and has no helper (one thread; until slice
WS-S3c a small table's own pass too), it unwinds with the to-space not installed, and
from-space, half forwarded, is as unusable as it was before this slice; a refused commit on Windows
ends the process.

**What the run-time guard sees now.** It is a count: the slots settled must be as many as the table
has, in every build (`SymbolPass::total`). A slot settled twice used to become a wrong reference; in
the copy it takes the same word twice now, and only the counts are wrong, which the sum shows. A
slot never settled holds an old word, and the sum shows it too. One slot left out and another
settled twice pass it, in the copy and in the compaction, S3's form as this one. What rules that out
is the partition: the ranges are cut end to end, a piece is taken from a range's front and a
donation from its back, so each slot lies in one range at any time. The test builds would find it by
the fill word and by the comparison with the serial copy, slot for slot; the shipped build does not
look for it.

**The share of a global stop, the array's place and the pass together.** `gc-log` reads the first as
`symbol_array_ns`, a part of `roots_ns`. 40 requested collections a run, the parallel executor, the
shipped choice of threads (mostly 8), five rounds on a machine other work shared (load 11 to 13);
ratios, no timed reading. The base is S3's form, the images the same. The medians' range, the
median of the five in brackets:

| Point | Slots | the region on: before | after | `--gc-frozen-code off`: before | after |
|---|---|---|---|---|---|
| `c0` | 65 536 | 17.1 to 18.9 % (18.0) | 9.9 to 13.4 % (12.0) | 9.1 to 9.7 % (9.2) | 3.6 to 6.8 % (6.5) |
| `c10000m14` | 1 048 576 | 29.6 to 31.2 % (30.1) | 8.3 to 10.9 % (8.7) | 17.8 to 21.9 % (21.7) | 11.6 to 12.8 % (11.9) |
| `c30000m10` | 2 097 152 | 27.0 to 28.8 % (28.2) | 6.5 to 8.5 % (7.0) | 23.6 to 23.9 % (23.7) | 13.7 to 15.8 % (14.1) |

Five rounds at `--gc-threads 8` read alike (18.2 to 11.1, 30.5 to 10.0 and 28.5 to 8.2 %, the region
on). At one thread, one round, the sum fell too: 18.0 to 11.8, 22.1 to 15.2 and 19.8 to 13.4 % with
the region on, by a point or less with it off. The place costs under a microsecond at every size,
where the copy cost 36, 590 and 1 200 µs.

*Beside the 5 % of section H (d).* The pass alone read 4.7 to 7.5 % at application size in the base
arm here, the region on (S3's rounds, on a less busy machine, 4.5 to 5.8 %). It reads 6.5 to 10.9 %
now, since it does what the leader's copy did before it: the cold read of the old array and the cold
store of the new one. So with the array's cost counted, which S3's table left out, the share at
application size is between a quarter and a third of what it was, and by these counts **still above
5 %** in the default configuration. The pauses decided what follows, as section H (d) says (the
notes of slice WS-M3).

**The forcing tests.** S3's sixteen defects, and six of them again without the guard, were each
caught on this form. New ones, in `symbol_tests.rs`:

| Seeded defect | What caught it |
|---|---|
| a range left out and another settled twice, which the guard does not see; the same without the fill word; a range left out with neither guard nor fill word | the comparison with the serial copy and the table's own check |
| the first header not stored; the length word not stored; the forwarding header not stored | the table's check, the array's walk; for the length word an array of 2^24 slots |
| the second header (hash, tag) not stored | `a_labelled_array_and_one_of_overflow_length_are_settled_from_their_reservation`, by its assertion on hash, tag, ID and label, added because the test passed without it |
| the array's shape read in from-space after its header had become a forwarding one | the same test: a short array's shape comes out right by chance, the long one's does not |
| the slots read from the headers on, or one word early; read in to-space, as before this slice | the table's check in nearly every test |
| a tombstone not stored; the array's first slot not handed to the helpers | the same |
| the array's range left as scan work, in the open chunk or in a chunk of its own | the fill word, at the first slot scanned |

The image suite ran as for slice WS-S3, twelve runs with the three verifiers in one binary, the pass
shared at 4, 8 and 15 threads. An image built by this form is byte for byte the one S3's form built.

**Beside the question: other large objects.** The copy moves every object whole on the one thread
that claimed it, and only its scan is shared, so any other array of a million slots costs its thread
what the table's did, about 0.6 ms for 8 MiB. It holds up nobody else: the threads have the rest of
the heap meanwhile, which they did not have while the leader copied the table's array first.

## Notes of slice WS-M3 (2026-12-22): the hold

S2 is read: main at ccb0cbfb (format 2) against 1e559c2d, the tree before 0.9.0, at L0 and L1 on the
release Mac under D55's floor. The rule, the builds, every row and its ranges are in
`crates/mt-conformance/benches/RESULTS.md`, section "WS-M3: 0.9.0's holds".

**What interning and loading cost** (medians, L0 and L1; ratios are format 2's over format 1's):

| Row | Today's image: before → after | Ratio | `c30000m10`: before → after | Ratio |
|---|---|---|---|---|
| `asSymbol` of an existing name | 361, 362 → 284, 289 ns | 0.787, 0.797 | 397, 396 → 291, 291 ns | 0.733, 0.735 |
| `asSymbol` of a new name | 65 → 0.48 µs | 0.007 | 1 413, 1 421 → 0.58, 0.57 µs | 0.0004 |
| A class of 12 methods by `PackageManager` | 17.0 → 14.2 ms | 0.836, 0.835 | 58.6, 58.7 → 14.5 ms | 0.247 |

So the hash in place of the binary search, the price section G asked about, is none: a lookup by
name is faster at both sizes. A new name costs nearly the same at every size, and so does a class.
The new names here fall all over the names' order, so format 1's times are those of an average
place; the context's counts are of names that moved 83 % of the table, on an older tree. The
reference suite's wall is level (0.990 and 1.001 over the tests both trees have). None of
`platform_costs`' `interp` rows interns, and all but two are within 1 % at one layout or both; the
two, `ifNotNil` and `garbage`, are in ADR-039's notes of this slice and in RESULTS.md.

**The pauses, which decide H (d)** (1 000 requested collections a run beside 14 allocating Tasks, 15
workers, the JIT on, 14 runs an arm; each run's own quantile, then the median over the runs):

| Image | p50, ms | p99, ms | The longest of a run, ms |
|---|---|---|---|
| Today's | 0.327 → 0.351 (+0.024; **1.075**) | 0.619 → 0.638 (+0.019; 1.032) | 0.656 → 0.665 (+0.009; 1.014) |
| `c30000m10` | 3.924 → 3.592 (-0.332; 0.916) | 4.404 → 4.051 (-0.353; 0.920) | 5.003 → 4.807 (-0.196; 0.961) |

- *No second table.* The limit was p99 longer by more than 5 % at either size. Where a table of the
  region's Symbols apart would save the most, at 30 000 classes, the pause is already shorter than
  before 0.9.0.
- *Today's image pauses longer*, by 7.5 % in the median: with 7 or 8 copy threads the pass and the
  helpers' end take about 46 µs where the old pass took 24, and the roots, without the leader's copy
  of the array, give 25 µs back, while the scan takes 16 more (medians of the `gc-log` builds, for
  scale). The table there has 65 536 slots for the some 13 000 entries of the sorted array. One
  pause of 14 000 took 3.9 ms, where the longest before was 0.76.
- *The medians hide a slower mode.* Over all pauses of today's image pooled, p99 is 1.18 of what it
  was. A collection plans min(knee, L ÷ V₀) threads (ADR-032 D.4). The start's count-up is unchanged
  and finds a knee of 8 or of 15 about as often as before; L, the last copy's live words, went from
  114 700 to 181 000, because the copy counts the array's 65 536 slots, which no thread copies any
  more. At a knee of 8 both trees plan 8 threads, and p99 is 0.618 and 0.634 ms, the pass's own
  price. At a knee of 15 the old tree planned 12 and this one plans 15: p99 is 0.682 and
  **0.845 ms**, with 12 or 13 threads the scan taking 177 to 188 µs for 138 and the wait for the
  helpers' end 38 to 40 for 12. An image of 30 000 classes plans the knee either way. Slice WS-S3c
  takes the array out of L.
- *Read again with slice WS-S3c*, the same evening: 225bd8ab, the candidate of 0.9.0, against
  1e559c2d as above, by the same doit. At every knee and V₀ both trees met, the candidate plans the
  threads planned before. Today's image: p50 0.327 → 0.345 ms (+0.018; 1.054), the runs' p99 0.613 →
  0.616 (1.004), pooled over all pauses 0.612 → 0.649 (**1.060**, above the 1.05 set before the
  hold, and so a flag; ccb0cbfb read 1.273 beside it). Two of the candidate's 14 runs started at a
  knee of 15 and the smaller V₀, with 12 threads, where none of the older tree's did; without them
  it is 1.015, computed after the result was seen. At `c30000m10` the three ratios are 0.915, 0.902
  and 0.921. The decision against a second table stands: its measure, the runs' p99, is level.
- *The share of a stop, corrected.* The hold reads the array's place, the pass and the helpers' end
  together at 13.2 and 14.8 % in today's image (L0 and L1), where the notes of slice WS-S3b have 9.9
  to 13.4 % from a machine other work shared, and at 7.4 and 7.5 % at `c30000m10`, within their 6.5
  to 8.5 %.

## Implementation notes (slice WS-S3c, 2026-12-22)

**The array asks for no threads.** A collection counts its threads from the last live words L
(ADR-032 D.4): one for each break-even volume V₀ of copying, at most the knee. The hashed table's
array is a live object like any other, 65 538 words in today's image, so L rose from about 114 000
to about 180 000 words with it and the count from 12 threads to 15 or 16 — for words that no thread
copies since slice WS-S3b. L for the count leaves the array out now, its headers with it
(`SharedHeap::note_live`). The pass over its slots has a rule of its own for its threads,
`SymbolPass::ranges`.

- *Every collector and the load* note L at one place, so the first collection, whose L is the
  image's, a compaction and a re-form, whose table is shorter afterwards, count alike.
- *Everything else reads the live words with the array*: the statistics and `gc-log`, the heap
  rule's threshold, the mark past which the copy threads are made, and the size of a thread's copy
  chunk. So at a given thread count the to-space is laid out as before.
- *A heap of an application's size* keeps its count: at 30 000 classes 3.6 million words are left of
  5.7 million, enough for some 200 threads at the larger V₀ below.

The threads planned for today's image, with V₀ fixed at the two values its sweep finds most (a test
knob), the knee the start's own; 20 starts an arm and V₀, each with 20 requested collections beside
14 allocating Tasks. Counts, no timed reading:

| Knee | V₀, words | before 0.9.0 | the array counted | without it |
|---|---|---|---|---|
| 16 | 9 198 | 12 (11 to 13) | 16 | 12 (11 to 13) |
| 16 | 18 367 | 6 (5 at times) | 9 (10 at times) | 6 (5 at times) |
| 8 | 9 198 | 8 | 8 | 8 |

At 30 000 classes a start plans its knee, 8 or 16, before and after. `--gc-threads N` switches V₀'s
rule off and plans N, as before.

**The forcing test**, `a_collections_threads_are_counted_without_the_tables_array`
(`symbol_tests.rs`): two images that differ in the table's length alone, one 32 times the other's,
plan the same threads after the load, a copy, a compaction and a re-form, and an application-sized
heap the knee. Seeded, each caught: the count taken from all live words, after the load alone,
after a copy alone, after a compaction alone; and an array measured an eighth short.

**The leader's pass overlaps the helpers' end.** Today's table is shared at up to 8 threads; at 12
or 15 the leader settles it alone. It did so after the job's end, the wait until every helper has
left (`gc-log`'s `join`), so the two added up. No phase follows the pass, so the leader finishes the
job first now, settles while the helpers leave, and waits for them after it
(`Leader::settle_alone`). The same holds for a re-form's rebuild. The compaction's pass is followed
by more phases and is unchanged, as is a shared pass.

- *What the pass reads is there without that wait.* A helper stores every forwarding header and
  every word of to-space inside a phase, before it counts itself out of it (`left`, a release); the
  leader has left the phase, the last scan's too, only once every helper registered in it was
  counted (an acquire), and none registers in a phase that ended. `copy_model.rs` checks this form
  too: one phase, the finish, the pass, the retract, with its property V and four seeded defects,
  each found.
- *What a helper still touches as it leaves:* the phase word and the `finished` flag, by loads; its
  own lane, with its counters, open chunk and records, which it hands over under a mutex; the job
  slot's words. The pass reads and stores none of these, and the leader merges the lanes after the
  wait, as before.
- *A panic in this pass* ends the process now where the copy had helpers, as one anywhere else in
  the leader's part does (ADR-032 A.3).

Medians of 600 requested collections, `gc-log`, a machine other work shared; for scale only, no
timed reading:

| Today's image | Threads | pass + wait: before | after | the wait left |
|---|---|---|---|---|
| the region on | 12 | 91 µs | 64 µs | 2 µs |
| | 15 | 100 µs | 65 µs | 3 µs |
| `--gc-frozen-code off` | 12 | 279 µs | 235 µs | 10 µs |
| | 15 | 301 µs | 246 µs | 11 µs |

At 8 threads, and at 30 000 classes at 8 and 15, where the threads share the pass, nothing moved. In
a probe build every helper had left before the leader's pass ended in 1 197 of 1 200 collections at
12 and 15 threads.

*Not taken: the pass shared among eight of the threads*, the others kept out of its phase. Read in
the same probe, with the region on it left more than the overlap (81 and 102 µs at 12 and 15
threads, against 67), since the wait still came after it, and it is the condition in the job's
protocol that slice WS-S3 left out. With the region off it left less (138 and 169 µs, against 221
and 231): there each Symbol's header is loaded and the work is worth more threads. The region is on
by default.

**The forcing tests of the overlap** (`symbol_tests.rs`):
`the_leader_settles_while_the_helpers_leave` holds every helper that took a seat at its exit, its
lane still in its hands, until the leader has settled the table, at 12 to 15 threads, with the
region and without it, and for a re-form; the table, its counts and the Symbols dropped are the
serial copy's. The ephemerons' chain of slice WS-S3 runs with the leader's pass too. Seeded, each
caught: the wait before the pass, the job not finished before it, the pass before the weak policy
and the fixpoint, the pass left out, a re-form's pass without the region's map.
