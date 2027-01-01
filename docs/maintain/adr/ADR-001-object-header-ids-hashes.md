# ADR-001: Object header, formats, object IDs and identity hashes

Status: Accepted (the administrator's approval 2026-10-18 after the acceptance review: "ADR-001 to 005, 007, 008 and 011 accepted; ADR-006 accepted in part (instrumentation rule and day-one hooks), its transaction design stays Proposed until M5; open questions as recommended";
evidence from spike `spikes/toy-heap` recorded below)
Date: 2026-10-17
Spec: §1 (object model), §1.7.5 (derived hashing), §2 (identity objects and hashing), §4.13.1
(leaf subdivision), §29 (GC), §2.1 (image identity domain)

## Context

Every object needs, cheaply and at every access: its branch (value or identity), its class, its
ownership tag for the access barrier (ADR-002), a definitive identity hash before application code
can observe it (§2.2, including inside tentative execution), and a stable 64-bit object ID that
encodes no order, address or ownership (§2.1). Hashes and IDs must survive relocation by a moving
collector and image save/restore. Level 0 (stages 7–8) must later be able to defer ID reservation
to valid frontiers (§2.5) without changing hashing.

## Decision

Two 64-bit header words precede every heap object.

| Word, bits | Field | Notes |
|---|---|---|
| H0 0–2, 6, 7 | GC mark, FORWARDED, PINNED, REMOTE, RESIZED | the forwarding pointer overlays H0 during a copy; a sliding compaction forwards from side tables (ADR-034 A.3); RESIZED (bit 7, since slice WS-PF6 and D205, the amendment below) marks an object `basicResize:` shrank; REMOTE (bit 6, the amendment of slice tessera-hood-standin below) marks a remote object's stand-in; no bit is left reserved for ADR-006's barriers |
| H0 3 | BRANCH | 0 identity, 1 value |
| H0 4 | COMPLETED | construction storage vs completed value (§1.3) |
| H0 5 | HAS_ID | an object ID exists in the side table |
| H0 8–15 | FORMAT | pointers, bytes, words, compiled code, weak, and all-ASCII bytes (the kinds of bits 8–13; the last since ADR-021's amendment below); REFERENCE_FREE (bit 14, ADR-016 amendment below); overflow-length (bit 15) |
| H0 16–39 | CLASS_INDEX | 24-bit class-table index; the class record holds the optional value descriptor |
| H0 40–63 | SIZE | slot count; larger objects store a length word |
| H1 0–31 | IDENT_HASH | assigned at allocation from a per-worker, address-independent xorshift stream; for values replaced at completion by the cached semantic hash so `identityHash = hash` (§1.1) |
| H1 32–63 | LEAF_SUBDIVISION | ownership tag: 0 runtime-protected, 1 immutable contents (completed values, and read-only identity objects such as the Arrays of `asReadOnlyCopy`, descriptors and manifests — equality follows BRANCH), otherwise an index into the subdivision table (ADR-002) |

Immediates — SmallInteger, Character, SmallFloat — are tagged words in the value branch. One tag
pattern is reserved for internal deferred references (§25) and is never produced before stage 7.

**Object IDs (decision D5).** A 64-bit ID is a 48-bit counter value in bits 0–47 plus bits 48–63
reserved for future use: zero today, never interpreted by the baseline, preserved verbatim across
save/restore. Counter values are assigned lazily — on first numeric observation, on use as a
ledger principal key, or at image save — from a global 48-bit counter handed out to workers in
blocks and passed through a keyed 48-bit bijection (a four-round Feistel network over two 24-bit
halves with a per-image key) so that no allocation order is recoverable. IDs live in
`IdTable: Oop → u64`, rebuilt by the collector for objects with HAS_ID when they move. The key,
the high-water mark and the table are the identity domain saved with the image. Abandoned block
remainders are never reused. Exhausting the 48-bit space is an allocation failure (§2.1).

Hashes and IDs are independent (§2.5 last paragraph): hashing is free in tentative execution,
while ID reservation goes through a reservation primitive that Level 0 can defer to a valid
frontier and that an abort can never recycle.

## Consequences

- 16 bytes of header per object; a 24-bit class index bounds the class table at 16 M classes.
- The access barrier reads only H1 (tag) on the fast path; registration (§4.13.2) and lease
  consolidation (§4.22.6) rewrite H1 of affected members under the quiescence handshake.
- Values gain hash stability "for free": the semantic hash computed at completion is the
  identity hash, and it never changes afterwards (§1.7.5).
- The collector must keep `IdTable` consistent across relocation; GC-at-every-allocation stress
  tests cover this.
- Diagnostics that want "how many objects have IDs" read `IdTable`, not the heap.

## Evidence

`spikes/toy-heap` (2026-10-17, Apple M4 Max, release, median of 11 runs; `RESULTS.md` there has
the full tables). A toy heap with this exact header, tagged words, semispace Cheney collection
between *different* base addresses, lazy 48-bit Feistel IDs in a side table and a byte-level image
round-trip to a third base address, driven by a fuzzer with a shadow model (1.16 M objects,
~460 k IDs, two collections per round plus restores). All invariants held:

- hashes and IDs unchanged across every collection and every save/restore;
- IDs unique and never re-issued after an object dies (`IdTable` keys are weak roots: rewritten
  when the object moves, dropped when it dies);
- the Feistel network is a bijection on 2^20 consecutive inputs; Spearman ρ(allocation order, ID)
  = −0.00067 over 100 k objects, so no order is recoverable;
- the top 16 bits of every ID are zero; a counter started at 2^48 − 1500 yields exactly 1500 IDs
  and then an error, never a wrap.

| Measurement | Result |
|---|---|
| GC, 100 k live objects (4 MB) | 1.64 ms per collection, 2.4 GB/s, 16 ns per object (1 M live: 22.8 ms) |
| ID first assignment / repeated lookup | 15.5 ns / 3.6 ns with an in-tree hasher (20.7 / 7.5 ns with SipHash) |
| `IdTable` rebuild per GC, 100 k live, 1 % / 10 % / 100 % of objects with IDs | ≈ 0 / +69 µs (4 %) / +707 µs (43 %) |
| `IdTable` rebuild per GC, 1 M live, 1 % / 10 % / 100 % | ≈ 0 / +1.8 ms (8–10 %) / +21.7 ms (≈ doubles the pause) |
| Inline ID slot alternative (+1 word per object) | 4.5–5.8 ns per object, paid by every instance |

Verdict: the lazy side-table design stands. Rebuild cost is linear in *live* objects that have
IDs, invisible at 1 % density and a bounded ≈ 2× pause only when every live object carries an ID
at the 1 M scale. Two recommendations adopted: the `IdTable` uses an in-tree hash function, not
SipHash (also supports ADR-007), and the table is double-buffered like the semispaces.

## Implementation notes (M1a, 2026-10-17)

`mt-core` and `mt-heap` implement this record with the following refinements:

- **Oop tags** (Spur-style, low three bits): `xx1` SmallInteger (63-bit two's complement);
  `000` heap reference (the all-zero word `Oop::NULL` is a physical "no reference", never an
  object); `010` Character (scalar in bits 3–23); `100` SmallFloat, reserved with a documented
  encoding and no constructor until the amendment on SmallFloats at the end; `110` deferred reference (§25), reserved — only a predicate
  exists and the physical store debug-asserts it is never written.
- **FORMAT byte**: bits 8–14 hold the kind (Pointers 0, Bytes 1, Words 2, CompiledCode 3,
  Weak 4; bits 8–13 once ADR-016's reference-free mark takes bit 14, see the amendment below);
  bit 15 is the OVERFLOW_LENGTH modifier (SIZE = 0 and a 64-bit length word follows
  H1). SIZE counts elements in the unit of the format — bytes for byte objects, so 16 MB before
  the length word is needed.
- **CompiledCode** objects are scanned exactly like pointer objects (an all-oop literal frame);
  bytecodes live in a separate `Bytes` object referenced from a slot. **Weak** slots are not
  traced and dead referents are cleared to `nil` after the copy.
- `nil` is a root held by the heap (`Heap::set_nil`) and is the fill word of fresh pointer slots
  and cleared references; `image_root` is the second heap-held root.
- `complete_value(oop, semantic_hash)` sets COMPLETED, writes the semantic hash into IDENT_HASH
  and sets the H1 tag to `Tag::VALUE`.
- References are virtual (`base + 8·index` into a `Vec<u64>` semispace), so no oop ever denotes a
  machine address and the spaces may be reallocated; the only two `unsafe` blocks are the
  `&[u64] → &[u8]` byte views, pinned to little-endian hosts.
- IDs reserved by objects allocated in a discarded attempt are consumed, never re-issued,
  consistent with §2.5 ("abort does not make a reserved ID reusable").
- `ClassRecord` carries `class_object` and `branch` beside the planned fields; `ImmediateClasses`
  answers `class_index_of` for SmallInteger, Character and SmallFloat.

Measured: 100 000 live three-slot objects collect in 2.07 ms (2 029 MB/s of live data, 20.7 ns
per object) — the spike's unchecked toy heap did 1.64 ms; the difference is chunk bookkeeping
and bounds-checked indexing. 39 tests incl. the ported fuzz suite (1 M objects, 28 collections,
save/restore every second round) and an 8 745-flip image-corruption sweep with zero panics.

## Implementation notes (M2 slice 2, WS-A2, 2026-10-17)

The heap became the shared heap of ADR-011 A.2. The header layout is unchanged; what changed
around it:

- **Semispaces.** They are `Box<[AtomicU64]>` reserved at `max_words` (default `1 << 28` words
  each) and never reallocated, so a word never moves. References stay virtual: `base + 8·index`
  into one of two spaces `SPACE_STRIDE` apart. Every slot and header access is a single-word
  atomic, `Relaxed` except the SeqCst accessors of shared cells. *Amended 2026-11-12 (ADR-032
  E.9; slice WS-R1P.3; D94 question 12):* `SPACE_STRIDE` is 2⁴² (4 TiB; 2³⁶ before), its shift in
  `SharedHeap::locate` derived from the constant, so that a ceiling may pass 32 GiB; a session's
  heap reserves its ceiling per semispace (`HeapConfig::with_ceiling`), the library's default
  staying `1 << 28` words. No header, image format (1) or runtime layout version (10) changes.
- **IDENT_HASH.** Each worker's `Heap` handle draws it from its own xorshift64* stream, seeded
  from the image key, the hash salt and the worker index. The stream state of every worker slot
  is saved with the image and resumed when a slot is attached again, so hashes remain
  address-independent, and no two workers share a stream.
- **IDs.** The 48-bit counter and the `IdTable` sit behind mutexes, and the blocks stay per
  worker. A first `object_id` checks HAS_ID and inserts under the table lock, so two workers that
  ask at once agree on one ID.
- **`unsafe`.** Besides the byte views, three places use it: the construction of the atomic word
  slices (`space::zeroed_words`, `Space::over`), the atomic class table, and the lent roots of the
  handshake. All stay in `mt-heap` (ADR-007 note).

## Implementation notes (ADR-014: sealed class-side state, 2026-10-17)

ADR-014 offered a reserved header bit of the class object for the sealed state of class-side
instance variables; none was taken. Sealing uses the H1 tag, whose value 1 the barrier already
treats as immutable contents: a sealed global or class-variable binding is retagged 1, and a
class side is sealed when its metaclass's declarations record (`class_object::
CLASS_SIDE_DECLARATIONS`, ADR-005 note) is. H0 bits 6–7 stay reserved for the transaction and
Level 0 barriers (ADR-006 hook 2).

## Open questions

Both closed at the acceptance review (2026-10-18):

- ~~Hash width: 32 bits (default) versus full SmallInteger range.~~ *Closed:* 32 bits. The hash
  fills the low half of H1, every image uses it, and a wider hash would need a third header word
  or a smaller ownership tag.
- ~~Inline ID slot.~~ *Closed:* not adopted. The spike's trigger stays recorded: consider an
  extended header with an inline ID only for a class whose instances reach ≥ 27–60 % ID density
  among ≥ 10^5 live, *moving* objects. A mostly non-moving old generation would make this moot
  for long-lived ID-bearing classes such as `Process`.

## Amendment (ADR-016: reference-free values, 2026-10-18)

Approved by the administrator on 2026-10-18 ("ADR-016 and the amendment to ADR-001 approved").

- **FORMAT bit 14 is `REFERENCE_FREE`.** The format kind narrows from bits 8–14 to bits 8–13
  (64 kinds; five are used), and bit 15 stays `OVERFLOW_LENGTH`. The H0 bits 6–7 remain reserved
  for the transaction and Level 0 barriers (ADR-006 hook 2).
- **Meaning.** Set only on a completed value whose representation contains no identity reference
  at any depth (ADR-016 §2): every slot an immediate, `nil`, `true`, `false` or a reference-free
  completed value; completed byte and word values qualify. A clear bit means "not known to be
  reference-free", never "has references", so the mark is a conservative cache.
- **Written once.** Value completion computes it from the slots' marks in O(slots) and writes it
  together with COMPLETED; nothing clears it afterwards. The collector copies H0 with the object,
  and the image saves and restores it.
- **Read by** the boundary engine (admission without the walk) and the failure encoder
  (`#completedValue` in O(1)). Equality, hashing, the barrier and reflection do not read it.
- **Compatibility.** Every image written before the change carries the bit clear, which is
  correct. The implementing change bumps the runtime layout version as every header change does
  (ADR-005) and changes `Header0::FORMAT_MASK` from `0x7F` to `0x3F`.

*Implemented 2026-10-18 (WS-V; ADR-016 implementation notes):* `Header0::REFERENCE_FREE`,
`reference_free()`, `with_reference_free()` and the narrowed `FORMAT_MASK` in `mt-core`;
`SharedHeap::complete_value` computes and writes the mark for every completion path, so the heap
alone guarantees it (`nil` counts by definition, compiled-code and weak shapes never qualify);
the image loader rejects a mark that the object's slots do not support, so a hand-made image
cannot claim one. Runtime layout version 3 (ADR-005 note). No measurable cost at completion
(ADR-016's table).

## Amendment (ADR-018: the tag space and 48-bit pids, 2026-10-18)

ADR-018 (M4's runtime interfaces, Proposed; G.3, A.1) keeps H1's ownership tag at 32 bits and
names its consequence: tags are never reissued and the high-water mark travels with a saved image,
so the tag space — not the pid space, nor the object-ID counter — is the long-run limit of an image
lineage. M7 may reissue retired tags that a full collection proves absent (ADR-018 open question
6, the administrator's); reissuing earlier would let a retained alias gain a new owner's authority,
and widening the tag is a header change of this record.

*Built in slice M4.0 (2026-10-18; ADR-018 "Implementation notes (M4.0)"):* the tag budget of the
authority tables counts the tags issued and the tag credits admissions hold. A lineage issues at
most 2³² − 3 tags (2 to 2³² − 2): `u32::MAX` is the empty marker of the per-operation caches of
ADR-002, so no subdivision carries it. Logical process ids are 48 bits wide, the width of the
object-ID counter (D5), and like object IDs never reissued; the header is unchanged.

*Built by WS-A7, slice A7.1 (2026-10-18; ADR-018 "Implementation notes (WS-A7, slice A7.1)"):*
run-time creation takes its tag from the budget — `OwnedRegion create`, a subregion's
registration and a host's process refuse a spent budget before any effect — or from a tag credit
an admission secured (a child's lazy home region, an actor's home region), so exhausting the
space is a `ResourceExhausted`, never a wrapped or reissued tag.

## Amendment (the Foundation's revision of 2026-10-19: representation identity, §1.8.4)

The administrator revised Foundation §1.1, §1.2, §1.5, §1.7.1 and added §1.8.4, the baseline numeric
domain. No header word or format changes; what changes is what the runtime answers:

- **`==` on values is representation identity** (§1.1–1.2): the same class with identical
  completed representations — byte and word representations equal element for element, pointer
  fields pairwise the same identity object or identical values, every field and not only the
  equality key (`mt_values::representation_identical`, the `identityEqual` primitive). It used to
  answer value equality. It is defined by representations, never by allocations, so a value and
  any copy the runtime makes of it are `==`; `identityHash = hash` still holds for values, and
  `==` implies `=`.
- **Floats**: every NaN is stored as the one canonical quiet NaN (`canonical_float_bits`, at
  allocation and for literals), so `Float nan == Float nan` and `==` never depends on a payload.
  `0.0` and `-0.0` keep their bits: equal, hashing alike, not `==`.
- **Fractions**: completion admits a denominator of 1 (`Fraction numerator: 1 denominator: 1`,
  §1.5); its exact key is the Integer's, so it equals and hashes like it.
- **Order**: `numeric_compare` is one total order consistent with `=` (§1.8.4), every NaN above
  every other number. The comparison primitives answer it for any two numbers without coercing,
  which fixed `(1/3) > 0.3333333333333333`, `Float infinity > (2 raisedTo: 2000)` and
  `Float nan <= Float nan`.

## Amendment (ADR-019: transactions, 2026-10-20)

ADR-019 (M5's runtime interfaces, Proposed; its questions decided by the administrator on
2026-10-20) changes no header word: H0 bits 6–7 stay reserved, and the striped orecs of every shared
location but a `SharedStorage` cell and a `var` binding's `VALUE` are keyed on `IDENT_HASH` (ADR-019
D.1): the hash is fixed at allocation and address-independent, so a stripe survives collections and
saves and a read-set entry for it holds no oop. A hash observed inside an attempt is definitive
(ADR-019 C.7): the object keeps it after the commit, and a discarded object takes it away.

*Built in slice M5.0 (2026-10-20; ADR-019 "Implementation notes (M5.0)"):* the stripe table
(`mt_authority::orecs::StripeTable`) indexes an orec as `mix(IDENT_HASH, unit) mod 2ᵏ`, Knuth's
multiplicative hash of the identity hash plus the slot or 64-bit unit; nothing uses it before
WS-T2.2. Runtime layout version 7 adds no header bit.

## Amendment (ADR-021: the object ID observed, an ASCII kind, the tag space, 2026-10-23)

ADR-021 (M7, the first outcome, Proposed; its sixteen questions decided by the administrator on
2026-10-23, D37) amends this record: `objectId` (ADR-021 D.3; `IdentityObject >> objectId`, a
corpus choice) **observes the lazy ID** of §2.1 — observing reserves it (§2.5), so the inspector
asks for it only on request (`inspect.id`) and a value, which has no allocation identity, is refused
before any reservation —; a format kind for ASCII-only byte values (`variableByteAscii`, among the
kinds of FORMAT bits 8–13), set at completion only (ADR-015 §5.1), joins the header if E.4 (b)'s
rule adopts it (slice A11.2, under the same runtime layout version); and the tag space's reissue of
retired tags is decided per the administrator's question 10: the budget's horizon measured and
published as a known limit in 0.1 (`RuntimeDiagnostics tagBudget`, E.4 h), the census and the
reissue built in M8.

*Declared in slice M7.0 (2026-10-23; ADR-021 "Implementation notes (M7.0)"):* `objectId` is
registered as an always-failing placeholder with its row in `corpus/PRIMITIVES.md`, built by
WS-A11.1; no header bit changed. Runtime layout version 8 (ADR-005) touches no header.

*Built in slice WS-A11.1 (2026-10-24; ADR-021 "Implementation notes of slice A11.1"):* `objectId`
(`IdentityObject >> objectId`, `mt-interp/src/primitives/system.rs`) calls `Heap::object_id` — the
lazy assignment of §2.5 through the keyed bijection, the `IdTable` entry and the `HAS_ID` bit — and
answers the ID as a SmallInteger; a value receiver (an immediate, or a completed value by its
branch) fails into the body before any reservation, and an exhausted identity domain signals
`ResourceExhausted`. The ID is stable across collections (`InspectorPrimitivesTest`) and across a
save and a restore of the image, since the `IdTable` travels in the protected-metadata segment
(`crates/manytalk/tests/object_id.rs`). The header is unchanged.

*Built in slice WS-A11.3 (2026-10-27; ADR-021 "Implementation notes of slice A11.3"), E.4 (b)'s
rule having adopted it (slice WS-P1.2: the prefix check 18.3 % of the ASCII loop at 16 K):*

- **FORMAT kind 33 is `variableByteAscii`** (`mt_core::Format::BYTES_ASCII_KIND`), the sixth of
  the 64 kinds of bits 8–13: a completed byte value whose bytes are all ASCII (below 0x80), so
  that each byte is one character. 33 is the `Bytes` kind (1) with the kind's high bit (FORMAT
  bit 13) set, so that the runtime decodes a header its heap holds from the kind's low five bits
  (`Header0::live_format`) with exactly the code the five formats alone needed; the first build
  took kind 5 and mapped it onto `Bytes`, which cost every slot access's decode some five
  instructions (C.1's `Plain` loop 3.3 % slower; ADR-021's notes of slice A11.3). Kinds 5–32 and
  34–63 stay unassigned: `Header0::format`, which the loader validates every header with, reads
  them as corrupt.
- **Set at completion only** (ADR-015 §5.1). `SharedHeap::complete_value` writes it with
  COMPLETED when one pass over the bytes, a word at a time, finds them so; every path that
  completes a byte value reaches that function — the image builder's literals, the live
  compiler's, `mt-values` for the corpus, every primitive that answers a String, Symbol or
  ByteArray —, so the heap alone decides it, for any byte value whatever its class (a
  LargeInteger or a nominal value class's byte value may carry it too, which nothing reads).
  Nothing changes it afterwards: a value's bytes never change (debug builds check every byte
  write into the heap), and no reader sets it.
- **Treated exactly as `Bytes`** by every reader of the format: `Header0::format` and
  `Header0::live_format` read kind 33 as `Bytes`, so the collector (which copies H0 with the
  object), image save and load, `become:`'s refusal, the barrier, the boundary's validation,
  value equality, hashing and representation identity (`==`) never tell it apart (`mt-values`'
  test of a marked and an unmarked twin).
  `Header0::ascii` (`SharedHeap::is_ascii`) does, for `String >> at:` and `size` — the byte at
  the index and the byte count, in O(1) — and `StringBuilder >> nextPutAll:`'s character count;
  the §31 diagnostic `RuntimeDiagnostics isAscii:` reads it for the tests and for the bootstrap
  fixpoint, which compares the two compilers' literals by it.
- **A conservative cache**, as the reference-free mark is: the plain kind on a completed value
  means "not known to be all ASCII" — a value with other bytes, or one completed before the kind
  existed —, and such a String answers `at:` through the word-at-a-time prefix check as before.
  The loader rejects the kind on an object that is not a completed value of all-ASCII bytes
  (`ImageError::Corrupt`), so a hand-made image cannot make `at:` answer a byte of a longer
  character.
- **Runtime layout version 9** (ADR-005 notes), not "the same runtime layout version" ADR-021 E.4
  (b) expected: a binary of layout 8 reads kind 33 as a corrupt header while its `verify`, which
  compares the header's versions only, would answer "ok" — the misreading ADR-005's version
  exists to report. A layout-9 binary reads an image of layout 8 correctly (its values carry the
  plain kind); `verify` refuses it and `manytalk build` rebuilds it, as for every layout change.

## Amendment (ADR-022: the deferred payload, a helper's hashes, `objectId`, 2026-10-29)

ADR-022 (M8, restricted Level 0 as a flagged experiment, Proposed; its twelve questions decided by
the administrator on 2026-10-29, D40) amends this record: the deferred reference's payload (D.1) —
the word `(generation << 11) | (slot << 3) | TAG_DEFERRED`, the slot and the generation of the
issuing process's attempt table, never an address, never in a heap slot or an image —; the hashes a
helper worker's stream draws inside a speculative attempt are definitive (§2.2; B.2: the per-worker
streams are address-independent, so an accepted identity result keeps the hash it was observed
with); `objectId` is a guard inside an attempt and a barrier in the continuation (§2.5: observing an
ID reserves it, which an attempt must not; E row 15). No header change: H0's bits 6–7 stay reserved
and unused.

*Declared in slice M8.0 (2026-10-29; ADR-022 "Implementation notes (M8.0)"):*
`mt_core::Oop::deferred(slot, generation)`, `deferred_slot` and `deferred_generation` with their
tests, the generation's low 53 bits (`Oop::DEFERRED_GENERATION_BITS`); `mt-core`'s invariant now
reads that only `mt-interp`'s `Level0` mode produces one, through that constructor — nothing does
before WS-L1.1 —, and the heap's debug assertions, the image loader's `ImageError::Corrupt` and
completion's `CompletionError::DeferredReference` are unchanged. `objectId`'s deny is
`mt_interp::L0Class::of_entry`'s, not a recategorisation (N.1).

*Built in slice WS-A12.3 (2026-10-30; ADR-022 J row 5, "Implementation notes of slice A12.3"):* a
retired H1 tag is **reissued by proof**. The collector copies H1 verbatim, and since the slice it
also notes the tag of every object it copies in a census (`mt_heap::census`, one bit per tag of the
issued range from tag 3 on — tags 0, 1 and region 0's tag 2 are never noted); the authority tables
issue a retired tag again only once a census has proved that no live object carries it, so a
retained alias's object keeps its tag retired and its accesses failing, and nothing writes a
retired tag into an object afterwards (allocation takes a live selection's tag, `set_tag` a live
subdivision's, completion tag 1). This record's "tags are never reissued" now reads "never before
such a proof". No header change: H1's layout, the hash stream and H0's bits are untouched, and the
runtime layout version stays 9.

## Note (ADR-023, Proposed, 2026-10-29): ephemerons and the weak policy

ADR-023 (weak references in M8, by the administrator's decision D44) proposes, with its slice
WS-W2.1, a weak policy the collector applies by the weak object's own H1 tag: a runtime-protected
weak object clears every dead referent; a private one clears dead identity referents and keeps
values, which have no allocation lifetime (§1.2); and one in region 0 or a shared region, in a
lease's fresh storage, or in a region that is lent or whose owning domain is inside a transaction at
the stop, holds strongly (ADR-023 B.2). The policy changes what kind 4 means in an image, so it
comes at runtime layout version 10 (its question 3). With its slice WS-W2.2 the record proposes a
sixth format kind, `ephemeron` — FORMAT kind 5: the first body word the key, the rest the value
part, which the collector traces only once the key is reached from elsewhere; never a value's, never
reference-free (ADR-023 D.1). No header bit: H0's bits 6–7 stay reserved.

## Amendment (ADR-023 slice WS-W2.1: the weak policy at runtime layout version 10, 2026-10-30)

Slice WS-W2.1 built the note's first half (ADR-023 B.2, D.2; the administrator's decisions D47). The
weak format, kind 4, keeps its number and its body — every word an oop the object does not keep
alive —, and what a collection does with a weak object's referents is now decided by **that object's
own H1 tag**, read from the header the copy moves anyway: tag 0 (the runtime's tables)
allocation-weak, every referent nothing else reaches cleared, a value's allocation included; tag 1,
region 0's tag 2 and every tag of a shared region strong; a process's or an actor's tag strong while
a grant or a default allocation lease lends its region or its owning domain is inside a transaction
attempt at the stop, application-weak otherwise — an identity referent nothing else reaches cleared,
a value referent kept, since a value has no allocation identity to end (§1.2) —; an escrowed,
discarded or retired tag application-weak (`mt_heap::weak`). The H1 tag carries no new meaning: it
names the subdivision as before, and the policy reads it, never writes it. Because the policy
changes what kind 4 means in an image — a binary of layout 9 would clear a region-0 weak object's
slots and its values, and would load an image of layout 10 without a word, the loader comparing the
image format only — the runtime layout version is **10** (`mt_core::layout::RUNTIME_LAYOUT_VERSION`;
ADR-005's notes). No header bit, no slot index and no well-known class changed; H0's bits 6–7 stay
reserved, and kind 5, the ephemeron, is WS-W2.2's.

## Amendment (ADR-023 slice WS-W2.2: format kind 5, the ephemeron, 2026-10-31)

Slice WS-W2.2 built the note's second half (ADR-023 D.1, D.2, D.6; the administrator's decisions
D47). FORMAT bits 8–13 take a seventh assigned kind, **5, the ephemeron**
(`mt_core::Format::Ephemeron`): every body word an oop, the first the key and the rest the value
part, which the object keeps only while its key is reached from somewhere other than ephemerons'
value parts. It holds oops (`holds_oops`), and `Header0::live_format` decodes it with the bounds
test the five formats had, one higher, so no access path pays for the kind; it is never a value's —
completion refuses it and the loader refuses one in the value branch — and never reference-free. No
header bit marks an ephemeron: H0's bits 6–7 stay reserved (ADR-006 hook 2). The collector decides
an ephemeron by its own H1 tag, as it decides a weak object (ADR-001's amendment of slice WS-W2.1),
and its fixpoint (ADR-023 D.1) uses **H0's GC mark bit (bit 0)**, which nothing used before, on a
*from-space* key that deferred ephemerons wait on, threading their list through that key's
from-space H1 for the length of the copy — the true H1, identity hash and tag, saved by the
collector and the one `fwd` copies, so no hash and no tag is lost or seen changed. To-space headers
are written without the collector's bits as before, and the image loader refuses a saved header
carrying the mark, as it refuses a forwarded one. The kind shares runtime layout version 10 with the
weak policy (ADR-023 D.2: no binary of layout 10 had been released when it merged).

## Amendment (ADR-023 slice WS-W2.3: the weak symbol table, 2026-10-31)

The symbol table (special object 5, `{ SYMBOLS. SIZE }`) is weak on allocations (ADR-023 D.3): the
collector finds its array from the image root, copies it with its slots untraced and, once the
strong edges are closed, drops each Symbol nothing else reached and compacts the array in its
byte order, `SIZE` lowered (`mt_heap::gc`). The array keeps kind 0, its pointer format, in the
heap and the image: the weakness is the collector's treatment of one well-known object, decided by
where the object sits, not by a format or a tag, so no header word, kind or tag changes and the
runtime layout version stays 10. A Symbol is a value (§1.1): its hash is its semantic hash, held
in its header from completion (`identityHash = hash`), so a spelling interned again after its
Symbol went answers a Symbol `==` to every Symbol of it with the same hash, and nothing records
which allocation a Symbol was.

## Amendment (ADR-028: no change; a recovered segment's hashes, `objectId`, 2026-11-08)

ADR-028 (M9, broader Level 0 as a flagged experiment, Proposed; its ten questions decided as
recommended by the administrator on 2026-11-08, D74) changes nothing here: the hashes of a recovered
segment's allocations are never observed outside their process (§2.3) — a segment's objects are its
own process's, discarded with its label at its recovery (ADR-028 C.1, D.4) —, and `objectId` stays a
barrier of the continuation (§2.5; ADR-028 I.1 row 15: a recovery would abandon a reservation). No
header change: H0's bits 6–7 stay reserved and unused, and runtime layout 10 is unchanged (ADR-028
P.2).

*Slice M9.0 (2026-11-08; ADR-028 "Implementation notes (M9.0)"):* nothing changed here.

## Amendment (ADR-034 slice WS-RC1: a sliding compaction forwards from side tables, 2026-11-18)

A sliding compaction (ADR-034, `--gc-compact always`; `mt_heap::compact`) moves objects within the
active semispace, so it cannot overlay a forwarding address on H0, which it reads until it moves
the object: its forwarding lives in **side tables beside the semispaces** — a bitmap of live words
(one bit a word), a 16-bit offset per block of 64 words and a record of 40 bytes per region of
2 048 words, 360 bytes per 16 KiB, 2.2 % of the words they cover —, made at the heap's first
compaction and covering the semispace's reservation (on Windows' reservation arm the carved words,
until slice WS-RC3). The new address of a word is three loads and a popcount (A.3). No header word,
bit, kind or tag changes; H0's GC mark keeps its one user, the ephemeron index, whose marks a
compaction clears at each key's claim (ADR-023's amendment of 2026-11-18), so no compacted object
keeps a GC bit; the runtime layout version stays 10 and the image format 1. The side tables'
pages between rounds are slice WS-RC2's.

## Amendment (ADR-034 slice WS-RC2: the side tables' pages, 2026-11-18)

Under `--gc-compact auto`, the default, and `always` the ceiling counts the side tables' touched
pages beside both semispaces' (ADR-034 C.1): the threshold's bound while the heap compacts is C′,
the ceiling less the side tables, about 0.978 of it. The tables are touched as a compaction covers
the carved words and ahead of the next one between rounds as the threshold grows (C.5), and freed —
their pages given back — on `auto`'s return to the copy and after `RuntimeDiagnostics
collectGarbageCompacting` (B.4), the next compaction making them again. No header word, bit, kind
or tag changes; the runtime layout version stays 10 and the image format 1.

## Amendment (ADR-033 slice WS-FC1: the frozen code region's stride, 2026-11-22)

ADR-033's stage C (the administrator's decisions D133, D135, D136; G.2) adds a space beside the two
semispaces: on macOS and Linux a heap's spaces are four strides of `SPACE_STRIDE` from its base —
the semispaces 0 and 1, the frozen code region 2, an empty 3 —, `locate` masking two bits where it
masked one, and the count-up's scratch heap lies four strides up. Under `--gc-frozen-code on` the
region holds the image's code, Symbols and completed values from the load on, at fixed addresses
never copied (Windows compiles it off until slice WS-FC2). **No header word, bit, kind or tag
changes**: a region object's headers are the image's, of tag 0 or 1, and the only header bit ever
set there is HAS_ID (`objectId`), with its `IdTable` entry, carried over by every collection
unchanged since the key never moves (G.3). The identity hash, fixed at allocation, and the lazy ID
are as before; the runtime layout version stays 10 and the image format 1.

## Amendment (ADR-T01 H1: H0 bit 6 is `REMOTE`, the stand-in, slice tessera-hood-standin, 2026-11-24)

ADR-T01 (TESSERA on ManyTalk, remote objects; Accepted by the administrator on 2026-11-24, its
decision T10: "Root + stand-in bit") takes the first of ADR-006 hook 2's two reserved bits:

- **H0 bit 6 is `REMOTE`** (`mt_core::Header0::REMOTE`, `remote()`, `with_remote()`): the object
  is a **stand-in**, the form a remote object has outside its home (ADR-T01 D.1). Its CLASS_INDEX
  names the remote object's own class, a subclass of `RemoteObject`; its branch is identity; its
  FORMAT `Bytes` and SIZE 24, the body its own and not its class's shape — the OID (16 bytes) and
  the timeline (8 bytes, big-endian; `mt_core::layout::stand_in`); its H1 the identity hash
  TESSERA edition 16 R5.4 gives the OID — its last four bytes as a big-endian unsigned Integer,
  modulo 2^30 (`stand_in::oid_hash`), the resident's too (ADR-T01 B.4) — and tag 1, immutable
  contents, so that every process reads it and none writes it.
- **The resident's hash** (*2026-12-28*): the `residentNew` primitive (`RemoteObject class >>
  privateNewWithOid:`) allocates an instance as `basicNew` does and writes the OID's hash over the
  drawn one (`mt_heap::Heap::set_fresh_hash`) before it answers the object, so that no hash changes
  that anybody has seen (§2.2). No bit says so and no layout changes.
- **Bit 7** was left reserved by the slice (ADR-T01 D.7) and is `RESIZED` since the merge of main's
  0.9.0 (D205; the amendment of slice WS-PF6 below), so **no bit of H0 is left reserved**:
  `RESERVED_MASK`, `reserved_bits()` and `with_reserved_bits` are gone. A stand-in never carries
  `RESIZED` — `basicResize:` refuses tag 1 —, and the loader and the verifier refuse the two bits
  together.
- **Written once.** The `standInNew` primitive alone sets the bit, through
  `mt_heap::SharedHeap::seal_stand_in` — the bit, the hash and tag 1 together, on a fresh identity
  byte object of the stand-in's size —; nothing clears it. The collector copies H0 with the object
  clearing only `GC_BITS`, a sliding compaction moves the words as they are, and the image saves
  and restores them, so the bit, the hash and the tag survive every collection and every image;
  the loader refuses the bit on any other shape (ADR-005's notes of runtime layout version 15).
- **Read by** the send path (`mt_interp`'s `send_at`, on the word it reads the receiver's class
  from: a stand-in's selector is looked up in `RemoteStandIn`'s own method dictionary, a miss sent
  to the class as `remoteForward:arguments:to:`), the runtime's `==` (two stand-ins are identical when
  their bodies are equal, whatever their words; `mt_values::stand_ins_identical`, inside
  `representation_identical` and `semantic_equal`'s identity components), the boundary engine (a
  stand-in passes and stops the walk, as an `ActorReference` does) and the stand-in's primitives.
- **Runtime layout version 15** (ADR-005's notes; the branch's own 11 and then 13 until it merged
  main, whose layouts 11, 12 and 14 are the resized objects', the hashed tables' and the array
  literals'): an image of layout 14 holds no stand-in. The
  object ID (§2.1) is untouched: a remote object's identity is its OID, which no side table holds.

## Note (ADR-026 B.5, slice WS-SC1: the method cache keys by the identity hash, 2026-11-27)

The method cache (`mt-interp`'s `send::MethodCache`; ADR-026 B.5 as amended, the administrator's
decision D153) chooses a send's set from the receiver's class index and the selector's IDENT_HASH,
one load of its H1 word (`send::selector_key`), where it used the selector's virtual address. A
Symbol is a value: its hash is its semantic hash from completion (§1.1; ADR-026 Found 4), computed
from its bytes and the image's hash salt (§1.7.5, saved in the image header), so it is the same at
every base, at `--gc-frozen-code on` and `off`, after every collection, compaction and re-form, all
of which copy H1 as it is — and the cache's collisions no longer move with where the image, the
collector or the frozen code region places a selector (ADR-025's Found 1; ADR-033's notes of
WS-PL1). The cache is still emptied at every collection, since its entries hold oops, and an entry
is still compared by the selector's oop, so two Symbols whose hashes meet share a set and nothing
else. A selector that is no reference, which has no header, keys by its bits. 0.2.1's slice
WS-A13.1 took the same key (its note of 2026-11-04 is in that release's tag; the lever was not
kept). No header change: H1's layout, the hash streams and H0's bits are untouched, and the runtime
layout version stays 10.

## Note (the Foundation's revision of 2026-12-08, D175: scaled decimals, slice WS-L1a2)

*2026-12-08 10:33.* The administrator's decision D175 admits scaled decimals to the baseline
numeric domain (§1.8.4, a compatible revision under §1.8.3; F-34.3-231 to F-34.3-233). **No header
word, bit, format kind, tag or well-known position changes**, and the runtime layout version stays
10. `ScaledDecimal` is a corpus value class (`Kernel-Numbers`) declared `#domain : #numeric` with
the fields `numerator denominator scale`; `mt_values::KnownClasses` gains `scaled_decimal`, an
`Option`, which the builder sets from the plan by name and a loaded image by class
(`KnownClasses::with_scaled_decimal_of`): the one class, besides the four other numeric ones, whose
protected descriptor declares the numeric domain, which declaration validation grants to the known
classes alone. Whatever global names it, a rebinding of `ScaledDecimal` demotes no instance; a
class table with two such classes, or one that is no pointer class of three fields, is refused.
`Number::ScaledDecimal(value, scale)` is the fourth representation: completion checks Integers in
lowest terms, a positive denominator and a scale from 0 to 1000 (`Number::MAX_SCALE`; §1.8.4
asks for a bound of at least 1000), and `Values::number_of` takes a completed one beyond it, which
only a crafted image holds, for no number, an O(1) check where the value is used rather than a
walk of every loaded heap; the exact key, and so equality, the hash and the
total order, is the value's alone, the scale left out; representation identity (`==`) compares
every field, the scale too, so `1.5s1 == 1.50s2` is false while the two are equal and hash alike.

*Amended 2026-12-08 11:43 (the review of slice WS-L1a2).* The note first said a loaded image found
the class through the sealed global `ScaledDecimal`; a boot phase or package that rebound that
global before the image was written would have demoted every instance at reload (`1.5s1 = (3/2)`
false). The class is now found by its descriptor in the class table, as above, and the scale is
bounded. *Amended 2026-12-08 12:51:* the loader's walk over the heap for a scale beyond the bound
gave way to the check in `Values::number_of`.

## Amendment (slice WS-PF6: RESIZED, H0 bit 7; the administrator's decision D205, 2026-12-18)

Round PF's C2 (WS-PF3's finding 5): the logical sizes of the objects `basicResize:` shrank (§4.13.4)
lived in the interpreter's world, a hash table keyed by the raw oop behind an `RwLock`. It was a
strong root that never emptied — every resized object stayed alive for the session — and, once any
object had been resized, every indexed-size read took the lock and a SipHash probe (3 to 10 % of the
image suite's CPU); an image save dropped it, so a reloaded object answered its physical size. The
administrator chose a header bit over weak entries (D205, 2026-12-18 11:21): an object never resized
then pays no lock or hash at all, where weak entries could only filter it approximately.

- **The bit.** H0 bit 7 is RESIZED (`Header0::RESIZED`): `basicResize:` shrank the object below its
  physical element count, which SIZE (or the length word) keeps. On main bit 6 stayed reserved for
  the transaction and Level 0 barriers (ADR-006 hook 2); with the TESSERA branch it is `REMOTE`. The slice was built and measured with the two the other way round; the integrator
  exchanged them at the merge (2026-12-22), since TESSERA's stand-ins have carried bit 6
  (`REMOTE`) since November and are read by its compiled code.
- **The length in the tail.** The logical length is written into the dropped tail, which is at least
  one element: an oop object's last physical slot as a SmallInteger (the collector reads an
  immediate), a word object's last word, a byte object's last byte as the count dropped when it is
  below 255, otherwise 255 with the length in the eight bytes before it (at least 246 more are
  dropped). Every other dropped element is `nil` or zero, so the tail keeps nothing alive; the oop
  stores pass the store site (`SharedHeap::set_logical_len`). A growth back within the physical size
  clears the old encoding — the slots it brings back read `nil` or zero, as §4.13.4 asks of new
  slots — and a growth to the physical size clears the bit; `basicResize:` refused every growth
  before, and still refuses one beyond the physical size into its body.
- **What reads it.** `SharedHeap::logical_len` reads H0 once for the length, as `len` does, and tests
  the bit (`Interpreter::logical_len` is that call). The collector, the sliding compaction, the
  process-local space's global stops and the image copy the header and the tail with the object, so
  the length follows it without any table: the world's `Resized` table, its lock, its count and its
  ordered rebuild in the rewrite visit (ADR-034 A.5, slice WS-RC0) are gone, with the world's test of
  that rebuild and its E.4 seeded defect (the heap's own `Keyed` holder in `slide_tests.rs` keeps the
  contract's test). The object no longer escapes for the table (ADR-037's row "`basicResize`'s
  object"); its primitive row stays `Freeze` (B.2).
- **Concurrent header writes.** HAS_ID (`Heap::object_id`, under the ID table's lock) and RESIZED (the
  owner's structural change, under no common lock) are now set and cleared by atomic
  read-modify-writes of H0 (`or_bits`, `clear_bits`), so neither can lose the other.
- **The owner's alone** (the review RV-PF6, 2026-12-22, findings 1 and 2). The length is the
  owner's structural change because `basicResize:` refuses every object another process may write:
  region 0's (`IMAGE_SHARED_TAG`, `OwnershipError` before any effect, as a shared region's — §4.13.4's
  "owned, writable", which main had not enforced: a transaction's buffered store landed on the
  length at its commit, a concurrent `at:put:` passed the logical bound and stored later), lent and
  sealed storage, tag 0 and values; and it refuses a closure (`OwnershipError`, as `basicAt:put:`
  does: slice WS-K40's rule, the closure's slots the runtime's alone, which the shrink cleared). It
  is forbidden in an attempt (TxClass Forbidden) and a barrier for Level 0, and failure export
  copies completed values only, so no two processes meet on a stored length (the primitive's
  comment argues each route). `logical_len` decodes through `resized_len`, which answers no length
  for an invalid tail — a debug build panics, a release build reads the physical length, never a
  wrapped one —, and the image loader refuses an image whose RESIZED object is a value or holds no
  valid length (`corrupt image: RESIZED on an object without a valid logical length`).
- **The readers** (finding 3). `valueWithArguments:` (a closure's and a safe callable's),
  `perform:withArguments:`, `fromFields:`, the footprint, registration and borrow primitives that
  walk a program's Array, the barrier's bulk byte read (`read_bytes`) and the host's byte
  arguments read the logical size; the runtime's own structures and the shape checks against a
  layout's slot count read the physical one, which a resize never makes smaller than a named
  part.
- **Versions.** Runtime layout version 11 (`RUNTIME_LAYOUT_VERSION`; the administrator's word with
  D205): an image of layout 11 may carry the bit, which a binary of layout 10 ignores, reading such an
  object at its physical size (as it did after any reload). An image of layout 10 holds no resized
  object's bit and reads correctly, but `manytalk verify` refuses it and `manytalk build` rebuilds it.
  The image format (1) and bytecode (2) versions are unchanged: no field, slot index or size moved.
- **The JIT.** No template reads a logical length: its slot checks (`checked_object`, arm64 and
  x86-64) bound the physical length, as the interpreter's slot checks do, for a method's literals,
  outer contexts and a materialised frame's temporaries — named slots, which every logical length
  covers — and every indexed-size read runs in a primitive. The bit changes no template.
- **Tests.** `manytalk`'s `resized_objects.rs`: a resized Array and ByteBuffer nothing reaches are
  collected under the reference and the parallel executor, each with and without `--low-latency`
  (on main the world's table kept them); the lengths survive a copy, a compaction and local
  collections, with each encoding, and the growths. `mt-interp`'s `executor.rs`:
  `a_resized_object_keeps_its_logical_length_in_the_image` (on main the reloaded Array answered 10,
  not 3). `mt-core`'s header test covers the bit's field.

## Amendment (slice WS-EQ: what a comparison costs, and where it fails, 2026-12-24)

No header word, format or layout changes, and no answer of `=` or `==`. To 0.9.1 both relations
recursed over the parts of the two values, once for each path to a part: exponential in the number
of shared levels, and a native stack as deep as the nesting, whose overflow ended the program — at
100 000 levels on the main thread (8 MiB), at 10 000 (`==`) and 20 000 (`=`) on a worker's (2 MiB).

- **The bound.** A comparison looks at some 1024 pairs at most, a pair again for each path to it,
  before it changes to the merging walk, which looks at no more pairs than the two values have
  distinct parts, keeps working storage in proportion to them, and takes a constant part of the
  native stack (`mt_values`' module `compare`). The walk merges the two parts of each pair it looks
  at into one class (a union-find) and passes over a pair whose parts are in one class already. That
  is right because each relation is an equivalence (§1.2, §1.8.4) and so is one look at a pair, and
  because the graph of values is acyclic (§1.4). Remembering the pairs alone would not bound it: `m`
  copies of a part in one value against `n` copies in the other are `m·n` pairs, and fewer than
  `m + n` merges.
- **Small values.** A recursion of at most 64 levels and 1024 pairs comes first, 64 words of content
  or 64 fields to go through counting as a pair; the recursion itself allocates nothing. The merging
  walk starts over where it gives up. The same word, two immediates and two classes are told apart
  before either.
- **Failure.** Working storage is native memory, reserved before each growth. Where it cannot be
  had, the comparison has no answer: `mt_values::ComparisonExhausted`, of which the interpreter
  makes `VmError::Allocation(OutOfMemory)`, at a send of `==`, `~~`, `=` or `~=` that it answers itself
  (D190; §1.7.4) and in the primitive `semanticEqual`. So `=` and `==` can now end their
  process out of memory, as an allocation can; before, the program ended.
- **As before.** A comparison is one step of its process: no collection runs until it ends. A look
  at two numbers, in either form, still allocates its intermediate integers without a check, so that
  the bounds on allocation above are the walk's alone.
- **Tests.** `mt-values`' `compare_tests.rs`: both ways against the old recursion on random graphs
  with sharing, that cross the limits often, the number of looks and of fields, 200 shared levels, a
  million nested ones on a thread with 128 KiB of stack, each growth refused in turn. `mt-interp`'s
  `jit.rs`: under both executors, in compiled code, on pool workers, and out of memory.
  `ValueComparisonTest` in the image.

## Amendment (slice WS-FL: a number is hashed without building its exact value, 2026-12-31)

No header word, layout or hash changes. A value gets its hash when it is completed, and every Float that
a program computes is completed. The hash of a number is that of its exact value (§1.8.2), and for a
Float that value was built: two big integers and their bytes, each in memory of its own. It took half of
the time of floating-point programs.

- **The definition stays**: the bytes of the numerator and of the denominator in lowest terms, each with
  its length, or the kind of a NaN or an infinity. So equal numbers of all representations hash alike, and
  the hashes that images and the frozen region hold stay right.
- **The way there is short** (`mt_values`, `float_hash`). A finite Float is an odd `m` of at most 53 bits
  times a power of two, so the words that the two byte strings consist of follow from its 64 bits
  (`Mixer::integer`). A SmallInteger goes the same way (`small_integer_hash`), which every `hash` of one and
  every key with one asks for. A LargeInteger's bytes were read where they lie before; now nothing is
  allocated beside them. A Fraction and a ScaledDecimal still write out their two integers, but copy them no more.
- *Rejected:* **the hash computed when somebody asks for it.** `IDENT_HASH` uses all 32 bits, so nothing in
  the header says "not computed yet", and a bit that did would be a new layout. Two processes that ask at
  the same time would both write the header of a value, which is immutable for everyone else and may lie in
  the frozen region. And every reader of a hash would get the question that only a computed Float needs.
- **Tests.** `a_float_hashes_as_its_exact_value_does`: every exponent with every single bit of the fraction,
  both signs, against the definition; `an_integer_is_absorbed_as_its_bytes_are`: every length of an integer
  at every place in a word. Before the change was kept, the new function was compared with the old one over
  2 billion numbers: any 64 bits, every shape of a mantissa with every exponent, and integers. All were alike.

## Amendment (SmallFloats: a Float in the reference itself; runtime layout 17; slice WS-SP5, 2027-01-01)

Every Float was an object of three words, hashed when it was made. It is the last of the five steps of D276 that most
Floats are immediates now, under the tag that this record had set aside.

- **Which.** The 64 bits of the datum are rotated left by one, so that the sign is lowest, and 896 is taken off the exponent.
  What is left of 256 of the 2,048 exponents fits into the 61 bits above the tag (`Oop::small_float`). These are the
  magnitudes above 2⁻¹²⁷ and below 2¹²⁹, about 1.5e-39 to 6.8e38. Zero would not be among them; 0.0 and -0.0 take the two
  words that ±2⁻¹²⁷ would have. Everything else stays an object of one word: numbers that are smaller or larger, with the
  denormalized ones, both infinities, and the one NaN.
- **One form for each Float.** All 2⁶¹ words are Floats, each another one, and no Float that fits is ever an object. That is the
  rule of a LargeInteger, and it is held in the same places: whoever makes a number asks (`Values::alloc_float`, the image
  builder), completion refuses the other form (`CompletionError::InvalidFloat`), and the heap verifier looks for it
  (`HeapFault::Float`).
- **`==`, `=` and `hash` answer what they did.** Representation identity (§1.1) never was the allocation: `1.5 == (1.5 + 0.0)` was true
  for two objects, by their bits. It is true now because the words are the same; two different words are two Floats; an
  immediate and an object are two Floats too. An immediate's hash is computed when it is asked for, from the same bits.
- **One class.** The class table names `Float` for the immediates of the tag. `instanceShape` answers `#words` as before,
  `basicSize` 1, and `basicAt: 1` the datum where a SmallInteger holds it. Size limits count 64 bits (§1.4).
- **Who walks references** asks `Oop::is_reference`, in the collections, the walks of a transfer, a change of a layout and the
  barrier, or tests the three bits of the tag, in compiled code. Characters went the same way before. An access to an object through
  `SharedHeap::locate` or `Space::index` asserts it in every build.
- *Rejected:* **a boxed form beside the immediate one**, for a Float in an old image or a copy. Every comparison of two words would
  have to ask whether one of them is a Float in the other form.
- *Rejected:* **NaN boxing**, which has room for every Float and costs every reference and every SmallInteger a longer test.

Tests: `a_float_that_fits_has_one_word_and_every_word_one_float` (`mt-core`); `a_float_that_an_immediate_holds_is_never_an_object`,
`numeric_representations_agree` (`mt-values`); `float_tests.rs` in `mt-heap`, with Floats whose words are addresses but for the tag.
