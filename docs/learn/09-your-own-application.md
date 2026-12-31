# 9. Your own application, with tests

*Learn, for whoever begins with ManyTalk. About fifteen minutes. You need: [8. Actors](08-actors.md). Next:
[10. Working with Claude Code](10-working-with-claude-code.md).*

In this step you keep your code in files, and test it with one command.

## A folder

Type `stop` in the terminal. Make a folder `bank` beside the one you are in, with an empty folder `src` in it: on macOS
with `mkdir -p ../bank/src`, on Windows with `mkdir ..\bank\src`. With a text editor, save this in `bank` as
`project.st`:

```smalltalk
Project {
	#name : 'Bank',
	#sources : 'src'
}
```

This makes the folder a [project](../use/glossary.md#project). Start ManyTalk with it:

```sh
./manytalk serve --project ../bank --open
```

## Your class, in files

Make the package `Bank` and the class `Account` again, with `initialize`, `balance` and `deposit:`, as in
[step 2](02-your-first-class.md). After each **Save** the line at the bottom names the file that was written. Look into
`bank/src/Bank/Account.class.st`: there is your class, as text. These files are your program. Each start makes the image
from them.

This time nobody can withdraw more than there is:

```smalltalk method Account
withdraw: anAmount
	anAmount > balance ifTrue: [ Error signal: 'not enough money' ].
	balance := balance - anAmount
```

## Its tests

Make a second package, `Bank-Tests`. Under **Requires** write `Bank SUnit`: your package, and ManyTalk's own for tests.
Make its class in the same way as `Account`, with another superclass:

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

Open a second terminal in the same folder as the first:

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
