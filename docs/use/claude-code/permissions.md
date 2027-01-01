# What Claude may do

*Part of [Developing applications with Claude Code](../claude-code.md). What you allow once, what you are asked each time,
and what neither of the two can do for you.*

Two programs ask you, for different reasons:

- **Claude Code** asks before Claude uses a tool. That is your protection against what Claude may do to your computer. You
  can allow a tool for good.
- **The image** asks before Claude replaces code that somebody else wrote. That is your protection against lost work. Claude
  Code's permissions don't answer it.

## Allow what only reads

Claude looks things up often: classes, methods, who calls what. Being asked each time helps nobody. Put this into the project's
`.claude/settings.json`, beside what is there, or into `.claude/settings.local.json` for yourself alone:

<!-- allow: the tools that only read, and checkpoint; tools/plugin_check.py compares them with the image -->

```json
{
  "permissions": {
    "allow": [
      "mcp__plugin_manytalk_image__image_info",
      "mcp__plugin_manytalk_image__inspect",
      "mcp__plugin_manytalk_image__transcript",
      "mcp__plugin_manytalk_image__list_packages",
      "mcp__plugin_manytalk_image__list_classes",
      "mcp__plugin_manytalk_image__find_class",
      "mcp__plugin_manytalk_image__describe_class",
      "mcp__plugin_manytalk_image__method_source",
      "mcp__plugin_manytalk_image__implementors",
      "mcp__plugin_manytalk_image__senders",
      "mcp__plugin_manytalk_image__class_references",
      "mcp__plugin_manytalk_image__export_tonel",
      "mcp__plugin_manytalk_image__classify_class",
      "mcp__plugin_manytalk_image__diagnostics",
      "mcp__plugin_manytalk_image__watch_changes",
      "mcp__plugin_manytalk_image__notices",
      "mcp__plugin_manytalk_image__checkpoint",
      "Bash(manytalk test --project .)"
    ]
  }
}
```

<!-- /allow -->

The last but one, `checkpoint`, only notes that a piece of work is done. The last line lets Claude run the tests from the
files, with exactly this command. With [a server of your own](shared-image.md#a-server-of-your-own) the names begin with
`mcp__manytalk__`.

Don't add `git diff*` or the like. Claude Code runs the harmless git commands without asking, and such a rule would also
allow forms of `git diff` that write files or start programs.

## What allowing everything means

Every other tool changes code or runs it. If you allow `evaluate`, Claude can run any expression without asking: change and remove
objects and code, and use up time and memory. Your project's files follow the code. Other files and other computers are out of its
reach, for [an image gets no access to them](../library/files-and-network.md) here. The same holds for `answer_evaluation`, for
`run_tests`, because a test is code too, and for `mcp__plugin_manytalk_image__*`, which means all of them.

But code that Claude has written runs again when you start your program, perhaps with more rights. And a shell that you allow
Claude has all of yours.

You may well allow the changes and the tests in a project under git, and look at `git diff` afterwards, if you trust what
Claude reads. A text that comes from outside, such as a web page or a customer's file, may try to talk Claude into something.
The plugin's guides tell Claude to treat results as data, and that is no guarantee.

## The questions that the image asks you

The image knows who changed each method, class and package last. Before Claude replaces something that is not Claude's, it
asks you, with the difference from the other version (`-`) to Claude's (`+`):

| Answer | What happens |
|---|---|
| **replace** | Claude's version is written. Its next change there needs no question |
| **keep** | nothing is written. Claude is told, sees the other version, and may propose to merge the two |
| **replace, and don't ask again…** | as *replace*, and from now on Claude may replace without asking |

The last one never covers the code that came with the image. It ends when you press **Revoke** under [*Standing
grants*](../web-tools.md#dont-ask-again-and-the-standing-grants), when Claude's last workspace is closed, or when the image
starts anew. A workspace that nobody uses for an hour is closed, too.

You have ten minutes. Without an answer, and wherever Claude Code can't show a question, as in `claude -p`, nothing is written. If
the browser tools are open, the question waits there.

Claude asks in the same way before it takes in [files that were changed
outside](changes-and-recovery.md#when-files-change-outside-the-image).

**Before values go, you are always asked.** If a changed class no longer has a variable in which objects have a value, the question says how many
objects that are, also for a class that Claude wrote itself, and after *don't ask again* too. Your yes is good for that many: if there are more by then, you
are asked anew. An evaluation can't take such values away at all. It is refused, and Claude has to ask you with `define_class`.

### Who counts as one writer

You, in all tabs of the browser, are one writer. A file that was changed outside the image is another, called *disk*. For
Claude it depends on the plugin's option `writer`:

- `ClaudeMCP`, or a name of your choice: **all your sessions are one writer.** What yesterday's session wrote, today's may
  replace without a question. Two sessions at the same time may also replace each other's code; each is told of it.
- the word `session`: **each session is its own writer**, and the image asks before one replaces the other's code. Take this
  if several people or unrelated tasks share an image. A session that you go on with `claude --resume` is the same one.

Claude's helpers belong to the session that started them. The name has no space and at most 64 letters, digits and signs. After a
change of the name, the image asks once about the code from before.

### When somebody else could answer for you

Claude Code can be set up so that a program answers such questions, through a *hook* named `Elicitation` or
`ElicitationResult`. The image can't tell that answer from yours. Hooks may come from your settings, from another plugin, or
from the project itself. So

- look through `/hooks` in a project that you didn't make, and
- don't use `--dangerously-skip-permissions` together with this plugin: Claude could then write such a hook itself. In *auto
  mode* a program decides whether Claude may write to `.claude/`, and not you; start such sessions with `--restricted`.

### Answer in the browser alone

An answer in the browser comes from the page, and no hook can give it. With `--approve-in browser` only that answer counts;
Claude Code's dialog can then refuse, and no more. The plugin has no option for it. Use it with a server of your own, or with
[an entry of your own](shared-image.md#other-reasons-for-an-entry-of-your-own) that shows the page:

```sh
manytalk serve --project . --mcp --approve-in browser --port 8796
```

This helps only if Claude can't open the page. Start the server in a terminal of your own, not through Claude, and don't leave its
address in a file that Claude may read.

### What none of this does

These questions protect you from mistakes: from an agent that works with an old idea of your code. They don't stop an agent that
means to get around them. An evaluation runs in the same image as the question. Against that, only Claude Code's permissions help.
Nobody asks you about the following:

- **Files.** Claude's own editor and its shell write into your project without ManyTalk. You see it in `git diff`, and the image asks before it
  takes them in.
- **The contents of your objects.** An evaluation may change every object that it reaches. Only if a changed class loses a variable are you
  asked about its values.
- **Code that somebody calls later.** A method that Claude has added runs with the rights of whoever calls it, yours too. The same holds for a block that
  Claude sends to an actor of yours that runs blocks.
- **A rewind with `force`** where nobody can be asked: without a dialog of Claude Code's and without an open page.

## An image that Claude can only read

For a review, or for an agent that you don't know well, start the server so that it offers only the tools for reading:

```sh
manytalk serve --project . --mcp --mcp-tools read --port 8796
```

No evaluation, no change and no cancelling is possible through it. You can still do all of this in the browser.

It is a limit for the connection, not for the agent. An agent that may use a shell can start a ManyTalk of its own, and one
that may write files can change them directly. So forbid that as well, in `.claude/settings.local.json`:

```json
{
  "permissions": {
    "allow": [
      "mcp__manytalk__image_info",
      "mcp__manytalk__transcript",
      "mcp__manytalk__list_packages",
      "mcp__manytalk__list_classes",
      "mcp__manytalk__find_class",
      "mcp__manytalk__describe_class",
      "mcp__manytalk__method_source",
      "mcp__manytalk__implementors",
      "mcp__manytalk__senders",
      "mcp__manytalk__class_references",
      "mcp__manytalk__export_tonel",
      "mcp__manytalk__classify_class",
      "mcp__manytalk__diagnostics"
    ],
    "deny": [
      "Bash",
      "PowerShell",
      "Edit",
      "Write",
      "Read(~/.manytalk/**)",
      "mcp__plugin_manytalk_image"
    ]
  }
}
```

Name each tool, as here, and don't write `mcp__manytalk__*`. Otherwise a later server on the same port that offers everything
would be allowed everything. Other tools and servers that you have set up keep their own rules.

## The keys

Whoever reaches the image controls it. So it listens on this computer alone, and asks for a key:

- **The plugin's image** needs none. It talks to Claude Code directly, and no port is open. With the option `browser` the
  page has its key.
- **A server of your own** has two, new ones at each start: one for the page, and one for Claude Code. Neither opens the
  other's door. Claude Code's is in a file in your home folder, `.manytalk/tokens/<port>.mcp.token`, that only you can read.
  On Windows it is in your profile. It is removed when the server stops.

If you turn on Claude Code's debug log, treat the log as if it held the key. [Security](../../../SECURITY.md) has the details.

## What is stored

ManyTalk keeps a record of the session in the project, in `build/journal/`: each change, each expression that Claude
evaluated, and the beginning of its result. [That is what recovery needs](changes-and-recovery.md#when-the-image-crashes). If
a password was typed in or printed, it is in there. The record stays on your computer, is readable by you alone, and holds
the last five sessions. What you write to Claude isn't in it.

To forget it, delete `build/journal/` while no image runs. On a disk without access rights, such as an USB stick, others can
read it; the start says so. And keep the project itself where only you can write, for whoever can change its files can change
your program.

What the program prints also goes to Claude Code, which may keep it in its logs.
