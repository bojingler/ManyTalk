# Example 55 — A process-local binding whose rule has an external effect

Spec: §33.6 item 55, §6.4 ("Initialization rules of process-local bindings"), §16.6. Executable form:
`corpus/Examples-ProgrammingModel/Example55RuleWithAnEffect.class.st` (matrix row E-33.6-55). Run it
with `manytalk test --filter Example55`.

```smalltalk
generator := ProcessLocal fresh: [ Random new ].
generator value
```

A process runs the rule itself, when it first reads the binding, as ordinary code at the place of
the read. `Random new` asks the operating system for entropy, which is an external effect.

| The first read | The rule | The binding |
|---|---|---|
| outside a transaction | completes | holds the generator |
| inside a transaction | is refused: `TransactionEffectError`, signalled inside the rule, before the effect | is still uninitialized |

The refusal is an exception like any other. The transaction may handle it and commit, and the next
read runs the rule again. Outside a transaction that read succeeds.

So the same program works or fails with the place of its first read. Read such a binding once before
the transaction, or give it a rule without an external effect.

The rule of a write-once binding is stricter. Another process may see its value, so it may do only
what a transaction may do, wherever the first read happens (§4.9.5).
