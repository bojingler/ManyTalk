# 2. Your first class

*Learn, for whoever begins with ManyTalk. About fifteen minutes. You need:
[1. The first expression](01-the-first-expression.md). Next: [3. Everyday words](03-everyday-words.md).*

In this step you write a class for a bank account, and use it.

## A package

Press **Browser** at the top. Its four lists show what the image holds: packages, their classes, the groups of a
class's methods (*protocols*), and the methods (*selectors*).

Press **Package ▾**, then **New package…**. Type the name `Bank`, leave the rest as it is, and press **Define**.

## The class

Press **Class ▾**, then **New class…**. Change the text so that it reads:

```smalltalk
Class {
	#name : #Account,
	#superclass : #IdentityObject,
	#instVars : [ 'balance' ],
	#category : 'Bank'
}
```

`#` stands before a *symbol*, a text that serves as a name. Each account has a variable `balance` of its own.
[`IdentityObject`](../use/glossary.md#identity-object) is the superclass for objects that can change. Under **Comment**,
say in a sentence what an account is for. Press **Save**.

## Its methods

Press **Method ▾**, then **New method…**. Replace the text with this, and press **Save**. (The
protocol may stay.)

```smalltalk method Account
initialize
	balance := 0
```

The first line is the method's name. `:=` gives the variable a value. `initialize` runs by itself when an account is made.
Write two more in the same way:

```smalltalk method Account
balance
	^ balance
```

```smalltalk method Account
deposit: anAmount
	balance := balance + anAmount
```

`^` gives the answer, like `return` elsewhere. Without it a method answers its object. `anAmount` is the argument. Only the
method `balance` shows the variable outside.

## Use it

In the workspace, select all lines and press **Print it**:

```smalltalk
| account |
account := Account new.
account deposit: 50.
account deposit: 20.
account balance
"=> 70"
```

The bars declare a name, and it gets its value once. (For one whose value changes, write `| var account |`.) A full stop
ends an expression, and the last one gives the answer. The name lives for this one **Print it**: select `account balance`
alone, and `account` is unknown. `Message not understood: account` means that a full stop is missing before it.

Several messages to one object, with semicolons:

```smalltalk
Account new deposit: 50; deposit: 20; balance
"=> 70"
```

## Try it yourself

An account can't do yet what you haven't written:

```smalltalk
Account new withdraw: 20
"=> Message not understood: withdraw:"
```

Write this method.

<details><summary>One way</summary>

```smalltalk method Account
withdraw: anAmount
	balance := balance - anAmount
```

</details>

The next message finds it at once:

```smalltalk
Account new deposit: 50; withdraw: 20; balance
"=> 30"
```

## Where your class is

It lives in the running image, and is gone when you type `stop`. Until step 10, which keeps it in files, let ManyTalk run.

## What you know now

- A class belongs to a package, and has variables and methods.
- You change the program while it runs.

*Look it up: [the browser](../use/web-tools.md#the-browser), [temporaries](../use/language.md#temporaries).*
