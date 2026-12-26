# TESSERA — Reproducibility part (Appendix A.1), edition 18

**Status:** this is the reproducibility part that §1.3 and Appendix A.1 of version 1.6 of the TESSERA specification require of an execution profile. It fixes the instruction set `TIS-1`, the canonical encoding `TCE-1`, the encodings of objects, code, bindings, results, and compared records, the encodings that trust suite `TS-1` adds to its standards, and test vectors for all of them. Every vector was produced by the reference program `tessera_a1_edition18_reference.py`, which accompanies this document, and is reproduced by that program's self-test. Nothing here has been run by a virtual machine or checked by a second implementation. Where this document and the specification disagree, the specification governs and the disagreement is a defect of this edition.

**Edition.** This is edition 18. It is published with profile `P0-default-24`, whose sizing part is Appendix A of version 1.6 of the specification. It supersedes edition 17, which `P0-default-23` carried, and the sixteen editions before that. It was produced as a new edition, from a copy of the sources of edition 17, and the earlier editions are unchanged. It bounds how deeply arrays and maps nest and how long a bignum is, so that no decoder follows its input without bound, whoever sent it (R1). It lists the responder's check of the initiator's channel proof (R9.4). R12 lists the differences. The file names of this edition name no profile, so that they do not go stale when the sizing part changes.

**Change rule.** The profile identifies this document, the reference program, and the vector file by content hash (specification, Appendix A.1). Changing a byte of any of them is a new edition and a new profile version.

**Conformance:** **MUST**, **MUST NOT**, **SHOULD**, and **MAY** are used as in the specification. References with § are to the specification. References with R are to this document.

---

## R0. Conventions

- Integers are decimal unless written with `0x`. Byte strings are written in hexadecimal.
- `H(x)` is SHA-384 (FIPS 180-4) of the bytes `x`: 48 bytes. It is the hash of trust suite `TS-1` (§6.5.2).
- `C(x)` is the first 16 bytes of `H(x)`. It is the checksum of §2.1: it detects faults and carries no authenticity. Wherever a digest stands for content in a signed statement or serves as an identity, `H` is used in full.
- `TCE(v)` is the canonical encoding of `v` under R1.
- A **record** is a TCE array whose first element is its type code. The type code separates every kind of record from every other.
- `#name` abbreviates the Symbol `[3, name]`, with the name as ASCII bytes.

## R1. Canonical encoding `TCE-1`

`TCE-1` is a subset of CBOR (RFC 8949) in which every value has exactly one encoding.

- **Permitted items.** Unsigned and negative integers (major types 0 and 1), byte strings (2), arrays (4), maps (5), the bignum tags 2 and 3, and the simple values `false`, `true`, and `null`. Nothing else: no text strings, no floating point, no other tag or simple value, no indefinite length.
- **Shortest heads.** Every length and integer uses the shortest head that holds it.
- **Integers.** An integer from −2^64 to 2^64 − 1 is encoded in major type 0 or 1. Any other integer is a bignum whose byte string has no leading zero byte.
- **Maps.** Keys are unsigned integers, each at most once, in ascending order.
- **Bignums.** The byte string of a bignum is at most 512 bytes, which holds every integer of R2. A decoder MUST reject a longer one, and no encoder produces one.
- **Nesting.** An array or a map at the top of an input stands at depth 1, and one inside it at one more than the array or map that holds it. No input holds an array or a map deeper than 4,096. A decoder MUST reject input that would pass that depth, without following it further, and MUST accept input up to it. No encoder produces deeper input. The bound holds for every input, an opening message from a party that has proved nothing among them (R9.4). A value whose encoding would pass it is not a value of R2, and §1.3 of the specification says what an evaluation that would produce one does.
- **Decoding.** A decoder MUST reject input that breaks any rule above, and input followed by further bytes. Decoding and encoding again MUST give the input back.

Record type codes:

| Code | Record | Section |
|---|---|---|
| 1 | `OBJ`, an object version | R3 |
| 2 | `CODE`, a compiled method or block | R4 |
| 3 | `MANIFEST`, a code manifest | R4 |
| 4 | `CLASS`, a class | R4 |
| 10 | `KEY`, a request key | R6 |
| 11 | `BIND`, a binding | R6 |
| 12 | `QUERY`, the canonical form of a strict query | R6 |
| 13 | `SKEY`, the preimage of a query key | R6 |
| 20 | `RES`, a result | R7 |
| 21 | `REJ`, a recorded rejection | R7 |
| 22 | `RCPT`, a receipt | R7 |
| 30 | `CMP`, the compared part of a completion | R8 |
| 31 | `OBS`, an observation | R8 |
| 32 | `OBX`, an outbox item | R8 |
| 33 | `JREG`, a journal registration | R8 |
| 41 | `ISSUER`, an issuer credential | R9 |
| 42 | `MCRED`, a machine credential | R9 |
| 43 | `FLOOR`, a floor | R9 |
| 44 | `STMT`, a signed statement | R9 |
| 45 | `CHCTX`, the context of a secure channel | R9 |
| 46 | `CHPROOF`, a channel proof | R9 |
| 47 | `ENROLL`, an enrollment request | R9 |
| 48 | `ESEC`, the derivation input of an enrollment secret | R9 |

## R2. Values

A value is `null`, `false`, `true`, an integer, or an array whose first element is its kind.

| Kind | Encoding | Meaning |
|---|---|---|
| nil, booleans | `null`, `false`, `true` | `nil`, `false`, `true` |
| Integer | an integer | Any integer of magnitude below 2^4096 |
| 1 Character | `[1, codePoint]` | A Unicode code point, 0 to 0x10FFFF |
| 2 String | `[2, bytes]` | A byte string literal |
| 3 Symbol | `[3, bytes]` | A symbol |
| 4 ByteArray | `[4, bytes]` | A byte array literal |
| 5 Tuple | `[5, [value, ...]]` | An array literal |
| 6 Stored reference | `[6, oid]` | A bare 16-byte OID, as an object's field holds it (§1.1.1) |
| 7 Qualified reference | `[7, timelineId, oid]` | A live reference outside an object |
| 8 Version reference | `[8, timelineId, oid, homeRevision]` | The named object as it stood at that home revision |
| 9 Block | `[9, codeIdentity, [value, ...]]` | A block by code identity (R4), with its captured inputs in order |

The following rules apply:

- **Where each kind may appear.** Kind 6 appears only in object versions and code literals. Kinds 7 and 8 appear only in bindings, results, and records. Kind 9 appears only in bindings and, with no captured inputs, among code literals.
- **Immediates.** `nil`, booleans, integers, characters, and symbols have no identity. `==` compares them by value.
- **Literals are immutable.** A string, byte array, or tuple that arrives in a binding or stands among code literals is materialized as a frozen temporary (§1.1.3). A turn that wants a mutable one copies it.
- **No floating point.** `TIS-1` has no floating-point values.

## R3. Object versions

```text
OBJ = [1, oid, classOid, shapeVersion, flags, format, named, indexed]
```

| Field | Content |
|---|---|
| `oid`, `classOid` | 16-byte strings. `classOid` names the object's class (R4). |
| `shapeVersion` | Unsigned integer. |
| `flags` | Bit 0 is the immutable flag. Every other bit is 0. |
| `format` | 0: named fields only, and `indexed` is `null`. 1: indexable values, and `indexed` is an array of values. 2: bytes, and `indexed` is a byte string. |
| `named` | A map from stable field identifier to value. Every field of the shape is present, and `nil` is written as `null`. |

- Field values are of kinds nil to 6. A reference is always stored, never qualified.
- The encoding holds no `timelineId`, home, placement, revision, or address. A deeply immutable version therefore has the same bytes and the same checksum in every timeline (§5.3).
- The checksum of an object version is `C(TCE(OBJ))`.

## R4. Code, classes, and manifests

```text
CODE     = [2, 1, kind, numArgs, numTemps, primitive, selector, literals, bytecodes]
CLASS    = [4, name, superclass, shapeVersion, format, fieldIds, methods, classMethods]
MANIFEST = [3, [[oid, checksum], ...]]
```

- **`CODE`.** The second element is the instruction set, 1 for `TIS-1`. `kind` is 0 for a method and 1 for a block. `numTemps` counts arguments first, then, for the block of a request, its captured inputs, then other temporaries. `primitive` is 0 or a number of R5.4. `selector` is a Symbol for a method and `null` for a block. `literals` is an array of values of kinds nil to 6, and of kind 9 with no captured inputs for a nested block. `bytecodes` is a byte string.
- **Code identity** is `H(TCE(CODE))`. It does not depend on the OID under which the code is published.
- **`CLASS`.** `name` is a byte string, unique in a manifest. `superclass` is a 16-byte OID or `null`. `format` is the format of instances (R3). `fieldIds` lists the stable field identifiers of instances in ascending order. `methods` and `classMethods` are arrays of `[selector, codeIdentity]`, sorted by selector as byte strings.
- **Stored form.** A code or class object is a deeply immutable object whose canonical encoding is the `CODE` or `CLASS` record itself, and whose checksum is `C` of it.
- **`MANIFEST`.** The entries name every code and class object of the manifest, sorted by OID. The **code manifest identity** (§0.3) is `H(TCE(MANIFEST))`.

## R5. Instruction set `TIS-1`

### R5.1 Model

- A turn or query evaluates **activations**. An activation has a code record, a receiver, `numTemps` temporaries of which the first `numArgs` hold the arguments, an operand stack, and a program counter that starts at 0.
- A block activation also has an **outer** activation: the one that executed its `pushClosure`. Its receiver is that of its outer activation. Its **home** is the method activation at the end of the chain of outer activations.
- Operands follow the opcode, big-endian. `u8` and `u16` are unsigned, `i8` and `i16` signed. A jump is relative to the address of the instruction that follows it.
- At most 4,096 activations are live at once.
- Executing past the end of the bytecodes, or popping an empty stack, does not occur in code that a manifest admits (R5.7).

### R5.2 Bytecodes

| Opcode | Name | Operands | Effect |
|---|---|---|---|
| 0x01 | `pushSelf` | | Push the receiver. |
| 0x02 | `pushNil` | | Push `nil`. |
| 0x03 | `pushTrue` | | Push `true`. |
| 0x04 | `pushFalse` | | Push `false`. |
| 0x05 | `pushInt8` | i8 | Push the integer. |
| 0x06 | `pushLiteral` | u16 | Push the literal at that index. |
| 0x07 | `pushTemp` | u8 | Push the temporary. |
| 0x08 | `storeTemp` | u8 | Store the top of the stack in the temporary. Leave it on the stack. |
| 0x09 | `popIntoTemp` | u8 | Pop into the temporary. |
| 0x0A | `pushField` | u16 | Push the receiver's field with that stable field identifier. |
| 0x0B | `storeField` | u16 | Store the top of the stack in that field. Leave it on the stack. |
| 0x0C | `popIntoField` | u16 | Pop into that field. |
| 0x0D | `pushOuterTemp` | u8 depth, u8 index | Push a temporary of the activation `depth` steps out along the chain of outer activations. |
| 0x0E | `storeOuterTemp` | u8, u8 | Store into it. Leave the value on the stack. |
| 0x0F | `popIntoOuterTemp` | u8, u8 | Pop into it. |
| 0x10 | `pop` | | Discard the top of the stack. |
| 0x11 | `dup` | | Push the top of the stack again. |
| 0x12 | `pushGlobal` | u16 | The literal is a Symbol. Push the class of that name in the home's current manifest. |
| 0x13 | `pushNewArray` | u8 n | Pop `n` values and push a new temporary array that holds them in the order pushed. |
| 0x14 | `pushClosure` | u16 | The literal is a block. Push a closure of that code whose outer activation is this one. |
| 0x20 | `send` | u16 selector, u8 argc | Pop `argc` arguments and then the receiver. Send (R5.3). Push the answer. |
| 0x21 | `superSend` | u16, u8 | The same, with lookup starting in the superclass of the class in which the home's method was found. |
| 0x28 | `returnTop` | | Return the top of the stack from the home activation. |
| 0x29 | `blockReturnTop` | | Return the top of the stack from this block activation to its caller. |
| 0x2A | `returnSelf` | | Return the home's receiver from the home activation. |
| 0x30 | `jump` | i16 | Add the operand to the program counter. |
| 0x31 | `jumpIfTrue` | i16 | Pop. Jump if it is `true`. Continue if it is `false`. |
| 0x32 | `jumpIfFalse` | i16 | Pop. Jump if it is `false`. Continue if it is `true`. |

A store into a field of a frozen or deeply immutable object aborts the turn with `Rejected(ImmutabilityViolation)` (§1.1.3). There is no opcode for the current activation as an object, and none for a global variable: application state is reached from the home's root object (primitive 85).

### R5.3 Sends, and the failures a turn can meet

A send looks the selector up in the receiver's class and then along its superclasses. For a receiver that is itself a class, it looks in `classMethods` in the same way. The classes of immediates and closures are found by name in the manifest: `UndefinedObject`, `True`, `False`, `Integer`, `Character`, `Symbol`, `String`, `ByteArray`, `Array`, `BlockClosure`. A send to an object of another home follows §1.1.4.

If the method found names a primitive, the primitive runs first. If it succeeds, its result is the answer and the method's bytecodes do not run. If it fails, the bytecodes run as an ordinary method.

Each of the following aborts the turn as an application-signalled failure. It is recorded as `REJ` with reason 1 and the detail shown (R7), since it is determined by the binding and the home's state:

| Event | Detail |
|---|---|
| No method is found | `[5, [#doesNotUnderstand, selector]]` |
| A primitive fails and its method has no bytecodes | `[5, [#primitiveFailed, number]]` |
| A conditional jump pops a value that is not a boolean | `[5, [#mustBeBoolean]]` |
| `returnTop` or `returnSelf` in a block whose home has already returned | `[5, [#cannotReturn]]` |
| Primitive 84, `fail:` | The argument, as a value |

`TIS-1` has no exception handlers and no unwinding blocks. A failure ends the turn.

### R5.4 Primitives

`L(n)` is the number of 64-bit limbs of an integer: the greater of 1 and the bit length of its magnitude divided by 64, rounded up.

| No. | Selector | Receiver, arguments | Answer | Fails when | Extra work |
|---|---|---|---|---|---|
| 1 to 3 | `+` `-` `*` | Integer, Integer | The exact result | The argument is not an Integer, or the magnitude of the result reaches 2^4096 | `max(L) − 1`; for `*`, `L(a) × L(b) − 1` |
| 4, 5 | `//` `\\` | Integer, Integer | Quotient rounded toward negative infinity, and the matching remainder | As 1, or the argument is 0 | `L(a) × L(b) − 1` |
| 6, 7 | `quo:` `rem:` | Integer, Integer | Quotient rounded toward zero, and the matching remainder | As 4 | `L(a) × L(b) − 1` |
| 8 to 10 | `bitAnd:` `bitOr:` `bitXor:` | Integer, Integer | Bitwise result in two's complement of unbounded width | The argument is not an Integer | `max(L) − 1` |
| 11 | `bitShift:` | Integer, Integer | Shift left for a positive argument, right with sign for a negative one | The argument is outside −4096 to 4096, or the result reaches 2^4096 | `max(L) − 1` |
| 12 to 15 | `<` `>` `<=` `>=` | Integer, Integer | A boolean | The argument is not an Integer | `max(L) − 1` |
| 16, 17 | `=` `~=` | Integer, any | Equality of value. `false` and `true` for an argument that is not an Integer | Never | `max(L) − 1` |
| 20 | `==` | any, any | Immediates by value, objects by OID | Never | 0 |
| 21 | `class` | any | The receiver's class | Never | 0 |
| 22 | `identityHash` | any | For an object, the last four bytes of its OID as an unsigned integer, modulo 2^30. For an Integer, its value modulo 2^30. For a Character, its code point. For a Symbol, primitive 41. `nil` 0, `false` 1, `true` 2 | Never | 0 |
| 30 | `basicNew` | a class of format 0 | A new temporary with every field `nil` | The class has another format | 0 |
| 31 | `basicNew:` | a class of format 1 or 2, Integer `n` | A new temporary with `n` slots of `nil`, or `n` zero bytes | `n` is negative or not an Integer, or the format is 0 | `n / 8` slots or `n / 64` bytes, rounded up |
| 32 | `size` | any object | The number of indexed slots or bytes. 0 for format 0 | Never | 0 |
| 33 | `at:` | format 1 or 2, Integer | The slot, or the byte as an Integer. Indices start at 1 | The index is not an Integer in range | 0 |
| 34 | `at:put:` | format 1 or 2, Integer, value | The value stored | As 33, or the value is not 0 to 255 for a byte object | 0 |
| 35 | `replaceFrom:to:with:startingAt:` | format 1 or 2; Integer, Integer, object of the same format, Integer | The receiver. The copy behaves as if made through a buffer | A range is out of bounds, or the formats differ | Slots copied / 8, or bytes / 64, rounded up |
| 36 | `shallowCopy` | any object | A new mutable temporary of the same class and contents | Never | As 31 for its size |
| 40 | `=` | byte object or Symbol, any | `true` if the argument is of the same class and holds the same bytes | Never | Bytes / 64, rounded up |
| 41 | `hash` | byte object or Symbol | FNV-1a, 32 bits, of the bytes, modulo 2^30 | Never | Bytes / 64, rounded up |
| 42 | `asSymbol` | byte object | The Symbol with those bytes | Never | Bytes / 64, rounded up |
| 43 | `asString` | Symbol | A new temporary String with those bytes | Never | Bytes / 64, rounded up |
| 50 | `value:` | the class `Character`, Integer | The Character | The argument is outside 0 to 0x10FFFF | 0 |
| 51 | `asInteger` | Character | Its code point | Never | 0 |
| 60 to 63 | `value` to `value:value:value:` | closure, 0 to 3 arguments | The block's answer | The closure takes another number of arguments | 0 |
| 64 | `valueWithArguments:` | closure, array | The block's answer | The argument is not an array of the right size | 0 |
| 65 | `numArgs` | closure | Its number of arguments | Never | 0 |
| 70 | `perform:withArguments:` | any, Symbol, array | The answer of that send | The arguments are not a Symbol and an array | 0 |
| 71 | `respondsTo:` | any, Symbol | Whether lookup finds a method | The argument is not a Symbol | 0 |
| 80 | `publishDeeplyImmutable` | a temporary | As §1.1.3 | As §1.1.3; the abort there is not a primitive failure | Objects frozen |
| 81 | `deeplyImmutableCopy` | any | As §1.1.3 | As §1.1.3 | Objects copied |
| 82 | `isDeeplyImmutable` | any | As §1.1.3 | Never | 0 |
| 83 | `enqueue:` | the class `Tessera`, a value | The effect's ordinal in the request, from 1 | The argument does not canonicalize as an instruction (R8) | Encoded bytes / 64, rounded up |
| 84 | `fail:` | the class `Tessera`, a value | Does not return (R5.3) | Never | 0 |
| 85 | `homeRoot` | the class `Tessera` | The home's root object | Never | 0 |

Where a store by primitive 34 or 35 reaches a frozen or deeply immutable receiver, the turn aborts with `Rejected(ImmutabilityViolation)`. That is not a primitive failure.

### R5.5 Work

- Every bytecode executed counts 1 toward the turn-work bound of the profile.
- A primitive adds the extra work in its row once its operands are of the classes the row names, whether it then succeeds or fails.
- Activation depth beyond 4,096, and work beyond the profile's bound, end the attempt with `LimitExceeded(turnWork)` (§1.3).
- Allocation by bytecodes 0x13 and 0x14 and by primitives 30, 31, 36, 43, and 81 counts toward the private-allocation bound of the profile, one object each, at the encoded size of the object as R3 would write it.
- **Transition charge.** An evaluation is charged, toward the transition bound of the profile (§1.3), the sum of five terms. The first is the length of `TCE(BIND)`. The second is the profile's dependency charge for each object in its dependency set. The third is the length of `TCE(OBJ)` for each published object that it stored into and for each object that it publishes, taken from the whole object as it stands when the evaluation ends. The fourth is the length of `TCE` of its `RES` or `REJ` record. The fifth is, for each effect, the lengths of `TCE(KEY)`, of `TCE(BIND)`, and of `TCE` of the effect's instruction, and the profile's effect charge. A turn that is recorded as rejected writes no object and has no effect, and is charged the first, second, and fourth terms.
- An evaluation whose charge passes the bound ends the attempt with `LimitExceeded(transitionBytes)`. The charge is final when the evaluation ends. A later store can make an object shorter, and a turn that is recorded as rejected is charged no object and no effect, whatever it froze or enqueued before it signalled the failure. An evaluation MAY be stopped earlier only once the terms that every outcome still open to it bears pass the bound: the first and the second, which a rejection bears as a commit does, and of which the second only grows. The objects that it has frozen and its effects are not among them, because the turn can still be rejected. An evaluation stopped on them can refuse a turn that the same evaluation, run to its end, records as rejected, and the two would then disagree on whether the key is decided. The vector `CHG-03` is the charge of a rejected transition.
- Objects that an evaluation allocates and does not publish are not charged. The key, the fixed parts of the receipt, and the framing of the entry are not charged either. The room between the transition bound and the entry bound is for them.

### R5.6 Queries

A read-only query may execute every bytecode and every primitive, with these exceptions. Primitives 80, 81, and 83 stop with `MutationRequiresRequest`. A store by bytecode 0x0B or 0x0C, or by primitive 34 or 35, into a published object stops in the same way. Stores into the query's own temporaries are permitted.

### R5.7 Outside the set

- A manifest is admitted by `CodeControl` only if every `CODE` record in it names instruction set 1, uses only the opcodes of R5.2 and the primitives of R5.4, addresses only literals, temporaries, and jump targets that exist, and leaves the stack balanced on every path. A manifest that fails this check MUST NOT be installed.
- If an evaluation nevertheless reaches an opcode or primitive outside the set, the attempt ends with `NotAdmitted(…, LimitExceeded(instructionSet))`, or `Unavailable(LimitExceeded(instructionSet))` for a query. Nothing is recorded and nothing takes effect.
- Clocks, randomness, files, sockets, foreign calls, processes, `become:`, definition of classes at run time, and access to activations as objects have no opcode and no primitive.

## R6. Keys, bindings, and queries

```text
KEY   = [10, timelineId, homeId, callerIdentity, sessionId, token]
BIND  = [11, receiver, operation, arguments, preconditions, declared]
QUERY = [12, receiver, operation, arguments, declared]
SKEY  = [13, timelineId, homeId, callerIdentity, H(TCE(QUERY))]
```

- `timelineId`, `homeId`, and `sessionId` are unsigned integers. `callerIdentity` and `token` are byte strings.
- `receiver` is a qualified reference. `arguments` is an array of values.
- `operation` is `[1, selector]`, a send of that selector to the receiver with the arguments, or `[2, block]`, an evaluation of that block with the arguments. The block is a value of kind 9. Its captured inputs fill its temporaries after its arguments.
- `preconditions` is an array of blocks of no arguments. Each is evaluated against the home's state before the operation and must answer `true`. Otherwise the request is recorded as `REJ` with reason 2 and the index of the first that did not.
- `declared` is the array of declared dependencies (§1.2, rule 2). Each entry is `[kind, reference]`. `kind` is 1 for a read and 2 for a test. `reference` is a qualified live reference, of value kind 7, or with kind 1 a version reference, of value kind 8. The entries are in ascending order of the canonical bytes of the reference, and no reference occurs twice. The array is present when it is empty. A binding or a query whose `declared` is not in that order, or names a reference twice, or gives another kind, is malformed. The vector `BIND-10` is such a binding.
- A reference among the arguments, or among the captured inputs of a block, is not thereby declared. Only `declared` says what the turn may depend on outside its home.
- **Matching.** A retry matches its key's recorded binding if and only if `TCE(BIND)` is the same bytes (§1.4). The binding digest is `H(TCE(BIND))`.
- **Query key.** The query key of a strict query (§2.3) is `H(TCE(SKEY))`. Deliveries of one query from one caller are coalesced under it. Editions 1 to 6 called it the staging key. Its type code and its form are unchanged, and its value changes with the encoding of the query.
- **Bound.** A request or a status lookup whose `TCE(BIND)` is longer than the profile's binding bound is malformed, as one whose `TCE(KEY)` is longer than the key bound is (§1.4).

## R7. Results, rejections, and receipts

```text
RES  = [20, 1, 1, value]
REJ  = [21, reason, detail]
RCPT = [22, KEY, H(TCE(BIND)), homeRevision, manifestIdentity, outcome, effects]
```

- **`RES`.** The second and third elements are the schema and its version: schema 1, version 1, is a value of R2 of kinds nil to 5, 7, and 8. Kind 7 is the live reference of §1.4 and kind 8 its version reference.
- **`REJ`.** The reasons are:

| Reason | Name | Detail |
|---|---|---|
| 1 | Application-signalled failure | A value (R5.3) |
| 2 | Failed declared precondition | The index of the precondition, from 0 |
| 3 | `CrossHomeTransaction` | The qualified reference of the mutable object reached |
| 4 | `ImmutabilityViolation` | The qualified reference of the object, or `null` for a temporary |
| 5 | `UnpublishedForkObject` | `[qualified reference, homeId]` |
| 6, 7, 8 | `MergeConflict`, `OverlappingMerge`, `ForkClosed` | `null` in this edition (R11) |
| 9 | `UndeclaredRead` | The qualified reference of the object that the turn depended on and the request did not declare, or declared for testing alone |
| 10 | `NotYetPublished` | `[qualified reference, homeId, position]`: nothing was published under the OID in the turn's timeline at home revision `position` of that home, and the OID was not spent there |
| 11 | `ObjectGone` | `[qualified reference, homeId, position]`: nothing was published under the OID in the turn's timeline at home revision `position` of that home, and the OID was spent there, so nothing ever will be |

- **`RCPT`.** `outcome` is the `RES` or `REJ` record. `effects` is an array of `[ordinal, effectId]` in order of ordinal, where an effect ID is a 16-byte string.

## R8. Compared records

These are the parts of durable records that a retry, a lookup, or the journal compares. What else an implementation stores with them is its own affair.

```text
CMP  = [30, KEY, BIND, outcome, homeRevision, manifestIdentity, effects]
OBS  = [31, kind, subject, homeRevision, answer]
OBX  = [32, KEY, BIND, H(TCE(RCPT)), transition, [ordinal, count, effectId], instruction]
JREG = [33, KEY, BIND, transition, H(TCE(RCPT)), effects]
```

- **`CMP`.** `effects` is an array of `[ordinal, effectId, H(TCE(instruction))]`.
- **`OBS`.** Kind 1 observes a key's durable status: `subject` is the `KEY`, and `answer` is 0 `Unrecorded`, 1 `Committed`, 2 `Rejected`, 3 `ClosedSession`, 4 `RetiredRequest`, 5 `SessionRetired` with no disposition, 6 `SessionRetired` with the disposition `NoAdmissions`, or 7 `SessionRetired` with the disposition `HadAdmissions`. `NoAdmissions` says that no key under the key's session was ever admitted at the home, and `HadAdmissions` that one was. Answer 5 says neither: the home holds no disposition for the session, or no longer holds one (§1.5 of the specification). Kind 2 is a strict read: `subject` is `H(TCE(QUERY))` and `answer` is its `RES`.
- **`transition`** is `[groupLogIdentity, term, index, homeId, homeRevision]`, with the group log identity as a byte string.
- **`OBX`.** One item per effect, self-contained (§1.5). `count` is the number of effects of the request.
- **`JREG`.** `effects` is an array of `[ordinal, effectId, instruction]`. A registration for a key already registered is accepted only if its bytes are the same.
- **Instruction.** An instruction is a value of kinds nil to 5 and 7.

## R9. Trust suite `TS-1`

### R9.1 Identifiers

| Use | Algorithm | Identifier |
|---|---|---|
| Suite | `TS-1` | Suite number 1 in every record of this section |
| Key agreement | X25519 with ML-KEM-768 | TLS group `X25519MLKEM768`, code point 0x11EC (RFC 10024) |
| Records and key schedule | AES-256-GCM, HKDF with SHA-384 | TLS cipher suite `TLS_AES_256_GCM_SHA384`, code point 0x1302 (RFC 9846) |
| Signatures of issuers and machines | ML-DSA-65 with Ed25519 | `id-MLDSA65-Ed25519-SHA512`, the Composite ML-DSA combination of those two in RFC 10073 |
| Signatures of the trust root | SLH-DSA-SHA2-192s | FIPS 205, pure signing |
| Digests | SHA-384 | `H` |
| Enrollment secret | HKDF with SHA-384 | RFC 5869, over HMAC with SHA-384 (R9.5) |
| Code of an enrollment or rotation request | HMAC with SHA-384 | FIPS 198-1, as RFC 2104 describes it. 48 bytes, not truncated (R9.5, R9.6) |

Public keys and signatures are byte strings in the serialization their standard gives.

Three uses of a hash are distinct (§6.5.3). `H` is SHA-384. The key schedule of TLS uses SHA-384, as the cipher suite specifies. The composite signature hashes the message it is given with SHA-512, inside the scheme. An implementation MUST NOT hash a record before it signs it (R9.2), and MUST NOT put one of these hashes in the place of another. Enrollment and key rotation use SHA-384 once more, inside HMAC and HKDF, on bytes that are not hashed first (R9.5, R9.6).

### R9.2 Signed objects

A signed object is the TCE array `[tbs, signature]` of two byte strings. `tbs` is the canonical encoding of the record. The signature is over exactly those bytes, with the context string of the record's kind passed as the context of the signature scheme:

| Record | Context string (ASCII) | Signer |
|---|---|---|
| `ISSUER` | `TESSERA-TS1:issuer` | Trust root |
| `MCRED` | `TESSERA-TS1:machine` | Issuer of the lineage |
| `FLOOR` | `TESSERA-TS1:floor` | Issuer of the lineage |
| `STMT` | `TESSERA-TS1:statement` | The machine credential it names |
| `CHPROOF` | `TESSERA-TS1:channel` | The machine credential of the side |
| `ENROLL` | `TESSERA-TS1:enroll` | The key pair whose public key the record names |
| `ROTATE` | `TESSERA-TS1:rotate` | The key pairs whose public keys the record names as `oldPublicKey` and `newPublicKey`, each with a signature of its own |

An `ENROLL` and a `ROTATE` are signed in the same way. Neither travels as a signed object of this form: its `tbs` and its signatures are elements of a request (R9.5, R9.6).

### R9.3 Credentials, floor, and statements

```text
ISSUER = [41, suite, deployment, lineage, publicKey]
MCRED  = [42, suite, deployment, lineage, credentialEpoch, machineId, roles, publicKey]
FLOOR  = [43, suite, deployment, lineage, sequence, floorEpoch, revoked, retiredSuites]
STMT   = [44, suite, deployment, lineage, type, signer, subject, fence, body]
```

- `deployment` and `machineId` are byte strings. `lineage`, `credentialEpoch`, `sequence`, and `floorEpoch` are unsigned integers.
- **Roles.** `roles` is an array of `[role, scope]`, sorted by its encoding: 1 replica, with the group as scope; 2 identity authority; 3 directory; 4 journal; 5 recipient; 6 code publisher; 7 caller, with the `callerIdentity` as scope. The scope of roles 2 to 6 is `null`. Role 8, enrollee, is not a role of any credential. It appears only in the context of an enrollment connection, with the scope `null`, and an `MCRED` that lists it is malformed (R9.5).
- **Credential identity.** The identity of a credential is `H(tbs)`.
- **`FLOOR`.** `sequence` increases with every floor the issuer signs, and a machine keeps the one with the highest. `revoked` is a sorted array of credential identities. `retiredSuites` is a sorted array of suite numbers. Floor statements are cumulative: a later statement lists every credential that an earlier one revokes at or above the later one's `floorEpoch`, and every suite that an earlier one retires. A statement with the same `floorEpoch` as the one a machine holds replaces it only if its `sequence` is higher (§6.5.3). `revoked` holds no more identities than the sizing part allows.
- **`STMT`.** `signer` is a credential identity. `subject` is `[timelineId, homeId, group]`, each an unsigned integer or `null`. `fence` is `[kind, value]`, the identifier that the receiving protocol orders or fences (§6.5.5): 1 `moveId`, 2 `sessionId` or the upper end of a range, 3 placement generation, 4 `stagingId`, 5 home revision, 6 credential epoch, 7 the serving epoch of the lineage.
- **Statement types of Phase 0, and their bodies:**

| Type | Statement | Signer's role | Body |
|---|---|---|---|
| 1 | Session issued | 2 | `[sessionId, callerIdentity]` |
| 2 | Session closed at the authority | 2 | `[sessionId]` |
| 3 | Range of sessions certified closed | 2 | `[lo, hi]` |
| 10 | Code manifest published | 6 | The code manifest identity |
| 11 | Checkpoint manifest | 1 | `H` of the manifest's bytes |
| 13 | Lease of mechanism 3 | 2 | `[holder, request, duration]`, below |
| 14 | Staged objects and facts | 1 | `[count, H(TCE(items))]`, below |

The other types are reserved for statements of later phases: 4 a lineage's fence and `S_fence`, 5 the `homeId`s issued up to a cut, 6 a range reservation, 7 a checkout record, 8 a decision of the directory, 9 evidence of a group's committed state, and 12 a capability of mechanism 1. Their bodies are fixed with those phases (R11).

**A lease of mechanism 3 (type 13).** This is the grant by which a voter may make durable writes in one group of its lineage (§6.4.3 of the specification). `subject` is `[null, null, group]`: the group in which the holder writes. `fence` is `[7, servingEpoch]`: the serving epoch of the lineage under which the lease holds. In `body`, `holder` is the holder's `machineId`, `request` is the 16-byte identifier that the holder gave its request at the first sending, and `duration` is the lease's duration in milliseconds, which the holder measures from that first sending on its own timer. The scope of a lease is the holder in the group that `subject` names, and a lease names one group. The vector `TS-STMT-04` gives one.

**Staged objects and facts (type 14).** This is what a supplier signs when its reply to a fetch is relayed and so cannot rest on a secure channel (§1.2, rule 4; §6.5.5). `subject` is `[timelineId, homeId, group]`: the timeline the statement speaks of, the home of the objects, and the supplier's group, which the signer's role names. `fence` is `[5, homeRevision]`: the revision of the supplier's applied committed prefix at which the statement is made. The body is `[count, H(TCE(items))]`. `items` is an array of `count` items in ascending order of OID, with no OID twice. The items travel with the reply, beside the statement, and the stager checks them against the digest before it uses any of them. A statement is therefore of one size whatever it covers, and one signature can cover a whole reply. Each item is one of:

| Item | Meaning |
|---|---|
| `[1, oid, publishedAt, H(TCE(OBJ))]` | The object was published in that timeline at home revision `publishedAt`, and its canonical encoding has this digest. Its immutable flag is part of that encoding. |
| `[2, oid, publishedAt]` | The object was published in that timeline at home revision `publishedAt`, and carries no immutable flag. |
| `[3, oid, publishedAt, size]` | The object was published at `publishedAt`, carries the immutable flag, and its canonical encoding is `size` bytes long. No bytes are sent for it. |

Through the digest of its items the statement binds the OID of each thing it covers, with the digest of its content or the fact claimed of it, to the lineage, the timeline, the home, and the position that the statement names. Every item carries the position of the object's publication, which is what rule 4 of §1.2 compares, for a fact as for an object. A statement that names only a supplier and a position is not a statement of this type. Items for a version reference and for a referent that can never be published are added by the editions that enable them. A statement that nothing is published under an OID, and the answer of a strict read on which `NotYetPublished` or `ObjectGone` rests, are received on a secure channel from the supplier itself and have no signed form in this edition: a relayed reply carries neither (§1.2, rule 5).

### R9.4 Secure channel

- **Transport.** TLS 1.3 (RFC 9846) offering and accepting only group 0x11EC and cipher suite 0x1302, with no early data, no pre-shared key, and no resumption. The key schedule, the record format, and rekeying by `KeyUpdate` are those of TLS 1.3. Certificates inside TLS carry no authority.
- **Carrier authentication.** A TLS 1.3 handshake without a pre-shared key requires the server to send a certificate and a `CertificateVerify`. The carrier fixes that part as follows. The responder offers and the initiator accepts only signature scheme `ed25519` (0x0807). The responder's certificate is a self-signed X.509 certificate over an Ed25519 key that the responder generates for the carrier. That key MUST NOT be a key of any Tessera credential. The initiator completes the handshake's own checks of `CertificateVerify` and `Finished`. It MUST NOT validate the certificate against a trust store or a name, and MUST NOT take anything in it as evidence of identity. The responder requests no client certificate. This signature is classical, and it is there only to complete the carrier handshake. It grants no Tessera authority. Authority comes from the opening messages alone: each proof is bound to the exporter of this connection, so a party that completes the carrier handshake and cannot produce the composite proof is refused before any Tessera message is accepted. The composite signature is used above TLS and not as a TLS signature scheme.
- **Context.**

```text
CHCTX   = [45, suite, profile, deployment, lineage, [initiatorId, [role, scope]], [responderId, [role, scope]]]
CHPROOF = [46, side, binding, ownCredential, peerCredential]
```

- `profile` is the profile version in force, as ASCII bytes. The initiator is the TLS client. The vector `TS-CHCTX-01` is computed for `P0-default-24`, the profile this edition is published with, so it is also the context of a live channel under that profile between the two machines it names. Under any other profile version the vector does not apply, and the specification requires an edition that names that version (Appendix A.1).
- **Binding.** The binding is the TLS exporter of 48 bytes with label `EXPORTER-TESSERA-TS1-channel` and context `H(TCE(CHCTX))`.
- **Opening message.** The first bytes each side sends on the connection, initiator first, are the TCE array `[signedMCRED, signedISSUER, chctx, signedCHPROOF, signedFLOOR]`, preceded by its length as a four-byte big-endian integer. `signedFLOOR` is the floor statement of highest sequence that the sender holds. `chctx` is the byte string `TCE(CHCTX)`, and both sides MUST send the same bytes. The responder MUST find itself named in it, in a role it holds.
- **Opening bound.** The length that precedes an opening message counts the bytes of the TCE array and not its own four. A side MUST NOT send an opening message longer than the profile's opening bound, which is 131,072 bytes (128 KiB) under `P0-default-24`. A side that reads a length above the bound closes the connection and reads nothing further from it. A length at the bound is read. The vectors `TS-OPENLEN-01` and `TS-OPENLEN-02` give the four bytes at the bound and one byte over it. How many connections a side accepts before both proofs, and how long it waits for them, are rules of the specification (§6.5.4) and fix no bytes.
- **Proof.** `side` is 0 for the initiator and 1 for the responder. `ownCredential` is the identity of the side's own credential. `peerCredential` is the identity of the initiator's credential in the responder's proof, and `null` in the initiator's: the initiator sends its opening first, before it has seen the responder's credential, which changes with every renewal. The binding covers the key agreement, both machine identities, and both roles, so the initiator's proof serves no other connection and no other peer, and the initiator judges the responder's credential itself before it accepts anything. Each side checks that the peer's proof names the peer's credential as `ownCredential`, and the initiator checks that the responder's names its own as `peerCredential`. The responder checks that the initiator's carries `null` there, and refuses one that names a credential. The vectors `TS-CHPROOF-01` and `TS-CHPROOF-02` are the two proofs of one channel. The role a side claims in `CHCTX` MUST be among the roles of its credential. The one exception is an enrollment (R9.5): the initiator claims role 8 and presents no credential, and the responder's proof carries `null` as `peerCredential`.
- **Order of checks.** A side that receives a floor statement of higher sequence than the one it holds verifies it and installs it whole before it judges the peer's credential. A side accepts no other message until it has verified the peer's opening message against the trust root and the floor it then holds. That is the point from which Tessera traffic is accepted, and there is no earlier one.
- **An open channel and a new floor.** `KeyUpdate` changes traffic keys and verifies nothing. When a side installs a floor statement, from any source, it checks both credentials of every channel it has open: the peer's, and its own that opened the channel. It closes at once each channel of which the floor refuses either, and accepts nothing received on that channel afterwards (§6.5.4).

### R9.5 Enrollment

A machine that holds no credential which its floor accepts obtains one by enrollment, and a machine may ask at other times (§6.5.3). It opens the carrier of R9.4 to a machine that acts as the identity authority of its lineage. The two exchange one request and one answer, in place of the opening messages of R9.4. The connection carries nothing else, and it is not a secure channel.

```text
ENROLL = [47, suite, deployment, lineage, machineId, provisioning, publicKey, binding]
ESEC   = [48, suite, deployment, lineage, machineId, provisioning]
```

- `provisioning` is the provisioning number of the machine's enrollment record, an unsigned integer of at least 1. `publicKey` is the public key of a key pair that the machine generated itself and holds. At the first enrollment of the record, which holds no certified key until then, it is a new one, which the issuer has certified for no machine. After that it is the record's certified key: the key of that first enrollment, or the `newPublicKey` of the machine's last key rotation (R9.6, and check 6 below). `binding` is the binding of the connection, below.
- **Enrollment secret.** The secret of a machine is `HKDF-Expand(PRK, TCE(ESEC), 48)`, with `PRK = HKDF-Extract(salt, master)`. HKDF is that of RFC 5869, over HMAC with SHA-384. `salt` is the 25 ASCII bytes `TESSERA-TS1:enroll-secret`. `master` is the enrollment master secret of the lineage's issuer: 48 bytes from a cryptographic random source. The secret is 48 bytes. Changing any element of `ESEC` gives an unrelated secret, so a machine that is provisioned again, or given a new secret, under a higher number, has a new one (§6.5.3). The vectors `TS-ESEC-01` and `TS-ESEC-02` give two secrets of one machine under a test master.
- **Context and binding.** The context of an enrollment connection is a `CHCTX` (R9.4) that names the initiator as `[machineId, [8, null]]` and the responder in role 2. The binding is the exporter of R9.4, with the same label, over that context. The vector `TS-CHCTX-02` is such a context. Because the role differs, the binding of an enrollment connection is never the binding of a secure channel.
- **Request.** The first bytes that the initiator sends are the TCE array `[chctx, tbs, signature, mac]`, preceded by its length as a four-byte big-endian integer. `chctx` is the byte string `TCE(CHCTX)`. `tbs` is the byte string `TCE(ENROLL)`. `signature` is over `tbs`, with the context string `TESSERA-TS1:enroll`, by the private key of `publicKey`. `mac` is HMAC with SHA-384 of `tbs` under the enrollment secret: 48 bytes, not truncated. The vector `TS-ENROLL-01` gives a `tbs` and its `mac`.
- **Telling the openings apart.** An opening message of R9.4 is an array of five elements, and an enrollment request and a rotation request (R9.6) are arrays of four. A responder that reads an array of another length closes the connection. Of an array of four it reads the type code of `tbs`: 47 is an enrollment and 49 a rotation, and on any other it closes the connection. So does a machine that reads either request and does not act as an identity authority.
- **Checks of the issuer's machine, in this order.**
  1. `chctx` names the suite and the profile in force, the deployment and lineage of the issuer, the responder itself in role 2, and the initiator in role 8.
  2. The suite, deployment, lineage, and `machineId` of `ENROLL` are those of `chctx`, and `binding` is the exporter of this connection.
  3. The enrollment record of `machineId` exists, is enabled, and holds `provisioning`.
  4. `mac` is the code of `tbs` under the secret that the record gives. The comparison takes the same time whatever the bytes.
  5. `signature` verifies under `publicKey`.
  6. If the enrollment record holds a certified key, `publicKey` is that key. Otherwise `publicKey` is a key that the issuer has certified for no machine, this one or another. The record holds none only from the machine's provisioning to its first enrollment, so only that enrollment names a key that the record has not held, and never one that the issuer has certified before. A key that a key rotation has replaced, and the key of an earlier provisioning, are not the record's certified key, and are refused like any other (R9.6).
  7. Either no credential of `machineId` stands at the issuer's floor, or one that stands is over `publicKey`. That floor does not revoke the credential that would be issued.

  The issuer's machine verifies no signature and makes none for a request that fails checks 1 to 4. On any failure it closes the connection and sends nothing.
- **Answer.** The issuer's machine sends the TCE array `[signedMCRED, signedISSUER, chctx, signedCHPROOF, signedFLOOR, issued]`, preceded by its length. The first five elements are its opening message of R9.4: its own credential, which holds role 2, the issuer's credential, the same `chctx`, its proof, and the floor statement of highest sequence that the issuer has signed. In the proof, `side` is 1 and `peerCredential` is `null`. `issued` is a signed `MCRED` for `machineId` and `publicKey`, at the issuer's current credential epoch, with the roles of the enrollment record. The vectors `TS-CHPROOF-03` and `TS-MCRED-05` are such a proof and such a credential.
- **One credential for one request.** The record that `issued` signs is determined by the suite, the deployment, the lineage, the epoch, `machineId`, the roles, and `publicKey`. A request that is repeated at the same epoch, because its answer was lost, is therefore answered with a credential of the same identity.
- **Checks of the enrollee, in this order.**
  1. `chctx` is the bytes that it sent.
  2. `signedISSUER` verifies under the trust root that the machine was provisioned with, and names its deployment and lineage.
  3. `signedFLOOR` verifies under the issuer's key, and is a floor of that deployment and lineage. If the machine holds no floor statement, or one of lower sequence, it installs this one whole, as at an opening (R9.4).
  4. `signedMCRED` verifies under the issuer's key, names the responder of `chctx`, holds role 2, and stands at the floor that the machine then holds.
  5. `signedCHPROOF` verifies under that credential: `side` is 1, the binding is that of this connection, `ownCredential` is the identity of that credential, and `peerCredential` is `null`.
  6. `issued` verifies under the issuer's key, names the machine's deployment, lineage, and identity and the `publicKey` of its request, and stands at that floor.

  The machine then installs `issued`. On any failure it installs no credential.
- **Bounds.** The request and the answer are each held to the opening bound of R9.4, and a greater length is not read. The connection is pending for as long as it lasts, and is closed at the opening deadline (§6.5.4).
- **Nothing else.** After the answer each side closes the connection. A side that reads anything further on it closes it. No message of the protocol is accepted on an enrollment connection, before the answer or after it.

### R9.6 Key rotation

A machine changes its key by key rotation (§6.5.3). It opens the carrier of R9.4 to a machine that acts as the identity authority of its lineage, as for an enrollment, and the two exchange one rotation request and one answer in place of the opening messages of R9.4. In every other respect the connection is an enrollment connection (R9.5): its context, its binding, its bounds, and that it carries nothing else. It needs no credential that stands.

```text
ROTATE = [49, suite, deployment, lineage, machineId, provisioning, oldPublicKey, newPublicKey, order, binding]
```

- `provisioning` is the provisioning number of the machine's enrollment record. `oldPublicKey` is the record's certified key, as the machine knows it. `newPublicKey` is the public key of a new key pair that the machine generated itself and stored durably, with `order`, in one step before it first asks. A machine that stops between its request and the answer can then ask again. `order` is the 16-byte identifier of the rotation order that names the machine, as the issuer gave it (§6.5.3). `binding` is the exporter of the connection, over a context of R9.5.
- **Request.** The TCE array `[chctx, tbs, signatures, mac]`, preceded by its length, as an enrollment request is. `chctx` is as in R9.5. `tbs` is the byte string `TCE(ROTATE)`. `signatures` is the TCE array `[oldSignature, newSignature]`. Each is over `tbs`, with the context string `TESSERA-TS1:rotate`, the first by the private key of `oldPublicKey` and the second by that of `newPublicKey`. `mac` is HMAC with SHA-384 of `tbs` under the machine's enrollment secret (R9.5): 48 bytes, not truncated. The vector `TS-ROTATE-01` gives a `tbs` and its `mac`.
- **Asking again.** A machine asks with one new key pair until it has an answer, and never with two. A request whose answer was lost is sent again, with the same `oldPublicKey`, `newPublicKey`, and `order`, on a new connection and with that connection's binding.
- **Checks of the issuer's machine, in this order.**
  1. `chctx` meets check 1 of R9.5.
  2. The suite, deployment, lineage, and `machineId` of `ROTATE` are those of `chctx`, and `binding` is the exporter of this connection.
  3. The enrollment record of `machineId` exists, is enabled, and holds `provisioning`.
  4. `mac` is the code of `tbs` under the secret that the record gives. The comparison takes the same time whatever the bytes.
  5. `oldSignature` verifies under `oldPublicKey`, and `newSignature` under `newPublicKey`.

  The issuer's machine verifies no signature and makes none for a request that fails checks 1 to 4. On any failure it closes the connection and sends nothing.
- **Judging it.** The issuer's machine judges a request that passes every check by the enrollment record. The first of these that holds decides:
  1. **Already rotated.** A committed key rotation of `machineId` on `order` replaced `oldPublicKey` with `newPublicKey`, and the record still holds `newPublicKey`. No transition of rotation is committed, and the answer is over `newPublicKey`.
  2. **To rotate.** `oldPublicKey` is the record's certified key, `order` identifies a rotation order that names `machineId` and that no key rotation has used, `newPublicKey` differs from `oldPublicKey`, and the issuer has issued no credential over `newPublicKey`, to this machine or to any other. The issuer commits the transition below, and the answer is over `newPublicKey`.
  3. **Not rotated.** `oldPublicKey` is the record's certified key. No transition of rotation is committed, and the answer is over `oldPublicKey`, as at an enrollment over it.
  4. **Refused.** Otherwise. The issuer's machine closes the connection, sends nothing, and sets the contested mark, as a refusal under check 6 of R9.5 does (§6.5.3).
- **The transition.** The issuer commits one transition (§6.5.3). It revokes every credential of `machineId` that stands at its floor. It records `newPublicKey` as the record's certified key, and `oldPublicKey` as a key that is never certified again. It records the order as used by this rotation, with both keys. It signs the floor statement of the next sequence: the floor that it held, with the revoked credentials added to `revoked`, or the floor of a forced rise where the additions would pass the bound on revocations (§6.5.3). Nothing of it is given out before it is durable.
- **Answer.** The TCE array of the answer of R9.5, `[signedMCRED, signedISSUER, chctx, signedCHPROOF, signedFLOOR, issued]`. `issued` is a signed `MCRED` for `machineId`, over the key that judging gave, at the issuer's current credential epoch, with the roles of the enrollment record. Where a credential over that key at that epoch has been issued, it is that one. Otherwise the issuer issues it as at an enrollment over that key, and records the issue before it answers (§6.4.1 and §6.5.3 of the specification), so a request repeated after the floor has passed the epoch of the rotation's credential is answered with one that stands. `signedFLOOR` is the floor statement of highest sequence that the issuer has signed, which after a transition is the one that it signed in it. The vectors `TS-MCRED-06` and `TS-FLOOR-02` are such a credential and such a floor, for a request that is granted. A request that is repeated at the same epoch is answered with a credential of the same identity, as in R9.5.
- **Checks of the machine.** Checks 1 to 5 of the enrollee in R9.5, and then:
  6. `issued` verifies under the issuer's key, names the machine's deployment, lineage, and identity, is over `oldPublicKey` or `newPublicKey`, and stands at the floor that the machine then holds.

  The machine then installs `issued`. Over `newPublicKey`, the record holds the new key, and the machine destroys the old key pair. Over `oldPublicKey`, the key has not changed, and the machine may destroy the new key pair. On any failure it installs no credential, keeps both key pairs, and treats the answer as lost.
- **What a lost answer tells.** Nothing. The machine asks again (above), and the answer says which key the record holds, whatever became of the first request. It draws no conclusion from a refusal of its old credential. A floor refuses a credential that a rotation revoked and one below its epoch alike, and once it has passed that epoch its list no longer tells them apart.
- **Bounds.** The request and the answer are each held to the opening bound of R9.4, and the connection is pending for as long as it lasts, as an enrollment connection is.

## R10. Test vectors

The vectors below are the output of `tessera_a1_edition18_reference.py md`. The same vectors are in `TESSERA-A1-edition-18-vectors.json`. In each, `hex` is the canonical encoding and `sha384` is `H` of it.

- `TCE-BAD` vectors are inputs that a decoder MUST reject.
- `TCE-15` and `TCE-BAD-11` are a bignum at the bound of R1 and one byte over it. `TCE-16` and `TCE-BAD-12` are nesting at the bound and one level past it. They are too long to print: their bytes are `unit` repeated `count` times and then `last`, `length` bytes in all. `TCE-16` gives the `sha384` of those bytes.
- `EXE` vectors run a method of the `CODE` vector named by `code` on a receiver whose fields are given, and state the answer or rejection, the fields afterwards, and the work counted under R5.5.
- Public keys in the `TS` vectors are 32 placeholder bytes. Real keys are longer and are encoded in the same way.
- `TS-STMT-03` also gives `items`: the canonical encoding of the items that its body counts and digests (R9.3).
- `CHG` vectors state the transition charge of R5.5 for a small transition built from other vectors. `parts` gives the lengths that were summed, and the dependency charge and effect charge are those of `P0-default-24`, unchanged since `P0-default-10`. `CHG-01` and `CHG-02` are those of edition 7. `CHG-03`, new with edition 16, is a transition recorded as rejected: its binding, its dependency, and its reason, and nothing else.
- `BIND-10` is a binding that a home MUST refuse as malformed. Its `hex` is well-formed `TCE-1`, and its `must` says why it is refused.
- `TS-OPENLEN` vectors give the length that precedes an opening message (R9.4). `prefix` is its four bytes, `length` the number they state, and `must` what a side does on reading them: `read` the message, or `close` the connection. They have no `hex` and no `sha384`, because they encode no TCE value.
- `TS-ESEC` vectors give the derivation of an enrollment secret (R9.5). `hex` is `TCE(ESEC)`, which is the `info` of the HKDF. `salt` is its salt, as ASCII. `master` is a test master secret, which no deployment may use. `secret` is the enrollment secret that results.
- `TS-ENROLL-01` also gives `mac`: the code of its `hex` under the `secret` of `TS-ESEC-01`. Its `binding` is an example exporter value, 30..5f, which `TS-CHPROOF-03` carries too.
- `TS-ROTATE-01` also gives `mac`: the code of its `hex` under the same `secret`. Its `oldPublicKey` is the key of `TS-MCRED-05`, and its `binding` is an example exporter value, 60..8f, of a rotation connection whose context is `TS-CHCTX-02`. `TS-MCRED-06` and `TS-FLOOR-02` are the `issued` and the `signedFLOOR` of the answer to it, when it is granted: the credential over the new key, and the floor statement of the sequence after that of `TS-FLOOR-01`, which adds `TS-MCRED-05` to its revocations.

**TCE-01** — integer 0

```text
00
sha384: bec021b4f368e3069134e012c2b4307083d3a9bdd206e24e5f0d86e13d6636655933ec2b413465966817a9c208a11717
```

**TCE-02** — integer 23

```text
17
sha384: e9d93fbaf0a1b2a426fa5deb8ddfda2a79ea8bc59de5617c12614727fe75973a18ff5bcfa20c4b001af77d64771c31ba
```

**TCE-03** — integer 24

```text
1818
sha384: 36e5d1f4342895f57a3baa9af5369a58bc69f682597f7161b09e09ccb435c448f087e33211c0a206c60f459052ad2399
```

**TCE-04** — integer -1

```text
20
sha384: 588016eb10045dd85834d67d187d6b97858f38c58c690320c4a64e0c2f92eebd9f1bd74de256e8268815905159449566
```

**TCE-05** — largest head integer

```text
1bffffffffffffffff
sha384: 9fc3e9ec47a5e34c1f8b74e0321384d27f2b0ea95893505b447f01d0f4792b9162593208b79c86bb40edf44bd4ff451c
```

**TCE-06** — smallest positive bignum

```text
c249010000000000000000
sha384: 97cda515521f9bde942b97883eb88867bd6fa1812b7954306ab164febfbde238bae334542dace87f2af483b55ac0eeb6
```

**TCE-07** — most negative head integer

```text
3bffffffffffffffff
sha384: 817876637a42f4ef718a946b2abfc566a94baf9fb7cd039ee2d21ee24078f1f290097550828bfc3af6d1fc60b11c062b
```

**TCE-08** — first negative bignum

```text
c349010000000000000000
sha384: 727cd4d6dc675ca6b3a677f0aa6ed6531f71a664e750dcccd41cf881e42bb3b95965a21a78ac4b28609a22a49aa97f2c
```

**TCE-09** — nil

```text
f6
sha384: 30ca31901978f4e90ec93f0dbfd04c087e8ff367ae0ca991df9631290133f9ca633efbf5fbb667bdc9c3888165a7a6b4
```

**TCE-10** — false

```text
f4
sha384: 98e2f9f75893f2238afd48c7a087ba9ec70ea6a6308853066b970fbdd8c665619180bec81ec8484b22bac423e85e8e60
```

**TCE-11** — true

```text
f5
sha384: d4446f8e23ca22e0a59747452d32a1bee70081405c25b16be1208804233712048227001f37b675e55f76c3680a27ec96
```

**TCE-12** — empty byte string

```text
40
sha384: 0d7bd85ff682db03ea1a3d64ace8a89d5cc253a350ed7ab0de6b3db08d20e8d675c21e9ee402a3e224bfee2f4303cb0d
```

**TCE-13** — nested array

```text
8201820203
sha384: 28e161672ce8ab8e6bde0aef86dcc41c39ea27c131a0e4e05e2a8e2a0ea475cb373047f4c832f694bd42398f6c41677b
```

**TCE-14** — map, keys given out of order

```text
a201020304
sha384: 27d51883651b4f9305a56a4f9b173b510a9eed73de082fd9c562263d87005fe03f410d7fccc4aa5e9752ed749c1fae97
```

**TCE-15** — largest bignum: 2^4096 - 1, 512 bytes

```text
c2590200ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff
ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff
ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff
ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff
ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff
ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff
ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff
ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff
ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff
ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff
ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff
sha384: 52557564affdfaee934e839e02b6647016174c892e6037f9f84f5b07ee8bb2f0a50e2ee50977322cc7daa55d22db953b
```

**TCE-16** — arrays nested 4,096 deep, the deepest that a decoder accepts

```text
unit: 81
count: 4095
last: 80
length: 4096
sha384: 28c1d88dd90124436523d1b9ce6210b7be68e3af5eb28930594b76896b25079cce45f6d2549c23ade37c772251773a7e
```

**TCE-BAD-01** — integer 23 in a one-byte head

```text
1817
must: reject
```

**TCE-BAD-02** — map keys out of order

```text
a203040102
must: reject
```

**TCE-BAD-03** — text string

```text
6161
must: reject
```

**TCE-BAD-04** — float

```text
f93c00
must: reject
```

**TCE-BAD-05** — indefinite-length array

```text
9f01ff
must: reject
```

**TCE-BAD-06** — bignum that fits a head

```text
c24101
must: reject
```

**TCE-BAD-07** — bignum with a leading zero

```text
c2420001
must: reject
```

**TCE-BAD-08** — repeated map key

```text
a201020103
must: reject
```

**TCE-BAD-09** — tag other than 2 or 3

```text
c101
must: reject
```

**TCE-BAD-10** — trailing bytes

```text
0000
must: reject
```

**TCE-BAD-11** — bignum of 513 bytes: 2^4096, one past the largest integer

```text
c25902010100000000000000000000000000000000000000000000000000000000000000000000000000000000000000
000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000
00000000000000000000000000000000000000000000000000000000000000000000000000
must: reject
```

**TCE-BAD-12** — arrays nested 4,097 deep, one past the bound

```text
unit: 81
count: 4096
last: 80
length: 4097
must: reject
```

**VAL-01** — Character A

```text
82011841
sha384: cafe84005d0748f52a462c23b5a0a5bad1eba04ee73f32d0ea45dc3b7209394dbc127d67b8010df0401405cf6cadefc3
```

**VAL-02** — String

```text
8202426869
sha384: 531659db088d6866d65067debadea152f87375ad9a4abafeb68061f5d44e000a4591ac4762ce76c18de184ae6728eaed
```

**VAL-03** — Symbol

```text
820345636f756e74
sha384: 24ce8f0d6b6f4338af238595b29788cc6106953a10b58cafd42902da7cbfa73d166a09fd28e550aba165c72874f61bc8
```

**VAL-04** — ByteArray

```text
82044200ff
sha384: 13057c78b24d977526a4e4f4ea5d3fac9e22073817572735857ff65d838c80db582bf99584de0c515f04fc30abab7a3b
```

**VAL-05** — Tuple

```text
8205830182034161f6
sha384: b493e828b046a36845f2e1c8b97f4f25394b1f001e90cc68c63d48c4f28c82d037fbf731d0e5b51dfbbb6d46b244c319
```

**VAL-06** — stored reference

```text
820650000a0000000000000000000000000001
sha384: 651bcc7a88ff13d0b9d2d86816d8754f3ae175e954b3186d9d03a4790e46c9da97d6d5200e596aa15bec682c6491f366
```

**VAL-07** — qualified reference

```text
83070150000a0000000000000000000000000001
sha384: 37ef8199d1ab870a0cf5ac448cdda0e95b1d1090f97853d1c267206e25ae07f1ecb77f968d5f3635cfb1f27bc9ba3873
```

**VAL-08** — version reference

```text
84080150000a0000000000000000000000000001182a
sha384: a2638deee185430e864f3555d39369cb7c70da0ab9a67052e80a125128ae778bb9b554248e255471efeaea81273b90d2
```

**OBJ-01** — mutable object, two named fields, one a stored reference

```text
880150000a00000000000000000000000000015000000000000000000000000000000c01010000a2010102820650000a
0000000000000000000000000002f6
sha384: 485c0727f20a2e91d216d7492bc2c666d191974ed2e36f8c2d0ba134aaa484d8e37453c7427aadf7efa97a4d719d97ad
checksum: 485c0727f20a2e91d216d7492bc2c666
```

**OBJ-02** — deeply immutable byte object

```text
880150000a00000000000000000000000000025000000000000000000000000000000c02010102a043455552
sha384: cbe567c4a79aa027b42f40d0a1cbd16376ccf494f8725497f20853477b6f12ae6c07cc24285ae9f1b5c238f1d86b37fb
checksum: cbe567c4a79aa027b42f40d0a1cbd163
```

**OBJ-03** — indexable object with three slots

```text
88015000000000000000000000000000000a035000000000000000000000000000000c03010001a08301f682034178
sha384: d7520d018da26d68b2c89e80988af5c68cfa0f8243bb0883e399357e9ba4e54f85baf3ab643ca1c89ede372796071c32
checksum: d7520d018da26d68b2c89e80988af5c6
```

**CODE-01** — method reserveOneOrFail

```text
89020100000000820350726573657276654f6e654f724661696c858203413e8203475465737365726182034a6f75744f
6653746f636b8203456661696c3a8203412d58240a000105002000000131000b12000106000220000301280a00010501
200004010b000128
sha384: 9d020ca8293e50975cfba6ff14db48a54f5d9c688bf8ae3625e08f8a8444cb1f070614ffc1bfee9ad392355b1ca12b29
identity: 9d020ca8293e50975cfba6ff14db48a54f5d9c688bf8ae3625e08f8a8444cb1f070614ffc1bfee9ad392355b1ca12b29
listing:
    0 pushField 1
    3 pushInt8 0
    5 send 0 1
    9 jumpIfTrue 11
   12 pushGlobal 1
   15 pushLiteral 2
   18 send 3 1
   22 returnTop
   23 pushField 1
   26 pushInt8 1
   28 send 4 1
   32 storeField 1
   35 returnTop
```

**CODE-02** — method sumTo: with a backward jump

```text
8902010001030082034673756d546f3a828203423c3d8203412b582d0500090105010902070207002000000132001707
0107022000010109010702050120000101090230ffde070128
sha384: e33171bdfe3caa925b61a3a3f35998a4aee69c6295fd8ead126513e44c419dc1678ad4633d439ac5f314f9b1b9ef716e
identity: e33171bdfe3caa925b61a3a3f35998a4aee69c6295fd8ead126513e44c419dc1678ad4633d439ac5f314f9b1b9ef716e
```

**CODE-03** — block [:x | x + n]

```text
89020101010100f6818203412b4a07000d01002000000129
sha384: c5b07298fde4e50ac2983ce11fde380941926f94e1d393c05a00bfb2d4fb8b46c59292275c3edb5aeb86dbcbe7a2fba6
identity: c5b07298fde4e50ac2983ce11fde380941926f94e1d393c05a00bfb2d4fb8b46c59292275c3edb5aeb86dbcbe7a2fba6
```

**CODE-04** — method addWith: that creates and calls the block

```text
89020100010100820348616464576974683a8283095830c5b07298fde4e50ac2983ce11fde380941926f94e1d393c05a
00bfb2d4fb8b46c59292275c3edb5aeb86dbcbe7a2fba68082034676616c75653a4a14000005052000010128
sha384: 32f01de4f9d41e9c931e0cafe62ea29bb0ca5b402ab5e6535f4e400d1faaeb6b1ab576ba61058b3dbad439d9f30338c5
identity: 32f01de4f9d41e9c931e0cafe62ea29bb0ca5b402ab5e6535f4e400d1faaeb6b1ab576ba61058b3dbad439d9f30338c5
```

**CODE-05** — method with a bignum literal

```text
8902010000000082034362696782c2490100000000000000008203412a4b0600000600002000010128
sha384: e6b8cc16b241f16a94f1f2d551c2c54e48cbca99c542f577b771e52c408c9a4460c70d22f1d123b981bad4dc0884ec77
identity: e6b8cc16b241f16a94f1f2d551c2c54e48cbca99c542f577b771e52c408c9a4460c70d22f1d123b981bad4dc0884ec77
```

**CLASS-01** — class Stock: two fields, one method

```text
88044553746f636bf60100820102818250726573657276654f6e654f724661696c58309d020ca8293e50975cfba6ff14
db48a54f5d9c688bf8ae3625e08f8a8444cb1f070614ffc1bfee9ad392355b1ca12b2980
sha384: d2af4ade429d7e8febb96b04644896371433797a75f7b43ae2971e6701f5c53df21dd91528f5c318ee5317e1c6eff989
```

**MAN-01** — manifest of the five code records above

```text
820385825000000000000000000000000000000c10509d020ca8293e50975cfba6ff14db48a582500000000000000000
0000000000000c1150e33171bdfe3caa925b61a3a3f35998a4825000000000000000000000000000000c1250c5b07298
fde4e50ac2983ce11fde3809825000000000000000000000000000000c135032f01de4f9d41e9c931e0cafe62ea29b82
5000000000000000000000000000000c1450e6b8cc16b241f16a94f1f2d551c2c54e
sha384: eb4dbc67be5403cc6e145503eeab6a5229bd65c8408112567865608dda52febc495ea9d3b7abdce6fe996c0e262fa155
identity: eb4dbc67be5403cc6e145503eeab6a5229bd65c8408112567865608dda52febc495ea9d3b7abdce6fe996c0e262fa155
```

**EXE-01** — reserveOneOrFail with count = 1

```text
code: 9d020ca8293e50975cfba6ff14db48a54f5d9c688bf8ae3625e08f8a8444cb1f070614ffc1bfee9ad392355b1ca12b29
fields_before: {1: 1}
args: []
result: 0
fields_after: {1: 0}
work: 9
```

**EXE-02** — reserveOneOrFail with count = 0

```text
code: 9d020ca8293e50975cfba6ff14db48a54f5d9c688bf8ae3625e08f8a8444cb1f070614ffc1bfee9ad392355b1ca12b29
fields_before: {1: 0}
args: []
rejected: ApplicationFailure
detail: outOfStock
fields_after: {1: 0}
work: 7
```

**EXE-03** — sumTo: 10

```text
code: e33171bdfe3caa925b61a3a3f35998a4aee69c6295fd8ead126513e44c419dc1678ad4633d439ac5f314f9b1b9ef716e
fields_before: {}
args: [10]
result: 55
fields_after: {}
work: 140
```

**EXE-04** — addWith: 37

```text
code: 32f01de4f9d41e9c931e0cafe62ea29bb0ca5b402ab5e6535f4e400d1faaeb6b1ab576ba61058b3dbad439d9f30338c5
fields_before: {}
args: [37]
result: 42
fields_after: {}
work: 8
```

**EXE-05** — 2^64 * 2^64

```text
code: e6b8cc16b241f16a94f1f2d551c2c54e48cbca99c542f577b771e52c408c9a4460c70d22f1d123b981bad4dc0884ec77
fields_before: {}
args: []
result: 340282366920938463463374607431768211456
fields_after: {}
work: 7
```

**KEY-01** — request key

```text
860a01074863616c6c65722d411903e9420001
sha384: 8e09b0921214a517bbec4a303ad211890d0effa254ca22b62a2886ce770d047fb2c08962ab736b8028ee3dcb5bfbba27
```

**BIND-01** — binding: a block with one captured input

```text
860b83070150000a000000000000000000000000000182028309583054e9b7b67a7ec8f90e4300abe419cae24baba393
6fbf6d92074e39c9230d69fb95d6f3e64fdacd4f569a90fa6e5dade48183070150000a00000000000000000000000000
01808080
sha384: bb5807eab3d7cc4bec8dece3fea751526a5011dbe619498d576af74743da89995da21ce8bdcbd8cb029d2f26adb652c3
```

**BIND-02** — the same binding built again: equal to BIND-01

```text
860b83070150000a000000000000000000000000000182028309583054e9b7b67a7ec8f90e4300abe419cae24baba393
6fbf6d92074e39c9230d69fb95d6f3e64fdacd4f569a90fa6e5dade48183070150000a00000000000000000000000000
01808080
sha384: bb5807eab3d7cc4bec8dece3fea751526a5011dbe619498d576af74743da89995da21ce8bdcbd8cb029d2f26adb652c3
equals_BIND-01: True
```

**BIND-03** — captured input differs

```text
860b83070150000a000000000000000000000000000182028309583054e9b7b67a7ec8f90e4300abe419cae24baba393
6fbf6d92074e39c9230d69fb95d6f3e64fdacd4f569a90fa6e5dade48183070150000a00000000000000000000000000
02808080
sha384: a176ef964ae93ece16418e1d6ff16a714a66359701c910c514cb2ad4c42d88246679d012fe0e30f0cb91051c3b2fa5d8
equals_BIND-01: False
```

**BIND-04** — code identity of the block differs

```text
860b83070150000a00000000000000000000000000018202830958302bb931842017e16aa587ecd01d6d3d416586bde9
151befe91c14930610b2861e20b8cefcaf2647a14d9cc63d0afcc81f8183070150000a00000000000000000000000000
01808080
sha384: b7e7fcf7a517a900e699b6f11df8b97119d993e056b09f2e04a908273c123daef9bbe69b3a8d9713fd5ae85e64b14c1d
equals_BIND-01: False
```

**BIND-05** — timeline of the receiver differs

```text
860b83070250000a000000000000000000000000000182028309583054e9b7b67a7ec8f90e4300abe419cae24baba393
6fbf6d92074e39c9230d69fb95d6f3e64fdacd4f569a90fa6e5dade48183070150000a00000000000000000000000000
01808080
sha384: d78cffe2d6885984ae2ba9d1feb305c14b3f05a533ebc365008412feda1cb006af38c0c48b4cab473622aecc6e001c64
equals_BIND-01: False
```

**BIND-06** — binding: a selector with two arguments

```text
860b83070150000a000000000000000000000000000182014c7472616e736665723a746f3a820583070150000a000000
00000000000000000000028080
sha384: dac11d516bdd17e037616415bb864df4854e6526502abfd24b17a35c62600d1b4a78a1b8aa8a21ff25da6037c6575121
```

**BIND-07** — the same with the arguments in the other order

```text
860b83070150000a000000000000000000000000000182014c7472616e736665723a746f3a8283070150000a00000000
00000000000000000002058080
sha384: 962eb04c55578d42629c4d82dc1b74bc900c8d02affa23f7168f252b930be82c422747465f81c2cf023f781d471ce230
equals_BIND-06: False
```

**BIND-08** — BIND-06 with two declared dependencies: a read and a test

```text
860b83070150000a000000000000000000000000000182014c7472616e736665723a746f3a820583070150000a000000
00000000000000000000028082820183070150000b0000000000000000000000000001820283070150000b0000000000
000000000000000002
sha384: 358154e72699bfef9d5c144ef665545777c431710687565c30ae67ab8b1726bdebdeded00e24331e229cc629ea3f1801
equals_BIND-06: False
```

**BIND-09** — the same with the two kinds exchanged

```text
860b83070150000a000000000000000000000000000182014c7472616e736665723a746f3a820583070150000a000000
00000000000000000000028082820283070150000b0000000000000000000000000001820183070150000b0000000000
000000000000000002
sha384: 1bf1afd3beba80bf47abfafdb979daf1c632318de400386f30beec67ddfd36cb2a8fae6dd8b599ab90c1e490669548ac
equals_BIND-08: False
```

**BIND-10** — BIND-08 with its declarations out of order

```text
860b83070150000a000000000000000000000000000182014c7472616e736665723a746f3a820583070150000a000000
00000000000000000000028082820283070150000b0000000000000000000000000002820183070150000b0000000000
000000000000000001
sha384: 5fea6e4935427ff1f484c754dd1886ccde6972dcb59d63fde8a235654f50480f0a74bc345ac9f14724de55ed11286fca
must: refuse as malformed: declared dependencies are not in ascending order
```

**QRY-01** — strict query that declares nothing

```text
850c83070150000a0000000000000000000000000001820145636f756e748080
sha384: ab4f7980e13feb57c396a236bae44f22d50a677da4f5e3abc6435722f1ce2d02b2bb43329b58464fe35042f443aa5823
```

**SKEY-01** — query-key preimage of QRY-01; the query key is its SHA-384

```text
850d01074863616c6c65722d415830ab4f7980e13feb57c396a236bae44f22d50a677da4f5e3abc6435722f1ce2d02b2
bb43329b58464fe35042f443aa5823
sha384: bfbe92ae8f66a05119f7e8c7dd661b37867f2928fdb04d72e5e9073b746cd2e2e7b93899390a9a28bbcbccd5cc0b81f3
```

**QRY-02** — strict query that declares one read

```text
850c83070150000a0000000000000000000000000001820145636f756e748081820183070150000b0000000000000000
000000000001
sha384: a46b105e66c79d61d4b387223cce113457e2b3f06456d1c2b4f78e0fc2df9e9dfd9797930aa544b8387653503eeff25e
```

**RES-01** — result: the integer 0

```text
8414010100
sha384: 5736fb4ab3357c103a30ca2d32d1fd517916ebacfe3ab575735072127176f03672dde9039a202bc840b1e622757d722b
```

**RES-02** — result: a tuple with a live and a version reference

```text
841401018205838202426f6b83070150000a000000000000000000000000000284080150000a00000000000000000000
00000001182a
sha384: 5be0fae0b559abe8b988773220102dddbfee2411b51fcde58f27340d094d22a81016093ce32d359d3b135533d6b3ed44
```

**REJ-01** — application failure #outOfStock

```text
83150182034a6f75744f6653746f636b
sha384: 3dcdf35e8feb3f837c25109144cba520631c218e6d77ab7d9c3f546309365eb94531570768b6448de08ca164bc5c2a2f
```

**REJ-02** — failed declared precondition, index 0

```text
83150200
sha384: d48451171b2eb35061fc9495de56a86f88bf32f1b6eb00ecc7038c47f7570da04dbb10a2ca14c0f7aa0b2db6fbc72e7e
```

**REJ-03** — CrossHomeTransaction naming the mutable object

```text
83150383070150000a0000000000000000000000000002
sha384: 4c6b04c548fc8d951359f4f956d99332a6e2f20e0e8ddd5144dcb77245167db55763f99e6960a483851f1ee9fe22f509
```

**REJ-04** — ImmutabilityViolation

```text
83150483070150000a0000000000000000000000000002
sha384: 213dabaf21c7e6efa416fc88ea4217a2f8a95b29b127a5141ada9cadd9fc281ee6230c44db563b360df2ebda8e7e4944
```

**REJ-05** — UnpublishedForkObject naming the object and its home

```text
8315058283070150000a000000000000000000000000000209
sha384: a3e75024c9562c5b256dfe1cc553542984ca79e5dee423eba624f7d308adf0195ad4662a96eefec84d24d521010beb8e
```

**REJ-06** — UndeclaredRead naming the object that was not declared

```text
83150983070150000a0000000000000000000000000002
sha384: 5dc6e8400353f7ec759fc9e074ebc9f4c4c1ee18db850a08d4f38ecd30db614bf1fecf6603f5acf3bbbb51c668811372
```

**REJ-07** — NotYetPublished: nothing published under the OID at home revision 314 of home 9

```text
83150a8383070150000a00000000000000000000000000020919013a
sha384: d7090dd28d6662f24823423ee7ce56cb4a5dd371438658232f16fb7ae2f4560c38386311eec1cc5b783f32fc69237209
```

**REJ-08** — ObjectGone: the OID is spent and nothing is published under it at home revision 314

```text
83150b8383070150000a00000000000000000000000000020919013a
sha384: d2f9087164584d04a8a6a64ba414887f1e87a361a87d7fa3b56db4131606dd91f43a232b8dd5a546818159e1e9ea9d88
```

**RCPT-01** — receipt of BIND-01 under KEY-01

```text
8716860a01074863616c6c65722d411903e94200015830bb5807eab3d7cc4bec8dece3fea751526a5011dbe619498d57
6af74743da89995da21ce8bdcbd8cb029d2f26adb652c319013a5830eb4dbc67be5403cc6e145503eeab6a5229bd65c8
408112567865608dda52febc495ea9d3b7abdce6fe996c0e262fa155841401010080
sha384: e43cf9caf9b47dde7326219eda470564f92dbb6baeb99702233997532c568628d86b764b5340d51f9ed75d28f6dc12eb
```

**RCPT-02** — receipt with one effect

```text
8716860a01074863616c6c65722d411903e94200015830bb5807eab3d7cc4bec8dece3fea751526a5011dbe619498d57
6af74743da89995da21ce8bdcbd8cb029d2f26adb652c319013a5830eb4dbc67be5403cc6e145503eeab6a5229bd65c8
408112567865608dda52febc495ea9d3b7abdce6fe996c0e262fa1558414010100818201500000000000000000000000
0000000e01
sha384: a265cc70e2130a3fdc57f0d18dbfdda17a079d542fb3827a4943c2e288aed43d15f8bf638503bda4fa0cacfd458d13a3
```

**CMP-01** — completion, compared part

```text
87181e860a01074863616c6c65722d411903e9420001860b83070150000a000000000000000000000000000182028309
583054e9b7b67a7ec8f90e4300abe419cae24baba3936fbf6d92074e39c9230d69fb95d6f3e64fdacd4f569a90fa6e5d
ade48183070150000a0000000000000000000000000001808080841401010019013a5830eb4dbc67be5403cc6e145503
eeab6a5229bd65c8408112567865608dda52febc495ea9d3b7abdce6fe996c0e262fa155818301500000000000000000
0000000000000e015830887e24853fd671e41d385d8e7a39295e29d7a6572c50ccbcc1fec80a245a7f7f1d2ef79e6df9
38a60cf92a0efd6de890
sha384: 1624a4e31157e8f81531d5e8bb4f9b492b52c6d2917a16eabfacff401ff45c2fe780b1e8b2cbbe33eb978678bf694055
```

**OBS-01** — observation of a key's status: Committed

```text
85181f01860a01074863616c6c65722d411903e942000119013b01
sha384: 1cbbfe486f703dd6d890b6048980912631101f396da566b0ac94146b089d03a78fb54a5b3666affde0865dc3be5522c3
```

**OBS-02** — observation of a strict read

```text
85181f025830ab4f7980e13feb57c396a236bae44f22d50a677da4f5e3abc6435722f1ce2d02b2bb43329b58464fe350
42f443aa582319013b8414010100
sha384: b93d2567a7461b991f795e1ed3de1ab72d07b9a9f1aed9633163dec98522ce4a85f61ef8be5edec5cc2adeb4c31fb901
```

**OBS-03** — observation of a key's status: SessionRetired, no key of its session admitted at the home

```text
85181f01860a01074863616c6c65722d411903e942000119013b06
sha384: b84900fda469e4336b5f4a50b613ea679c19d6c7a23e8ed97ae04f87388aeab3e1b614db6fb0921135b0965952a976f9
```

**OBS-04** — observation of a key's status: SessionRetired, a key of its session admitted at the home

```text
85181f01860a01074863616c6c65722d411903e942000119013b07
sha384: efc1b8d3d0e0939af1c31b455cc8082dbe159edd2b0ecf9e2f0b286863a109494bcc98ec66c9c61c147ed1cbba815c78
```

**OBX-01** — outbox item, self-contained

```text
871820860a01074863616c6c65722d411903e9420001860b83070150000a000000000000000000000000000182028309
583054e9b7b67a7ec8f90e4300abe419cae24baba3936fbf6d92074e39c9230d69fb95d6f3e64fdacd4f569a90fa6e5d
ade48183070150000a00000000000000000000000000018080805830a265cc70e2130a3fdc57f0d18dbfdda17a079d54
2fb3827a4943c2e288aed43d15f8bf638503bda4fa0cacfd458d13a3854767726f75702d33051923290719013a830101
5000000000000000000000000000000e01820582820349536869704f726465721903e9
sha384: 3d80c219fd5d8112945c52d8f12ac00ebe54b351843518d7dd752879494e7030bfd7fc09305843748c48d61a373d8538
```

**JREG-01** — journal registration

```text
861821860a01074863616c6c65722d411903e9420001860b83070150000a000000000000000000000000000182028309
583054e9b7b67a7ec8f90e4300abe419cae24baba3936fbf6d92074e39c9230d69fb95d6f3e64fdacd4f569a90fa6e5d
ade48183070150000a0000000000000000000000000001808080854767726f75702d33051923290719013a5830a265cc
70e2130a3fdc57f0d18dbfdda17a079d542fb3827a4943c2e288aed43d15f8bf638503bda4fa0cacfd458d13a3818301
5000000000000000000000000000000e01820582820349536869704f726465721903e9
sha384: 761ddb3fdc19fe19f21fcfb6b95d4ef31ae3c5ba32cb71e5ce94cf20cfcae84af457740a8994f7e16f52807a077e27e9
```

**CHG-01** — transition charge: BIND-01, one dependency, OBJ-01 stored into, RES-01

```text
parts: {'binding': 100, 'dependencies': 1, 'dependency_charge': 32, 'objects': [63], 'outcome': 5, 'effects': []}
charge: 200
```

**CHG-02** — the same transition with the one effect of OBX-01

```text
parts: {'binding': 100, 'dependencies': 1, 'dependency_charge': 32, 'objects': [63], 'outcome': 5, 'effects': [{'key': 19, 'binding': 100, 'instruction': 18, 'effect_charge': 128}]}
charge: 465
```

**CHG-03** — the same binding and dependency, recorded as rejected with the reason of REJ-01

```text
parts: {'binding': 100, 'dependencies': 1, 'dependency_charge': 32, 'objects': [], 'outcome': 16, 'effects': []}
charge: 148
```

**TS-ISSUER-01** — issuer credential, to be signed by the trust root

```text
851829014c6465706c6f796d656e742d31015820a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5
a5a5a5a5
sha384: d1b0440dfc4f5e52be8f3dd2508f3b18e752a1198e7fc21d979b181ac1e5417d2af2a19c0f67e4121d32586ab08a4a6a
ctx: TESSERA-TS1:issuer
```

**TS-MCRED-01** — machine credential, replica of group 3, to be signed by the issuer

```text
88182a014c6465706c6f796d656e742d310104466e6f64652d318182010358205a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a
5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a
sha384: 9a372bb81501024fe6fff2bbaf83ac63535203b066a9011652e74a5d00f14928b3d0dfb2881c0cd979ed8f40b7eeedf0
ctx: TESSERA-TS1:machine
credential_id: 9a372bb81501024fe6fff2bbaf83ac63535203b066a9011652e74a5d00f14928b3d0dfb2881c0cd979ed8f40b7eeedf0
```

**TS-MCRED-02** — machine credential of the peer

```text
88182a014c6465706c6f796d656e742d310104466e6f64652d328182010358205a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a
5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a
sha384: 87ed43bbcfc48bb0f7f076b350a58a0ac43f5357323d0dd86017f31ea5cb7330222f98ae8566cafc1de50dd1b0a4304a
ctx: TESSERA-TS1:machine
credential_id: 87ed43bbcfc48bb0f7f076b350a58a0ac43f5357323d0dd86017f31ea5cb7330222f98ae8566cafc1de50dd1b0a4304a
```

**TS-MCRED-03** — machine credential of the identity authority

```text
88182a014c6465706c6f796d656e742d3101044b617574686f726974792d31818202f658205a5a5a5a5a5a5a5a5a5a5a
5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a
sha384: dc8fecbe5034dd164f61e2abd89acc96783ed217bbeae4b647f02f323667369bcde993d3ed36576c969f941887b5c150
ctx: TESSERA-TS1:machine
credential_id: dc8fecbe5034dd164f61e2abd89acc96783ed217bbeae4b647f02f323667369bcde993d3ed36576c969f941887b5c150
```

**TS-MCRED-04** — machine credential of a code publisher

```text
88182a014c6465706c6f796d656e742d3101044b7075626c69736865722d31818206f658205a5a5a5a5a5a5a5a5a5a5a
5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a5a
sha384: 2dbd7c501cd9288a77c13fd19c1c2a349edb0551aa4f1a2c42a0305c147392bd4a01482fe65671f6a13d2d38e932c8b6
ctx: TESSERA-TS1:machine
credential_id: 2dbd7c501cd9288a77c13fd19c1c2a349edb0551aa4f1a2c42a0305c147392bd4a01482fe65671f6a13d2d38e932c8b6
```

**TS-FLOOR-01** — floor: epoch 3, one credential revoked, no suite retired

```text
88182b014c6465706c6f796d656e742d31010c0381583087ed43bbcfc48bb0f7f076b350a58a0ac43f5357323d0dd860
17f31ea5cb7330222f98ae8566cafc1de50dd1b0a4304a80
sha384: baefef35417667d6f0a36010b052c3b83c0b95e0058365a955bdef1ea9a935d5dd5ebbd6a3518aea415be3289d18920a
ctx: TESSERA-TS1:floor
```

**TS-STMT-01** — signed statement: range certification [1001, 2000]

```text
89182c014c6465706c6f796d656e742d3101035830dc8fecbe5034dd164f61e2abd89acc96783ed217bbeae4b647f02f
323667369bcde993d3ed36576c969f941887b5c15083f6f6f682021907d0821903e91907d0
sha384: 93110febae4cce90eb850a64e048517331e10fa1200d03d433ae2f38d3d215dc3b6a25de36ea78e30eca970eee90da92
ctx: TESSERA-TS1:statement
```

**TS-STMT-02** — signed statement: code manifest publication

```text
89182c014c6465706c6f796d656e742d31010a58302dbd7c501cd9288a77c13fd19c1c2a349edb0551aa4f1a2c42a030
5c147392bd4a01482fe65671f6a13d2d38e932c8b6830107f6820519013a5830eb4dbc67be5403cc6e145503eeab6a52
29bd65c8408112567865608dda52febc495ea9d3b7abdce6fe996c0e262fa155
sha384: e58de2761d0d101de026f55fa9f97a9752caa0f5b8c29e85a0919baf018668e35a772f1c177e48fd2240149a6ba52bcf
ctx: TESSERA-TS1:statement
```

**TS-STMT-03** — signed statement: staged objects and facts, one mutable fact and one object

```text
89182c014c6465706c6f796d656e742d31010e58309a372bb81501024fe6fff2bbaf83ac63535203b066a9011652e74a
5d00f14928b3d0dfb2881c0cd979ed8f40b7eeedf0830107038205190140820258302f321e5f04c009a53d2d5546da79
204ead6498929feaceb123d0a7d956d2fc5192347715eb13726ff15e702fdac08044
sha384: d7d2fbb388f36d70d90cff50b392249f162d55b5e097d9c87d802d7fc721d061e9a43753f5b29f892be6998119dc5996
ctx: TESSERA-TS1:statement
items: 82830250000a000000000000000000000000000118fa840150000a000000000000000000000000000219012c5830cbe567c4a79aa027b42f40d0a1cbd16376ccf494f8725497f20853477b6f12ae6c07cc24285ae9f1b5c238f1d86b37fb
```

**TS-STMT-04** — signed statement: lease of mechanism 3 for node-1 in group 3, 3,600,000 ms

```text
89182c014c6465706c6f796d656e742d31010d5830dc8fecbe5034dd164f61e2abd89acc96783ed217bbeae4b647f02f
323667369bcde993d3ed36576c969f941887b5c15083f6f60382070183466e6f64652d3150101112131415161718191a
1b1c1d1e1f1a0036ee80
sha384: 4be568a6ab1d84156bcca78bcb5be6abe11ead51afa1930b16271d5a60839058268d956f9f88a9ec03579e061c844465
ctx: TESSERA-TS1:statement
```

**TS-CHCTX-01** — channel context; its SHA-384 is the exporter context

```text
87182d014d50302d64656661756c742d32344c6465706c6f796d656e742d310182466e6f64652d3182010382466e6f64
652d32820103
sha384: 935e4f40ae73a511e32e20dd386393f08cb732fc0c5e30b77bf434b1c14455b9946220fe3cbb8b9d5d248c5c61529b3c
exporter_label: EXPORTER-TESSERA-TS1-channel
exporter_length: 48
```

**TS-CHPROOF-01** — channel proof of the initiator, which has not yet seen the responder's credential, for an example exporter value 00..2f

```text
85182e005830000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20212223242526272829
2a2b2c2d2e2f58309a372bb81501024fe6fff2bbaf83ac63535203b066a9011652e74a5d00f14928b3d0dfb2881c0cd9
79ed8f40b7eeedf0f6
sha384: 922a9968392ae0014e62b944da7eba1eeb49b7c51e23444b873e7db3112744db76eab006fbda8084be3c99f83938c1ca
ctx: TESSERA-TS1:channel
```

**TS-CHPROOF-02** — channel proof of the responder

```text
85182e015830000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20212223242526272829
2a2b2c2d2e2f583087ed43bbcfc48bb0f7f076b350a58a0ac43f5357323d0dd86017f31ea5cb7330222f98ae8566cafc
1de50dd1b0a4304a58309a372bb81501024fe6fff2bbaf83ac63535203b066a9011652e74a5d00f14928b3d0dfb2881c
0cd979ed8f40b7eeedf0
sha384: e7c5c83c1cb826051d3ef3a6c8f2004e5dc932931064e30bd415c6efc1870de02cde4ddd6ca78d7d5b9ecedcaa4c49b8
ctx: TESSERA-TS1:channel
```

**TS-CHCTX-02** — context of an enrollment connection: the initiator is an enrollee, role 8

```text
87182d014d50302d64656661756c742d32344c6465706c6f796d656e742d310182466e6f64652d338208f6824b617574
686f726974792d318202f6
sha384: 1d981f8a1ff5e0d217a289485e82ea896fd31bc571f378e8908c81184132f8668529f22ec303f53fdb2635dcf2924595
exporter_label: EXPORTER-TESSERA-TS1-channel
exporter_length: 48
```

**TS-ESEC-01** — the HKDF info of an enrollment secret: node-3, provisioning number 1

```text
861830014c6465706c6f796d656e742d3101466e6f64652d3301
sha384: c82322e77c19f0af009d35dc7881011a9468da273ce35b51435c6c35e229e81d258f35ab74f1efa150ab7ee51e6bdbbc
salt: TESSERA-TS1:enroll-secret
master: 404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f606162636465666768696a6b6c6d6e6f
secret: 2d9ffdffbb8a03c006b8e280cf1cee271b2c7e3e3878f1f6fbf5521fdec050f57b6475c7109521ea03c60f816b769b48
```

**TS-ESEC-02** — the HKDF info of an enrollment secret: node-3, provisioning number 2

```text
861830014c6465706c6f796d656e742d3101466e6f64652d3302
sha384: e0b025ab6b6c82c9d47a8cea3ae30cca3779bb8ee51105b4b24b04cf05472ed2c8e72d8c05436296917a2b85f0c64894
salt: TESSERA-TS1:enroll-secret
master: 404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f606162636465666768696a6b6c6d6e6f
secret: 26ddff42302e7440d53e6f0e70df757a712b559fb1718350ad655c938fa96bb1bffc8de935573dcf5121d6acdbdf24fe
```

**TS-ENROLL-01** — enrollment request of node-3, for an example exporter value 30..5f

```text
88182f014c6465706c6f796d656e742d3101466e6f64652d330158203c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c
3c3c3c3c3c3c3c3c3c3c3c3c5830303132333435363738393a3b3c3d3e3f404142434445464748494a4b4c4d4e4f5051
52535455565758595a5b5c5d5e5f
sha384: 16ed4978e40724338b8314c85e6fb6e9dae4eadbd71848dcbcf10deded6b21ff413ec3691803c9b45fa204fcf7242fc3
ctx: TESSERA-TS1:enroll
mac: 8b41b40c52354b7ea8b3a85c512772efafa1477db6e5cdac13ac68cd0e09b1c52d8a430b53e8260a2d9f7058b031a69f
```

**TS-CHPROOF-03** — proof of the issuer's machine to an enrollee, which presents no credential

```text
85182e015830303132333435363738393a3b3c3d3e3f404142434445464748494a4b4c4d4e4f50515253545556575859
5a5b5c5d5e5f5830dc8fecbe5034dd164f61e2abd89acc96783ed217bbeae4b647f02f323667369bcde993d3ed36576c
969f941887b5c150f6
sha384: 8cc06eddb174385b59d254e99ce9155257bcc776ed92f52c04e1e1ca7a97da263f183989c2d7d4821389b0f021af39ec
ctx: TESSERA-TS1:channel
```

**TS-MCRED-05** — machine credential issued on TS-ENROLL-01, over the key that the request names

```text
88182a014c6465706c6f796d656e742d310104466e6f64652d338182010358203c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c
3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c
sha384: 42df9724176a0cebcb2e4dda2389ea8f4b2a2197851e273087523ce32970cf1bb3ff347dfe7511520656209f1fa2cf1e
ctx: TESSERA-TS1:machine
credential_id: 42df9724176a0cebcb2e4dda2389ea8f4b2a2197851e273087523ce32970cf1bb3ff347dfe7511520656209f1fa2cf1e
```

**TS-ROTATE-01** — rotation request of node-3 from the key of TS-MCRED-05 to a new key, for an example exporter value 60..8f

```text
8a1831014c6465706c6f796d656e742d3101466e6f64652d330158203c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c
3c3c3c3c3c3c3c3c3c3c3c3c5820c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c35020
2122232425262728292a2b2c2d2e2f5830606162636465666768696a6b6c6d6e6f707172737475767778797a7b7c7d7e
7f808182838485868788898a8b8c8d8e8f
sha384: 3761d02abf24498d3b76ae62f9c85a2b1667ecec48f2fe8c41a2c5d9f081f7ee58e3b677caba5cba1d622776e23bc76e
ctx: TESSERA-TS1:rotate
mac: 1038eeb8b03759b62c31b06263a728752327809d32db154039fdbff15abe70057bee1e0da7299bd594deab8bb1513600
```

**TS-MCRED-06** — machine credential issued on TS-ROTATE-01, over the new key that the request names

```text
88182a014c6465706c6f796d656e742d310104466e6f64652d33818201035820c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3
c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3c3
sha384: 85254692abc9076c0a99414838ae75d6029896bb0b5ffd9d269a4e15d97689ef54db2c5c85eec97f25547dc35441fc66
ctx: TESSERA-TS1:machine
credential_id: 85254692abc9076c0a99414838ae75d6029896bb0b5ffd9d269a4e15d97689ef54db2c5c85eec97f25547dc35441fc66
```

**TS-FLOOR-02** — floor of the rotation: sequence 13, epoch 3, TS-MCRED-05 added to the revocations of TS-FLOOR-01

```text
88182b014c6465706c6f796d656e742d31010d0382583042df9724176a0cebcb2e4dda2389ea8f4b2a2197851e273087
523ce32970cf1bb3ff347dfe7511520656209f1fa2cf1e583087ed43bbcfc48bb0f7f076b350a58a0ac43f5357323d0d
d86017f31ea5cb7330222f98ae8566cafc1de50dd1b0a4304a80
sha384: 515801323e8b8093549cd6ca49b960a7fecb19c05596aca45f2d46c1712bd5f8079a1275cea4a68bce4d5ab0cc9dcfbe
ctx: TESSERA-TS1:floor
```

**TS-OPENLEN-01** — opening length at the opening bound

```text
prefix: 00020000
length: 131072
must: read
```

**TS-OPENLEN-02** — opening length one byte over the opening bound

```text
prefix: 00020001
length: 131073
must: close
```

## R11. Limits of this edition

- **Unexercised.** No virtual machine has run `TIS-1`, and no second implementation has reproduced these encodings. The reference program is the only check so far.
- **No signature values.** The `TS` vectors fix the bytes that are signed and the context strings. They contain no signatures, public keys, or handshake transcripts, because none was produced with a validated implementation of RFC 10073, FIPS 205, or RFC 10024. The known-answer tests of those primitives are those of their standards (§6.5, §7.10). That two peers accept each other is shown by the two-peer run of §7.10, and a later edition is expected to adopt its transcripts as vectors.
- **Values of HKDF and HMAC.** The `secret` of the `TS-ESEC` vectors and the `mac` of `TS-ENROLL-01` and of `TS-ROTATE-01` are the only values of a keyed primitive in this edition. The reference program computes them with the HMAC and the SHA-384 of its standard library. Its self-test first checks that library against test case 1 of RFC 4231, and its HKDF against test case 1 of RFC 5869, which is for SHA-256. No second implementation has reproduced the values.
- **Omitted from `TIS-1`.** Floating point, exception handlers and unwinding blocks, state on the class side, and reflection on activations.
- **Later phases.** The details of the merge rejections, the bodies of statement types 4 to 9 and 12, and the instruction form of production effects are fixed with the gates of their phases, in a later profile version. A version reference (value kind 8) carries no producing lineage. The edition that enables version references adds it (§1.2).
- **Provisioning.** How a machine is given its trust root, its deployment and lineage, its machine identity, and its enrollment secret is out of band (§6.5.3). No message of this edition carries it. How an issuer keeps its enrollment records and its master secret is not fixed here either. Enrollment and key rotation are R9.5 and R9.6. How a rotation order is placed, and how the issuer tells a machine of one, are messages inside a secure channel (§6.5.3).
- **A second suite.** This edition names one suite, and an enrollment secret is derived under it. How a secret is carried into another suite is fixed by the edition that names a second (§6.5.6).
- **Not part of A.1.** The messages that machines exchange inside a secure channel. A.1 fixes what must be identical for evaluation, for the matching of retries, and for trust. It does not make two implementations interoperate on the wire. The interoperation of implementations written independently is not a goal of Phase 0, by decision of the specification's owner, and a conformance report says so (§7).
- **Choices.** Every number, opcode, and layout here is an initial engineering choice, as the sizing part's values are.

## R12. Differences from earlier editions

From edition 17 to edition 18, for version 1.6 of the specification:

- R1 bounds the nesting of arrays and maps at 4,096, and the byte string of a bignum at 512 bytes, which holds every integer of R2. A decoder rejects input past either bound and accepts input up to it, and no encoder produces it. Edition 17 bounded neither. An input bounded only by its length, such as an opening message of 128 KiB from a party that has proved nothing, could then nest more than a hundred thousand levels deep, and a decoder that follows nesting by recursion would exhaust its stack. The vectors `TCE-15`, `TCE-16`, `TCE-BAD-11`, and `TCE-BAD-12` are new with them.
- R9.4 lists the responder's check that the initiator's proof carries `null` as `peerCredential`. Edition 17 listed the checks of the names in a proof without it, and the specification stated it (§6.5.4).
- `TS-CHCTX-01` and `TS-CHCTX-02` are computed for `P0-default-24`. They are the only vectors of edition 17 whose bytes changed.
- No opcode, primitive, type code, context string, charge term, or other encoding changed. An encoder that reproduces edition 17 reproduces the other 105 of its vectors, once it puts the profile in force in the channel context.
- The file names, the title, and the name of the reference program say edition 18.

From edition 16 to edition 17, for version 1.6 of the specification:

- R9.4 came to have the initiator's proof carry `null` as `peerCredential`. Edition 16 had it name the responder's credential, which reaches the initiator only in the responder's opening, after its own, and which changes with every renewal. At a first contact, and after each renewal of the responder, no initiator could build its opening. The responder's proof still named both credentials, and each side checked the credentials that the other's proof names. `TS-CHPROOF-01` changed with it.
- R9.5's check 6 came to refuse a first enrollment over a key that the issuer has certified before, for this machine or another, as R9.6 already refused such a key for a rotation. Edition 16 refused one only while the floor revoked the credential that would be issued, and once the epoch had moved on an excluded machine's old key, or a key that a rotation had replaced, could be certified again. Check 6 and the description of `publicKey` came to speak of the first enrollment of a record, which holds no certified key, and no longer of the first under a provisioning number: a new secret raises the number and keeps the key (§6.5.3).
- R9.3 came to say that a floor statement carries on every suite that an earlier one retired, as it carries on its revocations.
- R9.6 came to have the machine store the order's identifier with the new key pair, in one step. A machine that stopped between the request and the answer could otherwise not ask again.
- `TS-CHCTX-01` and `TS-CHCTX-02` were computed for `P0-default-23`. With `TS-CHPROOF-01` they were the only vectors of edition 16 whose bytes changed.
- No opcode, primitive, type code, context string, charge term, or other encoding changed. An encoder that reproduces edition 16 reproduces the other 104 of its vectors, once it puts the profile in force in the channel context.
- The Status came to name version 1.6 of the specification.
- The file names, the title, and the name of the reference program said edition 17.

From edition 15 to edition 16, for the twenty-second draft of version 1.4 of the specification:

- R5.5 came to permit an evaluation to stop early only once the first and second terms of the transition charge pass the bound, which every outcome still open to it bears. Edition 15 permitted it on the objects that the evaluation had frozen and on its effects as well. A turn recorded as rejected is charged neither, so an evaluation that stopped on them could refuse with `LimitExceeded(transitionBytes)` a turn that the same evaluation, run to its end, records as rejected, and a status lookup would then return `Unrecorded` for a key that another evaluator decides. The vector `CHG-03`, the charge of a rejected transition, was new with it.
- R9.6 came to say of a request already rotated, and of one not rotated, that no transition of rotation is committed, where edition 15 said that nothing more, or nothing, is committed. Its answer added that a credential at the issuer's current epoch over the key that the record holds is issued and recorded as at an enrollment where none has been. The specification had read edition 15 so (§6.5.3).
- `TS-CHCTX-01` and `TS-CHCTX-02` were computed for `P0-default-22`. They were the only vectors of edition 15 whose bytes changed.
- No opcode, primitive, type code, context string, charge term, or other encoding changed. An encoder that reproduces edition 15 reproduces the other 104 of its vectors, once it puts the profile in force in the channel context.
- The file names, the title, and the name of the reference program said edition 16.

From edition 14 to edition 15, for the thirteenth draft of version 1.4 of the specification:

- R9.6 moved key rotation from a secure channel under the credential that it revokes to a connection of its own, as an enrollment is. `ROTATE` came to name `oldPublicKey` in place of `oldCredential`. The request became `[chctx, tbs, signatures, mac]`, with a signature by each key, and the answer that of an enrollment. The issuer judged a request by the record, in four ways, and answered a repeated request with a credential over whichever key the record holds. Edition 14's recovery of a lost answer took a refused credential as proof that the rotation had committed, and a floor that rises past the credential's epoch refuses it too. Its repeated request could not be answered, because no machine that could answer it would accept a channel under the revoked credential.
- R9.5's rule for telling the openings apart came to read the type code of `tbs` as well, to tell a rotation request from an enrollment request.
- R9.2 named the two signers of a `ROTATE`. R11 no longer counted key rotation among the messages inside a secure channel.
- `TS-ROTATE-01` changed with the record, and `TS-CHCTX-01` and `TS-CHCTX-02` were computed for `P0-default-21`. They were the only vectors of edition 14 whose bytes changed.
- No opcode, primitive, type code, context string, charge rule, or other encoding changed. An encoder that reproduces edition 14 reproduces the other 103 of its vectors, once it puts the profile in force in the channel context.
- The file names, the title, and the name of the reference program said edition 15.

From edition 13 to edition 14, for the eleventh draft of version 1.4 of the specification:

- R9.6 was new. It fixed key rotation: the record `ROTATE`, with type code 49, the context string `TESSERA-TS1:rotate`, the request and its code under the enrollment secret, a repeated request, the answer, the checks of both sides, and what a machine does when the answer is lost. The vectors `TS-ROTATE-01`, `TS-MCRED-06`, and `TS-FLOOR-02` were new with it.
- R9.5 changed check 6. It had said that after a machine's first enrollment under a provisioning number, `publicKey` is the key of a credential that the issuer has issued to the machine under that number. After a key rotation that would accept the replaced key, at a lapse, from a holder of that key and the secret. Check 6 came to require the record's certified key, which is one key at a time. For a machine that has not rotated its key the two say the same. The description of `publicKey` followed it.
- R9.1 named the code of a rotation request, R9.2 the signer of a `ROTATE`, and R11 what of a rotation was inside a secure channel.
- `TS-CHCTX-01` and `TS-CHCTX-02` were computed for `P0-default-20`. They were the only vectors of edition 13 whose bytes changed.
- No opcode, primitive, other type code, other context string, charge rule, or other encoding changed. An encoder that reproduces edition 13 reproduces the other 101 of its vectors, once it puts the profile in force in the channel context.
- The Status came to name version 1.4 of the specification, where it had named v1.3.
- The file names, the title, and the name of the reference program said edition 14.

From edition 12 to edition 13, for the fourth draft of version 1.4 of the specification:

- R9.3 fixed the body of statement type 13, a lease of mechanism 3, and added the fence kind 7, the serving epoch of the lineage. Type 13 was reserved until then. The vector `TS-STMT-04` was new with it. `P0-default-19` declared mechanism 3 beside mechanism 2, enforced from the creation of every lineage, so Phase 0 uses leases.
- `TS-CHCTX-01` and `TS-CHCTX-02` were computed for `P0-default-19`. They were the only vectors of edition 12 whose bytes changed.
- No opcode, primitive, other type code, context string, charge rule, or other encoding changed. An encoder that reproduces edition 12 reproduces the other 100 of its vectors, once it puts the profile in force in the channel context.
- The file names, the title, and the name of the reference program said edition 13.

From edition 11 to edition 12, for the thirty-third draft of version 1.3 of the specification:

- `TS-CHCTX-01` and `TS-CHCTX-02` were computed for `P0-default-18`. They were the only vectors of edition 11 whose bytes changed.
- No opcode, primitive, type code, context string, charge rule, or encoding changed. An encoder that reproduces edition 11 reproduces the other 100 of its vectors, once it puts the profile in force in the channel context. `P0-default-18` changed how elapsed time is carried across a change of leader, which fixes no bytes here.
- The file names, the title, and the name of the reference program said edition 12.

From edition 10 to edition 11, for the thirty-second draft of version 1.3 of the specification:

- R8 gave the answer of an observation of a key's status two new values: 6, `SessionRetired` with the disposition `NoAdmissions`, and 7, `SessionRetired` with the disposition `HadAdmissions`. Answer 5 is `SessionRetired` with no disposition, as before. The vectors `OBS-03` and `OBS-04` were new with them.
- `TS-CHCTX-01` and `TS-CHCTX-02` were computed for `P0-default-17`. They were the only vectors of edition 10 whose bytes changed.
- No opcode, primitive, type code, context string, charge rule, or other encoding changed. An encoder that reproduces edition 10 reproduces the other 98 of its vectors, once it puts the profile in force in the channel context.
- The file names, the title, and the name of the reference program said edition 11.

From edition 9 to edition 10, for the twenty-fourth draft of version 1.3 of the specification:

- The rejection reasons 10, `NotYetPublished`, and 11, `ObjectGone`, were new, each with the detail `[qualified reference, homeId, position]`. The vectors `REJ-07` and `REJ-08` were new with them. `NotYetPublished` was named by the specification from its fourteenth draft, and had no code until then.
- R9.3 said that a statement that nothing is published under an OID, and the answer of a strict read on which the two reasons rest, have no signed form.
- `TS-CHCTX-01` and `TS-CHCTX-02` were computed for `P0-default-16`. They were the only vectors of edition 9 whose bytes changed.
- No opcode, primitive, type code, context string, charge rule, or other encoding changed. An encoder that reproduces edition 9 reproduces the other 96 of its vectors, once it puts the profile in force in the channel context.
- The file names, the title, and the name of the reference program said edition 10.

From edition 8 to edition 9, for the eighteenth draft of version 1.3 of the specification:

- R9.5 gained one check, check 6: after a machine's first enrollment under a provisioning number, the issuer grants a request only over a key that it has certified for that identity under that number. The check that was 6 became 7. The description of `publicKey` followed it.
- `TS-CHCTX-01` and `TS-CHCTX-02` were computed for `P0-default-15`. They were the only vectors of edition 8 whose bytes changed.
- No opcode, primitive, type code, context string, charge rule, or encoding changed. An encoder that reproduces edition 8 reproduces the other 96 vectors, once it puts the profile in force in the channel context.
- The file names, the title, and the name of the reference program said edition 9.

From edition 7 to edition 8, for the fifth draft of version 1.3 of the specification:

- R9.5 was new. It fixed enrollment: the records `ENROLL` and `ESEC`, with type codes 47 and 48, the derivation of an enrollment secret, the request and its code, the answer, and the checks of both sides. Role 8, enrollee, and the context string `TESSERA-TS1:enroll` were new with it.
- A `CHPROOF` came to carry `null` as `peerCredential`, in an enrollment answer and nowhere else.
- The vectors `TS-CHCTX-02`, `TS-ESEC-01`, `TS-ESEC-02`, `TS-ENROLL-01`, `TS-CHPROOF-03`, and `TS-MCRED-05` were new. Three of them carry values of HKDF or HMAC, the first values of a keyed primitive in any edition.
- `TS-CHCTX-01` was computed for `P0-default-14`. It was the only vector of edition 7 whose bytes changed.
- R11 no longer said that enrollment is out of band. Provisioning is.
- No opcode, primitive, charge rule, or encoding of edition 7 changed. An encoder that reproduces edition 7 reproduces the 92 vectors that the two editions share, once it puts the profile in force in the channel context.
- The file names, the title, and the name of the reference program said edition 8.

From edition 6 to edition 7, for version 1.3 of the specification:

- `BIND` and `QUERY` each gained one element, `declared`, the declared dependencies. It is present when it is empty, so every binding and every query became at least one byte longer.
- Every vector that holds a binding or a query changed with that, and so did every vector computed from the digest or the length of one: `BIND-01` to `BIND-07`, `QRY-01`, `SKEY-01`, `RCPT-01`, `RCPT-02`, `CMP-01`, `OBS-02`, `OBX-01`, `JREG-01`, `CHG-01`, and `CHG-02`.
- `BIND-08` to `BIND-10` and `QRY-02` were new. They show declared dependencies, a pair of bindings that differ in the kinds alone, and a binding that is malformed for the order of its declarations.
- The rejection reason 9, `UndeclaredRead`, was new, with the vector `REJ-06`.
- `SKEY` became the preimage of the query key. The name was new, and the form was unchanged.
- `TS-CHCTX-01` was computed for `P0-default-13`.
- No opcode, primitive, type code, context string, or charge rule changed.
- The file names, the title, and the name of the reference program said edition 7.

From edition 5 to edition 6:

- `TS-CHCTX-01` was computed for `P0-default-12`.
- R9.4 states the opening bound, with the vectors `TS-OPENLEN-01` and `TS-OPENLEN-02`. The bound followed the sizing part of `P0-default-12`. It was the first rule added to the secure channel since edition 3.
- No encoding, opcode, primitive, type code, context string, or charge changed. The other four values that `P0-default-12` added, which bound open channels and pending connections, are carried by no encoding.
- The file names, the title, and the name of the reference program said edition 6.

From edition 4 to edition 5:

- `TS-CHCTX-01` was computed for `P0-default-11`. Its bytes and its SHA-384 were the only vector values that differed between the two editions.
- The file names, the title, and the name of the reference program said edition 5.
- No rule, encoding, opcode, primitive, type code, context string, or charge changed. `P0-default-11` added one value to the sizing part, the inclusion lag bound, and no encoding carries it. An encoder that reproduces edition 4 reproduces edition 5 once it puts the profile in force in the channel context.

From edition 3 to edition 4:

- `TS-CHCTX-01` was computed for `P0-default-10`.
- R5.5 states the transition charge, with the vectors `CHG-01` and `CHG-02`, and R6 states the binding bound. Both follow the sizing part of `P0-default-10`.
- In statement type 14 the item for a mutable object carries the position of its publication. `TS-STMT-03` changes with it. This is the one encoding that changed.
- R9.4 has a side check its own credential as well as the peer's when it installs a floor.
- In the last two, edition 3 said less than the specification, which recorded them as known limits of that edition.

From edition 2 to edition 3:

- `TS-CHCTX-01` was computed for `P0-default-9`.
- R9.3 defines statement type 14, staged objects and facts, with the vector `TS-STMT-03`. It is the first vector added since edition 1.
- R9.4 fixes the authentication of the TLS carrier, adds the sender's floor statement to the opening message, states the order of checks at opening, and says what a side does with its open channels when it installs a floor.
- R11 records that enrollment is out of band.
- No encoding of edition 2 changed. The opening message has one element more.

From edition 1 to edition 2:

- The file names and the title name no profile. Edition 1 was named for `P0-default-5`.
- `TS-CHCTX-01` was computed for `P0-default-8`. In edition 1 it named `P0-default-5`. Its bytes and its SHA-384 were the only vector values that differed between those two editions.
- R9.1 gives the identifier of the composite signature and keeps the three uses of a hash apart. No algorithm changed.
- R9.3 says that floor statements are cumulative and how two at one epoch are ordered. The encoding of a floor did not change.
- R9.4 says which profile version a live channel carries.
- R11 records the limits that the specification has stated since edition 1.
- No encoding, opcode, primitive, type code, or context string changed. An encoder that reproduces edition 1 reproduces edition 2 once it puts the profile in force in the channel context.
