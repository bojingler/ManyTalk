# Example 50 — `outer` and `pass` under a handler that resumes

Spec: §33.6 item 50, §5.5.5. Executable form:
`corpus/Examples-ProgrammingModel/Example50OuterAndPass.class.st` (matrix row E-33.6-50). Run it with
`manytalk test --filter Example50`.

```smalltalk
[ [ | stock |
    stock := Warning signal: 'stock is low'.
    stock + 1 ]
        on: Warning
        do: [ :low | low outer * 10 ] ]        "or: low pass"
            on: Warning
            do: [ :low | low resume: 12 ]
```

Both forward the exception to the enclosing handler, which resumes it with 12:

| | `outer` | `pass` |
|---|---|---|
| The 12 arrives | at the `outer` expression, in the forwarding handler | at the signal expression |
| The forwarding handler | continues, and its value 120 is the value of its `on:do:` | does not continue |
| The protected block | does not continue | continues with `stock` = 12 and answers 13 |

With `outer` a handler asks the enclosing handler and then decides itself. It may still `resume:` the
signal with the answer or with another value. With `pass` it hands the exception over, so what it
wants to do itself comes before the `pass`.
