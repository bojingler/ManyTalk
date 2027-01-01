# Errors and restarts

*Understand: why it works like that. How to write it: [7. When something goes wrong](../learn/07-when-something-goes-wrong.md) and
[Exceptions](../use/library/exceptions.md). Exact rules:
[specification §5.5, §18 and §19](../../spec/foundation_specification.md).*

You read a file with a thousand lines. In line 700 somebody has written `x` where a number should be. What now?

The method that reads the line knows what is possible: leave the line out, take another number, give up. Only it doesn't know what
is wanted. You, who have called it, know that. A statistic can do without a line, and a bill can't. But you are far away, and have
never heard of line 700. Nearly everything about errors in ManyTalk comes from the wish to bring these two together.

## Before anything is given up

In Java, Python or C++ an error first clears the way to its handler. When the handler begins, the reading method is gone, and with
it the 699 lines that were right. The handler can report, or begin again from the start.

Smalltalk asks first. The handler runs on top of everything, while line 700 is still at work and waits for what comes of it:

![On the left all calls above your method are gone before the handler decides. On the right the handler runs on top of them, and line 700 can go on.](images/handler.svg)

This costs little: whoever has an error can wait a moment. And it costs a habit: when the handler runs, no `ensure:` has run yet.
A file is still open, and a list may be half changed. First the decision, then the tidying up.

## A name for each way out

Standard Smalltalk has `resume:` for going on, with a value in the place of the error. It doesn't say what the value will be used
for, and there is only one. Common Lisp has solved that better: the code around an error offers *restarts*, each with a name, and
the handler chooses one.

```smalltalk
Class {
	#name : #Import,
	#superclass : #IdentityObject,
	#category : 'Shop'
}
```

```smalltalk method Import class
numberIn: aString
	^ [ aString asInteger ifNil: [ Error signal: 'no number: ' , aString ] ]
		withRestart: #useValue
		offering: { #value -> #scalar }
		do: [ :value | value ]
```

```smalltalk method Import class
numbersIn: someStrings
	^ someStrings collect: [ :each | self numberIn: each ]
```

The reading knows the way out and doesn't choose. Two callers choose, each in its own way, and the import stays as it is:

```smalltalk
| lines statistic bill |
lines := #('7' 'x' '12').
statistic := [ Import numbersIn: lines ]
    on: Error
    do: [ :error | error invokeRestart: #useValue with: 0 ].
bill := [ Import numbersIn: lines ]
    on: Error
    do: [ :error | error return: error messageText ].
{ statistic. bill }
"=> #(#(7 0 12) 'no number: x')"
```

Without this the import would need a parameter for each thing that can go wrong, or it would decide by itself, which is worse.

## When the error is in another process

Now a hundred children read a hundred files. One finds an `x`. Your handler can't run on top of it: it is another process,
perhaps on another processor, and its objects [belong to it](ownership.md). You are busy, or you wait for somebody else. So not
you go there. The decision goes, and for that it has to be something that can travel: a name and a few values. There are two ways.

**You know beforehand what you want.** Then give it along, as a plan. The child reads it at the error, and nobody waits for
anybody:

```smalltalk
#(#('7' 'x') #('12')) asArray
    parallelCollect: [ :lines | Import numbersIn: lines ]
    answering: (AnswerPlan on: Error choose: #useValue with: { 0 })
"=> #(#(7 0) #(12))"
```

**You want to see it first.** Then the child is *supervised*: it stops at its error, holds everything, and asks. That is more, and
it has a price: somebody has to be there. Who starts such a child and never looks at it, keeps it waiting.
[Example 33](programming-model/33-supervised-child.md) tells how it goes.

In both cases only what was offered can be chosen, and `offering:` says what may come along. So nobody reaches into the work of
another process from outside. Restarts that cross from one process to another are ManyTalk's own, as far as we know.

## What is lost on the way

If nobody has chosen, the child ends, and its error arrives where you ask for the result. What arrives isn't the exception. It is
a new one, made after a description: the class, the text, and the variables that the class has declared for it.

| Lost | Why |
|---|---|
| the way back: `resume:` and the restarts | the work that could go on has ended |
| the objects that the exception knew | they belonged to the child, or have been taken back with its transaction |
| what the exception would answer by a method | nothing of the program runs for the description. A method could fail, or wait, at the worst moment |
| the cause of the cause, in the exception itself | it stands in the description: `failureDescription causes` |

It is the same at the end of a [transaction](transactions.md), and for the same reason: what has been taken back can't be handed
out. If something matters to whoever gets the error, put it into the error as a number or a text.
[Exceptions that cross](../use/language/classes.md#exceptions-that-cross) shows how a class declares it.

Not everything is lost. The description also says which restarts were on offer, so that the next attempt can go along with a plan.

## Where it still hurts

- **Somebody has to offer.** A restart is only there if the author of the method has thought of it. ManyTalk's own library offers
  few.
- **A name is a promise.** Nobody checks before the error that `#useValue` is meant as you think, or that it is there at all.
- **Two habits at once.** In the same process you get the error itself, and from another one a copy that can do less. One notices
  it at the first `resume:`.
- **The text may be missing.** A description has the text that was given to `signal:`, and not one that the class makes itself.
  The exception made after it has it again.

## Where the ideas come from

Lisp and Smalltalk have both asked first for a long time. Kent Pitman has told how the restarts came about, and why it is worth
keeping three things apart: to signal, to handle, and to go on. Most languages have decided against it. Giving up first is simpler
to build and to explain, and enough for many programs. [Credits](../../CREDITS.md) names the works.

**Before:** [Transactions](transactions.md) · **Back to** [the documents](../README.md#understand)
