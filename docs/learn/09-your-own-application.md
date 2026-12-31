# 9. Your own application, with tests

*Learn, for whoever begins with ManyTalk. About fifteen minutes. You need: [8. Actors](08-actors.md). Next:
[10. Working with Claude Code](10-working-with-claude-code.md).*

In this step you keep your code in files, and test it with one command.

## A folder

Leave ManyTalk running. Open a second terminal in the same folder as the first, and let ManyTalk make a folder for your
program beside it:

```console
$ ./manytalk new ../bank
Made ../bank: the project Bank, with the packages Bank and Bank-Tests.
To write in it:  ./manytalk serve --project ../bank --open
To test it:      ./manytalk test --project ../bank
```

The folder is a [project](../use/glossary.md#project). `project.st` names it, and `src` has two packages, still without
classes: one for your program and one for its tests.

## Your class, in files

Take your `Account` along. In the browser, select it, press **Class ▾**, **Export as Tonel** and **Copy**. With a text
editor, save the text in `bank/src/Bank` as `Account.class.st`. Then type `stop` in the first terminal, and the second
line from above:

```sh
./manytalk serve --project ../bank --open
```

If `Account` is gone already, make it again now, in the package `Bank`, as in [step 2](02-your-first-class.md).

From now on the line at the bottom names the file that each **Save** has written. These files are your program. Each start
makes the image from them.

This time nobody can withdraw more than there is:

```smalltalk method Account
withdraw: anAmount
	anAmount > balance ifTrue: [ Error signal: 'not enough money' ].
	balance := balance - anAmount
```

## Its tests

Select the package `Bank-Tests`, and make a class in it, with another superclass than `Account`:

```smalltalk
Class {
	#name : #AccountTest,
	#superclass : #TestCase,
	#instVars : [ ],
	#category : 'Bank-Tests'
}
```

Each method whose name begins with `test` is a test:

```smalltalk method AccountTest
testDeposit
	self assert: 50 equals: (Account new deposit: 50; balance)
```

```smalltalk method AccountTest
testNoDebts
	self should: [ Account new withdraw: 1 ] raise: Error
```

`self` is the object whose method is running, here the test.

## Run them

In the second terminal:

```console
$ ./manytalk test --project ../bank
manytalk test: built ../bank/build/Bank.mtimage from …
Bank-Tests.AccountTest>>testDeposit ... ok
Bank-Tests.AccountTest>>testNoDebts ... ok
2 tests: 2 passed, 0 failed, 0 errors, 0 skipped …
```

The command takes only the files, so it proves that they are complete. Keep `project.st` and `src` under version control.
`build` is made anew each time.

## Try it yourself

Write a test that a withdrawal leaves the rest. One way:

```smalltalk method AccountTest
testWithdraw
	self assert: 30 equals: (Account new deposit: 50; withdraw: 20; balance)
```

## What you know now

- A project is a folder with `project.st` and your classes as files.
- You write in the browser, and ManyTalk writes the files.
- `manytalk test` builds from the files and runs every test.

*Look it up: [projects](../use/cli.md#application-projects), [the options of `test`](../use/cli.md#test).*
