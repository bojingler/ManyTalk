# The port's edition of the reproducibility part (edition MT-1)

TESSERA's profile has two parts (§1.3). The sizing part sets bounds; the reproducibility part
fixes what two implementations must agree on byte for byte. The port takes edition 16 as Appendix
A.1 publishes it, and adds this edition for what edition 16 cannot express on ManyTalk. Nothing
edition 16 expresses changes a byte (decision T6). The profile that names both is
[profile.md](profile.md). A byte of this edition changes only by a new edition, never in place
(A.1).

## What is taken from edition 16

`TCE-1` (R1), the values of R2, the records `KEY`, `BIND`, `QUERY`, `SKEY`, `RES`, `REJ`, `RCPT`,
`CMP`, `OBS`, `OBX`, `JREG` (R6 to R8), the object versions `OBJ` (R3), the checksum `C` and the
digest `H` (SHA-384, R0), byte for byte. The port reproduces edition 16's vectors `TCE`, `VAL`,
`OBJ`, `KEY`, `BIND`, `QRY`, `SKEY`, `RES`, `REJ`, `RCPT`, `CMP`, `OBS`, `OBX`, `JREG` and `CHG`
and refuses `TCE-BAD-01` to `TCE-BAD-10`, each for its own reason (`TesseraTceTest`,
`TesseraRecordsTest`, `TesseraObjectsTest`).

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

*Withdrawn in slice 5o (2026-12-06).* TESSERA v1.6 (L905) has a logged observation name the status
alone: `RetiredRequest` is edition 16's answer 4, and its disposition is the key's retirement
evidence, home state at the observation's revision, which a checker that holds the log reads. The
port logs answer 4 and writes neither 8 nor 9; histories written before keep them, and the checker
reads them (`history-format.md`). What follows is the section as it stood.

A status observation (R8's `OBS`) answers 0 to 7 in edition 16. This edition adds answer 8,
`RetiredRequest` with the disposition `WasCommitted`, and answer 9, `RetiredRequest` with
`WasRejected` (§1.4 rule 2, L685), as R8 added answers 6 and 7 for `SessionRetired`'s
dispositions. Edition 16's answer 4 carries no disposition, a finding against it.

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

## 4. Records of the port's own

These are the port's records, decided under decision T17 (edition 16 leaves an entry's framing to
the implementation, R5.5, R8). Two implementations need not share them: they frame a home's log,
its checkpoints and the Phase 0 identity authority's journal. They are listed so that a reader of
a log or a history knows them.

- **A home's log** (`TesseraHomeEntries`), type codes from 64: TRN 64 a keyed request's
  transition; GEN 65 the home's opening; OBV 66 a logged observation; BLK 68 an allocation block;
  NOP 69; TCK 70 a tick; CKC 71 a checkpoint's content; CPT 72 a checkpoint cut; INC 73 an
  inclusion record; RET 74 a retirement; SCL 75 a session's close; SRT 76 a session's compaction;
  RSV 79 a further range of the home's reservations (TM4's slice 4f5).
- **An entry** (`TesseraLogEntry`) is seven fields: group, term, index, home, type, payload,
  checksum. The types are §2.1's eighteen, then the port's: 19 AllocationBlock, 20
  AuthorityRecord, 21 RangeReservation.
- **The identity authority's journal** (`TesseraAuthority`), records 80 to 89: AGEN, AHOM, AINC,
  ARNG, ASES, ACLS, AGRT, ACLK, ALIF, ARSZ.
- **The wires between processes** (`TesseraWire`, `TesseraPeerWire`, `TesseraAuthorityWire`): a
  caller's deliveries and a home's answers, the voters' messages, and a node's requests to the
  identity authority, each a frame of its length, the payload and `C`.
