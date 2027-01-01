# Looking inside

*Reference of the tabs Processes, Regions, Inspector and System, four of the [web tools](../web-tools.md). The words in
italics stand in the [glossary](../glossary.md).*

These tabs show what the image is doing. Nothing in them changes your program, but for the buttons that say **Cancel…**,
**Close…**, **Stop server…**, **Collect garbage** and **Apply**. Beside each heading stands *lifecycle* or *diagnostics*:
[what the two mean](../web-tools.md#what-the-signs-mean).

Each view shows one moment. **Refresh** asks again, and **Auto-refresh** does so by itself while you look at it.

- [Processes](#processes): what runs, and what waits for what
- [Regions](#regions): what is lent, and to whom
- [Inspector](#inspector): one object
- [System](#system): options, memory, garbage collection

## Processes

![The Processes tab: this tab's session, another tab's session and the evaluation that runs there, each of these two with Cancel…](../images/web-tools/processes.png)

### Cancel an evaluation

1. Find the row whose name ends in *← this tab's evaluation*, or in *← session 2's evaluation* for another tab's.
2. Press **Cancel…** in that row, and confirm.

Only that evaluation ends. Its tab says so in the Workspace, and all the rest goes on: the session, its objects, the other
tabs. An evaluation stops at its next step, and its cleanups (`ensure:`) still run. If one of them takes longer than five
seconds, the Workspace says that the evaluation is still running, and evaluates nothing until it has ended.

**Cancel…** in the row of another *session* ends that whole session with its evaluation. Its tab gets a new one.

### What the sections show

| Section | What you see |
|---|---|
| **This connection** | which session serves this tab |
| **This session's actors** | the *actors* that your tab knows: its own evaluator, the web server, and those that your evaluations answered, the last sixteen. **Close…** ends one, where your session may do so: an actor can be closed only by the process that made it, or by itself |
| **Processes of the scheduler** | every *process*, one row each ([the columns](#the-columns)) |
| **Provisional attempts** | the *transactions* in progress ([more](#transactions-in-progress)) |
| **Actors** | every actor: how many messages wait for it, how many it has handled, how many failed. Below: who waits for whom ([more](#who-waits-for-whom)) |
| **Admission ledger** | how many processes, regions and shared storages exist, beside the most that may |
| **Collections** | garbage collections so far, and their pauses. [System](#system) says more |
| **Activity** | what happens in the sessions while you look: one opened or closed, an evaluation began, ended or was cancelled |

### The columns

| Column | What it says |
|---|---|
| Pid, Name | the process and what it is called. `session 3` serves a tab, `session 3 evaluations` evaluates for it, `web server` takes new connections. *Claude, workspace 5* is a workspace of Claude's |
| Band, Pool | its priority, and the group of workers that runs it |
| State | *runnable*: waits for a free worker. *running*. *waiting*. *terminal*: has ended, shown only with **Show ended processes** |
| Wait | what it waits for: *future* an answer, *sleep* the time, *scope* its own parallel parts, *access* something that is lent, *change* an element of a queue or room in it, *service* the network or a file |
| Steps | how much it has done so far |
| Workers | how many processor cores work for it now, its parallel children included. Point at the number to see the parts |
| Transaction | *attempt* where it is inside a transaction |
| Local words, Local freezes | only with `--low-latency`: the memory of its own, and how often it had to go over to the common one |
| Server control | **Cancel…** |

The line above the table says how many workers are busy, and of how many. On a computer with 16 cores there are 15.

### Transactions in progress

A row for each transaction that hasn't ended, the oldest first: how often it had to begin anew, what it is doing, and how
much it has read and written. None of its changes is visible to others yet.

| State | It means |
|---|---|
| *running* | it works |
| *parked* | it waits for something inside the transaction |
| *committing* | it is about to make its changes visible |
| *retrying* | somebody else was faster, or something it needs is lent. It begins anew |

Parallel work inside a transaction appears below it, indented. *provisional* beside a result means that it still can change, for
the parts take effect in their order.

With `--level0`, work that the system began ahead of time stands here as well, marked *Level 0*.

### Who waits for whom

Under **Actors**, each chain is a sentence or more: *process 12 (turn of 'A') waits for a request to 'B'*. If a chain comes
back to where it began, it is highlighted and marked *cycle*: these processes wait for each other and will never go on.
ManyTalk finds such a deadlock but doesn't break it. Cancel one of them, and look at the methods that ask each other.

*unknown dependency* is no error. It means that the process waits for something outside: the time, or the network.

## Regions

![The Regions tab: an owned and a shared region of this session, and below them one loan in progress in another tab](../images/web-tools/regions.png)

A *region* holds objects that are lent together ([Lending an object](../../learn/05-lending-an-object.md)). To see one of
yours here, evaluate something that answers it, such as `OwnedRegion create`, or a few lines whose last one names the region.
The session keeps the last sixteen.

**This connection's regions**, one card each:

- **Owned regions** belong to your session, and nobody else touches their objects, unless you lend them.
- **Shared regions** are open to every process. If your session made the region, you see all of it. If you only got to know
  it, you see that it is *managed elsewhere*, and no more.

On a card stand what was registered, a part with its objects or a range of an array, and what is lent at this moment. Your
own tab can't show a loan that its own evaluation has made, for the tab is busy as long as it lasts. Look from a second tab,
under **Leases**.

**Leases** lists everything that is lent in the whole image: *exclusive* or *readOnly* or for new objects (*allocation*), to
which process, and of which region. **Structured operations** lists the task scopes, parallel collections and reductions that
run, with how many of their parts haven't ended. **Counts** has their numbers, and the most that may be.

## Inspector

![The Inspector on an OrderedCollection: its class and hashes, its three fields, and its owner](../images/web-tools/inspector.png)

Press **Inspect it** in the Workspace, and the object opens here.

| Section | What you see |
|---|---|
| **Object** | its class, its text, its hashes, and whether it is an *identity object* or a *value*. For a value also the fields, and those by which two values are equal |
| **Fields** | its variables. **Inspect** opens one of them, **Back** returns |
| **Elements** | what it holds by number, 64 at a time. **Previous** and **Next** turn the pages |
| **Owner** | to whom it belongs: a process, an actor, a shared region. A value belongs to nobody |

An OrderedCollection keeps its elements in an array inside it: press **Inspect** in the row `array`.

- **Refresh** reads the object again. Another process may have changed it.
- **Observe ID** shows its number. Each object gets one only when somebody asks, and keeps it from then on. A value has none.
- **Release** lets go of it. The session holds the last 64 objects that you opened or that an evaluation answered, and as
  long as it does, they are not collected as garbage.

**Not readable from this session** stands where an object belongs to somebody else at the moment. You see its class and its
owner, and no contents. `AccessSuspended` means that it is lent, so try again later; `OwnershipError` that it belongs to
another process or actor.

*Retired version: yes* means that its class has been [made anew or removed](browser.md#retired-classes) after it was made.

The view shows an object as it is outside any transaction. What a running transaction has changed in it isn't visible yet.
Of a remote object of TESSERA's you see its number and its timeline. Its home isn't asked.

## System

![The System tab: the buttons, a box for each section, what the last collection did, the options in effect and the heap](../images/web-tools/system.png)

The view answers two questions: with which options does this image run, and how is its memory doing? Under **Show** you
choose the sections.

| Section | What you see |
|---|---|
| **Options in effect** | each [runtime option](../cli.md#2-the-runtime-options) with its value: how many workers, the limit of the memory, and the rest |
| **The heap now** | how much is in use after the last collection and when the next one comes; how long the pauses were, and which part of the time they took; *Low space*, which is *normal*, *low* or *critical* |
| **Collections by trigger and pause** | why each collection ran, and how long it stopped the program. A pause of 50 ms and more counts as a hiccup |
| **The idle trigger** | collections that ran while nothing else did |
| **The process-local young space** | with `--low-latency`: how much memory each process could use and clean up by itself. Without it a line says that it is off |
| **The copy threads' count-up** | how many threads collect garbage, and how the start found the best number |
| **Transactions over the session** | how many took effect, began anew or were given up, and why |
| **The JIT** | how much code has been compiled for the processor. The last part is filled only if the server was started with `MANYTALK_JIT_STATS=1` |
| **Counts** | the numbers of processes, endpoints, leases and so on, each beside the most that may exist |
| **Tunables** | the two settings that can be changed while the image runs |

Memory is counted in *words* of eight bytes, with MiB beside it. What each of these numbers means in detail stands with its
option on the page of [the command line](../cli.md#the-heap).

**Collect garbage** runs a collection now and shows its pause and the heap before and after. **Collect garbage, compacting**
also moves everything together and gives memory back to the computer. It is off where compaction is set to `never`.

**Tunables.** Type or choose a value and press **Apply**. It holds from the next collection on, until the server stops:

- the **copy threads**, the number of threads that collect garbage: from 1 to one fewer than the processor has;
- the **compaction**: `auto`, `always` or `never`. `never` is refused while the memory has no room for twice what is in use.

If a value is refused, the reason stands in its row.
