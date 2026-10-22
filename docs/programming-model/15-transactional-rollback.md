# Example 15 — Transactional recursive-construction failure discarding the corresponding allocation graph

Spec: §33.6 item 15, §4.22.9, §4.22.11, §20.1, §20.3, §20.4, §20.8. Executable form:
`corpus/Examples-ProgrammingModel/Example15TransactionalRollback.class.st` (matrix rows E-33.6-15
and R-4.22.11-02, the transactional rollback of §4.22.11's required pattern). Run it with
`manytalk test --filter Example15`.

## TreeBuilder inside a transaction

[Example 12](12-recursive-construction.md)'s `TreeBuilder` builds a tree in parallel callbacks,
each under a default allocation lease, without an allocation plan. Here the owner runs the same
construction inside `Transaction atomic:`, in its own region, and installs the result into a
holder node the region held before:

```smalltalk
Transaction atomic: [
    region allocateDuring: [
        holder childAt: 1 put: (Example15TransactionalRollback build: plan) ] ]
```

`build:` is `TreeBuilder class >> build:` with two statements added for the example:

```smalltalk
build: plan
    | node |
    node := ExampleTreeNode new.
    node payload: plan payload.
    node children: (plan children parallelCollect: [ :childPlan |
        Example15TransactionalRollback build: childPlan ]).
    self built: plan.        "note the node; the builder of #b2 then signals an Error"
    ^ node
```

The note is a checkpoint arrival (`Checkpoint reach:`), recorded at once and never rolled back, so
the test can tell afterwards which builders got as far as their node.

Inside a transaction every callback of a transaction-compatible `parallelCollect:` is a closed
child transaction (§20.1), and a callback that runs a `parallelCollect:` of its own becomes the
parent of a nested family (ADR-020 H.6): every level's callbacks are closed children of their
invoker. Each still allocates under its default allocation lease, which inside a transaction is a
transaction-local grant (ADR-020 H.2, H.5). Allocation-lease ancestry does not replace transaction
ancestry (§4.22.9): a callback's allocations are part of its contribution, and they survive only
through its validated, established success.

## A failure no level handles

The plan is `#root` with `#a` (`#a1`, `#a2`) and `#b` (`#b1`, `#b2` (`#b21`, `#b22`)). The builder
of `#b2` fails after building its subtree. Nobody handles it, and §4.22.9's list plays out level by
level:

1. `#b21` and `#b22` succeed; their established successes merge into `#b2`, nodes included.
2. `#b2`'s builder fails. Its established failure discards its whole contribution: its own node —
   "failure or cancellation discards that child's allocations and mutations" — and the nodes of
   `#b21` and `#b22` — "descendant successes merged into a subsequently aborted child are also
   discarded".
3. `#b`'s collection fails, and `#b`'s builder with it: the same two discards, for `#b`'s node and
   `#b1`'s, merged into `#b` before.
4. The root's collection fails, and the root builder: the `CollectionFailure` crosses the
   transaction, which aborts all its tentative contributions (§20.8) — `#a`'s subtree, merged
   into the transaction, among them. The holder's slot is never written.

```smalltalk
failure := [ Transaction atomic: [ ... ] ] on: TransactionFailure do: [ :e | e return: e ].
failure tag.                          "#CollectionFailure"
self builtPayloads.                   "#a1 #a2 #a #b1 #b21 #b22 #b2, in some order"
holder payloads.                      "#(#holder)"
```

Seven builders built their nodes; none of the nodes survived. The region holds nothing new, and a
collection of the heap afterwards (`RuntimeDiagnostics collectGarbage`) finds nothing that refers
into the discarded storage. A `CollectionFailure` has no escape schema, so the handler outside
receives a `TransactionFailure` tagged with its class name (§19.8).

## Into another region, through explicit leases

The second test is the construction of §4.22.11's second demonstration — another region of the
owner, an explicit root lease and explicit descendant requests (`TreeBuilder class >>
build:allocating:`) — inside a transaction. The owner cannot fork a builder there (a task scope is
refused in a transaction, §10.6), so a one-position `parallelCollect:` grants the root builder its
lease:

```smalltalk
Transaction atomic: [
    #(1)
        parallelCollect: [ :i :authority |
            Example15TransactionalRollback
                build: plan allocating: (authority allocationNamed: #growth) ]
        under: (AllocationRequest into: region named: #growth) ]
```

Every builder gives its callbacks descendant leases of their own, `AllocationRequest fromLease:
growth named: #growth`; inside the transaction all of them are transaction-local. The rollback is
the same, and every explicit lease has returned afterwards.

## The contrast with example 14

[Example 14](14-partial-progress.md) is the ordinary counterpart: a builder that fails leaves the
nodes it installed in the owner's graph, and every lease consolidates into the owner's (§4.22.8).
Inside a transaction a failed builder's subtree is discarded with it, its merged descendants'
included, and an abort discards the rest. Neither form is wrong; they are different contracts,
chosen by writing `Transaction atomic:` or not.

## About the plan's shape

The failing builder is the last of its collection, and its parent the last of the root's. An
established failure triggers the cancellation of the unfinished siblings (§20.7); every earlier
sibling is established before it, so none is cancelled, and the same seven builders build their
nodes in every permitted schedule.
