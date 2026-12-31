# Example 8 — Passing a safe callable as captured data to a parallel collection callback

Spec: §33.6 item 8, §6.9.1, §6.9.4–6.9.5, §6.8.11, §11.1–11.4. Executable form:
`corpus/Examples-ProgrammingModel/Example08SafeCallableInCollection.class.st` (matrix row
E-33.6-08). Run it with `manytalk test --filter Example08`. Written against the parallel
collections of ADR-018 F.

## Two operations

§6.9.1's example:

```smalltalk
transformation := [ :item | item scaledBy: factor ] asSafeCallableSnapshotting: #(factor).
answers := items parallelCollect: [ :item | transformation value: item ] snapshotting: #(transformation).
```

In the corpus `factor` and `transformation` are assign-once bindings (ADR-012), imported by copy,
so neither operation needs a plan:

```smalltalk
factor := 3.
transformation := [ :item | item * factor ] asSafeCallable.
answers := #(1 2 3 4 5) parallelCollect: [ :item | transformation value: item ].   "#(3 6 9 12 15)"
```

They are distinct operations. Constructing the callable validates the block and records `factor`
in an immutable template (example 10). The collection then imports the callable's *handle* into
every callback: a `SafeCallable` is a protocol object, admissible for every boundary (§7.5), so it
crosses as ordinary data. Neither operation shares a mutable lexical cell.

## Each callback, each invocation

Every input position is a logical callback process of its own (§11.1); each calls the callable
synchronously in that process (§6.9.5). Every invocation starts from the template with fresh
invocation-private cells (§6.9.4):

```smalltalk
counter := 100.
tally := [ :amount | counter := counter + amount. counter ] asSafeCallableUnder: #(counter).
#(1 2 3) parallelCollect: [ :amount | (tally value: amount) -> (tally value: amount) ].
"{ 101 -> 101. 102 -> 102. 103 -> 103 }; counter is still 100"
```

No callback sees another's assignment, and neither does a second invocation in the same
callback. The results come back in input-position order whatever order the callbacks ran in
(§11.4). A callback answers an `Association` here, but a fresh `Array` or collection of its own
reaches the invoker as well: every callback allocates under its default allocation lease, in the
domain the invoker had selected (§4.3, ADR-018 A9.1), so what it makes is the invoker's once the
collection settles (`ParallelCollectionTest>>testMutableResultsReturnUnderTheDefaultLease`).

## A handle in a mutable cell

When the handle sits in a `var` cell, the collection's one `under:` plan snapshots the cell at
admission (ADR-013) — the corpus form of `snapshotting: #(transformation)`:

```smalltalk
current := transformation.
snapshot := #(1 2) parallelCollect: [ :item | current value: item ] under: #(current).
current := [ :item | item negated ] asSafeCallable.
snapshot.                                                                          "#(3 6)"
```

The plan imports the handle the cell held at admission, never the cell.

## An ordinary block is not data

```smalltalk
block := [ :item | item * factor ].
#(1 2) parallelCollect: [ :item | block value: item ].        "BoundaryViolation"
```

The collection's common captures are validated once at admission, before any callback runs, and
an ordinary closure is refused whatever its binding (§6.8.11, example 9): it would carry its
creator's activation into every callback. Locally the block is still a block —
`#(1 2) collect: [ :item | block value: item ]` answers `#(3 6)`.

`SequenceableCollection >> parallelSort:` is the kernel's own use of this example: the sort block
becomes a safe callable that every slice's callback invokes (ADR-018 F.7).
