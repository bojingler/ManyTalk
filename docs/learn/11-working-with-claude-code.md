# 11. Working with Claude Code

*Learn, for whoever begins with ManyTalk. About fifteen minutes. You need:
[10. Your own application, with tests](10-your-own-application.md) and [Claude Code](https://code.claude.com/docs), installed
and signed in. This is the last step.*

In this step Claude Code works on your `bank` in a running image, and you watch it in the browser.

## What happens

Claude Code starts ManyTalk by itself, with your project. It reads your classes, tries expressions, writes methods and
runs the tests, all in the living image. Each change also goes into your files. A plugin, which came with ManyTalk, connects
the two and teaches Claude the language.

## Install the plugin

Type `stop` in the terminal where ManyTalk runs, for only one program at a time may write a project. Then, still in the folder
that you unpacked, on macOS:

```sh
claude plugin marketplace add "$PWD/claude-code"
MT="$PWD/manytalk"
cd ../bank
claude plugin install manytalk@manytalk --scope project --config manytalk="$MT" \
  --config watch=off --config browser=on --config writer=ClaudeMCP
```

On Windows, in PowerShell:

```powershell
claude plugin marketplace add "$PWD\claude-code"
$MT = "$PWD\manytalk.exe"
cd ..\bank
claude plugin install manytalk@manytalk --scope project --config manytalk="$MT" --config watch=off --config browser=on --config writer=ClaudeMCP
```

In a checkout, `MT` is `$PWD/target/release/manytalk`. The first line is needed once on each computer, the last one once for
each project. `browser=on` opens ManyTalk's tools beside Claude; the [guide](../use/claude-code/setting-up.md#the-four-options) explains
`watch` and `writer`. Leave the unpacked folder where it is: Claude Code uses the plugin and the program from there.

## Ask for something

Start `claude` in the folder `bank`, and type `/mcp`. The list names `plugin:manytalk:image`, connected. Then ask:

> Add a method to Account that moves an amount to another account. Write a test for it first, and run all tests.

Claude Code asks you before it changes or runs something. In the browser, **Changes** shows each change and who made it. You
can write methods there yourself meanwhile: before Claude replaces something of yours, it has to ask.

Claude's words and its code differ from time to time, so this page doesn't show them.

## Check it yourself

Leave Claude Code with `/exit`. Go back to the folder that you unpacked, and run the tests from the files, as in step 10:

```sh
./manytalk test --project ../bank
```

Read what Claude wrote in `bank/src`, too. It is your program.

## If it doesn't work

`/mcp` says why the image didn't start. The [guide](../use/claude-code/troubleshooting.md) has the causes and what to do.

## Where to go from here

You have seen ManyTalk's main ways to work on several things at once. From now on you look things up:

- [All documents](../README.md), by what you want to know
- [The command line](../use/cli.md) and [the browser tools](../use/web-tools.md)
- [What is different](../understand/what-is-different.md), and why
- [Examples](../understand/programming-model/README.md), each with its story
- [Developing with Claude Code](../use/claude-code.md), in full
