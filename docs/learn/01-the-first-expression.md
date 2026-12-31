# 1. The first expression

*Learn, for whoever begins with ManyTalk. About fifteen minutes. You need: ManyTalk, unpacked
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
terminal says `cannot listen`, it says what to do; to choose a port yourself, add `--port 8766`. Leave the terminal open.
`stop`, typed there, ends ManyTalk.

What runs now is an [image](../use/glossary.md#image): all of ManyTalk's objects and classes, alive, and you work inside it.

## Type an expression

Press **Workspace** at the top. Type `3 + 4`, select it, and press **Print it**:

```smalltalk
3 + 4
"=> 7"
```

The answer appears behind your text. On these pages it stands after `=>`, in a comment that you may leave out. **Do it**
shows the answer below the text instead, and **Inspect it** opens it as an object that you can look into.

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

## Which message goes first

Now ask for the size of that part:

```smalltalk
'hello' copyFrom: 1 to: 3 size
"=> Message not understood: size"
```

Nothing is inserted. The error stands under the workspace: `3` was asked for its size. There is an order:

1. what stands in parentheses
2. names without a colon: `size`
3. signs: `+`, `*`, `,`
4. names with a colon: `copyFrom:to:`

So `3 size` came first. Parentheses put it right:

```smalltalk
('hello' copyFrom: 1 to: 3) size
"=> 3"
```

Of two messages of the same kind the left one goes first, also with signs:

```smalltalk
3 + 4 * 2
"=> 14"
```

If you mean 11, write `3 + (4 * 2)`.

## Try it yourself

Every object answers `printString`, itself as a text: `42 printString` is `'42'`. How many digits has `100 factorial`?

<details><summary>One way</summary>

```smalltalk
100 factorial printString size
"=> 158"
```

</details>

## What you know now

- You write the object first, then the message.
- First come parentheses, then names without a colon, then signs, then names with a colon.

*Look it up: [the workspace](../use/web-tools.md#the-workspace-and-the-transcript).*
