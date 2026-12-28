# The port's edition of the reproducibility part (edition MT-4)

Edition MT-4 (2026-12-26, the profile's version 7) stands beside edition 18, names version 7 in the
context of a secure channel (section 6, with its two vectors), and has a snapshot hold its object
versions as canonical bytes (section 4, SNAP-02 in the place of SNAP-01). It changes no other byte that
MT-3 fixes; what a home's log and its checkpoints hold as bytes since is in section 5.
Edition MT-3 (2026-12-25, the profile's version 6) added section 6, the profile version that the
context of a secure channel names, and section 7, the value kind of an array literal, each with
its vectors, and changed no byte of MT-2. Edition MT-2 (2026-12-08, the profile's version 4) added
section 4, the snapshot of a copy, and changed no byte of MT-1. The earlier editions are in the
repository's history, under the SHA-384 that the conformance reports of their milestones name for
each: TM4's and TM5's for MT-1, TM6's for MT-2, and for MT-3 TM7's, which holds its vectors of
section 6.

TESSERA's profile has two parts (§1.3). The sizing part sets bounds; the reproducibility part
fixes what two implementations must agree on byte for byte. The port takes edition 18 as Appendix
A.1 publishes it (edition 16 until 2026-12-24 and edition 17 until 2026-12-26; of what the port uses,
edition 17 changed the bytes of the initiator's channel proof alone, and edition 18 none), and adds
this edition for what edition 18 cannot express on ManyTalk. Nothing edition 18 expresses changes a byte (decision T6). The profile that names both is
[profile.md](profile.md). A byte of this edition changes only by a new edition, never in place
(A.1).

## What is taken from edition 18

`TCE-1` (R1), the values of R2, the records `KEY`, `BIND`, `QUERY`, `SKEY`, `RES`, `REJ`, `RCPT`,
`CMP`, `OBS`, `OBX`, `JREG` (R6 to R8), the object versions `OBJ` (R3), the checksum `C` and the
digest `H` (SHA-384, R0), byte for byte. The port reproduces edition 18's vectors `TCE`, `VAL`,
`OBJ`, `KEY`, `BIND`, `QRY`, `SKEY`, `RES`, `REJ`, `RCPT`, `CMP`, `OBS`, `OBX`, `JREG` and `CHG`
and refuses `TCE-BAD-01` to `TCE-BAD-12`, each for its own reason (`TesseraTceTest`,
`TesseraRecordsTest`, `TesseraObjectsTest`).

The trust layer's records are edition 18's as well (R9), byte for byte: `ISSUER`, `MCRED`, `FLOOR`
and `STMT`, and since TM7's slice 7b `CHCTX`, `CHPROOF`, `ENROLL`, `ESEC` and `ROTATE`, the length
before an opening message and its bound, the context strings, and the derivation of an enrollment
secret with the codes under it. The port reproduces every `TS` vector (`TesseraTrustTest`,
`TesseraChannelRecordsTest`). Those vectors carry no signature; what edition 18 fixes of the
signature scheme is checked with the suite `TS-1` itself.

R1's two bounds hold for whatever the port reads or writes: arrays and maps nest at most 4,096 deep, and
a bignum has at most 512 bytes. A value passes them where a record that holds it would (§1.3): so a binding
and a result nest at most 4,095 deep by themselves, an instruction 4,093, an object version and a query 4,096.

What is not taken: the instruction set `TIS-1` and its vectors `CODE`, `CLASS`, `MAN` and `EXE`.
Turns run ManyTalk bytecode over the kernel's corpus (decision T1); the code identity below takes
the place of `TIS-1`'s.

## 1. A float type (decision T12)

A ManyTalk `Float` is a value of R2, as an Integer is. It is written as CBOR's binary64 item and no
other floating-point item: major type 7, additional information 27, the eight bytes of IEEE 754
binary64, most significant first. There is one NaN, `0x7ff8000000000000`; +0.0 and -0.0 are kept
apart. A decoder refuses half and single precision, any other NaN, and every other item of major
type 7 but `false`, `true` and `null`.

| Vector | Value | Bytes |
|---|---|---|
| FLT-01 | 1.5 | `fb3ff8000000000000` |
| FLT-02 | 0.0 | `fb0000000000000000` |
| FLT-03 | -0.0 | `fb8000000000000000` |
| FLT-04 | infinity | `fb7ff0000000000000` |
| FLT-05 | NaN | `fb7ff8000000000000` |

(`TesseraTceTest >> testFloatsAreBinary64Items`.)

## 2. A retired request's disposition (decision T40, withdrawn)

*Withdrawn in slice 5o (2026-12-06).* TESSERA v1.6 (L923) has a logged observation name the status
alone: `RetiredRequest` is edition 18's answer 4, and its disposition is the key's retirement
evidence, home state at the observation's revision, which a checker that holds the log reads. The
port logs answer 4 and writes neither 8 nor 9; histories written before keep them, and the checker
reads them (`history-format.md`). What follows is the section as it stood.

A status observation (R8's `OBS`) answers 0 to 7 in edition 18. This edition adds answer 8,
`RetiredRequest` with the disposition `WasCommitted`, and answer 9, `RetiredRequest` with
`WasRejected` (§1.4 rule 2, L701), as R8 added answers 6 and 7 for `SessionRetired`'s
dispositions. Edition 18's answer 4 carries no disposition, a finding against it.

| Vector | Record | Bytes |
|---|---|---|
| OBS-MT-01 | OBS-01's key and revision, answer 8 | `85181f01860a01074863616c6c65722d411903e942000119013b08` |
| OBS-MT-02 | OBS-01's key and revision, answer 9 | `85181f01860a01074863616c6c65722d411903e942000119013b09` |

(`TesseraRecordsTest >> testTheRetiredRequestObservationsOfThePortsEdition`, until slice 5o;
`testARetiredRequestObservationRecordsItsAnswerAlone` checks answer 4 since.)

## 3. The code identity of a block (decision T22)

A request in block form (R2's value of kind 9, R6) names its code by a code identity. Without
`TIS-1`, the identity is `H` of the canonical encoding of the record
`[67, className, isMeta, selector, disassembly, blockIndex]`: the name of the instance side of the
block's home method's class and the method's side, the method's selector and its disassembly
(canonical, no address, the same under both of ManyTalk's compilers and without sources; hood item
H10), each as UTF-8 bytes, and the block's index among the method's blocks, from 1
(`TesseraCode`). A retry's binding matches its key's recorded binding only if this identity is the
same, so two images running one corpus agree on it.

The disassembly is one text for one code and another for another code. It is read from its start: a string or a
quoted Symbol reaches to its closing quote, whatever line breaks it holds, and no name in a method that a compiler or
the assembly of a model has made can end early. A line has a level, 1 for the method's own lines and one more in each
block. Up to level 40 it is indented by two spaces a level; a deeper line by 80 spaces, after which `[41]`, its own level,
and a space stand before its content. So the text grows with the code, and not with the square of its depth. The deeper
lines were indented like the others before ManyTalk 0.11. No method of ManyTalk's corpus or of TESSERA's was that deep,
and the port was in no release, so no identity that anybody holds changed, and the edition kept its name.

## 4. The snapshot of a copy (decisions T53 to T55)

A stand-in's `deepCopy` and `level1Copy` read the object's graph by a strict query of the port's
own operation `tesseraSnapshot` (the QUERY of R6 with that selector and no argument; no method of
the object's class runs for it). Its result is a byte string, the canonical encoding of SNAP,
record 90:

`[90, revision, rootOid, classes, versions, outside]`

- `revision`, the home's revision the snapshot was read at; `rootOid`, the object's OID.
- `classes`, per class of a version, `[classOid, name, [instance-variable name, ...]]`, the names
  as UTF-8 bytes, a kernel collection's list empty, in ascending order of class OID (T14, T55).
- `versions`, the canonical bytes of every version (`OBJ`, R3) of the home's objects the root reaches
  through stored references, the root's among them, in ascending order of OID. Until MT-3 the versions
  themselves stood here, two levels deeper than an `OBJ` may stand that nests as deep as it may.
- `outside`, the OIDs of other homes those versions refer to, ascending, each once.

A snapshot whose `RES` would pass the result bound is answered with the application failure
`[#snapshotTooLarge, size]` (R7 reason 1). A level1 copy names the classes of the objects of
another home it keeps by a second operation, `tesseraClassesOf:`, whose argument is an array of at
most 256 OIDs of the receiver's home and whose result is an array of class names (Symbols), nil
for an OID the home does not hold.

| Vector | Value | Bytes |
|---|---|---|
| SNAP-02 | revision 7, root `0000000000000001 0000000000000002`, one class `TesseraItemFixture` (`label`, `count`), its version with `'catalog'` and 3, nothing outside | `86185a07500000000000000001000000000000000281835012f2d1432ae2708333035fc5b452ef2852546573736572614974656d4669787475726582456c6162656c45636f756e74815836880150000000000000000100000000000000025012f2d1432ae2708333035fc5b452ef28010000a201820247636174616c6f670203f680` |

(`TesseraRecordsTest >> testTheSnapshotRecordOfThePortsEdition`.)

## 5. Records of the port's own

These are the port's records, decided under decision T17 (edition 18 leaves an entry's framing to
the implementation, R5.5, R8). Two implementations need not share them: they frame a home's log,
its checkpoints and the Phase 0 identity authority's journal. They are listed so that a reader of
a log or a history knows them.

- **A home's log** (`TesseraHomeEntries`), type codes from 64: TRN 64 a keyed request's transition;
  GEN 65 the home's opening; both hold their object versions as canonical bytes, since MT-4; OBV 66
  a logged observation, the canonical bytes of its `OBS`, since MT-4; BLK 68 an allocation block;
  NOP 69; TCK 70 a tick; CKC 71 a checkpoint's content, a completion's outcome in it as canonical
  bytes, since MT-4; CPT 72 a checkpoint cut; INC 73 an inclusion record; RET 74 a retirement; SCL
  75 a session's close; SRT 76 a session's compaction; OBP 77 an observation of publication (TM5's
  slice 5e1); RSC 78 a certified range's close and coverage (TM6's slice 6a); RSV 79 a further range
  of the home's reservations (TM4's slice 4f5); SRR 92 a run's compaction to a retired range (TM6's
  slice 6d); OBC 93 the state changes of outbox items (TM6's slice 6h).
- **An entry** (`TesseraLogEntry`) is seven fields: group, term, index, home, type, payload,
  checksum. The types are §2.1's eighteen, then the port's: 19 AllocationBlock, 20
  AuthorityRecord, 21 RangeReservation, 22 PublicationObservation (TM5's slice 5e1), 23
  JournalRecord (TM6's slice 6k2), which no group's log carries.
- **The identity authority's journal** (`TesseraAuthority`), records 80 to 90: AGEN, AHOM, AINC,
  ARNG, ASES, ACLS, AGRT, ACLK, ALIF, ARSZ, ABND (the bound on open sessions, TM6's slice 6b).
- **The non-production journal's process** (`TesseraJournalRecords`; TM6's slice 6k2): entries
  of group `journal` and type 23, each record `[1, micros, home, target, operation, arguments,
  answer]` — the continuous clock's microseconds when the journal handled a call, the calling
  home, 1 for the test journal or 2 for the test recipient, the operation's UTF-8 bytes, and the
  call's arguments and answer in the journal wire's tagged form —, appended and synced before the
  call is answered and replayed in order at a start.
- **The wires between processes** (`TesseraWire`, `TesseraPeerWire`, `TesseraAuthorityWire`,
  `TesseraJournalWire`): a caller's deliveries and a home's answers, the voters' messages, the
  requests of nodes and callers to the identity authority, and a leader's calls to the journal's
  process with their answers, each a frame of its length, the payload and `C`, on an open channel
  (§6.5.4, R9.4). The channel says who speaks, so no message introduces its sender. TCE-1 has no
  text, so the journal wire tags its values: a Symbol is `[1, its UTF-8 bytes]`, an Array `[4, its
  elements]`, and Integers, ByteArrays, nil, true and false are written as they are.

## 6. The profile version in a channel's context

The context of a secure channel, and of the connection of an enrollment or a key rotation, names
the profile version in force as ASCII bytes (R9.4, `CHCTX`), and its digest enters the binding of
the connection. Edition 18's `TS-CHCTX-01` and `-02` name `P0-default-24`; under another profile
version the specification requires an edition that names it. The port's is `MT-P0-1-v7`, the ten
ASCII bytes of the profile's name and version ([profile.md](profile.md)). A later profile version
has another name here, a new edition and new vectors, so that two sides under different versions
have different bindings and open no channel.

The vectors are edition 18's two contexts under that name: `node-1` opens a channel to `node-2`,
both replicas of group 3; and `node-3` enrolls at `authority-1`. The digest is the exporter's
context.

| Vector | Bytes | SHA-384 |
|---|---|---|
| CHCTX-MT-01 | `87182d014a4d542d50302d312d76374c6465706c6f796d656e742d310182466e6f64652d3182010382466e6f64652d32820103` | `b950765818e19b3c46c06a8ad50212af276a491fb085175d74485678048578ec5796960a379a1e1043842e93c4694ecc` |
| CHCTX-MT-02 | `87182d014a4d542d50302d312d76374c6465706c6f796d656e742d310182466e6f64652d338208f6824b617574686f726974792d318202f6` | `d385dee92916fd78989a3215eae86ee735d3f98f9aef308f21e73c1c29f05174e77a4e74277fc30126485f5e958c347d` |

(`TesseraChannelRecordsTest >> testTheContextsOfThePortsEdition`.)

## 7. Array literals (decision T74)

In ManyTalk `#(1 2)` is a value of the class `LiteralArray` since the Foundation's revision of 2026-12-25
(§1.11): it never changes, and it equals no `Array`, whatever that holds. R2's tuple, kind 5, is an
`Array`. So a literal has a kind of its own, the first of the port's, which begin at 64 as its record
types do:

`[64, [value, ...]]`

The elements are values that a literal may hold: `nil`, `true`, `false`, an Integer, a Float, a Character, a
String, a Symbol, a ByteArray, and array literals. A decoder refuses anything else in it, a tuple and a
reference among them, a field that is no array, and another number of fields. An `Array` stays a tuple
whatever it holds, so no byte that was written before changes. A literal may stand wherever a value may:
in a field, a binding, a result, an instruction.

| Vector | Value | Bytes |
|---|---|---|
| LIT-01 | `#(1 #a nil)` | `821840830182034161f6` |
| LIT-02 | `#()` | `82184080` |
| LIT-03 | `#(1 #(2 3))` | `8218408201821840820203` |
| LIT-04 | `#('hi' $A #[0 255] true)` | `8218408482024268698201184182044200fff5` |

(`TesseraRecordsTest >> testTheArrayLiteralsOfThePortsEdition` and
`testWhatNoArrayLiteralHoldsIsRefused`.)
