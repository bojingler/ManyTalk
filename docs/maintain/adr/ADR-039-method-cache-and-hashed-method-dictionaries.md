# ADR-039: The method cache and hashed method dictionaries at application size — dictionaries hashed by the selector's identity hash in image format 2, the cache sized from the image with clears in O(1), the global epoch kept

Status: **Accepted** by the administrator's decision D201 (2026-12-17): hashed method
dictionaries in image format 2, older formats not loaded before 1.0, the cache sized from the image
up to 16 384 sets with a command-line override (section I), selective invalidation planned in a
record of its own and bound to no release (C.3, C.4). Written by slice WS-S0, 0.9.0's design round
(documents and untimed counts only, no runtime code changed), amended the same day after the
review RV-S0 (`level0_follow` under the stamp, the epoch's share at today's geometry, the clear as
a pause, resizing, option g for later, the migration's list) and after D201 (slice WS-S0b: the
decisions, the switch, the format policy). Built by M1 and M2 (their notes at the end); the hold,
M3, is read on the release Mac (the notes of slice WS-M3), its rows on Windows (section H) are not.
Date: 2026-12-17
Spec: §2.2, §28.3 ("Bindings, method dictionaries, layouts, and dispatch assumptions are validated
resources. Code and layout modification establish synchronization boundaries and invalidate
affected assumptions."), §33 (D2). ADR-005 (the image format), ADR-019 B.10, ADR-021 C.3 and L.12,
ADR-022 B.1 and C.5, ADR-026 B.5 (the method cache, load-bearing) and its amendment for 0.7.0
(D153), ADR-028 (`Level0Issue`), ADR-033 G.5 and H.7, ADR-036 B.6 (the inline caches and the
epoch), ADR-038 (its companion: Symbol interning); the size-sensitivity audit's F6 and F20
([size-sensitivity-audit.md](../archive/size-sensitivity-audit.md), section 9, slice 8); the
administrator's decisions D45, D153, D179, D201.

## Context

**The administrator's words.** As ADR-038's: D179 puts the audit's slices 7 and 8 at the 0.9
boundary, each with its ADR, both changing the image format; applications of 10 000 to 30 000
classes, forcing tests rather than "the suite passes at N" (2026-12-08); 0.8.2 first, then 0.9.0
(2026-12-17).

**The method cache today** (ADR-026 B.5 as amended for 0.7.0, slice WS-SC1; `mt-interp`'s
`send.rs`): per worker 1 024 sets of two ways, 64 KiB; the set of `(class index, selector)` from a
multiplicative mix of the class index and the selector's identity hash; least recently used
replacement; every entry stamped with the code-modification epoch. It is **emptied at every
collection** (its entries hold the selector's and the method's oops, which a collection moves:
`Interpreter`'s `Roots::trace`) and by the installing worker at every epoch move
(`bump_code_epoch`); the other workers' entries go stale by their stamps. Restricted Level 0
keeps a summary byte and a predictor record's index per slot beside it, and an issue record
carries the set (`Level0Issue::cache_index: u16`, `mt-process`'s `level0.rs`).

**A miss** (`lookup_fill`, out of line) walks the superclass chain and, in each class, scans the
method dictionary's `SELECTORS` linearly (`own_method`). The dictionary is `{ SELECTORS. METHODS.
SIZE }` (`mt_core::layout::method_dictionary`): two parallel Arrays in installation order, `nil`
past `SIZE`, doubled when full; an installation scans the selectors for the one it replaces
(`behavior_install_method`, under the world stop), a removal moves the last entry into the hole.

**The JIT's inline caches** (ADR-036 B.6): per worker and send site, `{ key, index, epoch, … }`,
no oop, filled from what a send the runtime made resolved to (`IcFill`) — the method cache's
answer — and compared at every hit against the epoch. A collection leaves them; an epoch move makes
every one stale lazily; a full code region empties them in a stop. Compiled code reads no method
dictionary and uses the method cache only on an inline cache's miss.

**What a method dictionary's change flushes.** Every installation and removal, and every
`Smalltalk at:put:`, advances the one global epoch (§28.3; ADR-006 hook 8): every worker's method
cache and inline caches go stale at once, whatever the change. Attempts compare the epoch at sends
(ADR-019 B.10), restricted Level 0 at an issue's validation (ADR-022 C.5).

**The audit's F6** simulated the cache against working sets: a hit rate of 98 % at 1 000 pairs
under Zipf access, 74 % at 10 000 and 55 % at 100 000; under uniform access 93 %, 20 % and 2 %.
F20's rest: a method's installation scans its class's selectors.

## Decision

### A. The counts that decide (section "Evidence" has their making)

**The reference suite's misses, by cause** (today's image, the reference executor, 502.5 million
lookups; the measuring build `placement`'s simulations, see Evidence):

| Cache | Misses | Without the collections' clears | Without the clears and the epoch's (a bound) |
|---|---:|---:|---:|
| 1 024 × 2 (today, 64 KiB) | 1 718 615 | 1 669 342 | 500 052 |
| 4 096 × 2 (256 KiB) | 1 511 581 | 1 451 299 | 112 910 |
| 16 384 × 2 (1 MiB) | 1 490 260 | 1 426 298 | 48 816 |
| 65 536 × 2 (4 MiB) | 1 485 116 | 1 420 316 | 35 763 |
| 262 144 × 2 (16 MiB) | 1 485 072 | 1 420 216 | 35 233 |

At today's 1 024 × 2, removing the **epoch's moves** (3 860 in the suite: the tests that install
methods or bind globals) from a cache already kept across the collections takes the misses from
1.67 to 0.50 million: 1.17 million (68 %) of today's 1.72 million follow the epoch; 49 000 (3 %)
follow the **collections** (225 clears); the remaining 0.50 million (29 %) are **capacity** misses
and first lookups. With a cache too large to evict anything the shares read 1.39 million (81 %)
for the epoch, 65 000 (4 %) for the collections, 35 000 (2 %) first lookups, and 234 000 (14 %)
of today's misses are capacity misses.
On the `c1000m4` image (1 673 classes) the suite misses 2.07 million times, 0.50 million of them
capacity misses (a larger image, tests that walk it). A miss scans **42.8 selectors** on average
over **2.58 classes** (73.5 million comparisons), at most 418 in one dictionary and 14 classes
deep.

**Loading code** flushes far more than it fills. Per item loaded (untimed counts at every size
alike):

| Load | Epoch moves | Misses | Selectors compared in the misses | Compared by the installation's scan |
|---|---:|---:|---:|---:|
| A class by `classDefine` (`lc`) | 2 | 375 | 14 900 | — |
| A method into a class of 2 000 (`lm`) | 1 | 540 | 18 000 | 1 000 on average (2 000 × 1 999 / 2 for the load) |
| A class of 12 methods by `PackageManager` (`lp`) | 14 | 1 050 | 39 000 | 55 |
| A method of an application's load step (`build --project`, 4 000 methods) | 1 | 1.2 | 63 | 1.5 |

**Application-size working sets** (the `c30000m10` image; a doit that sends W padding methods by
`perform:` over W instances of distinct classes, round robin and in a random order; each element
brings three keys; misses per element and pass in the steady state):

| W elements (keys) | 1 024 × 2 | 4 096 × 2 | 16 384 × 2 | 65 536 × 2 | 262 144 × 2 |
|---|---:|---:|---:|---:|---:|
| 1 000 (3 000) | 2.35 | 0.20 | 0.02 | 0 | 0 |
| 4 000 (12 000) | 3.00 | 2.28 | 0.51 | 0.03 | 0 |
| 16 000 (48 000) | 3.00 | 3.00 | 2.49 | 0.47 | 0.01 |
| 64 000 (192 000) | 2.98 to 3.00 | 2.90 to 2.96 | 2.54 to 2.89 | 1.06 to 1.17 | 0.09 |
| 256 000 (768 000) | 2.96 to 3.00 | 2.83 to 3.00 | 2.33 to 2.98 | 1.37 to 1.53 | 0.35 to 0.36 |

Each such miss compared 39 selectors (the padding classes hold 10 methods each; `perform:` is
found in `Object`).

**The dictionaries' shapes today** (1 346 classes and metaclasses): 7.6 selectors on average, 418
at most, 7 dictionaries of 100 or more and 2 of 300 or more; superclass chains 6.4 deep on average,
14 at most; the selectors along a chain sum to 143 on average and 514 at most — the scan of a miss
for a selector found at the chain's root. A Pharo-sized image has classes of a thousand methods
and more, and hierarchies past 10; the administrator's forcing cases (section F) are a
class of thousands of selectors and a hierarchy 40 deep, where a miss scans thousands.

### B. The options and their costs

Sizes as in ADR-038 A: **1×** (`c0`), **Pharo size** (`c10000m14`), **application size**
(`c30000m10`).

**The method dictionary.**

| Option | A miss, per class it passes | A miss, the suite's average | A 40-deep miss over 50-method classes | An installation | Format |
|---|---|---|---|---|---|
| 1. Linear (today) | its `SIZE` compared | 42.8 compared | about 2 000 compared, and `Object`'s | `SIZE` compared, then appended | 1 |
| 2. Hashed by the selector's identity hash (recommended) | about 2.5 probes, at a load factor of 1/2 | about 5.5 probes (1.5 in the defining class, 2.5 in each of 1.58 others) | about 100 probes | about 2.5 probes; a doubling rehashes | 2 |
| 3. Sorted by the selector's hash, binary search | log₂ `SIZE` probes | about 8 | about 230 | O(`SIZE`) moves (F8's shape again) | 2 |
| 4. Linear below 8 entries, hashed above | as 1 or 2 | about 5.5 | about 100 | as 1 or 2 | 2 |
| 5. One global table `(class, selector) → method` beside the dictionaries | one probe for the defining pair, but the walk's absent pairs are not in it | a probe a class passed | 40 probes | every subclass's entry kept current: O(subclasses) | 2, or rebuilt at load |

Option 2 changes the arrays' meaning, not their number: `SELECTORS` and `METHODS` stay parallel
Arrays, now of 2^k slots (k ≥ 2), a selector at the first free slot of its probe sequence from
`h & (2^k − 1)`, `h` its identity hash — for a Symbol its semantic hash in `H1`, the key the method
cache already reads (`selector_key`) — so a dictionary stays valid after every collection,
compaction, re-form and load. `SIZE` stays the count. Removal by backward shift (each later entry
of the cluster moved toward its home), under the world stop as today: no tombstone, since the
collector never removes from a dictionary. Memory: 2^k ≥ 2 × `SIZE` slots in each array where
today's are about 1.5 × `SIZE`: about 200 KiB more today, about 8 MiB more at application size
(the padding's classes of 10 methods double from 16 to 32 slots; 6 % of 125 MB). A load factor of
2/3 would keep today's sizes for most classes at about 5 probes for an absent selector instead of
2.5: M1's choice, by its counts. Option 4 saves little of that (most dictionaries are small, and a
small hashed one is as fast) at the price of two forms in every reader. Option 3 reintroduces F8's
shift. Option 5 is a second structure that every class definition and installation must keep
equal for every subclass.

**The cache's size.**

| Option | Memory a worker | The suite's misses (1×) | Application-size working sets | What it adds |
|---|---|---|---|---|
| a. 1 024 × 2, fixed (today) | 64 KiB | 1.72 million | every key of 12 000 misses | — |
| b. Sized from the image's methods at the session's start, a set per 8 methods, 1 024 to 16 384 sets (recommended) | 128 KiB today (2 048 sets), 1 MiB at Pharo and application size | between 1.51 and 1.72 million (2 048 sets were not simulated) | 12 000 keys: 17 % miss; 48 000: 83 % | the mask a field instead of a constant (one load on the hit path; its price in the notes of slice WS-M3) |
| c. As b up to 65 536 sets | 4 MiB at size | as b | 48 000 keys: 16 %; 192 000: 35 to 39 % | 127 workers × 4 MiB = 508 MiB on the 128-thread machine; `cache_index` still a `u16` (65 536 sets are indices 0 to 65 535) |
| d. A shared second level behind each worker's first | one shared table | as a | as its size | publication across workers of entries that hold oops, cleared at every collection: a design of its own |

With b or c the **clear** must stop costing the cache's size, and first for the **pauses**: every
collection empties every worker's cache inside its stop (`Roots::trace`), and a compaction visits
the roots twice — at 127 workers option b's memsets are 127 MiB a collection, 254 MiB a compaction,
several milliseconds of pause where today's 64 KiB caches take 8 MiB. Beside the pauses, a memset
of 1 MiB at each of the suite's 4 086 clears is about 0.1 s, of 4 MiB 0.5 s, and a load through
`PackageManager` clears 14 times a class — 30 000 classes at 4 MiB, about 40 s. The entry's 64-bit
stamp, compared at every hit today against the epoch, becomes the epoch and the worker's clears
since its last full clear (the low 24 bits): a clear is an increment, a full clear only when the
counter wraps (once in 16 million clears). An entry keeps its 32 bytes and a set its one line.

**Sized when?** At the session's start, as WS-K82 sizes Level 0's tables, the cache keeps the size
of the image it opened: a session that loads an application into today's image keeps 2 048 sets
however many methods it loads. A clear is the natural moment to resize — the cache is empty then —,
so M2 also resizes at a collection's clear when the image's methods (counted by the installations
and removals) have passed twice the count the size was taken from, the Level 0 arrays with it; an
issue record's `cache_index` from before the resize then names a set that `level0_follow` finds
empty or out of range, which it already treats as "no way holds the method".

**What a change flushes, and the collections.**

| Option | The suite's misses it removes (1×) | What it changes |
|---|---|---|
| e. Entries kept across collections where the selector and the method lie in the frozen region (ADR-033 H.7's open question) | at most 65 000 (4 %) | a frozen test at the fill and a filter at the clear; a re-form must clear |
| f. Selective invalidation: an installation makes stale only the entries and inline caches of its selector (per-selector versions), not every worker's every entry | 1.17 million (68 %) at today's geometry, 1.39 million (81 %) with a cache that never evicts; during loads nearly all their misses | the epoch's contract with attempts (ADR-019 B.10), Level 0's validation (ADR-022 C.5) and the inline caches (ADR-036 B.6) |
| g. No epoch move for the installation of a selector no class implements (no cached lookup can have found it) | the share of loads that bring new selectors | the same contracts, for that case: an attempt that met `doesNotUnderstand:` before such an install must still see the boundary |

### C. The recommendation

1. **Hashed method dictionaries** (option 2), in image format 2 with ADR-038's table (section G).
   A miss costs probes in proportion to the classes it passes, not to their sizes; an installation
   and a removal are O(1) expected (F20's rest closed); a class of 20 000 methods and a hierarchy 40
   deep cost what their depth costs. Every reader goes through one module of `mt-heap` (lookup,
   insertion, removal, iteration over the live slots), shared by `mt-interp`, `mt-boot` and the
   tests' image builder.
2. **The cache sized from the image's methods** (option b), with **clears in O(1)** by the stamp
   and a resize at a collection's clear when the image's methods have doubled. 16 384 sets at most:
   127 workers take at most 127 MiB. The ceiling is a question of memory, not of the record's
   field — up to 65 536 sets the set index fits `Level0Issue::cache_index: u16` as it is, so
   ADR-028's record is unchanged either way. `MethodCache::level0_follow` compares the stamp, not
   the bare epoch (section D). D201 (5) keeps the default and asks for an override on the command
   line: `--method-cache-sets N`, section I.
3. **Not in 0.9's slices:** e (4 % of the suite's misses: not worth the frozen test) and d (a design
   of its own). **Selective invalidation is planned** (D201 (4): "Yes, we should clear only the
   affected cache entries on method changes, but does not necessarily have to go to 0.8"): f, which
   the counts make the largest lever — 68 % of the suite's misses at today's geometry and nearly all
   a load's —, in a record of its own, since its contract is the epoch's with attempts, Level 0 and
   the JIT; bound to no release, and no condition of 0.9.0.
4. **That record's first step: g, the cheapest load lever.** An installation of a selector that no
   class implements changes no lookup any cache or inline cache can hold (a lookup that found
   nothing filled nothing), so the epoch need not move for it; the loads that bring new selectors —
   `lm`'s 2 000 methods, an application's load step — would keep their caches. What it must still
   respect is §28.3's boundary for an attempt or a Level 0 issue that met `doesNotUnderstand:` for
   that selector before the installation (ADR-019 B.10, ADR-022 C.5): a narrow case to settle in
   that record, before f. Its slices may follow M2 at any release once the record is accepted.

### D. Consequences for the readers and the records

| Place | Change |
|---|---|
| `mt-interp` `send.rs` (`own_method`, `lookup_method`, `lookup_fill`; `MethodCache`'s sets, mask, stamp and clear; `set_of`) | the probe; the cache's geometry from the session and its resize; the stamp |
| `mt-interp` `send.rs` `MethodCache::level0_follow` (called from `level0.rs`'s lesson, `:2021`) | it finds the method's way by `e.epoch == epoch`, the issue's bare code epoch: under the stamp it compares the epoch's part and the worker's current clear count, so that a lesson follows an entry of this epoch filled since the last clear and no other — without the change every lesson stops following |
| `mt-interp` `primitives/objects.rs` (`behavior_install_method`, `behavior_remove_selector`, `snapshot_method_dictionary`, `behaviorMethodAt`, `methodsHoldingBindingsNamed`'s walk) | insertion with growth prepared outside the stop, as today; backward-shift removal; iteration over the live slots |
| `mt-interp` `primitives/system.rs` (the metaclass's dictionary at a class's definition and new version) | insertion and growth through the module |
| `mt-interp` `level0_predictor.rs` (`image_methods`, `SIZE` read) | unchanged: `SIZE` is still the count |
| `mt-interp` `send/placement.rs` (the measuring build's simulations) | follow the shipped geometry |
| `mt-heap` `frozen.rs` (the region's seeds) | unchanged: it reads every slot of `METHODS` and skips what is no method |
| `mt-boot` `lower.rs` (the builder), `live.rs` (a new class's dictionaries), `declared.rs` (the generated method's install), `inspect.rs` (`ImageView`'s `methods_of`, `method_at`, `lookup`, `method_count`) | through the module; the builder fills each dictionary in plan order, so two builds stay byte-identical |
| `mt-process` `Level0Issue::cache_index` | stays `u16`: up to 65 536 sets fit, the default ceiling is 16 384 and the switch's 65 536 |
| `manytalk` `cli.rs` (the runtime options), the session's configuration, `docs/use/cli.md` | `--method-cache-sets` and `MANYTALK_METHOD_CACHE_SETS` (section I) |
| Restricted Level 0's per-slot arrays (`level0`, `level0_record`, `level0-bound`'s) | sized with the cache: 5 bytes a slot, 160 KiB a worker at 16 384 sets, only where the flag considers a send |
| The JIT (`mt-jit`, `mt-interp`'s `jit.rs`) | nothing: its inline caches keep their layout and the epoch; an inline cache's miss reaches a cheaper lookup |
| `Behavior >> methodDictionary`'s snapshot (ADR-021 L.12) | its copy follows the slots, the order of the hashes' low bits; the `IdentityDictionary` that answers it is made at its full size (`new:` the count) — one that grew while it took the entries in that order probed ever longer runs, quadratic in the methods (the notes of slice WS-M1, 8) |

ADR-026 B.5 is amended by the slice that builds b (the geometry from the session, the stamp's
clear); ADR-005 by section G's format; ADR-036 B.6 gains a note that the clears in O(1) leave the
inline caches as they are.

### E. The slices

1. **M1, hashed method dictionaries** (M to L; with ADR-038's S1, which is L, on one branch,
   merged in one batch so that the format moves once): the module, every reader of section D, the
   builder, the loader's validation of each dictionary (every selector reachable from its home,
   `SIZE` the count), the forcing tests below, `scripts/check.sh`; the counts of this record taken
   again (the suite's comparisons a miss, the loads' installation scans).
2. **M2, the cache sized from the image with clears in O(1)** (S-M; after M1, no format change): the
   sizing rule at the session's start beside WS-K82's tables and the resize at a clear, the stamp
   and `level0_follow`'s comparison, the switch `--method-cache-sets` with its variable, its
   validation, its tests and `docs/use/cli.md`'s rows (section I), the simulations; ADR-026 B.5's
   amendment.
3. **M3, the hold** (S; documents): section H, for M1 and M2 together, against main. Read on the
   release Mac on 2026-12-22 (the notes of slice WS-M3).

### F. Forcing tests

- **A class of thousands of selectors.** 20 000 and 70 000 methods installed into one class: every
  selector found by `lookup_method`, the installation's probes counted (bounded, no `SIZE`-long
  scan), half of them removed in a random order and every other one still found (backward shift),
  the dictionary's capacity at most four times the live count after the removals.
- **A hierarchy 40 deep** (and 200 deep), each class with 50 selectors: a selector of `Object`
  looked up from the leaf with its probes counted (at most a bound times the depth), against today's
  scan of every dictionary on the way, counted in the same test.
- **Colliding selectors.** Selectors found at test time whose identity hashes share a home slot at
  the dictionary's capacity, and selectors of equal 32-bit hashes: all found; a removal from the
  middle of a cluster leaves the rest reachable.
- **A cache thrashed by a working set past its size**: 4 × the cache's entries of keys sent round
  robin and in a random order, with collections forced (`MANYTALK_GC_STRESS`): every send runs the
  method `lookup_method` finds (the answer, never a stale one); the misses equal the simulation's.
- **The stamp.** An entry filled before a collection never hits after it, under GC stress on both
  executors; the counter's wrap forced by a test hook that starts it near 2^24: the full clear runs
  and no entry of a previous generation hits.
- **The epoch.** An installation on one worker is seen at another's next send, by the cache and by
  a compiled send's inline cache (ADR-036 B.6's existing tests, at the sized geometry).
- **Level 0.** An issue record's `cache_index` at the largest set (16 383) and a lesson that follows
  it on another worker's cache (the existing `level0_follow` tests at 16 384 sets); a lesson after
  a clear (the stamp moved, the epoch not) does not follow a pre-clear entry, and one after a resize
  finds nothing and changes nothing.
- **Resize.** A session over today's image that loads 30 000 methods: the cache resized at the next
  collection's clear, every send answering what `lookup_method` finds before and after.
- **Sizes.** A session over the `c30000m10` image allocates 16 384 sets, one over today's image the
  rule's 2 048; the suite's outcomes at both unchanged.
- **The switch.** `--method-cache-sets 64` and `65536` taken by `run`, `test`, `serve`, `verify
  --fixpoint` and `mcp`, the sets in force those (and no resize at a clear); `0`, `63`, `100`,
  `131072` and a word refused with exit status 2 naming the range; the variable's same values
  reported on standard error and ignored, the option winning over a valid variable. The suite
  under `--method-cache-sets 64` — a cache thrashed by every test — with every outcome the
  default's (`cli.rs`'s tests and a leg of the slice's own checks, not of `scripts/check.sh`).

### G. Image format 2 and the migration (one story for ADR-038 and ADR-039)

**What format 2 is.** The header's format version 2 (`mt_heap::image::FORMAT_VERSION`); section 4's
symbol table hashed (ADR-038 B: `{ SYMBOLS. SIZE. TOMBSTONES }`); every method dictionary hashed
(section B, option 2). Both are object layouts the runtime reads, so the runtime layout version
moves to 12 as well (`verify` compares it); the bytecode version stays 2. `manytalk version` prints
`(image format 2, bytecode 2, runtime layout 12)`. (*Corrected by slice WS-S1*: this record said 11,
which slice WS-PF6 took before the format's move for the RESIZED header bit, D205.)

**A format-1 image is refused, not converted** — and so, until 1.0, is every image of a format
older than the binary's (D201 (1): "A change in the image format can happen all time with reason.
The question is rather on whether to still suppor loading an older format. We can refrain from
doing so until the first version 1.0 (no beta)."). The loader compares the format version first
and answers `unsupported image format version 1` — to become a message that names the remedy,
"rebuild it with `manytalk build` (or `build --project`)". No converter is written, because no
image exists that its sources cannot rebuild: the image is a build artefact of the sources (D2;
ADR-005), and only `build` saves an image — a session's heap does not (ADR-033 G.5; a running
image's save is M10's). A converter would be code for no image. Since a format-1 binary also
refuses a format-2 image (its loader compares the same field), neither side misreads the other,
which a layout change alone would not guarantee (ADR-023 D.2's case: the loader does not compare
the layout). Under D45 the 0.8 series leaves support when 0.9.0 is cut. From 1.0 on, which formats
a binary still loads — a reader of the older one, or a conversion at load — is the question D201
leaves to that release, together with M10's saved images.

**What each consumer needs:**

- **`scripts/release-gate.sh`**: nothing new in its steps — it builds a fresh image (step 0) and
  every later step runs on it; the bootstrap fixpoint (`verify --fixpoint`, step 2) reads the
  dictionaries through the runtime; the expected `--version` line in `tools/tests/test_package.py`,
  `crates/manytalk/tests/cli.rs` and `crates/mt-boot/tests/image_round_trip.rs` moves to format 2
  and layout 12. The §34.4 baseline is taken again at the release, as after any change of code.
- **The bootstrap fixpoint**: unchanged in what it compares (methods by selector, bytecode and
  literals); the dictionaries' order no longer follows installation, which it never compared.
- **The archives** (`scripts/package.sh`; on Windows ADR-024 E.1's): each builds its image fresh
  from the corpus it carries; nothing to change. A user upgrading replaces binary and image
  together, as the archive ships them; a checkout's `build/kernel.mtimage` and a project's
  `build/<name>.mtimage` are rebuilt by `manytalk build`. The CHANGELOG of 0.9.0 says so.
- **`ensure_image`** (`run`, `test`, `serve` without `--image`): a default image of format 1 is
  refused at the load with the message above — today `run`, `test` and `serve` load an image of
  another layout without comparing it (`docs/maintain/development.md`; only `verify` refuses one), so this
  is new. The order of ADR-021 G.1 matters for the message: a stale `build/kernel.mtimage` in the
  working directory (a checkout's) takes precedence over the image bundled next to the executable,
  so a user who unpacks 0.9.0 and runs it inside an old checkout meets the old image; the message
  names the image's path and says that it took precedence and is to be rebuilt or removed. It is
  not rebuilt automatically: older formats are refused before 1.0 (D201 (1)), the default image
  among them.
- **`manytalk inspect`** refuses a format-1 image with the same message (it opens the image through
  the same loader) instead of describing it.
- **A server** swaps its binary only with a fresh image (ADR-023 G.8's rule); a format-1 image now
  fails at the load, not later.
- **Windows**: the same code and the same format (little-endian 64-bit words; the tables' order a
  function of the salt and the contents, no address), so images stay byte-identical across
  platforms as today; the x86-64 JIT reads neither table. The cache's memory at 127 workers is
  section B's; the readings of section H on the administrator's Windows machine, with notice.
- **The size sweep** (`tools/size_sweep.py`) and the stage gates build their images: nothing.
- **The documents that name format 1**: `README.md`'s two `--version` lines (macOS and Windows),
  `docs/maintain/development.md`'s `manytalk version` row, the roadmap's "Platforms and formats", ADR-005's
  notes; and `crates/manytalk/tests/cli.rs`'s layout test (an image of layout 9 crafted from a
  fresh one, which becomes a format test).

### H. Holds I would take

*Read on the release Mac on 2026-12-22 (the notes of slice WS-M3); the Windows rows are open.*

Nothing here hangs on a timed number for its direction; the prices are read in M3's hold, on the
release Mac against main at L0 and L1 under D55's floor (about 45 minutes): the `interp` rows of
`platform_costs` and `tx_costs`' `Plain` loop (the hit path's mask load, ADR-026 B.5's guards), the
reference suite's wall at 1 and 15 workers, `level0_costs --only idle`, ADR-038's three rows, and
the working-set doit of section A at `c30000m10` for W = 4 000 and 16 000 (the miss's cost with
hashed dictionaries and with each size), and the collections' pauses at 15 workers (the clears).
Every count of this record is the reference executor's: M2's slice counts the misses again under
`--parallel --jit on` (the suite's legs of `scripts/check.sh`), where the inline caches answer
most sends first, before the hold. On the administrator's Windows machine the `interp` rows and
the suite at 127 workers, for the cache's size against Zen 5's 48 KiB L1d and the pauses' memsets.

### I. The switch: `--method-cache-sets N` (D201 (5))

The administrator: "method cache size: Im am fine with the defaults, but this would call for
another CLI parameter for an override." M2 builds it:

- **The option** `--method-cache-sets N`, a runtime option of `run`, `test`, `serve`, `verify
  --fixpoint` and `mcp` (before the command or after it, as the other runtime options; `build`
  refuses it as it refuses them all): every worker's method cache has N sets of two ways for the
  whole session, and no resize at a clear. Without it the default of C.2: a set per 8 of the image's
  methods at the session's start, rounded up to a power of two, from 1 024 to 16 384 sets, resized
  at a collection's clear when the image's methods have doubled.
- **Its range**: a power of two from 64 to 65 536. 64 is the smallest whose least-recently-used
  bits fill one word (a bit a set, `CACHE_SETS / 64` words today); it lets a forcing test thrash the
  cache with any suite. 65 536 is the largest whose set indices, 0 to 65 535, fit
  `Level0Issue::cache_index: u16` (ADR-028's record, which an issue carries the set in) — a larger
  value would widen that record and is refused, as is every other value: a usage error, exit status
  2, naming the range (`--orec-stripes`' form).
- **Its variable** `MANYTALK_METHOD_CACHE_SETS`, as the collector's and the JIT's sizes have theirs
  (`MANYTALK_GC_LOCAL_BUDGET`, `MANYTALK_JIT_CODE_LIMIT`): it stands for the option, which wins; a
  value outside the range is reported on standard error and ignored, the default kept.
- **Its memory**, said in `docs/use/cli.md`: 64 bytes a set a worker for the entries (1 MiB at 16 384,
  4 MiB at 65 536), 10 bytes a set more for restricted Level 0's arrays where `--level0` considers
  a send; at 65 536 sets and 127 workers, 508 MiB, with Level 0's 587 MiB.
- **`docs/use/cli.md`'s rows**, in the runtime options' table and the variables' table:

  | Option | Value | Default | Environment | Commands | Meant for | What it does | Reference |
  |---|---|---|---|---|---|---|---|
  | `--method-cache-sets N` | a power of two, 64 to 65 536 | a set per 8 of the image's methods, 1 024 to 16 384, resized as code loads | `MANYTALK_METHOD_CACHE_SETS` | all four and `mcp` | tune | The method cache's sets a worker, two ways of 32 bytes each, fixed for the session: 1 MiB a worker at 16 384, 4 MiB at 65 536 | ADR-039 C.2, I (a link in `docs/use/cli.md`); D201 (5) |

  | Variable | Option it stands for | Read by | What an unusable value does | Reference |
  |---|---|---|---|---|
  | `MANYTALK_METHOD_CACHE_SETS` | `--method-cache-sets` | all four sessions and `mcp` | Reported and ignored (the default) | ADR-039 I; D201 (5) |

  and a paragraph beside the other caches' that says when to set it — a session whose working set
  passes the default's entries, a machine of many workers short of memory — and that the System
  view reports the sets in force (`RuntimeDiagnostics` gains them in M2). `tools/cli_doc_check.py`
  holds the option and the variable to the rows.

## Consequences

- A miss costs probes in proportion to the classes it passes: about 5.5 in the suite where it
  compares 42.8 selectors today; a class of any size and a hierarchy 40 deep stop being cliffs;
  installing N methods into one class is O(N), no longer O(N²).
- At application size a working set of 12 000 keys hits 83 % of the time instead of never; 48 000
  keys still miss mostly — cheaply.
- The cache's memory grows with the image, to 1 MiB a worker; its clears stop costing its size.
- The image format moves to 2 with ADR-038, the runtime layout to 12; format-1 images are rebuilt.
- What loads pay most — the epoch's global flush — stays in 0.9; selective invalidation is planned
  in a record of its own, option g first, bound to no release (D201 (4)).
- The cache's sets can be set for a session (`--method-cache-sets`, section I).
- No image of an older format loads before 1.0 (D201 (1)).

## Evidence

**How the counts were taken.** ADR-038's counting patch (a local branch of main 86601f54, never
merged) adds to `lookup_fill` a second, counting walk of the same chain (classes visited, selectors
compared, the largest dictionary scanned, histograms), to `behavior_install_method` its scan's
comparisons, and to `bump_code_epoch` and the collections' clear their counts; with the measuring
feature `placement` and `MT_CACHE_SIMS=on`, the simulations (ADR-026 B.6 item 5) were set to the
identity index and LRU at 1 024 × 2 to 262 144 × 2, each in three forms: as shipped; **kept**
across the collections' clears (keyed by the selector's hash, which no collection moves); and kept
**and blind to the epoch** — a bound on what selective invalidation could reach, not a cache that
could ship. The suite's runs used a second build machine (untimed); the working-set doits the
release Mac outside every hold.

**The reference suite** (`manytalk test`, the reference executor, seed 1; 2 462 tests, 2 327
passed, 135 skipped):

| Image | Lookups | Misses (1 024 × 2) | Classes a miss | Selectors a miss | Largest dictionary, deepest chain | Clears: epoch, collections |
|---|---:|---:|---:|---:|---|---|
| `c0` (673 classes) | 502.5 million | 1 718 615 | 2.58 | 42.8 | 418, 14 | 3 860, 225 |
| `c1000m4` (1 673 classes) | 547.6 million | 2 070 211 | 2.88 | 41.3 | 418, 14 | 3 860, 230 |

The selectors a miss compared, in powers of two (`c0`): 1: 109 223; 2–3: 166 840; 4–7: 221 748;
8–15: 223 258; 16–31: 313 058; 32–63: 369 210; 64–127: 154 117; 128–255: 138 460; 256–511: 22 585;
512–1 023: 137. On `c1000m4` the simulations read 2 070 211, 1 796 835, 1 572 033, 1 567 423 and
1 567 321 misses from 1 024 × 2 to 262 144 × 2, and 57 228 kept and blind to the epoch at 65 536 ×
2.

**The bootstrap fixpoint** (`verify --fixpoint`, today's image, 87 s on the second machine): 1.31
million misses with no epoch move at all (the in-image compiler's working set and 101 collections),
39 selectors a miss, 357 858 interning calls of which one inserted.

**The loads** (ADR-038's doits; the counts per item are the same at `c0`, `c1000m4`, `c10000m14`
and `c30000m10` within 1 %, since the loader's own code is the working set): section A's table.

**The working sets** (`c30000m10`, the release Mac, untimed): a doit builds W instances of the
padding classes `SweepPad00001…` and their selectors `sweepPadNNNNNmK`, then sends each by
`perform:` once a pass, in order or in a fixed random permutation; a run of one pass and a run of
six, the counts' difference divided by five; no collection fell in the passes but at W = 256 000
(three, in both runs alike).

## Decisions (D201, 2026-12-17)

The administrator's words, at about 13:56, answering this record's questions and ADR-038's:

> "A change in the image format can happen all time with reason. The question is rather on whether
> to still suppor loading an older format. We can refrain from doing so until the first version
> 1.0 (no beta). Symbols shall be collected (as we never know what an application will do with
> them). But we may restrict the collection of method selectors and Class names to a full GC if
> that helps. No need for any interim speed-up in the 0.8 that 0.9 will fix anyway. Yes, we should
> clear only the affected cache entries on method changes, but does not necessarily have to go to
> 0.8. method cache size: Im am fine with the defaults, but this would call for another CLI
> parameter for an override."

1. **Selective invalidation** (question 1): wanted — "Yes, we should clear only the affected cache
   entries on method changes, but does not necessarily have to go to 0.8" —, planned in a record of
   its own, option g first (C.3, C.4), bound to no release and no condition of 0.9.0.
2. **The cache's ceiling** (question 2): the default, 16 384 sets — "Im am fine with the defaults"
   —, with an override on the command line, `--method-cache-sets` (section I).
3. **A default image of format 1** (question 3): refused, as every image of an older format until
   1.0 (G).

## Notes of slice WS-M1 (2026-12-22): the dictionaries as built

M1 is built as sections B (option 2), C.1, D, E.1, F and G say, in `mt_heap::method_dictionary`;
the cache (C.2, I) is M2's. What the build settled, added or corrected:

1. **The versions.** The triple is `(image format 2, bytecode 2, runtime layout 12)`. G and the
   Consequences, as accepted, say 11, which D205 took for the resized objects (slice WS-PF6)
   afterwards.
2. **The load factor is two thirds**, B's upper bound. The counts, over the suite as below:

   | Load factor | Slots read a miss | Slots read a class | Image |
   |---|---:|---:|---:|
   | the linear scan (before) | 43.0 | 16.7 | 19 361 152 bytes |
   | 2/3 (built) | 4.52 | 1.76 | 19 495 600 bytes (+0.7 %) |
   | 1/2 | 3.63 | 1.41 | 19 583 280 bytes (+1.1 %) |

   One half saves 0.9 slots a miss. It was not taken because it cannot keep F's bound of four slots
   an entry after removals: a dictionary that has just shrunk would be half full, its own limit, and
   the next installation would grow it again. At two thirds a growth leaves the arrays a third full
   and a shrinking half full, so at least a quarter of the entries are installed or removed between
   two rehashes.
3. **A removal shrinks the arrays** when it leaves fewer than a quarter of the slots taken, which B
   did not say and F's bound needs. The smaller arrays are allocated before the world stop, as a
   growth's are; where the heap refuses them, or another worker changed the dictionary meanwhile,
   the removal keeps the arrays it has, so it never fails for memory. A dictionary then has more
   slots than the bound until the next removal.
4. **Only a completed Symbol is installed.** The hash decides an entry's slot, and an instance of
   Symbol under construction (`Symbol basicNew:`) gets another hash at its completion: the entry
   would be lost. `behaviorInstallMethod` fails for one before any effect; the linear dictionary
   took it. The loader refuses an uncompleted selector for the same reason.
   Since 2026-12-27 what is installed is the interned Symbol of the same characters
   (`primitives::symbol_arg`): a send looks up by that one, and never found the method under another. A lookup by
   reflection and a removal take the interned one too (`Interpreter::name_to_compare`).
5. **`nil` and immediates.** A free slot is `nil`, and a send can be handed `nil` as a selector
   (`perform:`), so the lookup answers "none" for `nil` and for what is no reference before it
   probes.
6. **One preparation for both writers.** The class update's regenerated method (D's `system.rs` row)
   uses the installation's own two steps, what the change needs allocated before the stop and stored
   within it; it copied both arrays at every update before. The method it replaces is now reported
   to the frozen region's ceiling (ADR-033 H.9), as the installation's is.
7. **The loader's check** (E.1) also refuses a selector in two slots, a method without a selector or
   the reverse, arrays of different lengths or of no power of two, and a SIZE outside the load
   factor. Since the slice's review it refuses as well what an entry must not hold and arrays that
   are not a dictionary's own: a selector that is no Symbol and a method that is no CompiledMethod
   (by the image's well-known classes; compiled code of a block passed before, whose slots a send
   would read as a method's), METHODS being the SELECTORS array, and an array two dictionaries
   share, into which an installation in one class would write the other's. And it checks the
   dictionary of every class object a lookup would read one from, one of fewer than sixteen slots
   too, which it left out. It reads each dictionary's slots once, plus one probe sequence a
   selector, and one header of each selector and each method; the arrays are compared by sorting
   their places. At `c30000m10`: 61 346 dictionaries, 624 340 slots in each of the two kinds of
   array, 310 232 entries, 469 335 slots read by their probes and 122 692 places sorted: about 2.7
   million words read, where the loader's general checks go over the image's 17.0 million. The
   review's additions are the 310 232 methods' headers and the sort; the kernel image has 1 346
   dictionaries and 10 232 entries.
8. **The snapshot is made at its full size.** `Behavior >> methodDictionary` copies the entries in
   slot order, sorted by their hashes' low bits, and answers an `IdentityDictionary`, which probes
   by the same bits. Grown from its smallest size as it was before, it took each half of the
   entries into one half of its slots, in one run: the review counted 12.8 million interpreter
   steps for a class of 5 000 methods and 158 million for one of 20 000, where the linear
   dictionary's order of installation had cost 1.7 and 7.2 million. `IdentityDictionary new: count`
   has room for every entry from the start, and in a table that does not grow the order of the
   entries does not change what they cost together:

   | Steps a method | 250 | 1 000 | 5 000 | 20 000 | every kernel class |
   |---|---:|---:|---:|---:|---:|
   | Before the slice | 396 | 377 | 349 | 358 | 2.56 million in all |
   | The slice as first built | 550 | 536 | 2 562 | 7 919 | 2.69 million |
   | Made at its full size | 126 | 131 | 130 | 130 | 1.33 million |

   Every other reader of a dictionary's or the symbol table's slots was read for the same pattern.
   `move_into`, the symbol table's growth, the re-form's and the builder's tables are made at their
   full size; `methodsHoldingBindingsNamed` answers an Array; `ImageView`'s readers are the host's,
   whose tables hash otherwise. The corpus's readers go through the snapshot: `allSelectors`' Set
   and the selector index's dictionaries grow while they take its keys, and those are half full at
   most now, so that they no longer cluster (a class of 20 000: 413 steps an entry, 8 537 before
   the slice). What a hashed collection of the corpus costs that grows while it takes another's
   elements is the collections' own and older than this ADR.
9. **The re-check inside the stop** is forced, not raced: a debug build runs what a test set between
   the preparation and the stop (`mt_interp::primitives::before_code_stops`), so that another
   worker's change falls there every time — the last room taken, the prepared arrays outgrown, the
   selector installed meanwhile, the smaller arrays too small, and a class update's dictionary
   filled.

**The counts taken again** (untimed; section Evidence's patch at the lookup and the installation,
over the parent of this slice and over the slice; the second build machine). The suite is the
reference executor's, 2 471 tests, every outcome the same in both:

| Load | Misses | Classes a miss | Compared or read a miss, before → after | An installation's scan → its probe sequence |
|---|---:|---:|---:|---:|
| The reference suite | 1.72 million | 2.57 | 43.0 → 4.52 | 3.9 → 1.7 |
| The suite on `c1000m4` (1 673 classes) | 2.08 million | 2.88 | 41.5 → 4.87 | 3.9 → 1.7 |
| A method into a class of 2 000 (`lm`), per method | 540 | 2.23 | 33.3 → 3.8 (17 960 → 2 050 a method) | 999.5 → 2.7 |
| A class of 12 methods by `PackageManager` (`lp`), per class | 1 052 | 2.24 | 37.3 → 3.8 (39 230 → 4 040 a class) | 55 → 22 |
| An application's build of 4 000 methods (`build --project`), per method | 1.24 | 5.66 | 50.6 → 7.6 (63 → 9.5 a method) | 1.5 → 1.4 |

An installation makes its probe sequence twice, before the stop and within it, and moves fewer than
two entries on average over a dictionary's growth. The Consequences expected about 5.5 a miss.

**Forcing tests** (F's first three, and the loader's): `mt-heap`'s `tests/method_dictionaries.rs`
completes its selectors with hashes it chooses, so that clusters, equal hashes and sequences that
wrap around the arrays' end arise at any size; `mt-interp`'s `tests/image.rs` drives the runtime's
primitives and lookup over the kernel image (20 000 and 70 000 methods in one class, hierarchies 40
and 200 deep, colliding Symbols found at test time, a removal in a heap that refuses the smaller
arrays), and `ClassDefinitionTest` a class update at every size of the class side from 0 to 12
methods. The review added the snapshot's steps at up to 20 000 methods, the re-check's cases (9),
the frozen region's count of a replaced and a removed method (6), the loader's further refusals (7),
those by well-known class over a kernel image in `mt-boot`'s `tests/image_round_trip.rs`, and in
`BehaviorSnapshotTest` two races: writers and readers of one dictionary, and a class update beside
writers of the class side. Each was seen failing under a seeded defect, the linear scan's cost among them (every home
slot 0).

## Notes of slice WS-M2 (2026-12-22): the cache as built

M2 is built as sections B (option b), C.2, D, E.2, F and I say, in `mt-interp`'s `send.rs`. What
the build settled, added or corrected:

1. **The arrays change at the first fill after the clear**, not in it (B, "Sized when?"). A
   collection's leader clears every worker's cache inside the stop (`Roots::trace`), so an
   allocation there would lengthen every worker's pause by all the workers' arrays. The clear
   compares the image's methods with twice the count the size was taken from and notes the new
   count; the worker makes its arrays when it next fills an entry, outside the stop. The cache is
   as empty then as at the clear. No worker resizes another's cache.
2. **A resize that cannot be allocated keeps the cache as it is** — all arrays are allocated before
   any is replaced — and the next collection asks again. A cache never shrinks: when methods are
   removed, a smaller count keeps the size.
3. **The methods are counted by the session's `World`**, by the installations that add an entry, the
   definitions of classes with forms, whose generated `initializeDeclaredBindings` no installation
   makes, and the removals; an installation that replaces a method counts nothing. The count is what
   `image_methods` reads of the class table, and a class redefined or removed keeps its place there
   (ADR-023): its methods stay counted, in the session and in one over an image saved from it. To
   take them off at the rebinding would need a mark on the retired class that both counts read, and
   the cost of not doing so is a cache larger than the live methods ask for, 1 MiB a worker at most.
4. **The stamp is the epoch above 24 bits of clears.** 0 names an empty way, so the clears count
   from 1, and a full clear empties the arrays when they would pass 2²⁴ − 1. The epoch keeps 40
   bits.
5. **The least-recently-used bit moved into the entry** (the first way's class word, bit 31; class
   indices have 24 bits). With the mask a field, the hit would otherwise load two words more: the
   sets' count and the clears, beside the array of bits. **The hit path**, read in the generated
   code of the release build's `lookup_cached` (arm64, and x86-64 for Windows; one codegen unit):

   | | Before | After |
   |---|---|---|
   | Words loaded | the sets' address, the way's tag, class, selector and stamp, the hit count, the method, the resolution, the word of LRU bits | the sets' address, **the sets' count, the clears**, the way's class (with its bit), selector and stamp, the hit count, the method, the resolution |
   | Compared, first way | tag, class, selector, epoch | class, selector, stamp (on arm64 one branch for the three) |
   | Branches added | — | one, for a cache of no set, which the compiler cannot rule out |

   One load more, as B allows. The set's index needs no bounds check. Section I's reason for 64 as
   the smallest size, that the bits fill one word, no longer applies; the range stays as decided.
6. **A clear leaves Level 0's bytes and record indices** where it wrote them all before: a slot's
   are reset by its fill, and no send reads a slot's without a hit in it.
7. **`level0_follow` compares the stamp** (D), and an issue's set that lies past the arrays of the
   cache that learns the lesson finds nothing. After a resize a set of before names another set of
   the new arrays; the lesson then needs an entry of the same class and method with today's stamp,
   which is the entry it is for.
8. **`RuntimeDiagnostics methodCache`** (primitive `methodCacheStats`, a diagnostic) answers the sets
   in force, whether the switch fixed them and the count of the image's methods; the System view
   shows them.

**The counts taken again** (untimed; the measuring build `placement` of the parent of this slice
and of the slice; every outcome of the suite the same in both). The simulations follow the
shipped geometry: `shipped-2048x2` counts what the cache counts, hit for hit.

| The reference suite | Lookups | Misses | Evictions | Clears |
|---|---:|---:|---:|---:|
| Reference executor, before (1 024 sets) | 517.9 million | 1 767 354 | 346 946 | 4 194 |
| Reference executor, after (2 048 sets) | 518.6 million | 1 615 518 (−8.6 %) | 122 558 (−65 %) | 4 197 |
| On `c30000m10`, before (1 024 sets) | 2 527.2 million | 7 985 871 | 6 508 199 | 4 206 |
| On `c30000m10`, after (16 384 sets) | 2 523.9 million | 5 699 894 (−29 %) | 2 842 642 (−56 %) | 4 208 |
| `--parallel --jit on`, 15 workers, before (two runs) | 241.9, 241.5 million | 2.66, 2.64 million | 146 534, 144 029 | 7 325, 7 310 |
| `--parallel --jit on`, 15 workers, after (two runs) | 242.0, 242.2 million | 2.63, 2.63 million (−1 %) | 55 278, 57 587 (−61 %) | 7 343, 7 358 |

Under the parallel executor with the JIT the inline caches answer half of the sends before the
cache is asked. 98 % of the misses that remain fill an empty way: they are the first lookups of
fifteen caches after a clear, which no size saves. At application size it is the working set that
misses:

| W elements (keys), `c30000m10` | Misses an element and pass before (1 024 sets) | After (16 384 sets, the default) | `--method-cache-sets 65536` |
|---|---:|---:|---:|
| 1 000 (3 000) | 2.35 | 0.02 | 0.00 |
| 4 000 (12 000) | 3.00 | 0.51 | 0.03 |
| 16 000 (48 000) | 3.00 | 2.49 | 0.47 |
| 64 000 (192 000) | 2.97 to 3.00 | 2.54 to 2.89 | 1.06 to 1.16 |
| 256 000 (768 000) | 2.96 to 3.00 | 2.33 to 2.98 | — |

They are section A's simulated values. What they cost in time is in the notes of slice WS-M3.

**Forcing tests** (F's cache rows; each at any size of the corpus, each seen failing under a seeded
defect):

| Row | Where | Seeded defects it failed under |
|---|---|---|
| Thrash | `send.rs` (a model of least recent use beside the cache, four times its entries, in order and at random), `tests/image.rs` (against `lookup_method` at 64 to 65 536 sets) | the wrong victim, no bit written, a selector not compared, a mask of the old size |
| The stamp | `send.rs` (the wrap), `tests/image.rs` (collections that exchange the selectors' addresses, looked up through two workers' caches) | a clear that does not count, a wrap that does not empty, a collection that clears its leader's cache alone |
| The epoch | `send.rs` (epochs that differ in one bit), `tests/image.rs` (one worker's installation, another worker's filled cache), `tests/jit.rs` (every executor) | a stamp without the epoch, or with 16 bits of it |
| Level 0 | `send.rs` (an issue's set before and after a resize, at the largest set), `tests/level0.rs` (also the counts at 64, 2 048 and 65 536 sets) | an issue that keeps 8 bits of the set; a lesson that ignores the stamp, the method or the set's range; a fill that keeps the slot's byte; arrays that stay behind |
| Resize | `send.rs`, `tests/image.rs` (30 000 methods loaded into today's image, then removed), `tests/jit.rs` (a cache of 1 024 sets resized under every executor, one worker and four, the JIT off and on) | no resize, one before the doubling, one inside the stop, one counted though refused, a replacement or a removal miscounted, a definition's generated method not counted |
| Sizes, the switch | `send.rs`, `manytalk`'s `session.rs` and `tests/cli.rs` | another rule, a fixed size that resizes, a worker of the default's size, the variable over the option, a size that is no power of two |

The image suite under `--method-cache-sets 64` and `65536` answers the default's
outcomes and messages, test for test (`tools/level0_diff.py`'s pairing), in every form run: the
reference executor, the same with `--low-latency` and `--level0=broad`, `--parallel` with the JIT
off and on, and in the build of the three verifiers (`barrier-verify`, `heap-verify`,
`frozen-verify`) a collection forced every 10 000 allocations under the reference executor and
under `--parallel --jit on`; at 64 sets also `--level0=broad --parallel`, and in the verifiers'
build `--gc-compact always` with collections forced and `--low-latency` in parallel.

## Notes of slice WS-M3 (2026-12-22): the hold

M3 is read on the release Mac: main at ccb0cbfb against 1e559c2d, the tree before 0.9.0 (1 024 sets,
sorted dictionaries), at L0 and L1 under D55's floor. The rule, the builds, every row and its ranges
are in `crates/mt-conformance/benches/RESULTS.md`, section "WS-M3: 0.9.0's holds".

**The hit path's price** (one worker, the JIT off, today's image, 2 048 sets; after over before, L0
and L1; a row is flagged above 1.01 at both):

| Row | Ratio | Row | Ratio |
|---|---|---|---|
| Plain | 1.005, 1.005 | ifNotNil | **1.011, 1.023** |
| Plain, `--reference` | 0.997, 0.997 | storeRef | 0.994, 1.005 |
| loop | 0.988, 0.996 | object | 1.009, 1.013 |
| send | 1.004, 1.004 | storeOld | 0.998, 1.014 |
| SmallInteger | 1.0096, 1.016 | Array | 0.992, 1.003 |
| Float | 0.994, 0.992 | garbage | **1.013, 1.013** |

Plain, whose every send makes the one load more of the notes of slice WS-M2, item 5, reads 1.005.
**The size is not the cause of `ifNotNil`'s 1 to 2 %**: read once more with the switch, it is 1.014
and 1.006 at 1 024 sets, the old size, and 1.005 and 1.011 at 2 048. The flag did not repeat, and
what is left, about 1 %, is the code's or its placement's. `garbage` is a row of collections, not of
sends; a bounded look (RESULTS.md) found the symbol table's pass too small to be its cause.

**The working sets** (`c30000m10`, 16 384 sets by the default; the misses are the notes of slice
WS-M2's):

| W elements (keys) | Order | Time, after over before (L0, L1) | Misses an element and pass |
|---|---|---|---|
| 4 000 (12 000) | round robin | 0.729, 0.736 | 3.00 → 0.51 |
| 4 000 (12 000) | random | 0.754, 0.758 | the same |
| 16 000 (48 000) | round robin | 0.806, 0.815 | 3.00 → 2.49 |
| 16 000 (48 000) | random | 0.850, 0.855 | the same |

At W = 16 000 five in six of the misses remain and a fifth to a seventh of the time is gone, so
there most of the gain should be the hashed dictionaries' (section B's option 2), the misses made
cheap, and not the size's; the hold has no arm that separates the two.

**The rest of section H.** The suites' walls over the tests both trees have: 0.990 and 1.001 under
`--reference`, 0.981 and 0.979 under `--parallel --jit on` at 15 workers. `level0_costs --only
idle`: no row flagged, 0.973 to 1.020 at a layout. ADR-038's three rows and the collections' pauses
are in [its notes](ADR-038-symbol-interning.md#notes-of-slice-ws-m3-2026-12-22-the-hold). **Not
read**: the administrator's Windows machine, the `interp` rows and the suite at 127 workers, for the
cache's size against its 48 KiB L1d and the clears at 127 workers.
