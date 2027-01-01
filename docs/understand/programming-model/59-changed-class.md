# Example 59 — A class that gains an instance variable while its instances are elsewhere

Spec: §33.6 item 59, §28.3 ("Layout modification of identity classes"). Executable form:
`corpus/Examples-ProgrammingModel/Example59ChangedClass.class.st` (matrix row E-33.6-59). Run it with
`manytalk test --filter Example59`.

```smalltalk
Behavior primReshape: {
	#layoutEpoch -> RuntimeDiagnostics layoutEpoch.
	#classes -> { { ExampleCrate. #(#label #weight) } } }.
```

| A crate | At the change | Afterwards |
|---|---|---|
| lent exclusively to a child | has the variable `weight`, holding `nil` | the child reads and writes it. The owner's access signals `AccessSuspended` until the crate has returned |
| a member of a unit in escrow | the same, although nobody may access it | whoever claims it finds `nil` there |
| the program's own | the same | the same object, with its label |

**The class decides, and no instance.** Whoever changes a class needs no authority over its instances and
gets none. An instance that is lent, sealed or in another process's region doesn't delay the change, and it
is changed in the same event as all others. Nobody ever sees some crates with the variable and some without.

**What a program does about it.** No method of an instance runs on account of the change. So a program that
needs a weight everywhere fills it in itself, each owner for its own crates, or treats `nil` as "not
weighed yet".
