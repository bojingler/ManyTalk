# Several writers, and going back

*Part of [Developing applications with Claude Code](../claude-code.md). What happens when several change the same code, when
files change outside the image, and how you get back to an earlier state.*

You, Claude, Claude's helpers and git may all change the same code within minutes. The image keeps track, so that nobody builds on
something that is no longer there.

## Who is told of what

**Claude** is told when somebody else changes what it has read: the method, the class, the list of callers. The news stands at the
beginning of the next answer that Claude gets, with the new text:

```
Notices: other writers changed code this workspace took into account — read it again before you build on it:
  Greeter >> greet: changed by the browser (session 3) at 10:42:05 UTC (seq 12), base now m14.3915223790; its source now:
```

Until it has got the news, Claude can't change or run anything in that workspace. So it may happen that a step is refused
once and works the next time. That is meant. If more than 30 files changed at once, as after a switch of the branch, Claude
gets one message for all, with the packages.

**You** see it in the browser. [*Changes*](../web-tools.md#the-changes-view) lists each change as it happens, and if you are
editing what Claude has just changed, [the browser shows both versions](../web-tools/browser.md) and keeps your text.

**A change that was made on an old version is refused**, with the word `stale`. Claude then reads again and repeats its work on
the new one. If the last change was yours, [you are asked](permissions.md#the-questions-that-the-image-asks-you).

**An evaluation can't replace somebody else's code.** Claude has to use the tools for changing code, which ask you. The
refusal is called `CodeChangeConflict`. Nor can an evaluation take values from objects, or sign a change as somebody else,
whichever way it sends the change. What an evaluation adds that is new is allowed, and is in no file; Claude is told so.

Between two of your questions the plugin asks the image for news, so Claude may begin an answer with what you have changed.
What Claude did outside the image, such as editing a file or running a command, can't be held back in this way.

## When files change outside the image

You edit a class in your editor, you switch the branch, or Claude uses its own file editor: then the files and the image
differ. The image looks at the files before each step. It never overwrites such a file. A change to that class is refused
(`filesChanged`, or `conflict`), other work goes on, and you decide:

| You want | Do this |
|---|---|
| the image to take over the files | tell Claude "take in the changes on disk". You are asked, with each difference. In the browser it is **Load from disk…** |
| the files as they were | undo your change, with git or your editor. The image notices |
| to start anew from the files | `/manytalk:rewind-image` |

If a method was changed in both places, the file's version wins, unless Claude names the method and you agree.

Some changes need a start from the files: a package that was added or removed, or a package's variables and globals. Choose
**Reconnect** in `/mcp`, or restart your server.

A file that no build would take is told with its line and the reason, and nothing of it is taken in: a slip in one method holds back
everything else that has changed in this file. Other files don't wait for it. Mend the line, and take the changes in again.
Until then no unit ends, and going back to an earlier moment is refused, for no image could start. Claude can go back with `force`, if
you want that: every file is then as it was at that moment, this one too.

A file whose form alone is another is no change: other line ends, which git on Windows can give to every file, or the keys of a header in another order.

## Go back to an earlier moment

The image divides the session into numbered **units**, and keeps the files of each. A unit ends when Claude has finished a turn
or a piece of work, and only while nothing runs. Unit 0 is the state at the start.

```
/manytalk:rewind-image
/manytalk:rewind-image 3
/manytalk:rewind-image before the currency
```

- **Without a number**, the image follows the files that you have just taken back, with git or with Claude Code's `/rewind`.
  ManyTalk looks for the unit that they belong to; if there is none, it takes the last one and keeps your files as they are.
- **With a number or a name**, the files go back to the end of that unit, and the image with them. Ask Claude which units
  there are. It can also give a unit a name: "Mark this as *before the currency*."

What the image wrote after that unit is taken back. What you wrote yourself, with your editor, stays, unless you ask Claude
to restore that too. All that came later is **offered**: Claude can replay a single change or a whole unit, if the place is
still as the change found it. An evaluation is never repeated by itself, for nobody knows what else it did.

**If somebody else has changed code after that unit**, in the browser or in another session of Claude Code, you are asked first.
The question names the changes and says how many objects go. Claude can't answer it, and nothing happens without your yes.

The image itself starts anew. Its objects and workspaces are gone. **If you have run code in the browser**, you are asked for that reason too: what you
have made there in memory is in no file, and nothing can offer it again. The same holds while an application in the image serves on a port of its own,
for people may have entered something there.

With [a server of your own](shared-image.md#a-server-of-your-own) this command can't work, because the server is yours. Take
the files back with git, stop the server, and start it again. It builds the image from the files, and offers nothing.

## When the image crashes

An image can crash, or stand still. ManyTalk notices it, and starts a new one by itself:

- The files go back to the end of the last unit, and the image is built from them.
- What came after is offered, as above. Claude gets the list with its next answer, and can replay it.
- The step that ran is answered with `restarted`, and the old workspaces with `closed`. Claude opens a new one.
- A tab of the browser reconnects.

ManyTalk does this three times within ten minutes, and then gives up. `/mcp` then shows the server as failed, and
**Reconnect** tries again.

The same happens if the whole program was killed, or the computer went off: the next start finds the record and goes on from
there. What you changed by hand meanwhile is kept. If a change had written several files and you edited one of them, the
others stay too, so that a method which moved from one to the other is in one of them. The start says which change it was.

If a change was interrupted halfway, its files go back to what they were before, and the start names it. To take a
method out that it was about, remove it in the image, with Claude or the browser, and not in the file: a file that looks exactly as the
interrupted change would have left it is put back too.

## When memory runs out

If the image comes near the end of its memory, Claude is told, and tells you. Ask it to close workspaces and let go of
results. If that isn't enough, give the image more with `--heap-limit`, in [an entry of your
own](shared-image.md#other-reasons-for-an-entry-of-your-own).

## One program writes, the others read

Only one ManyTalk writes a project at a time. A second one, such as another session of Claude Code, can read, evaluate and
test. It names the program that writes. When that one ends, the second begins to write within a few seconds and says so. If
the first one changed files that the second hasn't seen, they are treated as [files changed
outside](#when-files-change-outside-the-image).
