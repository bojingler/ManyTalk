# Example 18 — Rejection of a discarded identity embedded inside an otherwise valid value payload

Spec: §33.6 item 18, §1.4, §19.3, §19.5, §19.8, §19.11.4, §19.11.6. Executable form:
`corpus/Examples-ProgrammingModel/Example18DiscardedIdentityInValue.class.st` (matrix row
E-33.6-18), with the fixtures `ExampleStockroom`, `ExampleReservation` and
`ExampleReservationRejected`. Run it with `manytalk test --filter Example18`.

## A value that embeds an identity

A stockroom reserves bolts from bins — an owned `Dictionary` of bin → count — inside a
transaction, recording its picks in a working `OrderedCollection`. When the bins cannot fill the
reservation it signals `ExampleReservationRejected` with the reservation:

```smalltalk
Class { #name : #ExampleReservation, #superclass : #ValueObject, #kind : #value,
    #fields : [ #sku, #quantity, #picks ], #equalityKey : [ #sku, #quantity ], ... }

Class { #name : #ExampleReservationRejected, #superclass : #Error,
    #instVars : [ 'reservation' ],
    #escapeSchema : { #tag : #ExampleReservationRejected, #delivery : #typed,
        #fields : { #messageText : #immutableText, #reservation : #completedValue },
        #omitting : { #signalContext : nil } }, ... }
```

The reservation is a valid value in every respect the value model checks: completed, immutable,
equal to any reservation of the same sku and quantity, whatever its picks (§1.7.1: "equal values
may have different non-key fields"). `#completedValue`
is the representation kind for values, and it encodes the **complete** representation, the non-key
`picks` included (§19.3). But here `picks` refers to the working collection, an identity object
the aborted attempt allocated.

## What the caller receives

```smalltalk
failure := [ [ Transaction atomic: [
        ExampleStockroom reserve: 3 of: #bolt from: bins recording: [ :picks | picks ] ] ]
    on: ExampleReservationRejected do: [ :e | e return: e reservation ] ]
        on: TransactionFailure do: [ :e | e return: e ].

failure class.         "TransactionFailure"
failure tag.           "#ExampleReservationRejected"
failure reason.        "#descriptive"
failure description isOmitted.                                    "true"
failure description fieldAt: #reservation ifAbsent: [ #absent ].   "#absent"
failure description messageText.                                  "'short of stock'"
```

Identity objects allocated in the aborted scope cannot be preserved, and that includes "identity
references embedded in values" (§19.5); §19.3 is explicit that the rule holds "even when embedded
in an immutable value or used only as an equality-key component". The encoder follows the value
into its fields, finds the discarded identity and refuses the field (ADR-019 L.3). It does not
drop the field and pretend the rest is the original: a required payload that fails validation is
never silently omitted (§19.11.6). The delivery falls back to the standardized descriptive failure
(§19.8): a `TransactionFailure` with the tag, the message, the remaining fields and the mark that
something was omitted — and no reference to the rejected payload. No handler of
`ExampleReservationRejected` runs, and the rollback restores the bins. After
`RuntimeDiagnostics collectGarbage` the failure and its description are unchanged: nothing refers
into the discarded attempt.

## Read-only content is still identity

Copying the picks into a read-only Array does not help:

```smalltalk
ExampleStockroom reserve: 3 of: #bolt from: bins recording: [ :picks | picks asArray asReadOnlyCopy ]
"the same descriptive TransactionFailure"
```

A read-only Array is an immutable-content identity object, and "immutable-content identity
objects are still identity objects" (§19.11.4).

## The fix: describe at signal time

When the failure should cross typed, its payload must be a value all the way down. The domain
code describes the picks before signalling — here as a `String` (compatibility plan, row 33:
"describe at signal time") — and the reservation is reference-free:

```smalltalk
reservation := ... recording: [ :picks | picks printString ] ...
reservation class.    "ExampleReservation"
reservation picks.    "'an OrderedCollection(#bin1 -> 1 #bin2 -> 1)'"
```

It crosses typed, its non-key field included (F-34.3-055). So does an array literal, which is a value
unlike the read-only Array (§1.11), where the elements are ones that a literal can hold:

```smalltalk
reservation := ... recording: [ :picks | (picks collect: [ :each | each key ]) asArray asLiteralArray ] ...
reservation picks.    "#(#bin1 #bin2)"
```

## Why this matters

Value equality is not a licence to export. A value that embeds an identity carries that identity
wherever it goes; exporting it from an aborted transaction would hand the receiver a reference to
storage that no longer exists, or that the abort has just discarded. The boundary checks every
embedded reference independently (§1.4, §19.3), and when it must refuse one it says so in the
failure it delivers instead of shipping a quietly incomplete value.
