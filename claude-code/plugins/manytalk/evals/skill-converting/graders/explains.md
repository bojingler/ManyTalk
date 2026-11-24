---
type: llm
---

PASS if the reply moves the class under IdentityObject (not Object), and replaces the lazily
initialised class variable with a ManyTalk form: a constant bound by the class-side initialize, or
a `once` class variable whose first reader computes it (`'once Default := [ self new ]'` or
equivalent), noting that class-side state is sealed after initialisation; mentioning
`manytalk convert` or `#classVariables : #classic` as a step is a plus, not required.
FAIL if it keeps `Object` as the superclass or keeps the `ifNil:` assignment to a class variable
outside initialisation as the final form.
