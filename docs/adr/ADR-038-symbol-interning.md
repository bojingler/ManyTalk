# ADR-038: Symbol interning at application size — a hashed symbol table keyed by the Symbol's semantic hash, weak as today, in image format 2

Status: **Proposed** (slice WS-S0, 0.9.0's design round, 2026-12-17; documents and untimed counts
only, no runtime code changed). Defaults apply until the administrator decides; the questions are
in "Open questions".
Date: 2026-12-17
Spec: §1.1, §1.7.5, §2.2, §28.3, §33 (decision D2: the image is a build artefact of the sources).
ADR-005 (the image format's section 4, "the weak symbol table"), ADR-019 C.6, ADR-021 C.3, ADR-023
D.3, ADR-033 G, ADR-035 B.7, ADR-039 (its companion: the method cache and hashed method
dictionaries, and the one migration story in its section G); the size-sensitivity audit's F8 and
F20 ([size-sensitivity-audit.md](../size-sensitivity-audit.md), section 9, slice 7); the
administrator's decisions D45, D179.

## Context

**The administrator's words.** D179 (2026-12-09): "please plan the size-audit slices as you deem
logic" — the plan put the audit's slices 7 (Symbol interning, F8) and 8 (the method cache and
hashed method dictionaries, F6) "at the 0.9 boundary, each with its ADR", both changing the image
format. 2026-12-08: test runs are not to be trusted to find size edge cases, and applications will
add many classes and methods — design for 10 000 to 30 000 classes, with forcing tests, not "the
suite passes at N". 2026-12-17: 0.8.2 first, then 0.9.0.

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
the class's 78 ms. Today they move 125 000 (about 1 ms of 20 ms).

## Decision

### A. The options and their costs

The sizes are the size sweep's points with today's corpus inside (`tools/size_sweep.py`; the audit,
section 7): **1×** today's image (`c0`: 673 classes, 10 185 methods, 13 655 Symbols), **Pharo size**
(`c10000m14`: 10 673 classes, 150 185 methods, 173 656 Symbols, 13× today's), **application size**
(`c30000m10`: 30 673 classes, 310 185 methods, 373 656 Symbols, 27×). An entry moved costs about
7 to 8 ns in the counting build (the evidence: 8.2 ns in `intern`'s worst case, about 7 ns in a
class's definition); a probe of the binary search reads one Symbol's header and bytes, a dependent
load that misses the cache once the table is large.

**Option 1, today's sorted array.** Kept for comparison.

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
size costs about 30 000 × 78 ms = 39 minutes, 71 % of it in the shifts; loading it into today's
image grows the table from 13 655 to about 370 000 Symbols on the way, and the shifts sum to about
half the application-size figure.

**Option 2, a hashed table in the heap (recommended).** `SYMBOLS` becomes an open-addressed table of
2^k slots: each slot `nil` (empty), the tombstone (below) or a Symbol, placed by linear probing
from `h & (2^k − 1)`, `h` the Symbol's semantic hash (§1.7.5: the image's salt and the bytes, by
`mt_values`' mixer), which its `H1` holds since its completion (ADR-001; ADR-026 Found 4) — so the
table is valid after every collection, compaction, re-form and load without rehashing. A probe
compares the slot's `H1` with `h` and, on a match, the bytes. The load factor stays at most 1/2:
an insertion that would pass it grows the table to twice its capacity first.

| Operation | 1× | Pharo size | Application size |
|---|---|---|---|
| Lookup by name | about 1.5 probes (a hit), 2.5 (a miss), at a load factor of 1/2 | the same | the same |
| A new Symbol | the hash (computed once and given to the completion, which computes it today) and about 2.5 probes; no move | the same | the same |
| A class by `classDefine` | 2 insertions | the same | the same |
| A class by `PackageManager` | 23 insertions; the class's cost left is the compilation and the definition, 19 to 23 ms in this build (the evidence) | the same | the same |
| Growth | a doubling rehashes every entry once: 13 655 hashes read | 173 656 | 373 656: about 2 ms, once per doubling, amortised O(1) |
| Lock held | a few probes; a growth's rehash | the same | the same |
| Save, load | the array as it is (the hashes are the Symbols' own) | the same | the same |
| A collection | reads every slot (2^k, at most twice `SIZE`), writes a tombstone for each dropped Symbol | as at 1× | 1 048 576 slots read |
| Memory | 32 768 slots, 256 KiB (+128 KiB) | 524 288, 4 MiB (+2 MiB) | 1 048 576, 8 MiB (+4 MiB, 3 % of the 125 MB image) |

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
recommended; it is the fallback if the administrator wants no format change in 0.9.

**Weak or strong Symbols (orthogonal).** Weak as today (ADR-023 D.3, Accepted): a Symbol nothing
reaches is dropped at the next copying collection. Strong Symbols would let the collector ignore
the table but keep every Symbol a program ever interned — `asSymbol` of user or network text in a
long-running `serve` session is a leak without bound — and the suite alone interns 1 735 Symbols
(1 529 + 206) beyond its image's. Kept weak; with option 2 the collector's pass writes a tombstone
where today it compacts.

### B. The design recommended (option 2)

- **Layout** (special object 5, `mt_core::layout::symbol_table`): `{ SYMBOLS. SIZE. TOMBSTONES }`,
  `SLOT_COUNT` 3 — the live Symbols and the tombstones counted apart, so that an insertion knows
  when to rehash without a walk. `SYMBOLS` a pointer Array of 2^k slots, k ≥ 3.
- **The tombstone** is the SmallInteger 0 (an immediate, never a Symbol, never moved, readable by
  every reader without a heap access). A lookup passes over it; an insertion takes the first
  tombstone of its probe sequence after it has seen that the name is absent.
- **Insertion** under the symbol lock, as today: allocate the Symbol (and, when `SIZE +
  TOMBSTONES + 1` would pass half the capacity, a table of twice the live entries' need) outside
  the lock, then under it search again and insert, or rehash into the prepared table and insert —
  the copy and the install in one critical section, as ADR-023 D.3's growth makes them today.
- **The collector's weak pass** (`gc.rs`, `compact.rs`, `slide_oracle.rs`): reads every slot; a
  forwarded or frozen survivor's slot takes its new reference, a dead one the tombstone; `SIZE`
  lowered and `TOMBSTONES` raised by the dropped count. No hash is computed in the collector, no
  entry moves, so no reader ever meets a half-placed table. A frozen region's re-form moves
  Symbols, never their hashes.
- **The builder** (`mt_boot::lower`, which writes the table after everything it interns): every
  Symbol is completed already, so its hash is its `H1`; the table is filled in the Symbols' byte
  order (so two builds stay byte-identical) at the capacity the live count needs. A built image has
  no tombstone: the save's collection may make some, which a format-2 image may carry.
- **Readers**: `ImageView::symbols` answers the live entries in slot order and `find_symbol`
  becomes a probe (it is a linear scan today, below); `ImageView` computes the hash from the image
  header's salt with `mt_values`' mixer, exported for it as a pure function of the salt and the
  bytes (it is crate-private today).
- **The loader** validates the table as it validates the rest (ADR-005's M1a notes: "`load`
  validates everything"): the shape, each Symbol reachable from its home slot without an empty
  slot between, `SIZE` and `TOMBSTONES` equal to the counts, the load factor; a violation refuses
  the image.
- **Adversarial names.** The hash is 32 bits of a 64-bit mix seeded by the image's salt, which an
  image carries in its header (the shipped kernel's is public). A program that interns names an
  attacker chooses — `asSymbol` of request text — can be fed names that share a home slot, and
  linear probing then degrades to a scan of the cluster: O(n) for n such names, never worse than
  today's O(S) shift, and correct. Accepted as such; a server that interns untrusted text is built
  with its own salt (`manytalk build --salt`), and the forcing tests below hold the bound.

### C. What changes, reader by reader

| Place | Today | With option 2 |
|---|---|---|
| `mt-interp` `runtime.rs`: `find_symbol_bytes`, `search_symbols`, `intern` | binary search, sorted insertion with the shift | probe; insertion with growth and rehash; the hash computed once and handed to the completion |
| `mt-boot` `live.rs`: `symbol_table`, `search_symbol`, `intern_symbol` | the same, the live compiler's | the same change; one shared probe function with `mt-interp`'s, in `mt-heap` (both depend on it) |
| `mt-boot` `lower.rs` (the builder) | the sorted array, built last | the hashed table, filled in byte order |
| `mt-boot` `inspect.rs` (`ImageView::symbols`, `find_symbol`, `method_at`) | "in table order (byte order)"; `find_symbol` copies every entry and compares bytes, O(S) a call | the live entries; `find_symbol` a probe |
| `mt-heap` `gc.rs` (`SymbolTable::find`, the weak pass), `compact.rs`, `slide_oracle.rs` | compaction in order, `SIZE` lowered | tombstones, `SIZE` and `TOMBSTONES` written; `SymbolTable::find` checks `SLOT_COUNT` 3 |
| `mt-heap` `image.rs` | format 1 | format 2 (section F); the table's validation in `load` |
| `Symbol` primitives (`stringAsSymbol`; `primitives/text.rs`) and the runtime's ~60 `intern` calls | through `intern` | unchanged callers |
| The JIT (`mt-jit`) | reads no symbol table (selectors are literal oops) | nothing |
| Tests: `mt-heap` `tests/properties.rs`, `slide_tests.rs`; `mt-interp` `tests/executor.rs` (the table's growth), `tests/common/mod.rs` (the test images' table) | build and read the sorted form | the hashed form, through the shared functions |
| `manytalk` `test.rs` (`DECIDING` through `find_symbol`), `build.rs` (the load step through `method_at`) | O(S) per call | a probe |

### D. The slices

1. **S1, the table** (M; `mt-core` layout, `mt-heap`'s shared probe and the collector's pass,
   `mt-interp`'s `intern`, `mt-boot`'s live compiler, builder and `ImageView`, the loader's
   validation, image format 2 with ADR-039's dictionaries — section F —, the tests): the forcing
   tests below; `scripts/check.sh`; the counts of this record taken again on the slice's build (the
   evidence's table, before and after), untimed.
2. **S2, the hold** (S; documents): the timed rows of section G against main, on the release Mac.
3. Before either, as fixes of their own that need no format change (S each, 0.8.2 or the next
   batch, the administrator's call): `ImageView::find_symbol` as a binary search of the sorted
   table today (F23 below), and the boot's walk of `bootstrapExcept:` over an `IdentitySet` (F22
   below).

### E. Forcing tests

Every test forces its condition whatever the corpus's size (the administrator, 2026-12-08):

- **Sizes.** A table driven through 2^20 insertions of fresh names by the shared probe functions on
  a test heap: every name found afterwards, `SIZE` exact, the load factor never past 1/2, each
  growth rehashing every live entry once (counted); and an insertion's probes bounded (the mean
  under 3 at every size, counted, not timed).
- **The collector.** 100 000 Symbols interned, half of them held, a collection: the held ones found,
  the dropped ones absent and their slots tombstones, `SIZE` and `TOMBSTONES` exact; the same
  across a sliding compaction and a frozen region's re-form; a name interned again after its
  Symbol was dropped answers a new Symbol `==` to every later one of that spelling (§1.1).
- **Tombstones.** A table filled with tombstones to its rehash point by alternating interning and
  collections: the next insertion rehashes, lookups stay correct throughout, no probe sequence
  passes the capacity.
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
  one (a Symbol beyond an empty slot of its probe sequence, a wrong `SIZE`) refused; a format-1
  image refused with the rebuild message (section F).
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
under D55's floor, about 30 minutes.

## Consequences

- Interning and lookup by name are O(1) expected at every size; a class's load at application size
  falls from about 78 to about 23 ms in this build, and the lock is held for a few probes.
- The table needs at most twice the live entries' slots: 4 MiB more at application size.
- The collector's weak pass reads every slot (2^k) instead of the live entries and writes
  tombstones instead of compacting; it computes no hash.
- The image format moves to 2 (with ADR-039's dictionaries); format-1 images are refused and
  rebuilt (ADR-039 G).
- The table's order is no longer the names' order. Nothing reads it in order but `ImageView`'s
  listing, which no tool shows sorted by the table (the tools sort their own lists).
- A hostile name set can still cost O(n) per insertion (section B), no worse than today.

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
  the class's time without it is 19 to 23 ms at every size. `classDefine` alone (`lc`): its two
  new Symbols — the class's name, which the doit interned, and one the definition interns through
  the live compiler — account for the whole growth from 0.74 to 5.6 ms (6.8 ns a moved entry).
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
audit's table:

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

## Open questions

1. **The format change.** Option 2 moves the image format to 2 (with ADR-039); option 4 would keep
   format 1 at the cost of a second structure the collector keeps. Default: option 2.
2. **Strong Symbols** for simplicity, or weak as today. Default: weak (ADR-023 D.3 stands).
3. **F22 and F23** before 0.9 as small fixes (0.8.2's batch or the next), or with S1. Default:
   before, since an application of 4 000 classes cannot be built today.
