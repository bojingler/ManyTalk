# Web tools

*Reference of the tools in your web browser. Learn them first: [1. The first expression](../learn/01-the-first-expression.md).
Every option of the command: [`serve`](cli.md#serve).*

ManyTalk has no window of its own. A running image serves its tools as a page to the web browser on your computer. There you
read and change code, evaluate expressions, look into objects, and see what the system is doing.

- **This page**: starting and stopping, the tabs, what the signs mean, the Workspace, the Changes and the Approvals, and
  [what to do when something goes wrong](#when-something-goes-wrong)
- [The browser](web-tools/browser.md): reading and editing packages, classes and methods
- [Looking inside](web-tools/looking-inside.md): the Processes, the Regions, the Inspector and the System view

## Start the tools

```sh
manytalk serve --open                      # the image as it is delivered, to try things out
manytalk serve --project bank --open       # your project in the folder bank, made by: manytalk new bank
```

Type the command as it is on your system: `./manytalk` in the folder that you unpacked, `.\manytalk.exe` in PowerShell,
`target/release/manytalk` in a checkout.

The terminal shows one address, and `--open` opens it in your browser. Without `--open`, copy it into Safari or Chrome:

```
serving http://127.0.0.1:8765/?token=<32 letters and digits>
type stop (or press Ctrl-D) to stop the server cleanly; Ctrl-C ends it at once
```

What becomes of your changes depends on how you start:

| You start with | Your changes |
|---|---|
| `--project <folder>` | go into the files of your project at once. ManyTalk's own code can't be changed |
| `--sources-dir <folder>` | go into the files of that folder, a working copy of ManyTalk's own sources. For work on ManyTalk itself |
| neither | live in the image alone, and are gone when the server stops. **Export as Tonel** shows the text of a class to copy |

### The address is a key

Whoever has the address can run any code in the image and change your project, so treat it like a password. Your other files
and other computers are out of its reach. It works on this computer alone. Each start makes a new one, and the old one then
opens nothing. [Security](../../SECURITY.md) says more.

## Stop them

Any of these stops the server cleanly:

- type `stop` in the terminal;
- press Ctrl-D in the terminal (on Windows, Ctrl-Z and then Return);
- press **Stop server…** in the tab *Processes*. It asks first.

Ctrl-C ends the server at once. That harms no file, but evaluations that run get no chance to clean up. Nor
is anything written then that a warning had called *not written*: stop the server in one of the other ways, and it tries once more and names what is missing.

### In the background

Give the server an empty input, so that it doesn't wait for your typing. In the terminal of macOS or Linux, and in Git Bash:

```sh
nohup manytalk serve --port 8790 > serve.log 2>&1 < /dev/null &
```

In PowerShell the redirection goes through `cmd`, for `Start-Process -RedirectStandardInput NUL` looks for a file named `NUL`:

```powershell
Start-Process cmd -ArgumentList '/c manytalk.exe serve --port 8790 < NUL > serve.log 2>&1' -NoNewWindow
```

The address stands in `serve.log`. Keep that file out of version control. Stop such a server with **Stop server…**, or in
PowerShell with `Stop-Process -Id` and its number.

## The tabs

| Tab | What it is for | |
|---|---|---|
| **Browser** | read and change packages, classes and methods | [The browser](web-tools/browser.md) |
| **Changes** | see what was changed in the code, by whom, and the difference | [below](#the-changes-view) |
| **Approvals** | answer when Claude asks before it replaces something of yours | [below](#the-approvals-view) |
| **Workspace** | evaluate expressions, with the transcript beside it | [below](#the-workspace-and-the-transcript) |
| **Transcript** | the same transcript, in full width | [below](#the-transcript) |
| **Processes** | see what runs, cancel it, stop the server | [Processes](web-tools/looking-inside.md#processes) |
| **Regions** | see which objects are lent, and to whom | [Regions](web-tools/looking-inside.md#regions) |
| **Inspector** | look into one object | [Inspector](web-tools/looking-inside.md#inspector) |
| **System** | see the options in effect and the memory, collect garbage | [System](web-tools/looking-inside.md#system) |

With the keyboard, Tab reaches the chosen item, and the arrow keys, Home and End choose another.

## What the signs mean

**At the top**, beside the tabs, stands the state of the connection:

| You see | It means |
|---|---|
| *Connected, session 3* | all is well. The number tells your browser tab from others |
| *Disconnected, reconnecting* | the server stopped, or can't be reached. The page tries again by itself |
| *Not connected: ManyTalk was started again* | this page belongs to the start before. [What to do](#when-manytalk-was-started-again) |
| *This session continues in another tab* | you duplicated the tab. **Take it back** works here again, **New session** makes the two tabs independent |
| *Not connected: enter the session token…* | the page has no valid key. Type the part of the new address after `token=`, or open the new address |

**A bar under the tabs** tells of something that concerns the whole page:

| The bar says | It means |
|---|---|
| *Claude asks your approval* | a change waits for your answer. **Review** opens it |
| *An evaluation waits at its error* | the Workspace waits for you to choose. **Go to it** leads there |
| *Read-only: …* | Claude Code or another ManyTalk is writing this project. You can read, evaluate and test here, and can't save. The bar says who it is and what to do. Once the other one has ended, it says *You can save here now* |
| *Low space: …* | after a garbage collection three quarters of the allowed memory or more are still in use |
| *Critical: …* (red) | collecting garbage frees almost nothing any more. Let go of large objects, or start with a larger [`--heap-limit`](cli.md#the-heap) |

**In the lists of the browser:**

| Sign | It means |
|---|---|
| ◆ after a name | Claude has read this and builds on it. If you change it, Claude is told. Point at the name to see which workspace |
| *italics* and *retired* | an older version of a class, or a removed one. [It can only be read](web-tools/browser.md#retired-classes) |
| *v2* beside a class | the class has been made anew once |
| a grey class | it is from another package and stands there only to show the hierarchy |

**Beside the headings** of the tabs that look inside stands one of two words:

- *lifecycle* (green): what your session knows for certain about what belongs to it.
- *diagnostics* (orange): what the system looked like at one moment. It may be different already. It is for your eyes; a
  program should not decide by it.

## Your tab and its session

Each browser tab has a session of its own, and several tabs work side by side. An evaluation that takes long holds up the
Workspace and the Inspector of its own tab, and nothing else: the other views of the tab go on, and so do the other tabs.

**If you reload the page**, you find everything again: the text in the Workspace, what the browser showed, text that you
hadn't saved, and the object in the Inspector. An evaluation runs on meanwhile, and its answer appears when it is done.

**If you close the tab**, the session ends after a minute. An evaluation that is still running ends first, however long it
takes, so cancel it if you don't need it.

**If you duplicate the tab**, the new tab takes over the session of the first one. Open the address in a new tab instead, if
you want a second session.

### When ManyTalk was started again

Each start is a new ManyTalk with a new address. A page that is still open from the start before notices that within a few
seconds and says so at the top:

![A page after a new start of ManyTalk: the bar with the field for the new address, and the Workspace with its text](images/web-tools/restarted.png)

Nothing can be evaluated or saved in it any more, and an evaluation that ran has ended. What you typed is still there, in the
Workspace and in an open editor, to be selected and copied.

To go on, copy the address that the terminal shows now into the field, and press **Open a fresh page**. It opens in a tab of
its own, with the text of the Workspace, and the old page stays as it is. Close it once you have copied what you need. The
page can't find the new address by itself: [it is a key](#the-address-is-a-key), and only the one who started ManyTalk has
it.

## The Workspace and the Transcript

![The Workspace: Do it, Print it, Inspect it and Wait at errors above the text; the transcript beside it](images/web-tools/workspace.png)

Type an expression, select it, and press one of the buttons:

| Button | Keys (Cmd on macOS) | What happens |
|---|---|---|
| **Do it** | Ctrl-D | the line at the bottom shows the answer |
| **Print it** | Ctrl-P | the answer is written behind your text |
| **Inspect it** | Ctrl-I | the answer opens in the [Inspector](web-tools/looking-inside.md#inspector). A number, a character, `true`, `false` and `nil` have nothing inside, so the line at the bottom shows them |

If nothing is selected, the line with the cursor is evaluated, and only that one. So select all of an example that has several
lines. There is one exception: in a line that holds nothing but a comment, the lines above it are evaluated too, up to an empty
line, if the comment is an answer such as `"=> 70"` or the last line of its paragraph. A comment that stands over code evaluates
nothing, and the line at the bottom asks you to select what you mean.

**If the expression fails**, you see the error and below it the methods that led there, beginning where it happened.
`SmallInteger>>/` is the method `/` of SmallInteger, `[] in` before a name means a block in that method, and `DoIt` is your
own text.

**A warning** says that the compiler saw something that will fail or is probably not meant, and how to write it instead. The
expression is evaluated all the same.

**While an evaluation runs**, the Workspace doesn't react and the pointer shows that it is busy. To stop it, press
**Cancel…** beside *this tab's evaluation* in the tab [Processes](web-tools/looking-inside.md#cancel-an-evaluation).

### When an evaluation fails: Wait at errors

An evaluation that fails ends. Tick **Wait at errors**, and it stands still at the error instead, wherever there is something
to choose, until you say how it goes on:

![The Workspace with an evaluation that waits at a division by zero: under the error a button for each way
on, fields for values, and the time left](images/web-tools/workspace-waiting.png)

- **The first buttons**, *Use another value* and *Answer nothing* in the picture, are the ways on that the program itself
  offers, its [restarts](glossary.md#restart). One that needs a value has a field beside it.
- **Go on with this value** puts a value in the place of what failed, a division by zero for example. Type a number, or a
  text in single quotes. Nothing else is taken, and nothing you type there is evaluated. If an object is open in the
  Inspector, you can go on with it too.
- **Send again** is there when an object did not understand a message. Open the Browser, write the missing method, come
  back and press it. In every other view a notice at the top leads back.
- **Give up** ends the evaluation with the error, as without the box.

The result then appears where it always does. The evaluation may also meet its next error and wait there, twenty times at most.

Try it with `10 + (1 / 0)`: tick the box, press **Print it**, type `5` into the field and press Return. The answer is 15.

Meanwhile you can use every other view, but nothing else can be evaluated or inspected in this tab. If you reload the
page, the question is there again. If you close the tab, or the page loses its connection for as long, the evaluation
gives up after a minute.

**You have ten minutes.** To have half an hour, evaluate this in the Workspace:

```smalltalk
Smalltalk at: #EvaluationWaitSeconds put: 1800
```

It holds for every later wait, in every tab, until the image is started again. A whole number from 1 to 86,400 counts.

The box is off until you tick it, and each tab remembers its own. An error that leaves nothing to choose, such as
`Error signal: 'no ink'`, ends the evaluation at once. When an error leaves a transaction, the transaction's work has been
undone by the time you are asked. An evaluation in the Browser never waits. What exactly happens stands in the
[protocol](../understand/architecture/web-protocol.md#an-evaluation-that-waits-at-its-error).

### The Transcript

The transcript shows what the image writes to `Transcript`, in every tab. Evaluate `Transcript show: 'hi'; cr`, and it
appears there. **Clear** empties the view. What was written before you opened the tab isn't shown.

Here you also find the errors of work that runs beside your evaluation. The first lines say what ended and who gets the
error, and the methods follow:

| The text begins with | Who gets the error |
|---|---|
| *A future ended with …* | whoever asks the future, or the task, for its value |
| *A child of a task scope ended with …* | the scope |
| *A call of a parallel operation's block ended with …* | the parallel collection or reduction |
| *A request to an actor ended with …* | whoever asks for the reply |
| *Unhandled …* | nobody. The program did not learn of it |

## The browser

The tab **Browser** shows the packages, classes, protocols and methods of the living image, and you edit them there. It has
[a page of its own](web-tools/browser.md): [read code](web-tools/browser.md#read-code),
[find a class](web-tools/browser.md#find-a-class), [write a method](web-tools/browser.md#write-a-method),
[define and change a class](web-tools/browser.md#define-a-class), [packages](web-tools/browser.md#packages),
[who sends this message?](web-tools/browser.md#who-implements-it-who-sends-it), and
[when somebody else changes the same code](web-tools/browser.md#when-somebody-else-changes-the-same-code).

## The Changes view

![The Changes view: one line for each change, with its time, what was changed, how, by whom and in which package](images/web-tools/changes.png)

One line for each change that the running image has seen, the newest first: the time, what was changed, how, and who did it.
*This tab* is you, *browser session 4* another tab, *Claude, workspace 5* Claude, under the number that it has in every tab,
*an evaluation in …* a program that changed code, *a file on disk* a file that was [changed outside
ManyTalk](web-tools/browser.md#files-changed-outside-manytalk).

- **Choose a line**, and the difference to the version before appears below: `-` is a line that went, `+` one that came.
- **Browse**, or a double click, or Return, opens it in the Browser.
- **Show** limits the list to one of them.
- **Follow** a workspace of Claude's, and the Browser opens each method that Claude saves, as it saves it. **Stop following**
  in the Browser ends that. While you have unsaved text there, it stays where it is.

The view shows the last 300 changes.

## The Approvals view

This tab matters when Claude works on the same image ([Developing with Claude
Code](claude-code/permissions.md#the-questions-that-the-image-asks-you)). Before Claude replaces something that you or
somebody else changed last, it has to ask you. You may answer in Claude Code, or here: while a question waits, the tab reads
*Approvals (1)* and a bar leads to it. The first answer counts.

Each question shows who asks, what is to be replaced, who changed it last, and the difference from their version (`-`) to
Claude's (`+`):

- **Replace** lets Claude's version replace the other one.
- **Keep** keeps the other one. Nothing is written, and Claude is told.
- **Replace, and don't ask again…** replaces, and from then on this writer need not ask. It is there when Claude has said which
  session of Claude Code it is.

You have ten minutes. Without an answer nothing is replaced. After your answer the question stays in the list, with what you
answered, until Claude's call comes back for it.

Claude may also ask whether it may close a stretch of work although files differ from the image. The choices are then
**Accept the files** and **Keep**.

### Don't ask again, and the standing grants

*Standing grants*, under the questions, lists every writer who need not ask, and who allowed it. **Revoke** ends it. It also
ends by itself when that writer's last workspace closes, or when the image starts anew. It never covers the code that came
with the image: for that Claude still asks.

If one name stands for all your sessions of Claude Code, which the plugin sets up, then the grant holds for all of them.

## Processes, Regions, Inspector and System

These tabs show what the system is doing. They have [a page of their own](web-tools/looking-inside.md).

## When something goes wrong

| What you see | What to do |
|---|---|
| The terminal says `cannot listen` | another program uses the port, perhaps ManyTalk itself in another window. Stop that one, or start with `--port 0`, which takes any free port. On Windows a range may be reserved for Hyper-V or WSL: `netsh interface ipv4 show excludedportrange protocol=tcp` lists it, and another `--port` avoids it |
| The page shows only *a valid session token is required* | the address is from an earlier start, or incomplete. Copy the one that the terminal shows now |
| *Disconnected, reconnecting* stays | see whether the server still runs, and start it again if not. Then [open its new address](#when-manytalk-was-started-again) |
| The terminal says `suspended (tty input)` | the server runs in the background and waits for your typing. Start it [with an empty input](#in-the-background) |
| The Workspace doesn't react | an evaluation runs. Cancel it in the tab [Processes](web-tools/looking-inside.md#cancel-an-evaluation) |
| *The evaluation was asked to stop, but is still running…* | it cleans up, which can't be cut off. The Workspace works again when it is done. Until then, open the address in a new tab |
| *Not run: an evaluation waits at its error* | choose in the Workspace how it goes on, or press **Give up** there |
| *The evaluation ended with its session*, or your objects are gone from the Inspector | somebody cancelled your session, or the page was away for more than a minute. Evaluate again |
| *Not saved: … changed on disk* | a file was changed outside ManyTalk. [Load it first](web-tools/browser.md#files-changed-outside-manytalk) |
| *Read-only: …*, or *Not saved: this page is read-only* | another program writes this project, and the bar at the top says which. Work there, or stop it |
| *… would change the kernel's package …* | with `--project`, ManyTalk's own code stays as it is. [Put your method into your own package](web-tools/browser.md#a-method-for-a-class-of-manytalks) |
| An object is *not readable from this session* | it belongs to somebody else at the moment. [The Inspector](web-tools/looking-inside.md#inspector) says why |
