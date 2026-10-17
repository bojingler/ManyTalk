# Example 10 — Independent invocation-private cells initialised from one safe-callable template

Spec: §33.6 item 10, §6.9. Executable form:
`corpus/Examples-ProgrammingModel/Example10InvocationPrivateCells.class.st` (matrix row E-33.6-10).
Run it with `manytalk test --filter Example10`.

## Templates, not closures

A safe callable is an immutable template. It carries no live binding to its creator's activation,
which is what makes it safe to hand to another process, a parallel collection or an actor
(examples 8, 9 and 11, later stages): there is nothing to race on.

A block that references a mutable lexical cell of its creator, a temporary that is assigned
somewhere, cannot become a safe callable unless the creator states a capture policy for that
cell (§6.8.3, §6.9.3):

```smalltalk
total := 100.
[ :amount | total := total + amount ] asSafeCallable.                        "InvalidCapture"
template := [ :amount | total := total + amount. total ] asSafeCallableUnder: #(total).
```

Without a policy, construction fails before any handle exists. With the **snapshot** policy,
construction reads the cell once, under the creator's authority, and records the value in the
template (§6.9.4). The policy is the capture plan, passed as the one `under:` argument of the
operation (ADR-013; the specification writes `asSafeCallableSnapshotting: #(total)`, §6.9.1):
`#(total)` is the shorthand for `CapturePlan snapshotting: #(total)`, and `total` is declared
`| var total |`, a mutable cell (ADR-012).

## One template, one fresh cell per invocation

Every invocation starts from the template with its own invocation-private mutable cell initialised
from the recorded value:

```smalltalk
template value: 5.        "105"
template value: 7.        "107, not 112"
total.                    "100: the creator's cell is untouched"
total := 0.
template value: 1.        "101: the creator's later assignment does not reach the template"
```

Two invocation environments can be alive at the same time. A callable that answers closures gives
each closure the cell of the invocation that created it:

```smalltalk
accumulator := [ [ :amount | total := total + amount. total ] ] asSafeCallableUnder: #(total).
first := accumulator value.  second := accumulator value.
first value: 1.   "1"      first value: 2.    "3"
second value: 10. "10"     first value: 3.    "6"      second value: 10.  "20"
```

Snapshot capture is shallow: it records a reference or an immediate value and copies nothing.
Snapshotting a reference to a process-owned object neither copies nor shares that object; moving
mutable data uses the ownership-transfer protocol, not the lexical binding.

## The other policies

A *live shared binding* goes through an explicit shared-cell protocol (example 11, stage 2); a
*borrowed binding* is reachable only under an accepted scoped lease covering it (stage 4). Both are
explicit; the minimum model never relocates a lexical cell out of a live activation implicitly.
