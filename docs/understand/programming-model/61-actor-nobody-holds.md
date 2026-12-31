# Example 61 — An actor that nobody holds, and one in a global binding

Spec: §33.6 item 61, §4.12.4 ("Collection of actors"), §15.7. Executable form:
`corpus/Examples-ProgrammingModel/Example61AnActorNobodyHolds.class.st` (matrix row E-33.6-61). Run it with
`manytalk test --filter Example61`.

```smalltalk
total := ((Actor spawn: ExampleClerk with: spec) reference request: #enter: with: 12) value.

Smalltalk at: #ExampleNightClerk put: (Actor spawn: ExampleClerk with: spec) reference.
```

| | The first clerk: let go | The second: in a global binding |
|---|---|---|
| Its request | runs to its end and is answered | the same |
| Afterwards | nothing can reach it. A collection may take it, with its state | stays, however long nobody uses it |
| Its end | no termination: no code runs, and nothing is reported | when it is terminated |

An actor that is working is never collected, whether anybody holds it or not: a turn that waits, and a
message that has been accepted, keep it. So letting an actor go loses no work.

**What a program may rely on.** The specification permits this collection and requires it of no
implementation. ManyTalk collects such actors, also several that hold only one another. When it does isn't
fixed. Therefore:

- An actor that is to be there later is kept: in a global binding, or in the state of a process or of an
  actor that is itself kept. A weak reference keeps nothing.
- An actor whose end must release something, a connection say, is terminated through its control handle, or
  by itself with `Actor currentControl close`. Nothing runs when a collection takes it.
