# Example 23 — Partitioned initialization of an ancestor-created indexed object through temporary fresh-storage footprints

Spec: §33.6 item 23, §4.23.1–4.23.6, §4.23.9, §4.16.3. Executable form:
`corpus/Examples-ProgrammingModel/Example23PartitionedInitialization.class.st` (matrix rows
E-33.6-23 and R-4.23.9-01, the required example of §4.23.9). Run it with
`manytalk test --filter Example23`. Written against ADR-018 C.7, B.4 step 4 and B.7.

## The five steps

A builder holding an allocation lease (§4.23.1):

1. allocates an indexed object — a buffer — through its lease;
2. establishes temporary disjoint ranges within it;
3. lends those ranges to structured descendants;
4. settles them and regains access;
5. continues to use or returns the completed object.

```smalltalk
buffer := growth allocateDuring: [ Array new: 8 ].
ranges := growth temporaryDisjointRangesOf: buffer specifications: #(#(1 4) #(5 4)).
#(1 5)
    parallelDo: [ :first | first to: first + 3 do: [ :index | buffer at: index put: index * 10 ] ]
    under: (BorrowRequest exclusiveEach: ranges).
buffer.                    "#(10 20 30 40 50 60 70 80)"
```

`temporaryDisjointRangesOf:specifications:` (a corpus choice for §4.23.4's operation; `{ first.
count }` pairs, 1-based) establishes every descriptor or none: overlapping, out-of-range or
uncovered specifications establish nothing. Creating descriptors lends nothing and suspends
nothing; the descriptors grant nothing by possession. The disjoint plan `BorrowRequest
exclusiveEach:` lends range *i* to callback *i*, validated whole before any callback begins
(§4.16.3). While a range is lent the builder's own access to it is suspended through every alias,
and every access to the buffer is decided per slot (ADR-018 B.4 step 4). All range borrows return
before the builder reads the complete buffer.

The descriptors are bound to the lease that issued them: once the builder's lease has returned —
at its settlement — they are invalid, and they never migrate to an ancestor (§4.23.6). The owner
receives the buffer and the descriptors as the builder's result:

```smalltalk
(handed at: 1).            "#(10 20 30 40 50 60 70 80), the owner's"
(handed at: 2) isValid.    "false"
```

## The required example of §4.23.9

```smalltalk
growth allocateDuring: [
    | buffer ranges |
    buffer := Array new: input size.
    ranges := growth temporaryDisjointRangesOf: buffer specifications: partitionSpecifications.
    partitionSpecifications
        parallelDo: [ :partition :authority |
            partition first to: partition last do: [ :index | buffer at: index put: (input at: index) ] ]
        snapshotting: #(buffer input)
        borrowingDisjoint: ranges.
    buffer ]
```

`Example23PartitionedInitialization class >> copy:in:allocating:` is its corpus form. Two
adjustments:

- **One plan.** `buffer` and `input` are assign-once bindings (ADR-012), copied without a plan, so
  the `under:` argument is the disjoint borrow alone: `under: (BorrowRequest exclusiveEach: ranges)`.
  `manytalk lint --fix` makes exactly this rewrite (compatibility row 31).
- **Partitions and specifications.** A partition is an `Interval` (a value: it crosses into its
  callback as the input), the specification of its range `{ partition first. partition size }`.

The pattern's conditions hold as §4.23.9 lists them: each partition corresponds to one range;
every callback has its own logical process; the complete plan is validated before callbacks
begin; capturing `buffer` copies its reference only; the accepted borrow authorizes the
callback's range; `input` satisfies its own boundary rules — an array literal (and the partitions'
Array made read-only with `asReadOnlyCopy`) crosses into every callback; all range borrows return
before the builder resumes access to the complete buffer.

## Rejection of an out-of-range access

`copy:in:allocating:intruder:` is the same with callback 1 also writing the index after its
partition's last — a slot lent to callback 2:

```smalltalk
buffer at: partition last + 1 put: #intruder.     "OwnershipError"
```

The write is refused before it happens (§4.23.5: overlapping sibling access is prohibited; the
borrower receives only its designated footprint), the callback goes on with its own range, every
callback completes, and the buffer equals the input.

## When a lent part pays

While a part of an object is lent, no access to that object can be decided once and remembered. Each
one asks which loan covers its slot, under a lock that the whole program shares (ADR-018 B.4 step 4).
The same holds for the parts of a `SharedStorage` (`SharedStorageControl >> registerDisjointRanges:`,
§4.14.1). The callbacks run beside each other in everything else they do, but they pass this lock one
after the other.

- **Lend a part** where a callback computes much and touches its slots seldom: it writes each result
  once, in its place, and nobody has to put the results together.
- **Work on a copy** where a callback goes over its slots again and again. Fourteen callbacks that each
  read and write a thousand lent slots many times are slower together than one after the other. Let each
  one work in an object of its own, which it reaches without the lock, and store the finished values
  once, or answer them and let the parent put them together.

```smalltalk
#(1 5)
    parallelDo: [ :first |
        | own |
        own := Array new: 4 withAll: 0.
        1000 timesRepeat: [ 1 to: 4 do: [ :i | own at: i put: (own at: i) + i ] ].
        1 to: 4 do: [ :i | buffer at: first + i - 1 put: (own at: i) ] ]
    under: (BorrowRequest exclusiveEach: ranges).
```
