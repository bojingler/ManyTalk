# 10. Your own application, with tests

*Learn, for whoever begins with ManyTalk. About thirty-five minutes. You need: [9. Actors](09-actors.md). Next:
[11. Working with Claude Code](11-working-with-claude-code.md).*

You keep your code in files, run it and test it.

## A folder

Leave ManyTalk running. In a second terminal, in the same folder, type:

```console
$ ./manytalk new ../bank
Made ../bank: the project Bank, with the packages Bank and Bank-Tests.
To write in it:  …
To run it:       …
To test it:      …
```

This [project](../use/glossary.md#project) has a package for your program and one for its tests.

## Your class, in files

Take your `Account` along. (If it is gone: [step 2](02-your-first-class.md).) In the browser select it, press **Class ▾**, **Export as Tonel** (a class as text) and **Copy**. With a text editor, save this as plain text: `bank/src/Bank/Account.class.st`.

Then type `stop` in the first terminal. What is only in the image is lost now. Close the old page, and start again with your
project:

```sh
./manytalk serve --project ../bank --open
```

The bottom line now names the file that each **Save** has written. Select `Account`, *as yet unclassified* and
`withdraw:`, and let nobody take more than there is:

```smalltalk method Account
withdraw: anAmount
	anAmount > balance ifTrue: [ Error signal: 'not enough money' ].
	balance := balance - anAmount
```

## Run it

A program needs a beginning. Press **Class** beside **Instance**, and make a method of the class itself:

```smalltalk method Account class
demo
	| account |
	account := self new deposit: 50; withdraw: 20.
	Transcript show: 'There are ' , account balance printString , ' left.'; cr
```

In the second terminal:

```console
$ ./manytalk run --project ../bank --eval 'Account demo'
manytalk run: built …
There are 30 left.
Account
```

The answer comes last. `self` is the object whose method is running, here the class.

## Test it

Select the package `Bank-Tests`, and make a class in it:

```smalltalk
Class {
	#name : #AccountTest,
	#superclass : #TestCase,
	#category : 'Bank-Tests'
}
```

Press **Instance** again. Each method whose name begins with `test` is a test:

```smalltalk method AccountTest
testDeposit
	self assert: 50 equals: (Account new deposit: 50; balance)
```

```smalltalk method AccountTest
testNoDebts
	self should: [ Account new withdraw: 1 ] raise: Error
```

```console
$ ./manytalk test --project ../bank
manytalk test: built …
Bank-Tests.AccountTest>>testDeposit ... ok
Bank-Tests.AccountTest>>testNoDebts ... ok
2 tests: 2 passed, 0 failed, 0 errors, 0 skipped …
```

In the workspace, `AccountTest run` runs them.

## Without `--eval`

Change the `#run` line in `bank/project.st`:

```smalltalk project.st
#run : 'Account demo'
```

```console
$ ./manytalk run --project ../bank
manytalk run: built …
There are 30 left.
Account
```

## Try it yourself

Test that a withdrawal leaves the rest.

<details><summary>One way</summary>

```smalltalk method AccountTest
testWithdraw
	self assert: 30 equals: (Account new deposit: 50; withdraw: 20; balance)
```

</details>

## What you know now

- A project is a folder with your classes as files, for `run` and `test`.

*Look it up: [projects](../use/cli.md#application-projects), [`run`](../use/cli.md#run), [`test`](../use/cli.md#test).*
