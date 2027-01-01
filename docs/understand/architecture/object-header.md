# 2. Object header

**Modules:** `crates/mt-heap/src/ids.rs` · `crates/mt-core/src/header.rs` ·
`crates/mt-core/src/oop.rs` · `crates/mt-core/src/layout.rs` · `crates/mt-core/src/ids.rs` ·
`crates/mt-values/src/layout.rs` · `crates/mt-values/src/equality.rs` ·
`crates/mt-values/src/compare.rs` · `crates/mt-values/src/representation.rs`

Every heap object starts with two 64-bit header words, which travel with it through relocation
and image save. They hold the object's branch (identity or value), its completion state, format,
class and size, its identity hash and its ownership tag; immediates are tagged words instead.
[ADR-001](../../maintain/adr/ADR-001-object-header-ids-hashes.md) governs the layout, amended by ADR-016 §2
(reference-free values), ADR-021 E.4 b (the ASCII kind), ADR-023 D.1–D.2 (ephemerons, the weak
format) and the administrator's decision D205 (the resized mark; slice WS-PF6);
[ADR-042](../../maintain/adr/ADR-042-array-literals-are-values.md) governs the array literals' domain.

## The two header words

| Word, bits | Field | Notes |
|---|---|---|
| H0 0 | GC mark | see below |
| H0 1 | FORWARDED | the forwarding pointer overlays H0 during a move |
| H0 2 | PINNED | |
| H0 3 | BRANCH | 0 identity, 1 value (§1) |
| H0 4 | COMPLETED | construction storage vs completed value (§1.3) |
| H0 5 | HAS_ID | a 64-bit object ID exists in the side table |
| H0 6 | REMOTE | a stand-in of a remote object (ADR-T01 D.1, the decision T10; runtime layout version 15): the remote object's class in CLASS_INDEX, identity branch, `Bytes` of 24 — the OID and the timeline —, tag 1; set by `standInNew` alone, refused by the loader on any other shape |
| H0 7 | RESIZED | `basicResize:` shrank the object; its logical length is in its dropped tail (see below) |
| H0 8–13 | FORMAT: the kind | see [Formats](#formats) |
| H0 14 | FORMAT: reference-free | a completed value with no identity reference at any depth |
| H0 15 | FORMAT: overflow length | a length word follows the header |
| H0 16–39 | CLASS_INDEX | class table index; the class record holds the optional value descriptor |
| H0 40–63 | SIZE | slot count; larger objects use a length word |
| H1 0–31 | IDENT_HASH | see [Identity hashes](#identity-hashes-and-object-ids) |
| H1 32–63 | LEAF_SUBDIVISION | the ownership tag (§4.13.1), see below |

- **The GC mark** (bit 0) is set during a copy on a from-space key that deferred ephemerons wait
  on; that key's H1 then threads their list (ADR-023 D.1; WS-W2.2). An image's loader refuses a
  header carrying it.
- **RESIZED** (bit 7; D205; WS-PF6, round PF's C2; runtime layout version 11). The heap cannot
  shrink an object in place, so `basicResize:` (§4.13.4) keeps SIZE, sets the bit and writes the
  logical length into the dropped tail: an oop object's last physical slot as a SmallInteger, a word
  object's last word, a byte object's last byte as the count dropped (below 255), or 255 and the
  length in the eight bytes before it; every other dropped element is `nil` or zero, so the tail
  keeps nothing alive (`SharedHeap::set_logical_len`, `logical_len`). The bit and the tail travel
  with the object through every collection and the image, so no table keyed by address exists:
  until WS-PF6 the interpreter's world held the lengths in a table that was a strong root behind a
  lock, and an image save lost them. A growth back to the physical size clears the bit. The image
  loader refuses a RESIZED value, a RESIZED region-0 object (no shared object is ever resized, so
  a shared read reads every byte) or a tail without a valid length, as it refuses the other marks.
- **No reserved bit is left.** ADR-006 hook 2 kept bits 6 and 7 for transaction and Level 0
  barriers, which never needed them: an attempt's allocations, a transaction's or a
  speculative attempt's, are told apart by its chunk ranges instead (ADR-022 M.2). Bit 6 marks
  a stand-in (`REMOTE`, below), bit 7 a resized object; a later barrier needs another place.
- **The class index** (bits 16–39) leads to the class record, which holds the value descriptor of a
  concrete value class. The class object's `DESCRIPTOR` slot
  (`mt_core::layout::class_object::DESCRIPTOR`) holds the same descriptor, an exception class's escape
  schema, or, for an abstract value class with a constrained field, an Array of its fields'
  constraints (ADR-004's amendment of 2026-12-25).
- **The reference-free bit** (bit 14) is set at completion and marks a value that holds no
  identity reference at any depth (ADR-016 §2).
- **The ownership tag** in H1 is 0 for runtime-protected storage, 1 for a completed value, and
  otherwise an index into the subdivision table ([part 3](ownership-and-authority.md)).
- **The runtime's own objects have at least the slots that `mt_core::layout` names.** An `ActorMessage` has behind them
  what it tells of its sender (ADR-017); whoever reads one asks for at least `SLOT_COUNT`.

## Immediates

Immediates (SmallInteger, Character, SmallFloat) are tagged words in the value branch. The tag
scheme is Spur-style:

| Low bits | Meaning |
|---|---|
| bit 0 set | SmallInteger (63-bit) |
| `000` | reference |
| `010` | Character |
| `100` | SmallFloat |
| `110` | deferred reference (§25), internal to Level 0 |

**A Float has one of two forms** (ADR-001's amendment on SmallFloats; runtime layout 17). Zero, and every Float of
a magnitude above 2⁻¹²⁷ and below 2¹²⁹, is an immediate; the others, among them the infinities and NaN, are
objects of one word. Which one it is follows from the number alone. `Oop::small_float` decides, and whoever makes a
Float asks it: `Values::alloc_float` at run time, the image builder for a literal. Completion and the heap verifier
refuse the object of one that fits. So two words tell whether two Floats are `==`, unless both are objects. Both forms
have the class `Float`, and a program sees no difference: `basicSize` is 1 and `basicAt: 1` the datum, as of an object.

A deferred reference (`Oop::deferred`, M8) holds a slot and a generation of the issuing process's
attempt table. It is never an address and never appears in a heap slot or an image
([part 8](level0.md)).

## Formats

FORMAT bits 8–13 hold the kind. The kinds are the six formats and one variant of the bytes
format:

| Kind | Format | Notes |
|---|---|---|
| 0 | pointers | |
| 1 | bytes (`Bytes`) | |
| 2 | words | |
| 3 | compiled code | |
| 4 | weak | cleared as the collector's weak policy decides (runtime layout version 10) |
| 5 | `Ephemeron` | key first, value part after it (ADR-023 D.1; WS-W2.2) |
| 33 | `variableByteAscii` | the bytes kind with bit 13 set (runtime layout version 9; WS-A11.3) |

- **The weak format** means what the collector's weak policy decides (ADR-023 D.2; WS-W2.1; see
  [part 5](heap-and-collector.md#weak-references)). An ephemeron is never a value's and never
  reference-free.
- **The ASCII kind** marks a completed byte value whose bytes are all ASCII (ADR-021 E.4 b).
  Only completion writes it, in one pass over the bytes (`SharedHeap::complete_value`; ADR-015
  §5.1). Every reader of the format reads it as `Bytes` — the collector, the image, the barrier,
  the boundary, equality, hashing and `==` — so that only `Header0::ascii` tells it apart.
- **Decoding.** The runtime decodes its heap's headers from the kind's low five bits
  (`Header0::live_format`), the formats' own code. The loader validates every kind exactly
  (`Header0::format`).

**Stand-ins** (ADR-T01 B.1, D.1–D.4; runtime layout version 15). `Object` has a
third root, `RemoteObject` (well-known class 80), whose residents are identity objects of their
home's region; outside its home a remote object is a stand-in, an object with H0's `REMOTE` whose
body is its own 24 bytes, the OID and the big-endian timeline (`mt_core::layout::stand_in`), whose
identity hash is the OID's last four bytes modulo 2^30 and whose tag is 1. A send to it reads H0
once, for the class and the bit: its selector is looked up in `RemoteStandIn`'s own method
dictionary (well-known class 81) without a superclass walk, and a miss is sent to the stand-in's
class as `remoteForward:arguments:to:` — no `Message`, no `doesNotUnderstand:` (`mt_interp`'s
`send_at`); any other receiver pays one bit test. Two stand-ins with equal bodies are `==`
(`mt_values::stand_ins_identical`), and `=` with a stand-in on either side is `==`: the runtime answers
it before any lookup, so nothing is sent and no class's `=` is asked (§1.12, `Interpreter::equality_answer`).
The boundary engine admits a stand-in without a walk, as an `ActorReference`, and like one refuses it
in a failure summary (§19.12.3).

## Strings

A String is a byte value holding UTF-8; `at:` and `size` count characters. The primitives read
the bytes in place, never copying them:

- **A String or Symbol of the ASCII kind** (ADR-021 E.4 b, the ADR-001 amendment) answers `at:`
  with the byte at the index and `size` with its byte count, in O(1).
- **Any other String** (one with a byte from 0x80 on, or one from an image older than the kind)
  answers `at:` with the byte at the index when the bytes before it are ASCII, checked a word at
  a time, and decodes up to the index otherwise; `size` of an ASCII one is its byte count. That
  is O(index) and O(length) with a small constant (WS-K2).
- **A completed String that is not of the ASCII kind** decodes `at:` from the position each
  worker keeps for the last few such Strings it read, forward or backward, so that a loop over
  its characters is linear (`CharPositions` in `mt-interp`, emptied at every collection like the
  method cache; WS-K54). A byte object that is not a completed value keeps the path above.

The measurements (`sched_costs --only strings`) are in
`crates/mt-conformance/benches/RESULTS.md` (E.4 b) and in ADR-021's implementation notes of
slices A11.3 and WS-K54.

## Identity hashes and object IDs

- **The identity hash** (H1 0–31) is assigned at allocation from a per-worker,
  address-independent generator (§2.2). For a value, completion replaces it with the semantic
  hash, so that `identityHash = hash` (§1.1). A send of `identityHash`, and of `hash` to a value, is
  answered from here with no method (§1.7.4; [part
  7](syntax-sources-image.md#protected-selectors-equality-and-hashes)). Which object is a value the
  branch bit says, never the ownership tag, which read-only identity objects share.
- **A number's hash** is that of its exact value: the bytes of its numerator and denominator in lowest
  terms (`numeric_hash`). So `1.5`, `3/2` and `1.5s1` hash alike. A Float's is computed from its 64 bits
  without building the two integers (`float_hash`; ADR-001's amendment of slice WS-FL), for every Float
  that a program computes is completed and hashed. Images hold these hashes: another answer would be
  another image format.
- **Object IDs** (§2.1) are separate from hashes. A 64-bit ID is a 48-bit counter value in the
  low bits plus 16 high bits reserved for future use (zero today, preserved verbatim, never
  interpreted).
- **Assignment.** Counter values are assigned lazily, on first numeric observation, ledger use
  or image save. They come from a global 48-bit counter handed out in per-worker blocks and
  scrambled by a keyed 48-bit bijection, so that no order is encoded.
- **Persistence.** The key, the high-water mark and the `IdTable: Oop → u64` form the identity
  domain saved with the image.
- **Exhaustion** of the 48-bit space is an allocation failure, never wrap-around.

## Comparing two values

`=` (§1.7.3, §1.8.4) and `==` (§1.1) of completed values differ in what one look at a pair says
(`Relation::look` in `mt-values`: the classes, the content, and which parts still decide) and share
the walk over the parts (`compare`, the module; ADR-001's amendment of slice WS-EQ). Parts may be
shared and may nest as deep as memory allows, so the walk goes one of two ways, which answer alike:

- **Quick.** A recursion of at most 64 levels, over a bounded number of pairs, words of content and
  fields. The recursion allocates nothing (a look at two numbers makes its intermediate integers, in
  either way). Flat and small values end here.
- **Bounded.** Where that does not suffice: a stack of unfinished pairs in native memory, and a
  union-find over the parts, which merges the two parts of each pair looked at. Both relations are
  equivalences, so a pair whose parts are in one class already needs no look. There are no more
  looks than parts, each part counted once however many paths reach it, and working storage in
  proportion; the native stack does not grow.

For TESSERA a pair of two stand-ins is alike when their bodies are equal, in either walk
and for both relations (ADR-T01 D.4); any other pair with an identity object in it is not.

**The size of a value** (§1.4: its representation size) needs no pairs. `Representations`
(`representation`, the module) gives equal records to equal parts, bottom up, and counts each record
once; the failure encoder counts its payload with it ([part 7](transactions.md)).

Working storage that cannot be reserved is an error (`ComparisonExhausted`), which the interpreter
makes the existing out-of-memory of (`VmError::Allocation`): it ends the process, not the program. A
comparison is one step of its process, without a safepoint, as every primitive that only reads.

**Array literals** (§1.11; ADR-042) are the sixth privileged domain, `#literalArray`, claimed by the
known class `LiteralArray`: format `Pointers`, branch value, tag 1, one slot for each element. Two of
one length are compared by their elements, in either relation; every other pair is different, a
mutable `Array` with the same elements included. The hash mixes the elements' semantic hashes and
their number. Completion checks each element's exact class and completion, so every member is
reference-free (ADR-016 §2).
