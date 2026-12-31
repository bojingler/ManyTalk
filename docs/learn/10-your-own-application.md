# 10. Your own application, with tests

*Learn, for whoever begins with ManyTalk. About thirty-five minutes. You need: [9. Actors](09-actors.md). Next:
[11. Working with Claude Code](11-working-with-claude-code.md).*

In this step you keep your code in files, run it and test it.

## A folder

Leave ManyTalk running. In a second terminal, in the same folder, type:

```console
$ ./manytalk new ../bank
Made ../bank: the project Bank, with the packages Bank and Bank-Tests.
To write in it:  ./manytalk serve --project ../bank --open
To test it:      ./manytalk test --project ../bank
```

The new folder is a [project](../use/glossary.md#project), with a package for your program and one for its tests.

## Your class, in files

Take your `Account` along. (If it is gone, make it again: [step 2](02-your-first-class.md).) In the browser select it, press **Class ▾**, **Export as Tonel** (a class as text) and **Copy**. With a text editor, save this as plain text in `bank/src/Bank`, as `Account.class.st`.

Then type `stop` in the first terminal. What is only in the image is lost now. Close the old page, and start again with your
project:

```sh
./manytalk serve --project ../bank --open
```

The line at the bottom now names the file that each **Save** has written. Select `Account`, *as yet unclassified* and
`withdraw:`, and change it, so that nobody takes more than there is:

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
manytalk run: built ../bank/build/Bank.mtimage from …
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
manytalk test: built ../bank/build/Bank.mtimage from …
Bank-Tests.AccountTest>>testDeposit ... ok
Bank-Tests.AccountTest>>testNoDebts ... ok
2 tests: 2 passed, 0 failed, 0 errors, 0 skipped …
```

`AccountTest run`, printed in the workspace, runs them inside the image.

## Try it yourself

Write a test that a withdrawal leaves the rest.

<details><summary>One way</summary>

```smalltalk method AccountTest
testWithdraw
	self assert: 30 equals: (Account new deposit: 50; withdraw: 20; balance)
```

</details>

## What you know now

- A project is a folder with your classes as files. `run` and `test` work from them.

*Look it up: [projects](../use/cli.md#application-projects), [`run`](../use/cli.md#run), [`test`](../use/cli.md#test).*
