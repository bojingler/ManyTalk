# An evaluation that waits at its error

`evaluate` with `waitAtError: true` does not end at an error that leaves a choice. It answers at once,
no tool error, with `waiting`; the evaluation stands where it failed, nothing unwound, until
`answer_evaluation` says how it goes on, and that answers as `evaluate` does: the value, the
failure, or `waiting` again. Both tools and their arguments: [tools.md](tools.md).

## When to ask for it, and when not

Ask when starting over costs something: a long computation, objects built by hand, an effect that must
not happen twice; when you develop by running, so that each missing method is saved where it was
missed; when the code offers restarts and you want to know which.

Leave it out, which is the default, for everything else. A plain `evaluate` answers the same error with
the same stack and leaves the workspace free. In particular leave it out

- for a probe that you can simply run again;
- for an error inside a transaction: the work is undone before anybody is asked (§18.2), so only the
  restarts outside the transaction are left;
- where the evaluation has lent to parallel activities of its own what others need (below);
- when you do not mean to answer soon: tests, long unattended work.

An error with nothing to choose (an `Error signal:` without a restart around it) ends the evaluation at
once, as without `waitAtError`.

## The loop: a missing method

Evaluate, read `waiting`, save the method in the same workspace, send the message again. The work done so
far is kept: here the sum goes on in the middle of its loop.

```tools run
evaluate {"source": "#(2 3) inject: 0 into: [ :sum :n | sum + (Square side: n) perimeter ]", "waitAtError": true}
=> The evaluation waits under number 1: Message not understood: perimeter
=>   in Square >> doesNotUnderstand:, …
=>   in UndefinedObject >> DoIt [] in a block, line 1: #(2 3) inject: 0 into: [ :sum :n | sum + «(Square side: n) perimeter» ]
=> It stands at the error, nothing unwound, until answer_evaluation { workspace, number: 1, choice } says how it goes on; in …
=>   choice "value", 1 argument — it takes the place of what failed
=>   choice "sendAgain" — the message once more: save the missing method first (save_method)
=>   choice "giveUp" — the evaluation ends with its error
save_method {"class": "Square", "side": "instance", "source": "perimeter\n\t^ side * 4", "category": "measuring", "base": "absent"}
=> {"base":"m…
answer_evaluation {"number": 1, "choice": "sendAgain"}
=> 20
=> (a SmallInteger)
```

- The message is looked up from the receiver's class. An object keeps the class version it has: save
  the method on the class (`save_method`); a method of a new version (`newVersion: true`) does not reach
  an object of the old one, and the evaluation waits again.
- `sendAgain` is false for a failed send to `super`, and once the class has the method.
- Saving a *changed* method does not change the activation that stands on the stack. Give up and
  evaluate again when the method that failed was itself wrong.

## The choices

| `choice` | Offered when | Arguments | What happens |
|---|---|---|---|
| `restart` | it is in `restarts` | `restart`, its name; as many values as its `parameterCount` | the restart's block runs, and its value is that of its `withRestart:do:` |
| `value` | `resumable` (a division by zero, a message not understood) | one value | the value takes the place of what failed |
| `sendAgain` | `sendAgain` | none | the message is sent once more to the same receiver |
| `giveUp` | always | none | the evaluation ends with its error, as without `waitAtError` |

A value is typed in or is an object that the workspace holds. `sources` holds literals, each a number or
a String as Smalltalk writes it, with its own quotes inside (`"42"`, `"'a text'"`, not `"a text"`); `handles` holds handles; with several arguments
`null` in one holds the place of a value in the other. **Nothing is evaluated**: an expression is
refused. While the evaluation waits you cannot make an object in its workspace either, so make what you
may need before.

```tools run
evaluate {"source": "[ #(3 0) collect: [ :n | 6 / n ] ] withRestart: #skip report: 'Answer nothing' do: [ #() ]", "waitAtError": true}
=> The evaluation waits under number 1: division by zero
=>   choice "restart", restart "skip", no arguments — Answer nothing
evaluate {"source": "3 + 4"}
=> evaluationWaiting: not run: an evaluation of this session waits at its error, under number 1, …
=>   choice "restart", restart "skip", no arguments — Answer nothing
answer_evaluation {"number": 1, "choice": "value", "sources": ["3 + 4"]}
=> badRequest: the source 3 + 4 is neither a number nor a String. …
answer_evaluation {"number": 1, "choice": "value", "sources": ["7"]}
=> #(2 7)
answer_evaluation {"number": 1, "choice": "giveUp"}
=> evaluationNotWaiting: no evaluation of this session waits under number 1: …
```

## `waiting`

`number` (what `answer_evaluation` names; each wait of a workspace has its own), `text` and `stack` of the
error, `restarts` (`name`, `text`, `parameterCount`, the innermost first; at most 32, the rest counted in
`restartsOmitted`), `resumable`, `sendAgain`, `borrows`, `secondsLeft`, and `note` when the image's limit
is no usable number. One evaluation waits 20 times at most, then ends at its next error.

Have you lost the reply, after a compaction for instance? Every refusal below carries `waiting` and names
the choices, and `image_info` lists it under the workspace.

## What it holds while it waits

- **Its workspace.** `evaluate`, `inspect`, `release`, `run_tests` and the `regions` view of
  `diagnostics` are refused `evaluationWaiting` there. Browsing, the code tools and every
  other workspace go on: to try something meanwhile, open a second workspace. The workspace is busy, so
  it is not closed for being idle.
- **What it has lent** to parallel activities of its own that have not ended: `borrows` counts it. They
  keep it, and everybody else who uses it gets `AccessSuspended` until the evaluation goes on. Answer
  such a wait first, or give up.
- No transaction, no worker, and no call: nothing of yours runs on.

## What ends the wait

One of these, whichever comes first:

- a choice that fits. One that does not is `badRequest`, and the evaluation waits as before;
- the time, `secondsLeft`, 600 seconds at the start: the evaluation gives up. The limit is the image's
  global `EvaluationWaitSeconds`. It is the user's to set, in the browser's workspace
  (`Smalltalk at: #EvaluationWaitSeconds put: 1800`); an evaluation of yours that sets it is refused
  with `CodeChangeConflict`;
- `cancel_evaluation`, `close_workspace`, the user's **Cancel…** in the browser's Processes view, the
  end of the server.

An answer after that is `evaluationNotWaiting`. It has `ended`, how the evaluation ended, as soon as it has: a
cleanup (`ensure:`) may take a moment longer than the wait. Evaluate again.
When Claude Code cancels a call that runs the evaluation, the evaluation ends with it; a cancel of
`evaluate` after its reply, or of another call, leaves it waiting.

`timeoutSeconds` of `evaluate` counts until the reply that it waits, that of `answer_evaluation` for what
runs after the choice; the wait counts for neither.

## The user and other writers

- The user may be at the browser of the same image, sees that the workspace evaluates, and can cancel
  it. They cannot choose for you: only `answer_evaluation` with the workspace's handle can.
- When they change code that the workspace has read, `answer_evaluation` is held as `evaluate` is:
  `dependenciesChanged`, the evaluation still waiting. Read the notices, decide again, and answer
  again. `giveUp` is never held.
- When the choice is the user's to make, tell them what waits, the choices and the time left. Never
  leave an evaluation waiting that you no longer need: give up.
- Each choice taken is a line of the change journal.
