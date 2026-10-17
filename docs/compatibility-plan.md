# Compatibility plan (running document)

Purpose: ManyTalk keeps the well-known Smalltalk class and method names so existing application
code stays recognisable, but its semantics are ManyTalk's (ADR-009, principles P9–P11). Where
classic behaviour is deliberately absent, a **bridge** may later re-create it in the
**compatibility parcel** (`Compatibility-*` packages, milestone M10). Bridges are never part of
the kernel and their implementation is deferred; this document is the plan.

How to use it: whenever a work stream meets a compatibility question — a classic protocol the
kernel will not have, a semantic difference an application could trip over, a modern form adopted
under a familiar name — append a row and move on. Decisions are made when the parcel is built.

Status values: `deferred` (bridge wanted, not built), `kernel` (adopted in the kernel under the
familiar name), `none` (no bridge: the difference is intentional and documented), `open`.

| # | Area | Classic behaviour | ManyTalk behaviour | Bridge idea (compatibility parcel) | Status |
|---|---|---|---|---|---|
| 1 | Mutable strings | `String new: n`, `at:put:`, `WriteStream on: String new` | `String` is a value; building uses `StringBuilder` / `WriteStream on: StringBuilder new` | `MutableString` class with the classic protocol, `String new:` answering it in compatibility mode | deferred |
| 2 | Literal arrays | `#(1 2 3)` is mutable | read-only identity `Array`; `at:put:` → `ImmutableError` (ADR-004) | `copy` before mutation; compatibility compiler mode copying literals on load | deferred |
| 3 | Symbol vs String equality | Pharo: `#abc = 'abc'` is true | distinct value domains: false (§1.7.2) | `sameAs:` conventions; documented difference | none |
| 4 | Compiler leniencies | statements after `^`, `true`/`false`/`nil` as selectors, `super` as a value, numbered primitives | rejected by the ManyTalk policy (ADR-004) | a permissive compiler mode for loading legacy code with warnings | deferred |
| 5 | Classic process primitives | `Semaphore`, `Delay`, `[ ] fork`, `Processor yield` loops, `Mutex` | tasks, futures, task scopes, actors (§9–15); no semaphores in the kernel | emulations of `Semaphore`/`Delay`/`fork` on shared storage and actors | deferred |
| 6 | `become:` | identity swap | optional extension only (§28.5) | provide in the parcel if ever needed, under its own ADR | deferred |
| 7 | Reflective writes to values | `instVarAt:put:` works on anything | `ImmutableError` on completed values and read-only literals | none — intentional | none |
| 8 | Globals as variables | `Smalltalk at: #Foo put: 3` | allowed (shared bindings); class-side state is shared storage | none | none |
| 8a | Globals and class-side state holding owned objects | `Smalltalk at: #Registry put: OrderedCollection new`, a class variable lazily set to `Dictionary new` at run time | region-0 stores are boundary validated (§4.9, ADR-011 E.3): a process-owned identity object, an ordinary block or an owner-bound capability signals `BoundaryViolation` before the store; values, classes, shared objects and protocol objects (`SharedReference`, `SafeCallable`, `Future`) are allowed; class-side caches are built in the class-side `initialize` at boot (ADR-009 P1) or held in `SharedStorage` | a compatibility mode that allocates such objects in the shared region (every process may then read them, ownership stays unenforced), or an actor-held registry (M3) | deferred |
| 8b | `Transcript addListener:` with a block | a block receives every write | the listener registry is shared storage: a block is rejected with `BoundaryViolation`, a `SafeCallable` is accepted; the web tools' fan-out moves to `transcriptTake` and per-session `SharedQueue`s (ADR-011 H.5), the Transcript becomes an actor in M3 | `addListener:` wrapping a block into a safe callable where the block captures nothing owned | deferred |
| 9 | `Interval` identity | `(1 to: 3) == (1 to: 3)` false | `Interval` is a value: true | none — documented | none |
| 10 | Float printing | dialect-specific formats | shortest round-trip (`0.1`, `1.0e100`, `Infinity`, `NaN`) | `printString:`/`printShowingDecimalPlaces:` in the parcel if missing from the kernel | open |
| 11 | Time and dates | `Date today`, `Time now` as ordinary sends | external-effect primitives answering values (`Date`, `Time`, `Duration` as values, §30) | classic class-side selectors delegating to the clock interface | open |
| 12 | Random numbers | `Random new next` | process-local generator (transactional state) distinct from `EntropySource` (§30.4) | `Random` class name kept in the kernel; seeding from entropy explicit | open |
| 13 | Context tricks | `thisContext sender` inspection, `sender receiver` access | logical contexts without unrestricted source access (§6.8.8, §28.1) | none | none |
| 14 | Modern conveniences | absent or dialect-specific | adopt under familiar names: `sum`, `max`, `detectSum:`, `ifEmpty:ifNotEmpty:`, `at:ifAbsentPut:`, `join:`, `format:` | decide per protocol; record here | open |
| 15 | `Transcript` from any process | works | works (actor from M3); classic `Transcript show:` kept | none | kernel |
| 16 | Fraction with denominator 1 | `Fraction numerator: 3 denominator: 1` answers a Fraction | normalises to the Integer (canonical numeric domain) | none — intentional | none |
| 17 | Mutable collection literals and `#(...)` of strings | elements mutable | strings inside literal arrays are values | as row 2 | deferred |
| 18 | `Object>>initialize` on `new` | dialect-specific | `Behavior>>new` sends `initialize` (as Pharo) | none | kernel |
| 19 | Sorting | `asSortedCollection:`, in-place `sort:` / `sort`, `SortedCollection` | `Collection>>sorted:` / `sorted` answer a new Array (stable merge sort, pure, Level 0-friendly); nothing sorts in place and there is no `SortedCollection` | `SortedCollection` and `asSortedCollection:` in the parcel; in-place `sort:` on owned `Array`/`OrderedCollection` if ever needed | deferred |
| 20 | Stream enumeration results | `select:` / `collect:` / `reject:` on a stream are dialect-specific: absent, or a collection (or a stream over one) built from the materialised rest of the stream | lazy read-only streams (`SelectStream`, `CollectStream`) that pull from the source only as they are read and allocate no intermediate collection; `upToEnd` materialises; `contents` on a lazy stream is `upToEnd` (ADR-010) | compatibility mode in which `Stream >> select:` / `collect:` answer `(... ) upToEnd`, or `asCollection`-style conveniences on the lazy streams | deferred |
| 21 | Consuming stream queries | `detect:`, `detect:ifNone:`, `includes:`, `anySatisfy:`, `count:`, `inject:into:` are not stream protocol in most dialects, or are implemented without a position contract | inherited from `Iterable` through `Stream >> do:`: they read from the position, stop after the match (`detect:`, `includes:`, `anySatisfy:`) or at the end, and leave the stream there (ADR-010 tier 3) | non-consuming variants in the parcel: save and restore `position` around the query on a `PositionableStream`, or query `upToEnd` | deferred |
| 22 | Stream size | `PositionableStream >> size` (the read limit), `isEmpty`, `notEmpty` as stream protocol | `size`, `isEmpty` and `notEmpty` are collection protocol, not part of the Iterable contract; `PositionableStream` keeps `isEmpty` (no element at all) but has no `size` or `notEmpty`; the remaining length of any stream is `upToEnd size` | `PositionableStream >> size` answering the read limit and `notEmpty` in the parcel | deferred |
| 23 | `WriteStream` enumeration | inherits a `do:` that silently supplies nothing on a fresh write stream (it is always `atEnd`) and fails on `next` only after `reset` | a put-only stream refuses: `do:`, `next`, `collect:` and `select:` answer `shouldNotImplement`, `isIterable` is false; `ReadWriteStream` restores the contract (ADR-010, decided 2026-10-17) | none — intentional: a silent no-op hides bugs; code that reads back what it wrote uses `ReadWriteStream` | none |
