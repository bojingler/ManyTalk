# Developing applications with Claude Code

*How you work with Claude Code in a running image of your project. Do it once, step by step:
[11. Working with Claude Code](../learn/11-working-with-claude-code.md).*

An agent that only edits files has to guess what the program does, or start it each time to see. With ManyTalk, Claude works
inside the running program. It asks who calls a method, tries an expression, changes a class while its objects live, and runs
your tests in a moment. Every change goes into your files as well, so git shows you what was done.

- **This page**: what to expect, the first question, and what you need every day
- [Setting it up](claude-code/setting-up.md): ManyTalk in a fixed place, the plugin and its options, a new version
- [One image for you and Claude](claude-code/shared-image.md): watching and working beside it in the browser, a server of
  your own, more processors
- [What Claude may do](claude-code/permissions.md): allowing and refusing, the questions that the image asks you, what is stored
- [Several writers, and going back](claude-code/changes-and-recovery.md): who is told of what, files changed elsewhere,
  undoing, a crash
- [The tools](claude-code/tools.md): each one with its arguments, its answer and its errors
- [When it doesn't work](claude-code/troubleshooting.md)

## What it is good for

Ask for things that are easier to find out in a living system than in its text:

- "Why does this order cost 12 cents too much?" Claude makes the order, looks into it, and follows the value.
- "Add a method that greets several people, with a test." It writes both in the image and runs the test there.
- "Give Account a currency." The objects that exist get the new variable at once, together with the methods that use it.

Claude works on **your project**, a folder with a `project.st` that `manytalk new` makes. ManyTalk's own code can be read and
can't be changed there. Your project may add methods of its own to ManyTalk's classes; they are kept in your files.

## Set it up in five minutes

You need ManyTalk as a command ([a fixed place for it](claude-code/setting-up.md#a-fixed-place-for-manytalk)), and Claude
Code, installed and signed in. Then:

```sh
manytalk new greetings                                         # your project, if you have none yet
cd greetings
git init && git add . && git commit -m 'A new project'         # so that you can see and undo what Claude does
claude plugin marketplace add ~/manytalk/current/claude-code   # once on each computer
claude plugin install manytalk@manytalk --scope project \
  --config manytalk=manytalk --config watch=off --config browser=on --config writer=ClaudeMCP
claude
```

Give all four options, for Claude Code sets only those that you name. `browser=on` opens ManyTalk's tools in your browser, so
that you can watch. [The options](claude-code/setting-up.md#the-four-options) explains the others, and the same page has the
lines for Windows.

In Claude Code, type `/mcp`. The list should show `plugin:manytalk:image` as connected. Claude Code has started ManyTalk with your
project, and it will stop it when you leave. There is nothing else to start or to stop.

## The first question

Ask in your own words, for example:

> Write a class Greeter that greets a name with a salutation, and a test for it. Then show me what it answers for Ann.

Claude reads how ManyTalk's language differs from other Smalltalks; the plugin brings six guides for that. Then it usually goes
through these steps, and you can ask for any of them alone:

1. **Look around.** What project is this, and which classes are there?
2. **Change the code**, class by class and method by method. Each answer names the file that was written.
3. **Try it** in a *workspace*, a place in the image where expressions are evaluated and their results are kept.
4. **Run the tests** in the image. That takes a moment, so it does this often.
5. **Prove the files**: `manytalk test --project .` builds the project afresh from the files and runs every test. This counts
   before a commit, for the image may hold something that no file has.

Claude Code asks you before each step that changes or runs something. [Allow what you don't want to be asked
about](claude-code/permissions.md#allow-what-only-reads).

With `browser=on` you see it happen. **Changes** lists every change, who made it, and the difference:

![The Changes view: a method that Claude changed, with the old line and the new one](images/claude-code/changes.png)

## When Claude wants to replace something of yours

You may write code in the browser while Claude works. If Claude then wants to replace a method that you changed last, the image
asks **you**, in Claude Code and in the browser. Either answer counts:

![The Approvals view: Claude would replace a method that was changed in the browser; the difference, and the buttons](images/claude-code/approval.png)

*Replace* lets Claude's version in. *Keep* leaves yours, and Claude is told so. After ten minutes without an answer nothing is
replaced. [More about these questions](claude-code/permissions.md#the-questions-that-the-image-asks-you).

Claude is also told when you change something that it has read, before it goes on. It needn't ask you what you did.

## See what it did

- **git** has the truth: `git status` and `git diff` show every change that will stay.
- **Changes** in the browser shows them as they happen, yours and Claude's.
- **Transcript** shows what the program printed, and **Processes** what runs. **Cancel…** there ends an evaluation that takes
  too long.
- Ask Claude: "What does the image hold that no file has?" Objects are never saved, and neither is a method that an
  evaluation made without the tools for it. When the session ends, they are gone.

If you remove a class or a package, its file stays, for ManyTalk deletes none. The answer names it, and Claude deletes it
with git.

## Undo it

Undo the files first, then let the image follow:

1. Take the files back, with git: `git restore src`, or an older commit. New files stay; delete them too.
2. Type `/manytalk:rewind-image` in Claude Code. The image is built anew from the files.

Claude Code's own `/rewind` is not enough here. It takes back what Claude wrote with Claude Code's editor, and not what the image
wrote. The objects in the image are gone after step 2. What you have taken back by mistake is still offered: ask Claude to
replay it.

You can also go back to a moment of the session without git, and a crash loses little.
[Several writers, and going back](claude-code/changes-and-recovery.md#go-back-to-an-earlier-moment) explains both.

## An evaluation that waits at its error

Sometimes minutes of work stand before the error. Ask Claude to let the evaluation *wait at its error*. Then nothing is
thrown away. Claude sees the error and may go on with another value, with a way out that your program offers, or, after
writing the missing method, with the same message once more. It can also give up.

It has ten minutes for that, and until then this workspace does nothing else. To give it more time, evaluate this in the
browser's own workspace; an evaluation of Claude's can't change it:

```
Smalltalk at: #EvaluationWaitSeconds put: 1800
```

## Several agents, several sessions

- **Claude's helpers** (subagents) work in the same image, each in a workspace of its own. They count as the same writer, so they
  replace each other's code without asking you. Each is told what the others changed.
- **A second Claude Code session on the same project** can read, evaluate and test, but not save: only one program writes a
  project at a time. When the first one ends, the second takes over within seconds.
- **Two sessions that both write** need one common image: [start a server of your
  own](claude-code/shared-image.md#a-server-of-your-own) and let both use it.

At most eight workspaces are open in one image. A ninth closes the one that has been idle longest.

## Where it stops

- **An evaluation can do anything in the image**, and through it change your project's files. It reaches no other file and no
  other computer. What Claude does outside the image, in a shell for instance, is not ManyTalk's to limit: [what you
  allow](claude-code/permissions.md#what-allowing-everything-means).
- **Nothing is saved but files.** Objects, open workspaces and results end with the session.
- **The plugin's image uses one processor** and runs things in an order that repeats. That makes mistakes easier to find, and
  parallel code no faster. [More processors](claude-code/shared-image.md#more-processors) need an entry of your own.
- **One project for each image**, and the image is reached from this computer alone.
- **You can't step through a method** in the browser or with Claude. An error shows its stack, and can
  [wait](#an-evaluation-that-waits-at-its-error).

## When it doesn't work

| You see | Do this |
|---|---|
| `/mcp` shows the server as failed | run `manytalk build --project .` in the project. It prints what is wrong, with the file and the line |
| it failed right after the installation | an option is not set. `claude plugin configure manytalk@manytalk` lists them |
| Claude says that the project is *read-only* | another program writes it. Claude names it: work there, or stop it |
| Claude says that files differ from the image (`filesChanged`) | a file was changed outside. Let Claude take it in, or undo it ([how](claude-code/changes-and-recovery.md#when-files-change-outside-the-image)) |
| an evaluation doesn't end | **Cancel…** in the tab *Processes*, or ask Claude to cancel it |

[The whole list](claude-code/troubleshooting.md) has the messages that you may meet, and what to do about each.
