# Example 27 — Known-depth and parallelism-budget allocation policies

Spec: §33.6 item 27, §4.22.12.1–4.22.12.3, §4.22.12.5. Executable form:
`corpus/Examples-ProgrammingModel/Example27DelegationPolicies.class.st` (matrix row
E-33.6-27). Run it with `manytalk test --filter Example27`.

## What a depth bounds

The redelegation depth of an allocation lease bounds the lease edges below it (§4.22.12.1) — how
deep the tree of *leases* may grow. It does not bound recursive calls, graph depth, the number of
allocations, siblings or memory: those need their own policies, such as a quota (example 29).
An accepted lease's depth is never extended in place (§4.22.12.2), so the owner chooses it before
the build. The corpus demonstrates the two policies §4.22.12.2 requires, building the same plan —
a complete binary tree of height 3, fifteen nodes — with `TreeBuilder >> build:allocating:`:

```smalltalk
known := self build: plan in: region depth: plan height.     "known depth"
budget := self build: plan in: region depth: 1.              "parallelism budget"
```

where `build:in:depth:` forks one builder under `AllocationRequest into: region named: #growth
redelegationDepth: d`.

## Known depth

The input's structure is known, so the owner authorizes exactly the depth the build needs: the
plan's height. Every builder with children may redelegate, and the depth is never exhausted:
every node is built by a callback process of its own.

```smalltalk
known builders size.        "15"
```

## Parallelism budget

The owner authorizes a depth chosen for the parallelism it wants — here 1, below the eventual
height, which it need not know (§4.22.12.2: "The owner is not required to know the eventual graph
depth merely to authorize a finite amount of structured allocation delegation"). The root builder
builds its two children in parallel callbacks with depth 0; finding no depth left, those build
their subtrees locally, in their own processes and under their own leases (§4.22.12.5, example
28).

```smalltalk
budget builders size.       "3: the root's builder and its two children's"
```

## Same tree

```smalltalk
known shape = budget shape. "true"
```

Every node of both trees belongs to the owner's region. The policies differ in how much
structured parallelism the build uses — and so in how many leases, logical processes and
consolidations it costs — not in what it builds. The remaining depth a builder has is
`remainingRedelegationDepth`, answered to the lease's holder only (§4.22.12.3); creating siblings
does not decrease it, each descendant receiving its own permitted depth.
