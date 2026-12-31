# Example 45 — A copy that fails, and a hook that fails after a copy

Spec: §33.6 item 45, §28.2 ("Ordinary copies"). Executable form:
`corpus/Examples-ProgrammingModel/Example45CopyThatFails.class.st` (matrix row E-33.6-45) with the
fixture `ExampleDraft`. Run it with `manytalk test --filter Example45`.

`shallowCopy` is a field-for-field copy. It reads the fields, validates each one for the domain where
the copy would lie, and then makes one allocation with its contents in place. `copy` is `shallowCopy`
followed by the hook `postCopy`, an ordinary method sent to an object that exists.

`ExampleDraft >> postCopy` enters the copy in an archive, gives it lines of its own, and refuses a
draft without lines:

| | A shared region is selected | The process's own domain |
|---|---|---|
| The field-for-field copy | fails with `BoundaryViolation`: the draft's collections are not admissible in shared storage | succeeds |
| The hook | is not sent | enters the copy in the archive, then signals |
| `copy` | answers nothing | answers nothing |
| The object | does not exist | exists: a complete, ordinary draft, which the archive holds |

A failed `shallowCopy` leaves nothing to repair. A failed `copy` may leave an object behind, if its
hook told somebody about it. So a hook makes its checks first and hands the copy on last.
