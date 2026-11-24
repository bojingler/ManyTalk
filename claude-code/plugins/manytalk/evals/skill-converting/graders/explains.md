---
type: llm
---

PASS if the reply moves the class under IdentityObject (not Object) and replaces the lazily
initialised class variable with a ManyTalk form that can hold a mutable identity object such as a
Registry: a `local` class variable whose first reader in each process makes its own default
(`'local Default := [ self new ]'`), or an actor that owns the one registry every process shares;
or it makes Registry a value class and only then uses a `once` class variable. It notes that
class-side state is sealed after initialisation. Mentioning `manytalk convert` or
`#classVariables : #classic` as a step is a plus, not required.
FAIL if it keeps `Object` as the superclass, keeps the `ifNil:` assignment to a class variable as
the final form, or stores a mutable Registry instance in a `once` variable, a `var` or a constant
shared by every process (the image refuses it with BoundaryViolation).
