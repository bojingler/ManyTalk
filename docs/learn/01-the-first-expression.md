# 1. The first expression

*Learn, for whoever begins with ManyTalk. About ten minutes. You need: ManyTalk, unpacked
([Installing](../use/installing.md)). Next: [2. Your first class](02-your-first-class.md).*

In this step you start ManyTalk and write your first messages. You should know some programming language, but no
Smalltalk.

## Start it

Open a terminal in the folder that you unpacked, and type your line. Where a later step says `./manytalk`, use your form
again.

| You have | Type |
|---|---|
| the download for macOS | `./manytalk serve --open` |
| the download for Windows, in PowerShell | `.\manytalk.exe serve --open` |
| a checkout, after `cargo build --release` | `target/release/manytalk serve --open` |

Your web browser shows ManyTalk's tools. If it doesn't, copy the address from the terminal into Safari or Chrome. If the
terminal says `cannot listen`, add `--port 0`. Leave the terminal open; `stop`, typed there, ends ManyTalk.

What runs now is an [image](../use/glossary.md#image): all of ManyTalk's objects and classes, alive, and you work inside it.

## Type an expression

Press **Workspace** at the top. Type `3 + 4`, select it, and press **Print it**:

```smalltalk
3 + 4
"=> 7"
```

The answer appears behind your text. On these pages it stands after `=>`, in a comment that you may leave out.

## Everything is a message

First comes an object, then what you ask of it:

```smalltalk
'hello' size
"=> 5"
```

Elsewhere you might write `"hello".size()`. If the message takes something along, it has a colon:

```smalltalk
'hello' copyFrom: 1 to: 3
"=> 'hel'"
```

This is one message, `copyFrom:to:`, with two arguments. Counting begins at 1.

`+` is a message too, so ManyTalk reads from left to right. Use parentheses:

```smalltalk
{ 3 + 4 * 2. 3 + (4 * 2) }
"=> #(14 11)"
```

Braces make a list of the results. A full stop separates expressions.

## Code as an argument

```smalltalk
#(3 1 2) collect: [ :n | n * n ]
"=> #(9 1 4)"
```

`#( )` is a list too. The square brackets hold a *block*, code that you hand over. `collect:` runs it once for each
element, which it calls `n`.

## Names

```smalltalk
| words |
words := 'to be or not to be' substrings.
words size
"=> 6"
```

The bars declare a name, and `:=` gives it its value, once. A name whose value changes is declared with `| var words |`.
The last expression is the answer. Select all three lines before you press **Print it**.

## When it fails

```smalltalk
'hello' shout
"=> Message not understood: shout"
```

Nothing is inserted now. The error stands under the workspace.

## Try it yourself

How many digits has `100 factorial`? *(One way: `100 factorial printString size`. It answers 158.)*

## What you know now

- You write the object first, then the message.
- Messages are read from left to right.
- A block is code in square brackets.

*Look it up: [the workspace](../use/web-tools.md#the-workspace-and-the-transcript),
[temporaries](../use/language.md#temporaries).*
