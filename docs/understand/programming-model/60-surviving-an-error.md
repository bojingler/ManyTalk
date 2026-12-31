# Example 60 — A program that goes on after an error

Spec: §33.6 item 60, §5.4 ("A process that ends by an unhandled exception"), §10.8. Executable form:
`corpus/Examples-ProgrammingModel/Example60SurvivingAnError.class.st` (matrix row E-33.6-60). Run it with
`manytalk test --filter Example60`.

An error that nobody handles ends its process. A program that wants to go on handles it:

```smalltalk
total := [ self compute ] on: Error do: [ :e | e return: nil ]
```

In other Smalltalks one also finds the short form without a handler:

```smalltalk
total
    ^ [ self compute ] ifCurtailed: [ ^ nil ]        "does not save the process"
```

(The first `^` stands outside the brackets. In `[ ^ self compute ] ifCurtailed: [ ^ nil ]` it leaves the
protected block itself, so the second block runs, and the method answers nil even when `compute` succeeds.)

`ifCurtailed:` and `ensure:` run their block *because* something is on its way out. They do not handle it. In
ManyTalk a process that is ending ends, whatever its cleanup blocks do:

| The error of `compute` | The cleanup block's `^ nil` | Then |
|---|---|---|
| Somebody further out handles it: `[ self total ] on: Error do: [ … ]` | is performed | `total` answers nil |
| Nobody handles it | is not performed; the block ends there | the remaining cleanup blocks run once each, and the process ends with the error |

The reason is the error: with the second row otherwise, the program would go on and the error would be
gone. It is the rule of a cancellation (§8.3) and of a transaction that fails (§18.4) as well.

## In a cleanup block

- An error of the cleanup block itself is handled in the block: `[ … ] ensure: [ [ aFile close ] on: Error do:
  [ :e | e return: nil ] ]`. A handler around the whole isn't asked while the process ends.
- What the block calls works as everywhere. A method that it calls returns with `^`.
- An error that the block does not handle takes the place of the first one, which has been reported.

In the workspace of the web tools the short form seems to work: the workspace handles the error itself, so
that it can show it, and the process isn't ending.

## A task scope

The body of `TaskScope run:` that fails has its children cancelled. Nothing in the body lets it go on after
that: not a handler in the body, and not a `^`. The owner itself isn't ending. It goes on if it handles the
failure of the scope, which arrives when the children have settled:

```smalltalk
[ TaskScope run: [ :scope | … ] ] on: ScopeFailure do: [ :e | e return: nil ]
```

A cleanup block of the failing body may signal something itself, a `Warning` say, and a handler outside the
scope may take it. That handler decides how the program goes on: `e return: nil`, a restart and `^ nil` leave
the scope once the children have ended, unless one of them fails.
