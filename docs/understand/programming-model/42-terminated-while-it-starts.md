# Example 42 — An actor that is terminated while it starts

Spec: §33.6 item 42, §15.12.3. Executable form:
`corpus/Examples-ProgrammingModel/Example42TerminatedWhileItStarts.class.st` (matrix row E-33.6-42). Run it
with `manytalk test --filter Example42`.

`Actor createWith:arguments:` answers as soon as the actor exists. Its initializer runs in the actor's first
turn, which may begin later. So whoever terminates the actor at once doesn't know how far the initializer has
come:

| What came first | `creation initialization` |
|---|---|
| The termination, before the initializer began or while it waited | cancelled |
| The initializer returned | complete, with the actor's reference |

In both cases the actor ends, and a later send signals `ActorUnavailable`. A request that it had accepted and whose
turn has not begun fails with `ActorTerminated`. The handle doesn't fail, since nothing has gone wrong; it
fails only if the initializer does, or a cleanup of its cancellation.

Ask such a handle for its outcome, `creation initialization awaitOutcome`, and not for its value. Whoever must
know whether the initializer has begun lets it say so itself, in shared storage for example.
