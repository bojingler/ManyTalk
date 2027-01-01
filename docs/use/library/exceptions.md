# Exceptions

*Library reference. Learn it first: [7. When something goes wrong](../../learn/07-when-something-goes-wrong.md).
Exact rules: [specification §5.5, §18 and §19](../../../spec/foundation_specification.md).*

Signalling an error, handling it, tidying up, and going on. The protocol is that of standard Smalltalk. New are the restarts, and what
happens when an error leaves its process.

```smalltalk
[ 10 / 0 ] on: ZeroDivide do: [ :error | error return: 0 ]
"=> 0"
```

## Signalling

| Message | What it does |
|---|---|
| `Error signal: 'no paper'` | makes an exception and signals it |
| `Error new signal: 'no paper'` | the same for one that you have made, and perhaps filled, before |
| `Error signal: 'no print' cause: error` | keeps the error that led to this one: `cause` answers it |
| `self error: 'no paper'` | the short form of the first, understood by every object |
| `self assert: [ … ]`, `self assert: [ … ] description: 'why'` | signals `AssertionFailure` unless the block answers `true` |

The text is a `String`. Code that has more to say makes [an exception class of its own](#a-class-of-your-own).

## Handling

`on:do:` evaluates its block. If an exception of the class after `on:` is signalled in it, or of a class below, the block after `do:` runs. This is
the *handler*. It runs before anything is given up, so it can still decide how to go on:

| In the handler | What happens |
|---|---|
| `error return: 3` | the expression with `on:do:` answers 3 |
| `error return` | it answers `nil` |
| *the handler's end* | it answers the value of the last expression |
| `error retry` | the first block runs again, from its beginning |
| `error retryUsing: [ … ]` | this block runs in its place |
| `error resume: 3` | `signal` answers 3, and the program goes on behind it. Only for what [can be resumed](#what-can-be-resumed) |
| `error pass` | the next handler outside gets the exception, as if this one hadn't been there |
| `error outer` | the next handler outside gets it, and if that resumes, its value comes back here. For what can't be resumed it is `pass` |
| `error signal` | the exception is signalled anew, to the handlers outside |
| `error resignalAs: another` | the other exception is signalled at the same place |
| `error invokeRestart: #useValue with: 3` | goes on at a [restart](#restarts) |

```smalltalk
| var tries |
tries := 0.
[ tries := tries + 1.
  tries < 3 ifTrue: [ Error signal: 'not yet' ].
  tries ]
    on: Error
    do: [ :error | error retry ]
"=> 3"
```

```smalltalk
{ [ Error signal ] on: Error do: [ :error | error return ].
  [ Error signal. 3 ] on: Error do: [ :error | error retryUsing: [ 7 ] ].
  [ [ 1 / 0 ] on: ZeroDivide do: [ :error | error pass ] ] on: ZeroDivide do: [ :error | error return: 9 ].
  [ [ Error signal ] on: Error do: [ :error | error resignalAs: Warning new ] ] on: Warning do: [ :error | error class ] }
"=> #(nil 7 9 Warning)"
```

With `outer` a handler asks those outside, and then does something with the answer:

```smalltalk
[ [ (Warning signal: 'low on paper') + 1 ]
    on: Warning do: [ :warning | warning resume: warning outer + 100 ] ]
    on: Warning do: [ :warning | warning resume: 9 ]
"=> 110"
```

- Several classes: `on: ZeroDivide , KeyNotFound do:`. Several handlers: `on: ZeroDivide do: [ … ] on: KeyNotFound do: [ … ]`, where the first that
  fits is taken.
- The handler takes one argument or none. Anything but a block is an error, and it shows only when the handler is needed.
- While a handler runs, an exception signalled in it goes to the handlers outside, not to itself.
- `error isNested` tells whether a handler outside would take the exception too.
- `^` in a handler ends the method, as in every block.

## What you can ask it

| Message | Answers |
|---|---|
| `messageText` | the text of the error |
| `description` | the same, and the class's name if there is no text |
| `class` | the class, for the handlers of an `Error` that treat some errors in another way |
| `cause` | the error that led to it, or `nil` |
| `signalerContext` | the method or block that has signalled, for a log |
| `tag`, `tag: anObject` | whatever you attach to it. It stays in this process |
| `isResumable`, `restarts` | the ways to go on, see below |

```smalltalk
[ #(1 2) at: 5 ] on: Error do: [ :error | { error class. error messageText. error index } ]
"=> #(SubscriptOutOfBounds 'subscript out of bounds: 5' 5)"
```

```smalltalk
[ [ 1 / 0 ] on: ZeroDivide do: [ :error | Error signal: 'no share' cause: error ] ]
    on: Error
    do: [ :error | { error messageText. error cause class. error isResumable. error isNested } ]
"=> #('no share' ZeroDivide false false)"
```

Without a text, `messageText` answers the class's name as a `Symbol`, which equals no string:

```smalltalk
[ Error signal ] on: Error do: [ :error | error messageText ]
"=> #Error"
```

An exception can be kept and asked later, but its signal is over when the handler has ended:

```smalltalk
| kept |
kept := [ Warning signal: 'low' ] on: Warning do: [ :warning | warning ].
kept return: 3
"=> CannotReturn: return: found no running handler of the exception"
```

## Tidying up

| Message | What it does |
|---|---|
| `[ … ] ensure: [ … ]` | the second block runs in any case, after the first, or when the first is left |
| `[ … ] ifCurtailed: [ … ]` | the second block runs only if the first is left before its end |

Both answer the value of the first block. The handler runs first, for the program may still go on. The cleanup runs when it is clear that it
doesn't:

```smalltalk
| log |
log := OrderedCollection new.
[ [ Error signal: 'jam' ] ensure: [ log add: #cleanup ] ]
    on: Error
    do: [ :error | log add: #handler. error return: nil ].
log
"=> an OrderedCollection(#handler #cleanup)"
```

- A cleanup also runs when the process is cancelled.
- An error in a cleanup takes the place of the first one. So write cleanups that can't fail.
- What a `^` in a cleanup does: [Errors and restarts](../language.md#errors-and-restarts).

## If nobody handles it

| Class | What happens |
|---|---|
| `Error` and below | the process ends. Whoever waits for it gets [the error](#when-an-error-leaves-its-process). In the workspace you see its text |
| `Warning` | its text goes to the transcript, and `signal` answers `nil` |
| `Notification`, `Exception` | `signal` answers `nil` |

```smalltalk
{ Notification signal: 'half done'. 3 }
"=> #(nil 3)"
```

A class can have its own `defaultAction`.

## What can be resumed

A `Warning`, a `Notification`, and every exception directly below `Exception`. Of the errors, only these two:

| Error | `resume: 5` means |
|---|---|
| `ZeroDivide` | take 5 as the result of the division |
| `MessageNotUnderstood` | take 5 as the answer. `sendAgain` sends the message once more, after somebody has written the method |

```smalltalk
[ (1 / 0) + 1 ] on: ZeroDivide do: [ :error | error resume: 5 ]
"=> 6"
```

```smalltalk
[ Error signal: 'jam' ] on: Error do: [ :error | error resume: 5 ]
"=> Error: Error is not resumable"
```

A class of your own decides with `isResumable`. Where others may choose how to go on, a restart says more than `resume:`, for it has a name.

## Restarts

A restart is a way to go on that the code around an error offers under a name. The handler, who knows what is wanted, chooses one. Standard
Smalltalk has `resume:` and `retry` alone for this.

```smalltalk
[ #('3' 'x' '5') collect: [ :text |
    [ text asInteger ifNil: [ Error signal: 'no number: ' , text ] ]
        withRestart: #useValue
        do: [ :value | value ] ] ]
    on: Error
    do: [ :error | error invokeRestart: #useValue with: 0 ]
"=> #(3 0 5)"
```

| Message | What it does |
|---|---|
| `[ … ] withRestart: #skip do: [ … ]` | offers `#skip` while the first block runs. If it is chosen, the second block's value is the answer |
| `… withRestart: #skip report: 'Leave it out' do: …` | the same with a text for people |
| `… withRestart: #useValue offering: { #value -> #scalar } do: …` | may be chosen from [outside the process](#choices-for-another-process) too |
| `error restarts` | what is on offer, the innermost first |
| `error hasRestart: #skip` | whether there is one of this name |
| `error invokeRestart: #skip`, `… with: 3`, `… withArguments: { 3. 4 }` | chooses one. The cleanups on the way to it run |

```smalltalk
[ [ Error signal: 'jam' ] withRestart: #skip report: 'Leave it out' do: [ #skipped ] ]
    on: Error
    do: [ :error | error restarts first reportText displayNl. error invokeRestart: #skip ]
"=> Leave it out"
"=> #skipped"
```

`resume:` is a restart too, and its name is `#resume`. A name that isn't on offer, or a wrong number of arguments, leaves everything as it was:

```smalltalk
[ [ Error signal: 'jam' ] withRestart: #skip do: [ nil ] ]
    on: Error
    do: [ :error | error invokeRestart: #useValue ]
"=> RestartSelectionError: no restart #useValue is visible to the signal"
```

## When an error leaves its process

Handlers belong to one process. An error that a child doesn't handle arrives where its result is asked for: at `value` of a
[future](futures.md), and at the end of a [task scope](task-scope.md) or of a [parallel operation](parallel-collections.md). What arrives is a new
exception, made from a description, and the child has ended. So it can't be resumed:

```smalltalk
[ [ 1 / 0 ] future value ] on: ZeroDivide do: [ :error | error resume: 5 ]
"=> ProtectedSemanticsError: a reconstructed exception cannot be resumed"
```

| Where | What arrives |
|---|---|
| `aFuture value`, or the end of a transaction | an exception of the same class, if the class [says how it crosses](../language/classes.md#exceptions-that-cross). ManyTalk's own do |
| `aFuture value`, if the class says nothing | an `IndependentFailure` |
| the end of a [transaction](transactions.md#errors), if the class says nothing | a `TransactionFailure` |
| a task scope | a `ScopeFailure` |
| a parallel operation | a `CollectionFailure`, or a `ReductionFailure` |
| `aFuture awaitOutcome` | no exception but an `Outcome`, which answers `isFailed` and `failureDescription` |

The `cause` of the error stays behind: it is `nil` in the new exception. `failures` of the groups, and `failureDescription`, answer
`FailureDescription`s: facts about an error, without the objects of the child.

```smalltalk
[ #(1 0 2) parallelCollect: [ :n | 12 / n ] ]
    on: CollectionFailure
    do: [ :failure | failure failures collect: [ :each | { each className. each reconstruct messageText } ] ]
"=> #(#(#ZeroDivide 'division by zero'))"
```

| A `FailureDescription` answers | |
|---|---|
| `className`, `tag` | the names of the error's class |
| `messageText` | the text that `signal:` was given, or `nil`. An error that makes its text itself, such as `ZeroDivide`, has none here |
| `fields`, `fieldAt: #key ifAbsent: [ … ]` | the variables that came along |
| `causes` | descriptions of the errors that led to it |
| `reconstruct` | the exception, made anew |

```smalltalk
| outcome |
outcome := [ [ Error signal: 'root' ] on: Error do: [ :error | Error signal: 'top' cause: error ] ] future awaitOutcome.
{ outcome isFailed. outcome failureDescription messageText. outcome failureDescription causes first messageText }
"=> #(true 'top' 'root')"
```

## Choices for another process

A child can go on after an error if somebody outside chooses for it. There are two ways, and both need a restart with `offering:`, which says
what its arguments may be. `ZeroDivide` offers `#resume` so by itself.

**In advance:** an *answer plan* goes along with the child, and chooses at the error. Nobody waits:

```smalltalk
#(1 0 4)
    parallelCollect: [ :n | 12 / n ]
    answering: (AnswerPlan on: ZeroDivide choose: #resume with: { 0 })
"=> #(12 0 3)"
```

`on:` takes a class or several, as in a handler. `onExactly:choose:with:` leaves out the classes below it, and `onEveryExceptionChoose:with:` takes
everything. `… times: 3` makes an entry serve three times, where it serves once otherwise, for each block. `firstPlan , secondPlan` is a plan with
the entries of both, tried in their order. A future takes a plan with `futureAnswering:`, a `Task` with `execute:answering:`, a scope with
`fork:answering:`, a transaction with `atomic:answering:`. More about them: [Answer plans](answer-plans.md).

**When it happens:** a *supervised* child waits at its error until the process that made it has chosen. `RestartOffered` is signalled there:

```smalltalk
| child |
child := [ [ Error signal: 'no price' ]
    withRestart: #useValue
    offering: { #value -> #scalar }
    do: [ :value | value ] ] futureSupervised.
[ child value ] on: RestartOffered do: [ :offered |
    offered answer: #useValue with: 5.
    child value ]
"=> 5"
```

`offered decline` lets the child fail. If nobody handles `RestartOffered`, the child fails as well, and its error arrives. Nobody answers a child for
which nobody waits: ask for its `value`, or for `awaitOutcomeOrOffer`. [Example 33](../../understand/programming-model/33-supervised-child.md) tells
the whole story, with a task scope.

What else a child may take along is a matter of [plans](plans.md).

## A class of your own

```smalltalk
Class {
	#name : #PaperJam,
	#superclass : #Error,
	#instVars : [ 'tray' ],
	#category : 'Office'
}
```

```smalltalk method PaperJam
tray
	^ tray
```

```smalltalk method PaperJam
tray: aNumber
	tray := aNumber
```

```smalltalk method PaperJam
messageText
	^ 'paper jam in tray ' , tray printString
```

```smalltalk
[ PaperJam new tray: 2; signal ] on: PaperJam do: [ :jam | { jam tray. jam messageText } ]
"=> #(2 'paper jam in tray 2')"
```

Outside its process it is an `IndependentFailure`, unless its header [says what goes along](../language/classes.md#exceptions-that-cross).

## The classes

| Class | Signalled when |
|---|---|
| `Exception` | never by ManyTalk: the superclass of all |
| `Notification`, `Warning` | never by ManyTalk: news, and a doubt. The program may go on |
| `Error` | the superclass of the rest |
| `MessageNotUnderstood` | an object has no method for a message. `receiver`, `selector`, `message` |
| `SubscriptOutOfBounds` | there is no element with this number. `index` |
| `KeyNotFound` | a dictionary has no such key. `key` |
| `ZeroDivide` | `dividend` |
| `InvalidArgument` | an argument makes no sense there |
| `AssertionFailure` | `assert:` has found something false |
| `ImmutableError` | something is stored into a value, a constant or a read-only object |
| `CannotReturn` | a `^`, a `return:` or a `resume:` finds the place gone that it should go to |
| `BoundaryViolation`, `InvalidCapture` | something that can't cross was to go into another process: [plans](plans.md) |
| `OwnershipError`, `AccessSuspended` | an object of another process was used, or one that is lent at the moment: [plans](plans.md#lending) |
| `TransactionEffectError` | a transaction was to do what can't be undone: [transactions](transactions.md#what-is-refused-inside) |
| `RestartSelectionError` | there is no such restart |
| `ResourceExhausted` | something is used up: the memory, or the stack of a recursion that never ends |
| `CompilationError` | `Compiler evaluate:` was given a text that doesn't compile |

Those of actors, scopes and shared storages are on [their pages](../library.md#several-things-at-once).

## If you come from Pharo

| In Pharo | Here |
|---|---|
| `[ … ] onErrorDo: [ … ]` | `on: Error do:` |
| `CollectionIsEmpty`, `NotFound`, `DomainError` | `Error`, with a text. So ask with `ifAbsent:`, `ifNone:` or `isEmpty` before |
| `description` is `'Error: jam'` | `'jam'` |
| `messageText` without a text is `''` | the class's name |
| `halt` | not there |

