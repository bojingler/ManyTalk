# When it doesn't work with Claude Code

*Part of [Developing applications with Claude Code](../claude-code.md). Look for what you see; most messages say what to do.*

- [The server doesn't start](#the-server-doesnt-start) · [The server of your own](#the-server-of-your-own)
- [The project is read-only](#the-project-is-read-only) · [Claude can't change something](#claude-cant-change-something)
- [Something takes too long](#something-takes-too-long) · [After a crash](#after-a-crash) · [The browser](#the-browser)
- [Hooks and plugin](#hooks-and-plugin) · [Report a fault](#report-a-fault)

## The server doesn't start

`/mcp` shows `plugin:manytalk:image` as failed. Claude Code may not show why. Ask ManyTalk itself, in the folder of your project:

```sh
manytalk build --project .
```

| What it says | What to do |
|---|---|
| a file, a line and a column, such as `Greeter.class.st:27:4: unterminated string …` | correct this place in your editor, or take the file back with git |
| nothing is wrong | the plugin's options: see the next line |
| `manytalk` isn't found | give the whole path in the option `manytalk`: `/plugin configure manytalk@manytalk` |

Then choose **Reconnect** in `/mcp`.

- **Right after the installation:** an option is missing. `claude plugin configure manytalk@manytalk` lists which. Set it
  with `/plugin configure manytalk@manytalk`, or install again [with all four](setting-up.md#the-four-options), and start a
  new session.
- **`no image: …`**: the folder has no `project.st`, and your command comes from a checkout of ManyTalk, which serves
  projects only.
- **``--jit on` needs the parallel executor``**: your own entry has `--jit
  on` without `--workers` or `--parallel`. Add one of them; then you don't need `--jit on`.
- **After the image had crashed several times:** it gave up. **Reconnect** starts it again.

## The server of your own

| You see | What to do |
|---|---|
| `cannot listen on port 8796: …` | another program has this port. Stop it, or take another port: in the command and twice in `.mcp.json` |
| `401` at `/mcp` | Claude Code still has the key from before. Choose **Reconnect**. If that doesn't help, compare the port in `.mcp.json` with the one of the server |
| `… ended without its stop (killed or crashed), so its token opens nothing` | the server is gone. Start it again, then **Reconnect** |
| `left …8796.mcp.token: which process wrote it cannot be told` | an old version left this file. Delete it when no server runs on that port |

## The project is read-only

Claude says that changes are refused with `readOnly`. Another ManyTalk writes the project: another session of Claude Code, a
server that you started, or the plugin's image beside an entry of your own. The message names the process and what it is.

- Work there, or end it. Then this image takes over within a few seconds and says so.
- After you changed an entry and chose **Reconnect**, it may be the image from before that hasn't ended. If no other session works
  on the project and the plugin's image is turned off, end it with the number that the message names: `kill <number>` on macOS,
  `Stop-Process -Id <number>` on Windows. No file is lost.

After taking over, Claude may find files that differ from its image, because the other one has changed them. [Take them
in](changes-and-recovery.md#when-files-change-outside-the-image).

## Claude can't change something

Most of these are meant to be. Claude knows what to do and tells you.

| You see | What it means |
|---|---|
| a question, *Claude, in workspace 2, would replace code another writer changed last* | you or somebody else changed it last. [Your answer decides](permissions.md#the-questions-that-the-image-asks-you) |
| `declined` | you chose *keep* |
| `approvalUnavailable` | Claude Code can't show the question here. Work in an ordinary session, or open the browser tools |
| `approvalPending` | the question waits in the browser, under *Approvals* |
| `dependenciesChanged`, `stale` | something has changed in between. Claude reads it again and repeats its step |
| `filesChanged`, `conflict` | a file was changed outside the image. [Decide which version you want](changes-and-recovery.md#when-files-change-outside-the-image) |
| a warning that a file was *not written* | the disk was full, or the file is protected. The change is in the image, and every later save and the end of the server try again. Until then it is in no file |
| a warning that a file was *not deleted* | that is right: ManyTalk deletes none. Claude does it, with git |
| `refused` with *the kernel's package* | ManyTalk's own code can't be changed in a project. A new method goes into a category like `*Greetings` |

[All words for errors](tools.md#errors).

## Something takes too long

- **An evaluation** ends by itself after 60 seconds, unless Claude asked for more. You can end it at once with **Cancel…** in
  the tab *Processes*.
- **It was ended and still runs** (`stillRunning`, `evaluatorBusy`): the program is cleaning up after itself, which nothing
  cuts short. Claude can go on in another workspace. If it never ends, close the session.
- **`evaluationWaiting`**: an evaluation waits at its error for an answer. Claude gives it, or you end it with **Cancel…**.
- **Claude goes on with something else**: Claude Code puts a call that takes more than two minutes into the background.
- **A long result is in a file**: Claude Code does that, and Claude can read it there. Ask for less, such as one class.

## Nothing starts

- **`… names the package Shop … Rename the folder`**: a package's folder has the package's name, with the same capitals. Rename it as the message
  says. If it says that the folder is there already, that one has what was saved before and then was missing.
- **`… is already defined in …, with the same text`**: a method is in two files. The message names both, with the lines and the categories, and
  says which one to keep: the one in the folder of the package that its category names. Delete the method in the other. If each is in its place,
  a save in another category was interrupted between the two files. Delete the one whose category you don't want.
- **`… the folder … has no package.st, so that no build reads it …`**: what is in these files is in no image. Versions up to 0.11.2 saved there in some
  cases. To have it, define the package with the folder's name, in the browser or with `define_package`, and take the files in, with Load from
  disk or `adopt_changes`. If a method is in another file too, the answer says which one to delete first.
- **`… file name does not match the class name ORDER. The two differ in capitals alone …`**: version 0.11.2 and the ones before wrote a new class
  ORDER over the file of Order where the disk takes both names for one file, on a Mac and on Windows. Get the file of Order back from your
  repository. Under Claude Code its methods may also be in `build/journal/`. Then give ORDER another name.
- **`… its category has to name Shop`**: a method stands in the wrong [category](../language/packages.md#methods-for-a-class-of-another-package).
  The message says which one to write.

## After a crash

| You see | What it means |
|---|---|
| `restarted`, and then `closed` | the image started anew. Claude opens a new workspace, and its next answer says what is [offered](changes-and-recovery.md#when-the-image-crashes) |
| `journalClosed` | the record of the session has reached 256 MiB. The work goes on without it. A new session begins a new one |
| `… line(s) of the change journal could not be read` | the record of your changes, `build/journal/journal.jsonl`, has a line that this version doesn't know: another version of ManyTalk wrote it, or somebody has edited the file. It and all that follow were put aside, in the files that Claude can name (`setAsideIn`). They can no longer be replayed or rewound to. Your sources stay as they are. If you need such a change, look it up there |
| `removed …writing-…, a temporary file an interrupted write left` | a change was cut off while it was written. Look at `git status` and `git diff` |
| two processes named `manytalk` | that is right: one serves, and the other watches it. To stop both, end the first |

## The browser

- **No page opens** with `browser=on`: no browser could be started. The image runs all the same. With [an entry of your
  own](shared-image.md#other-reasons-for-an-entry-of-your-own) you can have the address in a file.
- **The page says that it is disconnected:** wait a moment. After a crash or a rewind it finds the new image by itself. If it
  doesn't, the session has ended.
- **After you changed an entry,** the new image opens a tab of its own. Close the old one.

More on [the page itself](../web-tools.md#when-something-goes-wrong).

## Hooks and plugin

**An error of a hook at each of your questions**, naming `plugin:manytalk:image`: the plugin's image is turned off, or has
failed, and its hooks don't reach it. If you turned it off because you have an entry of your own, ignore it. To be rid of it,
turn the plugin off for yourself in this project; Claude then also loses the plugin's guides:

```sh
claude plugin disable manytalk@manytalk --scope local
```

**The plugin's image isn't started although it is on:** Claude Code starts a server once if two entries run the same command.
Your own entry is the one that runs.

## Report a fault

Tell us what you did, what you expected, and what you saw. Add what `manytalk --version` prints and what Claude gets from
`image_info`. If you can, add a record of all that Claude Code and ManyTalk said to each other. An entry of your own writes
it with `--trace-file <file>`. It holds your code and the results, and no key. Read it before you send it. [Where to
report](../../../CONTRIBUTING.md).
