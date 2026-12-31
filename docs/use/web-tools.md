# Web tools

The image is headless; its development tools are a web application the image itself serves (mission
statement, ADR-008). `manytalk serve` starts them and prints the URL to open in Safari or Chrome.
[Using the tools](#using-the-tools) is for the user of the page: the server, the URL, the main menu
and one section per tab. [Reference](#reference) is for developers: the protocol, the server, the
process model, the MCP endpoint, and how the tools are developed and verified. `SECURITY.md` has the
threat model.

## Contents

- [Using the tools](#using-the-tools)
  - [Starting the tools](#starting-the-tools)
  - [URL and token flow](#url-and-token-flow)
  - [The main menu](#the-main-menu)
  - [The browser](#the-browser)
  - [The Changes view](#the-changes-view)
  - [The Approvals view](#the-approvals-view)
  - [The Workspace and the Transcript](#the-workspace-and-the-transcript)
  - [The processes tool](#the-processes-tool)
  - [The region and lease inspector](#the-region-and-lease-inspector)
  - [The inspector](#the-inspector)
  - [The System reporter](#the-system-reporter)
- [Reference](#reference)
  - [The tools](#the-tools)
  - [Protocol](#protocol)
  - [The server](#the-server)
  - [Process model: a listener actor, a durable session of two processes per
    tab](#process-model-a-listener-actor-a-durable-session-of-two-processes-per-tab)
  - [MCP workspaces: sessions with the role `mcp`](#mcp-workspaces-sessions-with-the-role-mcp)
  - [The MCP endpoint at `/mcp`](#the-mcp-endpoint-at-mcp)
  - [Developing the page: `--assets-dir`](#developing-the-page---assets-dir)
  - [Writing the sources: `--sources-dir`](#writing-the-sources---sources-dir)
  - [Files changed on disk, and a second process](#files-changed-on-disk-and-a-second-process)
  - [Adding a tool](#adding-a-tool)
  - [Verifying](#verifying)
  - [Verifying in a real browser](#verifying-in-a-real-browser)

## Using the tools

This part covers the tools behind the one main menu — how `manytalk serve` starts and stops them,
the URL and token flow, and each tab:

- the **system browser**, editing methods, classes and packages since M7, its method menu's
  Implementors and Senders since M8;
- since slice WS-MV2 the **Changes** view (ADR-035 K.3: the image's code changes as several writers
  make them);
- since slice WS-MV3b the **Approvals** view (ADR-035 K.4 item 6: the MCP endpoint's questions to
  the user);
- the **workspace** and the **transcript**;
- the **processes** tool with its actor inspector, since M5 its **provisional attempts** (ADR-019 N)
  and since M8 the session's actors, the **Workers** column (the administrator's decision D43) and
  Level 0's attempts under `serve --level0` and `serve --level0=broad` (ADR-022 N.3; ADR-028 R.1);
- the **region and lease inspector** (ADR-018 K);
- since M7 the object **inspector** (ADR-021 D.3);
- since slice WS-E10.2 the **System reporter**.

### Starting the tools

```sh
target/release/manytalk serve                      # build/kernel.mtimage, port 8765
target/release/manytalk serve --port 0             # a free port
target/release/manytalk serve --assets-dir web/    # serve the page from the working copy
target/release/manytalk serve --sources-dir corpus/  # the browser's saves rewrite corpus/'s Tonel files
```

`serve` loads the image (building `build/kernel.mtimage` from `corpus/` when it is missing, as `run`
does), binds `127.0.0.1` and spawns the listener actor in the image (`WebTools
spawnListenerOn:assetsDir:sourcesDir:`), and prints exactly one line with the URL, then a hint how
to stop it:

```
serving http://127.0.0.1:8765/?token=<32 hex digits>
type stop (or press Ctrl-D) to stop the server cleanly; Ctrl-C ends it at once
```

Standard output carries nothing but those two lines: transcript output goes to the browser, and
errors go to standard error. The token appears nowhere else (SECURITY.md).

Open the URL in Safari or Chrome. The page shows the connection status and a main menu with nine
items: **Browser** (selected when the page opens), since slice WS-MV2 **Changes**, since slice
WS-MV3b **Approvals**, **Workspace**, **Transcript**, **Processes**, **Regions**, **Inspector** and,
since slice WS-E10.2, **System** ([the main menu](#the-main-menu)).

#### Stopping the server

*Records: ADR-008, decided in M3.*

A **clean stop** sends `#stop` to the listener actor: its `stop` cancels every connection task and
closes the listener, the slice queued behind it closes the actor, and once the actor has terminated
`serve` lets the cancelled tasks settle (at most five seconds), drains the `Transcript` service and
exits with status 0, printing `manytalk serve: stopped` on standard error. Three things ask for it:

| Trigger | When |
|---|---|
| a line `stop` on standard input | standard input is a terminal, a pipe or a socket |
| the end of standard input (Ctrl-D in a terminal, a supervising program closing the pipe) | the same |
| **Stop server…** in the Processes view (`server.stop`, after a confirmation) | always |

Standard input is **not** watched when it is `/dev/null`, another character device or a regular file
— what a background job of a script or of a non-interactive shell (Claude Code's included) gets —,
so `nohup manytalk serve … &` keeps serving whatever happens to its input, and the hint then reads
`press Ctrl-C to stop`. A background job of an interactive shell still has the terminal as its
standard input; reading it would suspend the server (`suspended (tty input)`, `SIGTTIN`), so
redirect it:

```sh
nohup target/release/manytalk serve --port 8790 > build/serve.log 2>&1 < /dev/null &
```

In Git Bash the line runs as it is. In PowerShell the server starts through `cmd`'s redirection, for
`Start-Process -RedirectStandardInput NUL` takes `NUL` for a file in the working directory and refuses it:

```powershell
Start-Process cmd -ArgumentList '/c target\release\manytalk.exe serve --port 8790 < NUL > build\serve.log 2>&1' -NoNewWindow
```

Stop it with **Stop server…** in the page or `Stop-Process -Id <its pid>`. The log holds the URL with the token: keep it out of
version control (`build/` is ignored).

If `serve` cannot listen on its default port, 8765, on Windows, the port may lie in a range that Windows reserves for Hyper-V or
WSL. `netsh interface ipv4 show excludedportrange protocol=tcp` lists them; choose another with `--port`. The listener
binds `127.0.0.1` alone, about which Windows Defender Firewall does not ask.

Ctrl-C (or any signal) still ends the process at once: the operating system closes the listener and
the connections, and the image file is untouched either way.

Since the administrator's decision D134 (slice WS-MC3b) `SIGINT` and `SIGTERM` — since slice WS-K38
`SIGHUP` too, the terminal closed — first remove the token files a server with `--token-file` or
`--mcp` wrote ([the command line](cli.md#serve)). Under `nohup`, as above, `SIGHUP` stays ignored.
What a kill or a crash leaves, the next start removes (slice WS-K53; [token files a kill
leaves](cli.md#token-files-a-kill-leaves)).

### URL and token flow

1. The token is made at start: 16 bytes of operating-system entropy as 32 lowercase hex digits —
   since slice WS-MC3 by `manytalk serve` itself, apart from the image's body (ADR-035 J.9), and
   handed to the image (`SessionToken withText:`); from Smalltalk (`WebTools serveOn:`) by
   `SessionToken generate` (`entropyBytes`, §30.4). The CLI reads the server's `url` inside the
   server's own process and prints it once (with `--token-file` it also writes it to that file).

   `SessionToken` is a value class (ADR-021 F.7, slice C8.0): one field, `text`, compared by
   content, built by `withText:` over `basicNew`, `setText:` and `complete`, no `=`, `hash` or `new`
   of its own; being reference-free it could cross a boundary as data, though the connection task
   builds its handler's token from the token text that crosses it, as before.
2. `GET /` and `GET /index.html` are served only with `?token=<token>`; without it, or with a wrong
   one, the answer is `403 Forbidden`. The static assets under `/web/` are public: the page
   references them without a token, and they are the same files as in the repository.
3. `app.js` takes the token from the page URL (the query stays in the address bar, so a reload
   works), keeps it in the tab's `sessionStorage` and opens the WebSocket to
   `ws://127.0.0.1:<port>/ws?token=<token>`. The server checks the token before anything else about
   the upgrade (`403` before `400`); after that the connection is authenticated for its lifetime. If
   the token is refused, the page shows a token field instead of connecting.
4. `SessionToken>>matches:` compares every character, so the time taken does not depend on where a
   wrong guess diverges; `printString` never shows the token.
5. Since slice WS-E9.0 (the administrator's decision D42) every tab's session has an **id**: 16
   bytes of operating-system entropy as a `SessionToken`, as the server token, compared in constant
   time, never printed, logged or shown.

   The first frame on every connection is the push `session.attached`, which carries it; `app.js`
   keeps it in the tab's `sessionStorage` (`manytalk.session`) and presents it beside the token when
   it connects again — `ws://127.0.0.1:<port>/ws?token=<token>&session=<id>` —, so that a reload or
   a reconnection reattaches to the same session.

   The token is still checked first: without it the answer is `403`, whatever id is presented, so
   the id grants nothing the token does not. A missing, unknown or retired id starts a new session,
   whose id the page stores. Chrome's **Duplicate tab** copies `sessionStorage`, so the duplicate
   presents the same id and takes the session over ([durable sessions](#durable-sessions)).

Restarting `serve` rotates the token; an old URL then answers `403`, and the ids of the old server's
sessions are unknown to the new one.

Since slice WS-MC3 (ADR-035 D.3) every request must name the server in its `Host` header —
`127.0.0.1:<port>` or `localhost:<port>`, as a browser on the printed URL does —, else `403` before
its token is read; and a `/ws` upgrade whose `Origin` is not the server's own
(`http://127.0.0.1:<port>`, `http://localhost:<port>`) is `403`. Under `serve --mcp` the MCP
endpoint's token is a second token, which opens `/mcp` alone ([the MCP endpoint at
`/mcp`](#the-mcp-endpoint-at-mcp)): on the page or `/ws` it is a wrong token.

### The main menu

The main menu selects one view at a time. Its items, in the menu's order:

| Tab | What it shows | Section |
|---|---|---|
| **Browser** (selected when the page opens) | packages, classes, protocols and selectors of the live image with the class's header and comment, or a method's source, in an editable pane — it defines and removes packages and classes, saves classes' headers and methods, and makes new versions of classes | [The browser](#the-browser) |
| **Changes** (since slice WS-MV2) | the image's code changes as several writers make them, newest first | [The Changes view](#the-changes-view) |
| **Approvals** (since slice WS-MV3b) | the MCP endpoint's questions to the user, answered by the tab's own session | [The Approvals view](#the-approvals-view) |
| **Workspace** | the workspace next to the transcript | [The Workspace and the Transcript](#the-workspace-and-the-transcript) |
| **Transcript** | the same transcript full width | [The Workspace and the Transcript](#the-workspace-and-the-transcript) |
| **Processes** | this connection's task and the scheduler's processes, the transactions in progress and the actors | [The processes tool](#the-processes-tool) |
| **Regions** | the regions this connection's evaluations answered and kept — owned regions and, since M5, shared regions of ordinary objects —, and the leases and structured operations of the whole image | [The region and lease inspector](#the-region-and-lease-inspector) |
| **Inspector** | one object an evaluation answered — its class, kind, hashes, descriptor and fields, each field with state one click away, the numeric object ID only on request — and, apart, its owner as a diagnostic | [The inspector](#the-inspector) |
| **System** (since slice WS-E10.2) | the options the session runs with, its heap now, the collections by trigger and pause, the idle trigger, the young space, the copy threads' count-up, the transactions over the session, the JIT and the counts; it runs a collection on request and changes the tunable parameters while the session runs | [The System reporter](#the-system-reporter) |

#### How the menu behaves

`<nav class="mt-menu" role="tablist">` in `index.html` selects one view at a time; `app.js`
implements it (`selectView`, `selectedView`). The selected item is remembered per browser tab in
`sessionStorage` (`manytalk.view`), so a reload comes back to the same view and a new tab opens on
the Browser. Its empty pane has a line on where to begin, until somebody has evaluated or saved something in a page of
this address (`manytalk.worked` in `localStorage`, which holds a yes and nothing else).

The same storage keeps more, so that a reload comes back to all of them:

- since slice WS-E9.0 the session's id (`manytalk.session`, never shown), the workspace's text with
  its selection (`manytalk.workspace`), the browser's selection — package, class, side, protocol,
  method (`manytalk.browser`) — and the handle the Inspector shows with its trail
  (`manytalk.inspector`);
- since slice WS-E10.2 the System view's settings — auto-refresh, its interval and the sections
  shown (`manytalk.system`);
- since slice WS-MV2 the browser's unsaved text (`manytalk.browser.unsaved`, with the base it was
  typed over), the text **Take theirs** set aside (`manytalk.browser.undo`) and the last `seq` and
  `life` of the stream the page saw (`manytalk.changes`).

Keyboard: Tab reaches the selected item, Left/Right (or Up/Down), Home and End move the selection
and activate it, as a tablist does; the items are ordinary buttons, so Enter and Space work too.

There is exactly one `<mt-transcript>` element: the menu moves it into the pane of the view that
shows it (the Workspace view next to the workspace, the Transcript view full width), so its contents
survive switching views.

#### Every tab has a session of its own

Every browser tab has a session of its own (since slice WS-E9.0, the administrator's decision D42):
its front process serves the tab's connection and every tool, and its evaluator actor runs the
evaluations and holds what they answered. So an evaluation that takes long holds up its own
workspace and inspector only:

- they show the busy cursor and do not react, while the browser, the processes and regions views and
  the transcript keep answering;
- it is cancelled from the Processes view;
- a reload reattaches to the session: the evaluation runs on and its answer shows afterwards, and
  the workspace's text, the browser's selection and the inspector's objects come back ([durable
  sessions](#durable-sessions)).


### The browser

The **Browser** is where you read and change the image's code. Four lists show the packages,
classes, protocols and selectors of the live image, and a pane under them shows the class's header
and comment, or a method's source, for editing. Since M7 it defines and removes packages and
classes, saves classes' headers and methods, and makes new versions of classes; since M8 its method
menu lists Implementors and Senders.

![The Browser tab: the packages, classes, protocols and selectors lists, each with its menu button,
over a method's source with Save, Revert and the Protocol field](images/web-tools/browser.png)

*Notice the ◆ marks of what Claude depends on, each list's ▾ menu and the Flat/Hierarchy switch.*

What you can do there:

- browse the code: select a package, a class, a protocol and a selector ([reading the
  code](#reading-the-code));
- edit a method: Save, Revert, New method…, Remove method… ([editing methods](#editing-methods));
- edit a class's header and comment, classified before it is saved, and make a new version ([editing
  classes](#editing-classes));
- define, edit and remove packages ([editing packages](#editing-packages));
- list a selector's Implementors and Senders, or a class's references, through each list's menu
  ([the method menu](#the-method-menu-implementors-and-senders), [every list's
  menu](#every-lists-menu));
- find a class by name, and show the classes as a hierarchy ([Find class…](#find-class), [the
  hierarchy](#the-hierarchy));
- see what other writers change as they change it, compare it with your unsaved text and merge
  ([several writers](#several-writers)).

#### Reading the code

Four lists — packages, classes, protocols (with an **Instance** / **Class** side switch) and
selectors — and a source pane (read-only before M7; it edits classes and methods since, below):

- selecting a package loads its classes (`code.classes`);
- selecting a class shows its Tonel-style definition and class comment (`code.class`) and loads the
  protocols of the selected side (`code.protocols`, the method categories, `as yet unclassified` for
  a method without one);
- selecting a protocol lists its selectors;
- selecting a selector shows the method source with its category, primitive and pragmas in the
  heading (`code.source`).

Lists are keyboard operable (Tab to a list, Up/Down, Home, End). Everything is loaded lazily on
selection, a request error is shown in the pane with its tag, and the lists reload (keeping the
selection where it still exists) whenever the connection (re)connects.

Classes declared at run time (`ValueClass named:…`) belong to no package and appear under
`(unpackaged)`; one never bound to its name counts as retired by ADR-021 C.5's rule as written and
is shown read-only.

#### Editing methods

*Records: M7, slice WS-E8.1; ADR-021 D.1, D.4.*

Since M7 the source pane edits methods. Selecting a method shows its source in a `<textarea>`
(monospace, Tab inserts a tab, Ctrl/Cmd-S saves, Ctrl/Cmd-D and Ctrl/Cmd-P evaluate the selection as
the workspace does) with **Save**, **Revert** and a **Protocol** field.

- **New method…** (in the selectors' menu, a button of their tool bar until slice WS-E10.1) opens a
  template for the selected class, side and protocol;
- **Remove method…** removes the selected method after a confirmation;
- **Export as Tonel** in the packages' and the classes' menus shows the Tonel text in a read-only
  pane with a Copy button: the text of the file that a project would have for the class.

**Save** compiles through `code.save` and installs through the §28.3 path:

- a compile error is marked under the editor at its line and column;
- the stale check refuses a save of a method that changed since it was loaded (since slice WS-MV2
  the compare view opens, below: no second save overwrites unseen);
- a protected selector of a value class is refused;
- the compiler's boundary-capture warnings are listed as the workspace lists them.

Under `manytalk serve --sources-dir` (since WS-E8.4) the status line of a save or a removal also
names the Tonel files it rewrote ("Saved Foo >> bar — wrote My-Package/Foo.class.st"),
and a file that could not be written is listed among the warnings while the image keeps the change
([writing the sources](#writing-the-sources---sources-dir)).

The lists refresh when what they show changes elsewhere, so another tab's save — or Claude's — shows
here, and a method shown while it changes elsewhere is reloaded or, with unsaved edits, compared
side by side (since slice WS-MV2, [several writers](#several-writers); `code.changed` events until
then). Ctrl/Cmd-I in the editor evaluates the selection and opens the result in the Inspector, as
the workspace's Inspect it does.

The class side's `initializeDeclaredBindings` that a header's `local`, `dynamic` and `once`
declarations generate (ADR-021 F.1) is shown **derived**: read-only, without Save, Revert or Remove
method…, a note saying to edit the header instead (`code.source` answers `generated`). The
inspector, slice E8.3, has a view of its own (below).

#### Editing classes

*Records: slice WS-E8.2; ADR-021 D.1, D.2, C.3–C.6; §28.6.*

Since slice WS-E8.2 the browser edits **classes and packages**. Selecting a class without a selector
shows its **class pane**: the Tonel header (`code.class`'s `definition`) and the comment, each in a
`<textarea>` (Tab inserts a tab in the header, Ctrl/Cmd-S saves), the value fields or the escape
schema noted under them, and **Save**, **Revert** and — when offered — **Create new version**.

**Save classifies first**: `code.classify` asks the image what the edited header would change,
without changing anything, and the page shows its sentence under the tool bar:

- *no change*;
- *an ordinary change* (the comment, the category, the package under equal policies, a class
  variable added), which Save then applies in place (`code.defineClass`, the header change; the
  comment, edited apart from the header, counts as ordinary for every class, the kernel's included);
- *a descriptor-changing change* (the instance variables, the type, a value class's fields, equality
  key or constraints, an escape schema, an export projection, the superclass, the kind, a class
  variable removed or its rule changed, any class-side instance variable), which is never applied to
  the class (§28.6.1).

  The page names the deciding properties and offers **Create new version**, which defines a new
  class under the name with the new header (§28.6.2: its methods recompiled from their sources, a
  fresh descriptor and domain; the old class retired, its instances keeping it), or, when no new
  version is possible, says why: a class with subclasses gets none (D37 question 12), and the
  sentence names the subclasses;
- or *refused* (a rename — define the new class and remove the old —, `Object` as the superclass, a
  privileged `#domain`, an unknown package, anything beyond the comment and the category of a class
  of `Kernel-*`, `System` or `SUnit`), with the reason.

A header that does not read is marked under the pane at its line and column, as a method's compile
error is.

**New class…** in the classes' menu opens the class pane on a header template for the selected
package (an identity class `MyClass` under `IdentityObject`, the package as its category) and an
empty comment, whose field says what a comment tells; Save defines it (`code.defineClass`) and
selects it. A comment left empty is saved as none.

#### Editing packages

**New package…** in the packages' menu opens a small pane — the name, the packages it requires
(prefilled with `Kernel-Objects`, the package of the roots `IdentityObject`, `ValueObject`
and `RemoteObject` —; any packages the image's registry holds, separated by
spaces or commas), the comment —, and
**Define** defines it (`code.definePackage`); it is listed at once, without a class.

**Edit package…** (since slice WS-K45; ADR-035 K.3) opens the same pane on the selected package's
record (`code.package`): the name fixed, its requirements and its comment editable; **Save**
redefines the package (`code.definePackage` with `redefine` and the record the pane read as its
`base`), its `package.st` written under `--sources-dir`. Its refusals and comparisons:

- a record another writer changed since the pane read it is refused `stale` and opens the compare
  view, as a class pane's stale save does — **Keep mine**, **Take theirs** (with **Put mine back**)
  and **Merge** over the record's text, its requirements and its comment;
- a requirement the registry does not hold and one that would make a cycle are refused with the
  manager's own text, nothing changed;
- a `package.st` changed on disk refuses it `conflict` until **Load from disk…** takes the file in;
- a package removed since is compared as absent — Keep mine defines it anew;
- another writer's change of the record reloads an unmodified pane and compares one with unsaved
  text;
- and unsaved text is kept for the tab, back at the next Edit package… of the package (the review of
  slice WS-K45).

The entry is disabled for `(unpackaged)` and, under `--project`, for a package of the kernel (its
record is the release's, ADR-035 B.5), the reason in the entry's title.

#### Removing, exporting and retired classes

**Remove package…** and **Remove class…** in the packages' and the classes' menus (**Remove…** in
their tool bars until slice WS-E10.1) remove the selected package or class after a confirmation
(`code.removePackage`, `code.removeClass`): a package with classes is refused until they are
removed, a kernel class and a class with subclasses are refused. **Export as Tonel** is in both
menus.

A **retired** class — a version a new version replaced, or a removed class: its name no longer finds
it (ADR-021 C.5, §28.6.6) — stays listed beside the class bound to its name, marked *retired* with
its version (`v1 retired`, in italics; a later version shows `v2`), and opens read-only: its header
and comment with a sentence saying what retired means, its protocols and methods browsable, nothing
editable.

Class and package changes reach every subscribed tab as `code.changed` events: another tab's change
refreshes the lists — the packages, the selected package's classes, the shown class's protocols —
and reloads the shown class unless its pane holds unsaved text, which is then marked "changed
elsewhere" and kept; this tab's own changes refresh what they changed themselves.

#### The method menu: Implementors and Senders

*Records: slice WS-E9.1; ADR-022 J row 7.*

Since slice WS-E9.1 a method has a **menu**: **Method ▾** in the selectors' tool bar — or a
selector's context menu, the right button on it, Shift+F10 or the context-menu key on the list —
offers **Implementors** and **Senders** of the selected method's selector, for a retired version's
method and a derived one too (they read, they change nothing), and since slice WS-E10.1 **New
method…** and **Remove method…** after them (below).

The menu is the WAI-ARIA menu button: Enter, Space or Down on the button opens it with the focus on
its first entry, Up and Down move, Enter chooses, Escape closes it and gives the focus back, a click
elsewhere closes it.

An entry opens a **list above the source pane**:

- its heading names what it lists and how many (*Implementors of #printOn: · 131 methods*);
- each line is a method — `Class >> selector` or `Class class >> selector`, its package and protocol
  beside it;
- a note over the list for a selector the compiler inlines or sends by `sendSpecial`, whose sends no
  literal names;
- **More** while methods are not listed yet (100 at a time) and **Close**.

Choosing a method in it, by a click or with Up, Down, Home, End and Enter as in the other lists,
browses it: its package, class, side, protocol and selector are selected in the four lists and its
source is shown, while the list stays open with the method marked.

The list is asked for again after every method or class change, this tab's or another's, so that it
stays the image's answer; Implementors lists the classes bound to their names that define the
selector themselves (a retired version implements nothing), Senders the methods whose literal frame
or one of their blocks' holds it.

#### Every list's menu

*Records: slice WS-E10.1; ADR-021 D.*

Since slice WS-E10.1 **every list has a menu**, the method menu's kind: its **▾** button in the
column's head — **Package ▾**, **Class ▾**, **Protocol ▾**, **Method ▾** — or the list's context
menu, the right button on an item (which selects it first; a greyed superclass is not selected),
Shift+F10 or the context-menu key on the list (at the selected item).

Each is the WAI-ARIA menu button: Enter, Space or Down on the button opens it on its first entry, Up
on its last, Up and Down move, a letter moves to the next entry it begins, Enter or Space chooses,
Escape closes it and gives the focus back, a click elsewhere closes it, and one menu is open at a
time.

An entry that does not apply to the selection is shown **disabled** — reachable by the keys, never
chosen:

- what reads a class or a method (Export as Tonel, Class references, Implementors, Senders) wants a
  class bound to its name or a selector, the reading entries of a selector serving a retired
  version's or a derived method too;
- what changes a class (New and Remove protocol, New method, Remove class) wants a class bound to
  its name, never a retired version;
- what changes a package (Remove package, New class) wants a package of the registry, never
  `(unpackaged)`;
- Remove method… is off for a derived or retired method.

The tool bars' buttons moved into the menus, none lost:

| Menu | Entries |
|---|---|
| **Package ▾** | Find class…, New package…, Edit package…, Remove package… (the packages' Remove… before) and Export as Tonel |
| **Class ▾** | Class references, New class…, Remove class… (the classes' Remove…) and Export as Tonel |
| **Protocol ▾** | New protocol… and Remove protocol… |
| **Method ▾** | Implementors, Senders, New method… and Remove method… |

None of the buttons had a keyboard shortcut. The editors' own bars — the method's Save and Revert,
the class pane's Save, Revert and Create new version, the package pane's Define and Cancel, the
export's Copy and Close — stay with their panes, and what changes the view stays in the column's
head: the protocols' **Instance**/**Class** switch and the classes' **Flat**/**Hierarchy** switch.

#### Find class…

**Find class…** opens a dialog in the page — a modal `<dialog>`, never a browser prompt —, whose
field matches class names as one types (`code.findClass`, asked once typing pauses for 120 ms),
case-insensitively, in this order and then by name, at most 50 with how many there are:

- exactly;
- as a prefix;
- by its **capitals** — each part of the pattern that begins at an uppercase letter begins one of
  the name's humps, in order, those between skipped: `OC` and `OrdCol` find `OrderedCollection`, as
  Pharo and VisualWorks find a class;
- or as a substring.

Each class is listed with its package; Up and Down choose, Enter or **Browse** (or a click) selects
its package and then the class, keeping the side, the focus on the classes list; Escape, **Cancel**
or a click outside closes it. A retired version is not found: Find class finds the class a name is
bound to.

#### Class references

**Class references** lists, in the list above the source pane where Implementors and Senders are
listed (*References to Foo · 3 methods*), the methods that refer to the selected class: those whose
literal frame, or one of their blocks', holds the class's global binding (`code.references`) — on
the class side too, the references being the class's —; a line browses its method, More pages, the
list is asked for again after every change, as the method menu's lists are.

After them, marked retired (*bound to a removed Foo*), come the methods still compiled against a
removed class of the name, with the text that saving one again with its source rebinds it (slice
WS-K43).

#### The hierarchy

The classes' **Hierarchy** shows the package's classes indented under their superclasses; a
superclass of another package is shown **greyed**, with its package, where it places its subclasses,
and is **not selectable** (a click, the keys and the context menu pass it over: browse it in its own
package, through Find class…), so that the list stays the package's classes.

A class without a superclass comes first; a retired version is listed under its superclass and takes
no subclass, the classes naming their superclass by name, which finds the class bound to it.
`code.classes` answers each class's `superclassPackage` for it (additively: an older page ignores
it). The choice is kept in the tab's `sessionStorage` with the selection, so a reload shows the same
view.

#### New protocol… and Remove protocol…

**New protocol…** asks, in the same kind of dialog, for a protocol's name and adds it, **empty**, to
the selected class and side, selected (an existing name is selected instead).

A protocol exists through its methods' categories (ADR-005), and Tonel stores no empty protocol, so
an empty protocol lives in the tab's session state — its `sessionStorage`
(`manytalk.browser.protocols`), listed in italics with 0 methods — until a method is saved into it:
New method… takes the selected protocol as its template's, and once the save files the method under
it the protocol is the image's and the tab keeps it no more. The dialog's hint says so.

**Remove protocol…** removes an empty protocol at once, without asking; a protocol with methods
after a confirmation that names how many (*Remove the protocol accessing of Foo and its 3 methods
from the image?*), its methods removed with it, as VisualWorks and Pharo do: `code.removeProtocol`
removes each through `code.removeMethod`'s path — one `PackageManager apply:` of a `MethodRemoval`
each, its change record (`#methodRemoved`) and, under `serve --sources-dir`, the class's Tonel file
rewritten —, after every check.

These are refused before the first removal, so the refusal reaches the status line with every method
in place, never a half-removed protocol:

- a retired version;
- a protocol holding the class side's generated `initializeDeclaredBindings` (the header derives it;
  `code.removeMethod` refuses it);
- a protocol whose methods are no longer those the confirmation counted (another tab changed it:
  *stale*, asked again).

Method removal itself is not refused for a class of the kernel's packages, so neither is a
protocol's.

#### The class pane's divider

*Records: slice WS-K9.*

The class pane's header and comment share its height through a **divider**: the *Comment* row
between them is a separator, the WAI-ARIA window splitter, which the pointer drags — pressing it
leaves the focus where it was — and which, once it has the focus (Shift+Tab from the comment: Tab in
the header inserts a tab), Up and Down move by a line of the header, Home and End to either pane's
minimum, and Enter to the header's minimum and, pressed again there, back.

One pane grows as the other shrinks, each within its minimum height, and the tool bar under them
stays where it is; the split lasts while the page lives and keeps its proportion when the window's
height changes.

A pane alone above or below its tool bar — the method editor above Save, Revert and the protocol,
the export's text, the workspace's text — fills its space and has no grip, so its tool bar stays
fixed. Until slice WS-K9 every text area had a grip, and those of the panes that grow with the
window resized nothing: a growing flex item's height is its share of the space, which the height a
grip sets does not change.

The package pane's comment, a form field, keeps its grip, which works: the form grows into the
pane's free space below it.

#### Several writers

*Records: slice WS-MV2; ADR-035 K.3; the administrator's decision D140.*

Since slice WS-MV2 (the administrator's decision D140: "the user can see what claude is doing in the
code, but also contribute directly") the browser is a view of the image's code that registers what
it shows with the image's dependency registry (`changes.watch`, view `browser`):

- the list of packages and the selected package's classes;
- the shown class's definition, comment and protocols of the side;
- the shown method and the open Implementors, Senders or Class references list.

They are registered again whenever the selection changes, before the reads it asks for, so that a
change between the two is not missed.

Each updates when what it shows changes, by any writer — another tab, Claude's MCP workspace, an
evaluation (this tab's own evaluations come from the stream: the registry tells a tab's views
nothing of the tab's own changes, and the operation that made a change through the browser refreshes
what it changed) —, and the status line names who and when: *Shape >> area changed by Claude,
workspace w2, 10:42: reloaded.*

A **gap** — notices the view's queue had no room for, registrations the bounded registry dropped, a
reconnection — makes the view register again and reload what it shows: the lists read again keeping
the pane, the open editor checked against the image (an unmodified one reloaded, one with unsaved
text compared), an open references list asked again. A burst of more than 16 notices waiting is
applied as one such reload.

*The user's contribution, never overwritten.* An editor keeps its **base** — the method's source and
epoch, the class's header and comment as loaded, or, for **New method…** and **New class…**,
*absent* — and its unsaved text includes the **Protocol** field and both halves of the class pane.

The **compare view** opens between the heading and the editor when:

- its method or class changes under unsaved text — a new version of the class, its removal or its
  definition under the name counting as a change of each of its methods —;
- or its save is refused `stale` (another writer's change that the notice had not brought yet);
- or a New pane's target exists (`stale { exists: true }`).

It shows who changed it and when, and three columns — the base, theirs and yours, theirs and yours
as their differences to the base, line by line, a method's protocol above each (a category moved is
a change too); a class removed under the pane is theirs *removed*. Its choices:

- **Keep mine** saves yours over theirs, theirs as the new base (its epoch; *absent* when theirs was
  removed), and theirs stays in view until **Close**;
- **Take theirs** shows theirs in the editor and keeps yours in the tab's storage, which **Put mine
  back** returns, unsaved, over theirs — one undo per tab: a later Take theirs replaces it;
- **Merge** makes theirs the base and leaves yours in the editor to merge by hand, the compare view
  beside it, and **Save** saves the merge.

The second save that overwrote unseen is retired. Unsaved text survives a reload in the tab's
storage with its base, and comes back over the method or class it was typed for — compared, when the
image moved on meanwhile; a New method or New class pane's text comes back in its pane.

An editor whose base the image still holds takes the base's epoch afresh after a reconnection, a gap
or a reload, since a restarted image counts its epochs from 0 again.

*What Claude depends on.* The lists **mark** (◆ after the name, who in the item's title) the
packages, classes and methods an MCP workspace's registrations name (`changes.marks`, read when the
lists change and every 5 seconds while the Browser is shown), so that the user knows which edit will
reach Claude. **Follow** (chosen in the Changes view, below) opens each method the followed writer
saves as it saves it, with a banner and **Stop following**, while the browser holds no unsaved text.

#### Known limits

Known limits of this first version, observed in a real browser session on 2026-10-17:

- the four lists are about ten rows tall, so long packages (`Kernel-Exceptions` has 25 classes) need
  scrolling;
- the binary selectors (`+`, `-`, `*`, …) are shown but carry no accessible name in the selectors
  list, so screen readers and the `find` tools cannot address them by text.

And of the class editing (WS-E8.2):

- a header change in place moves a class to another package only through its header's `#package` key
  (`code.defineClass`'s `package` names the class's package then);
- a class defined with methods, or a new version with methods of its own, is the protocol's
  (`code.defineClass`'s `methods`) — the page defines a class and then adds its methods one by one;
- a retired class is addressed by its identity hash, which `code.classes` answers, since its name
  finds another class or none.

### The Changes view

*Records: slice WS-MV2; ADR-035 K.3.*

The **Changes** view (`<mt-changes>`, `web/mt-changes.js`) lists the image's one ordered stream of
code changes, newest first: the time, what changed (`Shape >> area`, a class, a package), the kind
and who made it — *Claude, workspace w2*, *browser session 3* or *this tab*, *an evaluation in …*
(`originLabel`) —, filtered by **Show** (every writer, or one).

![The Changes tab: the code changes, newest first, each line with its time, the method, class or
package changed, its kind, who made it and its package, under the Show and Follow
selectors](images/web-tools/changes.png)

*Notice the Show and Follow selectors and, on each line, the kind of change and the writer.*

What you can do there:

- choose an entry, by a click or with Up, Down, Home and End: it shows the difference between the
  version the change replaced and the one it made (`changes.versions`, line by line: `-` the version
  before's lines, `+` this change's);
- **Browse**, Enter or a double click opens it in the Browser;
- **Follow** a workspace hands the Browser that writer ([several writers](#several-writers)) and
  switches to it.

The page keeps the latest 1 024 changes (`changeLog`, which the browser reads too): when the tab's
session attaches it subscribes since the last `seq` it saw (`changes.subscribe { since, life }`),
the image replaying what it missed from its ring, and it reads the ring again (`changes.list`) when
it has nothing yet, after a gap of the stream, or when the image is a new one.

### The Approvals view

*Records: slice WS-MV3b; ADR-035 K.4 item 6; the administrator's decision D142.*

When Claude, through the image's MCP endpoint, would replace a version another writer made — or
close a unit of the change journal over project files that differ from the image (`checkpoint`'s
accept) —, the endpoint asks the user, and where a listener serves browser tabs on the same image
(`manytalk serve --mcp`, `manytalk mcp --web-port`) every tab lists the question too. While one
waits a banner over the tools says how many (**Review** opens the view) and the menu item reads
**Approvals (n)**.

The **Approvals** view (`<mt-approvals>`, `web/mt-approvals.js`) shows each approval:

- its number, the tool and the asking workspace's session;
- the dialog's text — who asks, each target with who changed it and when, the line difference from
  their version (`-`) to Claude's (`+`);
- how long it stays answerable (ten minutes from asking);
- and its two choices, **Replace** and **Keep** (**Accept the files** and **Keep** for the files).

The first answer — this page's, another tab's or Claude Code's dialog — decides; an answered
approval shows who answered until the endpoint settles it, and a settled, expired or withdrawn one
leaves the list. The page keeps the list from its subscription (`approvals.subscribe` when the tab's
session attaches) and the `approval` events, and reads it again after a gap. Under `--approve-in
browser` this page's answer is the only yes the image takes ([the command line](cli.md#mcp)).

#### Don't ask again, and the standing grants

Since slice WS-MV7 (the administrator's decisions D144 and D145) an overwrite asked for a Claude
Code session — a workspace opened with `client`, Claude Code's session id; every workspace of one
session is one writer, which overwrites its own code unasked — offers a third choice, **Replace, and
don't ask again for this session**: the write is applied, and the session replaces other writers'
versions without asking while it has a workspace open in the image — never the image's own code,
never past the notices' gate.

**Standing grants**, under the approvals, lists every grant in force — its writer, who gave it —
with **Revoke**, which ends it; a grant ends too with its writer's last workspace and with a restart
of the image.

Since slice WS-MV8 (the administrator's decision D146), where the image was given one writer name
for all of one's Claude Code sessions (`manytalk mcp --writer`, the plugin's `writer` option,
`ClaudeMCP` by default), every session's workspaces are that one writer, **Claude Code ClaudeMCP**:

- the third choice reads **Replace, and don't ask again for Claude Code ClaudeMCP**;
- the grant holds for every session under the name, its line names that writer (`grants`' `writer`,
  beside the granting session's `client`);
- and it ends with the name's last open workspace.

Without a name (`--writer session`) the writer is the session, `Claude Code session <id>`, as above.
Every tab of the page is one writer, the browser: Claude's dialog names it so; between tabs the
compare view still opens when another tab's change lands under unsaved text, as a workspace's stale
base is still refused.

### The Workspace and the Transcript

The **Workspace** view shows the workspace, where you evaluate Smalltalk, next to the transcript,
which shows what the image writes to `Transcript`. The **Transcript** view shows the same transcript
full width.

![The Workspace tab: the workspace with Do it, Print it and Inspect it on the left, the transcript
with Clear on the right](images/web-tools/workspace.png)

*Notice Do it, Print it and Inspect it over the workspace, and the transcript beside it.*

What you can do there:

- type `3 + 4`, select it, and press **Do it** or Ctrl/Cmd-D. Without a selection only the line with the cursor runs;
- **Print it** or Ctrl/Cmd-P inserts the result after the selection;
- **Inspect it** or Ctrl/Cmd-I opens the result in the Inspector, unless it has nothing inside, such as a number;
- evaluate `Transcript show: 'hi'` in the workspace, and it appears in the transcript.

While an evaluation runs the workspace does not react and shows the busy cursor, and its text is
kept across a reload ([every tab has a session of its own](#every-tab-has-a-session-of-its-own)).
The Workspace and Transcript rows of [the tools' table](#the-tools) list their operations.

#### When an evaluation fails: Wait at errors

An evaluation that fails ends, and you see the error and the methods that led to it. Tick **Wait at errors**, and it
stands still at the error instead, wherever there is something to choose, until you say how it goes on:

![The workspace with an evaluation that waits at a division by zero: under the error a button for each way
on, fields for values, and the time left](images/web-tools/workspace-waiting.png)

*Notice the time beside Give up. When it is over, the evaluation gives up by itself.*

- **The first buttons**, *Use another value* and *Answer nothing* in the picture, are the ways on that the program itself
  offers, its [restarts](glossary.md#restart). One that needs a value has a field beside it.
- **Go on with this value** puts a value in the place of what failed, a division by zero for example. Type a number, or a
  text in single quotes. Nothing else is taken, and nothing you type there is evaluated. If an object is open in the
  Inspector, you can go on with it too.
- **Send again** is there when an object did not understand a message. Open the Browser, write the missing method, come
  back and press it. In every other view a notice at the top leads back.
- **Give up** ends the evaluation with the error, as without the box.

The result then appears where it always does: in the status line, in your text for **Print it**, in the Inspector for
**Inspect it**. The evaluation may also meet its next error and wait there.

Try it with `10 + (1 / 0)`: tick the box, press **Print it**, type `5` into the field and press Return.

Meanwhile you can use every other view, but nothing else can be evaluated or inspected in this tab. If you reload the
page, the question is there again. If you close the tab, or the page loses its connection for as long, the evaluation
gives up after a minute.

**You have ten minutes.** To have half an hour, evaluate this in the workspace:

```smalltalk
Smalltalk at: #EvaluationWaitSeconds put: 1800
```

It holds for every later wait, in every tab, until the image is started again.

The box is off until you tick it, and each tab remembers its own. An error that leaves nothing to choose, such as
`Error signal: 'no ink'`, ends the evaluation at once. When an error leaves a transaction, the transaction's work has been
undone by the time you are asked. An evaluation in the Browser never waits. What exactly happens is under
[An evaluation that waits at its error](#an-evaluation-that-waits-at-its-error).


### The processes tool

The **Processes** view shows this connection's task and the scheduler's processes, the transactions
in progress and the actors. It has eight sections and a toolbar (since slice WS-E9.2 **This
session's actors**, since slice WS-MV2 **Activity**, below), each section under its badge,
*lifecycle* or *diagnostics*. From here you also cancel another session or any session's evaluation,
and stop the server.

![The Processes tab: This connection and This session's actors under the lifecycle badge, then the
processes of the scheduler with the Workers column, Provisional attempts, Actors with their wait
chains, Admission ledger, Collections and Activity under the diagnostics
badge](images/web-tools/processes.png)

*Notice the lifecycle and diagnostics badges, the Workers column and Stop server… in the toolbar.*

The toolbar has **Refresh**, **Auto-refresh every second** (while the view is shown and the
connection is up), **Show ended processes** and, at its end, **Stop server…** (the `server.stop`
operation after a confirmation: every connection closes, this tab's included, and `manytalk serve`
exits).

**Show ended processes**: a host's process stays in its slot once it has settled, so that the host
can read its outcome, and its `terminal` row is hidden by default; a settled child — a connection's
task included — leaves no row, because the scheduler forgets it (ADR-011 A.2).

The badges are the §31 distinction made visible: diagnostics are implementation observations outside
the logical lifecycle APIs and outside the Level 0 guarantee, and the operation exposes no worker
identity, record index or other process's priority.

#### This connection

**This connection** (badge *lifecycle*) names the task serving this tab — since slice WS-E9.0 its
session's front process, `session <number>`; before it the connection task, `connection <handle>` —
and its base priority, from `lifecycle.self`: the only lifecycle facts the session holds authority
for (§8.11.7); nothing about another process is answered there, and no attempt; the line also names
the session's evaluator actor, in whose turns its evaluations run (from `session.attached`).

#### This session's actors

**This session's actors** (badge *lifecycle*, `lifecycle.actors`, since slice WS-E9.2), above the
table, lists the actors the session holds a handle for — its evaluator actor, the server's listener
`web server`, the sources writer under `--sources-dir`, and the actors its evaluations answered (an
evaluation answering `Actor spawn: …`'s control, or an `ActorReference`, is kept, at most 16, the
oldest dropped) — as their holders see them: name, role, state and the pid of the turn the actor
runs now.

An actor's turns are fresh processes, so the listener's and the evaluator's process rows change pid
from turn to turn, as the administrator noticed (D42); their actor rows here stay, the current
turn's pid beside them ("process 34", or idle).

**Close…** (`lifecycle.closeActor`, after a confirmation) is §15.7's authorized termination request
— new sends fail, queued messages never start, a running turn is cancelled —, offered where the
session may make it: only the process that spawned an actor, or the actor itself, may close it
(ADR-017 E.2).

A durable session's evaluations run in turns of its evaluator, each a fresh process, so an actor an
earlier evaluation spawned is listed without Close… (its row's title says why); the session's own
evaluator closes with its session, and the listener with **Stop server…**.

#### Processes of the scheduler

**Processes of the scheduler** (badge *diagnostics*) is the table `diag.processes` answers from
`RuntimeDiagnostics processes` (§31; ADR-011 A.1, H.10). Its columns:

- pid, name, band;
- pool (`default`, or `secondary` for a task created with `Task execute:on: #secondary` when the
  image runs with `--secondary-pool N`; §6.6);
- state (`runnable`, `running`, `waiting`, `terminal`);
- the logical kind of a wait (`service` for a socket read or accept, `future`, `checkpoint`,
  `sleep`, `access` for a waiting shared-storage access, …);
- the interpreter steps so far;
- in the **Transaction** column, the mark `attempt` on a process that runs a transaction (inside
  an attempt or at its retry point; ADR-019 N);
- and under `--low-latency` (since slice WS-Y4; ADR-037) **Local words** and **Local freezes**, the
  chunk words and the freezes of the process's local domain, both columns hidden without the switch.

The table scrolls sideways where the window is narrower than its columns, so every row's **Server
control** stays within reach.

There is one row per process the scheduler knows:

- the listener actor's current turn `web server` (each serving slice is a fresh process named after
  the actor, so its pid changes from slice to slice);
- one `session <n>` per tab's session — its front process, the same across a reload — and, while one
  of its evaluations runs, the turn of its evaluator actor, `session <n> evaluations` (both since
  slice WS-E9.0);
- a `connection <handle>` for a request being served (an asset, or an upgrade not yet handed to its
  session);
- the turns of the other actors that are running, and whatever the evaluations spawned.

The row of this connection's own task is marked.

#### The Workers column

Since slice WS-E9.2 (the administrator's decision D43; ADR-022 L.5 as amended) the table's
**Workers** column, after **Steps**, counts the workers active for each process now — the worker
running it, those running its speculative attempts (Level 0's shells, under its pid) and those
running the members of its structured operations, a member of a member's operation included.

So a workspace evaluation running a `parallelCollect:` over fifteen members on enough workers shows
15 on its row (`session <n> evaluations`, waiting on its operation) while each member's row shows 1;
the cell is blank for none and its title tells the three parts apart ("14 workers run members of its
structured operations").

A line above the table gives the busy workers of the total from `diag.workers` — "Workers: 15 of 15
busy · 0 polling for work, 0 asleep · the parallel executor: default pool 15 workers, 15 busy" —,
the workers by number only, never which runs what (§31 allows diagnostics to expose physical
workers; the operation answers counts).

Under the parallel executor a process another worker runs is listed with its name and steps — before
the slice its worker held the process and the row showed neither —: each worker publishes the
process it runs, and the snapshot is read while the world is stopped for a moment. Now and then such a
row still shows neither: for a moment, while a worker takes the process up or waits to stop the others,
and for as long as the process waits in the operating system, such as for output that nobody reads.
Under the reference executor the one worker runs the asking session's process, so nothing else counts a worker
at the moment of the snapshot.

#### Cancelling a session or an evaluation

Since slice WS-E8.4 (ADR-021 D.5) the row of **another** session's front process — or of another
connection's task — has a **Cancel…** button in its **Server control** column. After a confirmation,
`server.cancelConnection { pid }` asks the listener actor to cancel that task through the
cancellation capability its connection table holds:

- the listener forgets the session's id first;
- the task unwinds at its next send, backward jump or park;
- its `ensure:` closes the evaluator actor, whose evaluation ends with the cancellation, and the
  socket;
- and that tab reconnects to a new session and says so under its workspace.

The status line says "Cancelled session 2: its tab reconnects." It is a control of the server over
its own connection tasks, the `server.*` kind of `server.stop`, not a debugger: nothing of the
cancelled process — its stack, its objects — is read or shown (§28.2), and the image refuses a
cancel of the asking tab's own task (`ownConnection`; close the tab instead), so that row has no
button.

Since slice WS-E9.0 (the administrator's decision D42) the row of every **session's evaluation** —
this tab's own included — has a **Cancel…** of its own, marked "← this tab's evaluation" or "←
session 2's evaluation" in its name cell: the page learns which rows they are from
`server.evaluations`.

After a confirmation `server.cancelEvaluation { pid }` cancels that evaluation alone — this tab's
through the request its session made, another tab's through the listener actor, which hands that
session the cancel, so that every evaluation is cancelled by the session that started it and no
session holds another's capability. The turn unwinds at its next send, backward jump or park, the
session, its socket, its other tools and the inspector's other objects go on, and that tab's
workspace says "The evaluation was cancelled (Cancel… in a Processes view)".

#### Provisional attempts

**Provisional attempts** (badge *diagnostics*, ADR-019 N; §31, §4.16.7) lists `RuntimeDiagnostics
attempts`: the transactions in progress, whose reads and writes stay provisional until they commit,
oldest first — pid, process name, state (`running`; `parked` on a wait, with its kind; `committing`,
held before its commit; `retrying`, at its retry point between two attempts, with no log), the
attempts discarded so far and the sizes of the read set, the redo buffer and the undo log; counts
and pids, never contents, locations or versions.

A totals line counts them by state, with the discarded attempts summed, and says when more exist
than are shown (at most 50). The records are rendered generically, as the Regions view renders
leases: a field a later runtime appends gets a column of its own.

Since M6 each row also shows its open `atomicNested:` layers (**Layers**) and the transaction-local
grants its process holds (**Local grants**, ADR-020 I.8: a member's per-position grants; a family's
parent holds the operation's own).

The **families** of closed children (ADR-020 N.2; §20.1, §20.12.1) are drawn as a tree. Inside a
transaction the invocations of a `parallelCollect:`, `parallelDo:` or reduction are members of a
family, and the parent's row — the attempt that admitted the operation, parked in its join — is
followed by a row with the family's counts ("Family of 3 positions, 1 established in logical order
(1 succeeded, 0 failed, 0 cancelled) · 0 invalidations, 0 re-executions · window 0: one member after
another · 1 not started"; the transaction's doom when it is doomed), then by its members, indented
one level per family, a nested family's under the member that admitted it.

A member's **Member** cell names its position (`C1`), its state — running, complete, awaiting its
turn (M6b), re-executing, abandoning — and a complete member's candidate outcome, with a badge for
its mode, *head* or *candidate*, and the badge *provisional* on a complete outcome: §20.12.1's
provisional detection, which the family's owner establishes in logical order, after which the member
settles and leaves the list and the family's row counts it.

A member waiting for its establishment is parked on the wait kind `turn`. A totals line adds the
families and the members by state. A transaction is shown only here, as diagnostics: no lifecycle
operation lists an attempt, a member or a transaction-local grant (§4.16.7's second treatment).

Since slice WS-E9.2 (ADR-022 N.3) *Provisional attempts* also lists the speculative attempts of
Level 0 under `manytalk serve --level0`, and since slice WS-L2.1 under `--level0=broad` too — the
owner's pid and name, the state (`issued`, a preempted or held attempt too; `running`; `done`;
`dropped`), the method's class and selector and the slot of its owner's table, in the **Kind**
column after the badge *Level 0*, where a transaction's row says `transaction` —, with the badge
*Level 0* beside *diagnostics*.

The view shows `diag.levelZero`'s counts while the session runs Level 0 in either form: a line above
the table — the candidate sends, the attempts issued, accepted and dropped, by cause, the
observations that helped or waited, the rewinds, the predictor's suppressions, the attempts live —,
since slice WS-K12 opening by the form, "Restricted Level 0 (serve --level0):" or "Broader Level 0
(serve --level0=broad):". The totals line counts the Level 0 attempts apart from the transactions.
Counts and names, never a value (§31, §21.6).

#### Actors and their wait chains

**Actors** (badge *diagnostics*, ADR-017 J, §31.1) lists `RuntimeDiagnostics actors` — name, state,
the active turn's pid, queued messages, the mailbox capacity (`unbounded` for a mailbox declared so;
one spawned without a declaration shows the default, 1024), senders waiting for room, turns and
failures; counts and pids only, never actor contents; at most 50 rows, the live actors first, with a
note when there are more.

Below it come the **wait chains** of `RuntimeDiagnostics waitChains`, one sentence per edge
("process 12 (turn of 'A') waits for a request to 'B', active (turn 15)"; an edge the runtime cannot
follow, such as the listener's accept, is marked an unknown dependency).

A waiting shared-storage access (`awaitAt:`, `awaitAt:put:`; ADR-019 I.4, §31) is a known edge to a
holder of an ordinary grant that suspends it — or, while it only waits for its turn, to the access
queued ahead of it, which the edge does not tell apart — named with the process names of the table:
"process 17 'writer' waits for access to a shared storage on process 15 'borrower', which holds a
grant suspending it or is queued ahead of it".

A transaction waiting at its retry point for a grant's return (I.3) is named so: "process 18 'w', a
transaction at its retry point, waits for access to a shared storage that a grant held by process 15
'borrower' suspends".

A chain that returns to a process or actor already on it is a **cycle** — a logical deadlock the
runtime names but does not resolve (§15.9.1) — and is highlighted, together with the rows of the
actors, processes and attempts on it: a borrower that waits for the task its borrow keeps waiting
closes one through an access edge.

#### Admission ledger and Collections

**Admission ledger** (badge *diagnostics*) lists the first ten of the seventeen counts of
`RuntimeDiagnostics ledgerCounts`.

**Collections** (badge *diagnostics*, since slice WS-E8.4; ADR-021 D.7, E.1; §29.1, §31) lists the
collector's counters of `RuntimeDiagnostics collections` (`diag.collections`): the stop-the-world
collections so far, their total and their longest pause in milliseconds, the words the last one left
live — since 0.4 the words its parallel copy counted, exactly (ADR-032 C.3) — and the root slots it
visited — counts only, the numbers `gc_costs` reads; since slice WS-E11 the collections by trigger
and by pause too, which the System view groups; a counter a later runtime adds is listed under its
own name.

The copy threads' record, `RuntimeDiagnostics copyThreads` (ADR-032 D.4, D.5: the count-up's knee,
V₀, placement, time and steps, the last collection's threads and the observer's readings), has no
operation of its own: evaluate it in the workspace.

#### Activity

**Activity** (badge *diagnostics*, since slice WS-MV2; ADR-035 K.3), the last section, lists newest
first what the server's listener tells of its sessions as it happens (`activity.subscribe`, the
`activity` events): a tab's session or an MCP workspace opened or closed, an evaluation or a test
run started, ended or cancelled — "an evaluation started in session 4" —, each arrival refreshing
the view while it is shown; the tables are the samples of the rest (§31).

### The region and lease inspector

*Records: M4, ADR-018 K; shared regions since M5, ADR-019 J.9.*

The **Regions** view (`<mt-regions>`) shows two kinds of facts under their badges, with a toolbar
(**Refresh**, **Auto-refresh every second**) and a status line like the processes tool's. Under
*lifecycle* it shows the regions this connection's evaluations answered and kept; under
*diagnostics* the leases and structured operations of the whole image.

![The Regions tab: This connection's regions with its owned and shared regions under the lifecycle
badge, then Leases, Structured operations and Counts under the diagnostics
badge](images/web-tools/regions.png)

*Notice this connection's own regions under lifecycle, apart from the image-wide diagnostics.*

What you can do there:

- keep a region: evaluate `OwnedRegion create` or `SharedRegion create` in the workspace, or a doit
  whose last statement is a region, and read it here;
- watch the leases, the structured operations and the ledger's counts of the whole image;
- **Refresh**, or **Auto-refresh every second**.

#### This connection's regions

**This connection's regions** (badge *lifecycle*, `lifecycle.regions`): the session keeps every
`OwnedRegion` and every `SharedRegion` an evaluation answers — evaluate `OwnedRegion create` or
`SharedRegion create`, or a doit whose last statement is a region, and it is kept; any other value
is not — at most 16 of both kinds together, the oldest dropped.

Since slice WS-E9.0 the session's evaluator actor keeps them, whose turns created them, so a reload,
which reattaches to the session, keeps them, and only a new session starts with none; while an
evaluation of the session runs the view asks `diag.grants` alone and keeps this part as it was,
saying so.

Region 0, the boot shared region of `#globals` instances and class-side cells, has no `SharedRegion`
and is never listed (ADR-019 J.8). The kept regions are shown in two groups, each with a sentence
saying what such a region is and who may use it, one card per region, newest first.

**Owned regions** (§4.12): the session's task created them and owns them — the owner allocates into
one, reads and writes its objects, registers subregions and ranges and lends them to structured
children, and no other execution accesses it but under such a borrow — so the task inspects them
through the ordinary owner-only protocol.

Each card of an owned region shows the region's id, whether a transfer unit seals it, its
registrations (§4.13: subregions, ranges with their first slot, length and target class, unions with
their number of parts, each with its validity) and the ordinary grants lent from it now (mode,
footprint kind, holder pid, state — `OwnedRegion >> grants`). A region that belongs to another
domain after a transfer shows only its id and sealing.

**Shared regions** (§4.14.5): a shared region of ordinary objects is shared by every execution:
whoever holds the `SharedRegion` may allocate into it (`allocateDuring:`), and every execution
holding a reference to one of its objects may read and write the object's slots through its methods
— each read and each write one shared access, linearizable on its own and atomic with others only
inside `Transaction atomic:`, a store taking only values admissible for repeated sharing — unless a
borrow suspends the access.

Only its manager — the process that created it, or the actor whose turn did — holds its management
capability (`control`): it registers subregions and ranges of the region's objects and lends them,
and it alone inspects them.

A region the session's task manages — it created it in this tab — shows its id, that it is never
sealed, its registrations and the ordinary grants its manager lends from it now (`SharedRegion >>
grants`), read through the management capability as an owned region's are read through its owner. A
region the session only holds — another process created it and handed it over, through a global or a
future's value — shows only what any holder may know: that it is a shared region managed elsewhere,
without id, registrations or grants.

This is §4.16.7's second treatment — the ordinary authority state, reported without claiming that an
access is available now: no transaction in progress is shown here — a transaction's tentative
allocations and writes in a shared region included — and no transaction-local grant (M6).

A grant lives while the structured operation that lends it runs, and that operation is the lending
tab's own evaluation — for a shared region its manager's — so the tab's evaluator is busy until the
lease has returned and answers `lifecycle.regions` only then (since slice WS-E9.0 the tab's other
tools answer meanwhile): a lease is watched under diagnostics, from that tab or another. A session's
front process is an independent child, and its evaluator an actor, which no plan with requests
reaches (ADR-013), so the session holds no lease of its own.

#### Leases, structured operations and counts

**Leases**, **Structured operations** and **Counts** (badge *diagnostics*, `diag.grants`) show,
across the whole image:

- `RuntimeDiagnostics leases` — every live lease with its kind (`exclusive`, `readOnly`,
  `allocation`), grant class (`ordinary`, or since M6 `transactionLocal` for a
  grant a plan makes inside a transaction, with the age of its transaction in the **Transaction**
  column; ADR-020 I.8), state, holder (pid and the holder process's name), depth in its lease tree
  and coverage (`subtree`, `range`, `union`, `fresh`, `sharedStorage`), with totals by kind and
  class, the deepest depth and the range coverages. A structured child's default allocation lease
  has no lease record and is not listed (ADR-018 A9.1);
- `RuntimeDiagnostics scopes` — every live task scope, parallel collection and reduction with its
  kind, state, owner (pid and name), positions, unsettled members and whether it was cancelled;
- and the counts of `ledgerCounts` that bound them (live leases, lease capacity, temporary
  footprints, live structured operations, aggregate capacity, live regions, offer channels, offers).

Counts and pids only, never contents (§31); at most 50 records of each kind, the active leases and
the open scopes first.

A lease over a shared region's subregion or range is listed among the rest, with the coverage an
owned region's would have (`subtree`, `range`, `union`). Since slice WS-A11.1 (ADR-021 D.7) every
record also names its region's kind (`process`, `actor`, `shared`, `image`, `retired`, …) and the
region's diagnostic id — the `id` the lifecycle view shows for a kept region, never an address.

`diag.grants` names them `regionKind` and `regionId` since slice WS-E8.4, and the page shows them in
its **Region** column ("shared 31", "process 12", "image 0"; empty for a borrow of shared storage,
which has no region); before WS-A11.1 a record did not name the region it covers.

A row held or owned by this connection's task is marked. Records are rendered generically: a field
the page does not know by name (one a later runtime appends, which the session answers as
`field<n>`) gets a column of its own under that name and appears without a change of the page.

### The inspector

*Records: M7, ADR-021 D.3; slice WS-E8.3.*

The **Inspector** view (`<mt-inspector>`) shows one object at a time. An object reaches it from the
workspace: **Inspect it** (the button, or Ctrl/Cmd-I) evaluates the selection and, when the value
has state — any value but a SmallInteger, a Character, `nil`, `true` and `false` —, opens it here
(the evaluation's answer carries the value's handle, `object`); a value without state stays in the
workspace's status line.

![The Inspector tab: an identity object with its class, kind, print string, hashes and retired mark,
its fields with Inspect, its indexed elements with Previous and Next, and its owner under the
diagnostics badge](images/web-tools/inspector.png)

*Notice the object ID left unobserved until Observe ID, and the owner apart under diagnostics.*

The tool bar has **Back** (along the trail of objects opened), **Refresh**, **Observe ID** and
**Release**, and four sections:

- **Object** (badge *lifecycle*):
  - the class;
  - the kind — *identity object*, *value*, *class* or *protocol object* (an object of a protocol
    class of ADR-011 C.5: a future, a process, a shared or an actor reference, a shared region,
    compiled code, a descriptor, …);
  - the print string, cut at 1000 characters;
  - the definitive identity hash (§2.2);
  - the semantic hash, *not computable here* when computing it signals an error (an element the
    session may not read, for instance);
  - whether it is a value;
  - whether its class is a retired version — its name bound to another class now (ADR-021 C.5,
    §28.6.6);
  - and, for a value of a class with a descriptor, the descriptor on one line: its version, fields,
    equality key and equality domain, a privileged domain by name, a nominal one by its number,
    which tells two versions of a class apart where the version does not.

  The object ID is not shown: **Observe ID** asks for it (`inspect.id`) — observing an ID reserves
  it for good (§2.5), so the page never shows one unasked —; a value has none (§2.1), and the line
  says so.
- **Fields** (badge *lifecycle*): the named instance variables in slot order, read through
  `instVarAt:` — name, class, print string, and **Inspect** for a field with state, which has a
  handle of its own —; a field whose value the session may not read reads *not readable from this
  session*, and Inspect still opens it. A protocol object lists none: its state is its protocol's
  (§28.2). A remote object's stand-in counts as a protocol object too, but lists the `oid` and the `timeline` of the
  object that it stands for;
- **Elements** (badge *lifecycle*, since slice WS-E9.2): the indexed elements a page of 64 at a
  time, read through `basicSize` and `basicAt:` (`inspect.elements`) — index, class, print string,
  and **Inspect** for an element with state, which has a handle of its own —, with **Previous** and
  **Next** along them ("150 indexed elements; showing 65–128"); an element the session may not read
  reads *not readable from this session*. A protocol object shows none, its slots being its
  protocol's (§28.2); an `OrderedCollection`'s elements are its internal Array's, one Inspect away;
- **Owner** (badge *diagnostics*, `diag.owner`): the owning domain as `RuntimeDiagnostics ownerOf:`
  answers it — a process with its pid, an actor with its reference hash (the `referenceHash` of the
  Processes view's Actors), a shared region, region 0, a value without owner, runtime metadata, a
  read-only object, a unit in escrow or discarded, a retired region — and whether the object is
  reference-free: an implementation observation (§31), never a worker, a tag or an address, shown
  for an object the session may not read as well, since it reads none of its contents.

#### Not readable from this session

Every read runs under the session's own authority — since slice WS-E9.0 a turn of its evaluator
actor's, the actor that owns what the evaluations allocated, before it the connection's task's —
(§28.2: reflection never bypasses an authority rule).

An object another principal owns — an actor's storage reached through a retained alias, say — or one
a live grant suspends — the task lent it exclusively to a child, which holds it — answers
`notReadable`, and the page shows its class, *not readable from this session* with the reason
(`OwnershipError`, `AccessSuspended`) and nothing of its state; the owner section still names the
domain.

A process holds no reference to another process's owned storage outside such a borrow — a
process-owned object never crosses a boundary (§7) —, so these are the ways the inspector meets an
object it may not read.

The session decides it with one read of one slot through the access barrier — the first named
instance variable, else the first indexed slot —, never following the reference it answers.

A runtime-protected object (a future, a process, a shared region, compiled code) refuses that slot
read to every reader, its slots being its protocol's (§28.2), and describes itself through its
protocol, so an indexed object whose slot read is refused counts as not readable only when its
`printString` is refused too (`ToolSession >> readFailureOf:`). A value is readable by every
execution (§1).

#### The handles and their lifetime

A handle is a number the connection's session hands out for an object it keeps for the inspector:
the values with state `eval.evaluate` answered and the fields with state `inspect.fields` answered.
The session keeps at most 64; beyond that the least recently handed out is released, and an object
handed out again keeps its handle and becomes the most recently handed out.

Handles count up from 1 and are never handed out again in a session, so a released handle never
names another object.

The table is part of the session — since slice WS-E9.0 the state of its evaluator actor, before it
of the connection's task —, so a kept object stays alive until it is released (**Release**,
`inspect.release`), dropped, or the session ends. A reload or a reconnection reattaches to the
session and keeps its handles, the view reopening the handle it showed (kept in the tab's
`sessionStorage`) once no evaluation runs, while a new session's handles start afresh, and the view
says so.

While an evaluation of the session runs, the Inspector does not react — its buttons disabled, the
busy cursor —, since its requests would wait for the evaluation, whose actor holds the objects.

**What it never shows**: provisional transactional state — the inspector's reads are ordinary reads
outside any transaction, to which a transaction's tentative writes are invisible (TL2) —,
transaction-local grants (§4.16.7), addresses, worker identities, record indices, another
principal's contents.

### The System reporter

*Records: slice WS-E10.2.*

The **System** view (`<mt-system>`, `web/mt-system.js`; the administrator's request of 2026-11-19)
reports what the session runs with and what its heap does now, from one operation, `diag.system`,
which `ToolSession` builds from `RuntimeDiagnostics` ([Protocol](#protocol)). It also runs a
collection on request and changes the tunable parameters while the session runs.

The toolbar has:

- **Refresh**;
- **Auto-refresh every** with its interval, 1, 2, 5 or 10 seconds, while the view is shown and the
  connection is up;
- **Collect garbage** and **Collect garbage, compacting** (`system.collectGarbage`:
  `RuntimeDiagnostics collectGarbage` and `collectGarbageCompacting`, ADR-034 B.4), each followed by
  a line with the pause it took and the heap before and after it — the live, carved and touched
  words —, the compacting one disabled under `--gc-compact never`, where a requested compaction
  copies, its title saying so;
- and **Show**, a checkbox per section.

The view settings — auto-refresh, its interval and the sections shown — are kept per tab in
`sessionStorage` (`manytalk.system`), as the other tools keep theirs; the view refreshes when it is
shown. Every record is read generically: a key a later runtime adds to an answer is listed under its
own name.

#### The sections

Every section carries the badge *diagnostics*: its numbers are implementation observations (§31),
outside the logical lifecycle APIs and outside the Level 0 refinement guarantee (§21.6), never facts
an application decides on. Words are shown with MiB beside them, times in milliseconds, the share in
per cent.

Each section below is pictured from a 0.8.2 server under the parallel executor, with `--low-latency`
and `MANYTALK_JIT_STATS=1`, after a few evaluations that allocated, committed transactions and
looped.

- **Options in effect**: the session's runtime options ([cli.md](cli.md), section 2) as the image
  reads them back:
  - the executor and its worker threads with the pools, the secondary pool (`--secondary-pool`);
  - the seed (`--seed`: every scheduling decision of the reference executor, a label of the
    repetition under the parallel one);
  - Level 0's mode, the speculation window, the ledger's capacities, the mailbox capacity;
  - the heap's ceiling (`--heap-limit`, by default a quarter of the memory) or its fixed size
    (`--heap-fixed`);
  - the copy threads in force with the start's knee — the count-up's, or `--gc-threads`' count — and
    V₀ in force, the placement and the compaction setting in force;
  - the method cache's sets a worker, fixed (`--method-cache-sets`) or by the image's methods (since
    slice WS-M2; the picture is older).

  ![Options in effect: the executor, its workers and pools, the seed, Level 0, the ledger's
  capacities, the heap's ceiling, the copy threads, V₀, the placement and the
  compaction](images/web-tools/system-options.png)

- **The heap now**:
  - the live words the last collection left, the threshold (the live words and the budget the heap
    rule placed above them);
  - the words carved in the active semispace, the words both semispaces have had touched or are
    planned to be touched ahead, as B.2's test counts them, and the side tables' words;
  - the collections with their last, longest and total pause and the share of the session's wall
    time spent in pauses;
  - the compactions with their last and longest pause, `auto`'s switches and whether the heap is
    switched (ADR-032 E, ADR-034 B);
  - since slice WS-LS2 low space (ADR-032 E.11): the level — normal, low (3/4 or more of the
    heap's bound live after a collection) or critical (collections free almost nothing) —, the
    episodes with the entries into critical, and the least room of the last episode.

  Since slice WS-LS2 a long value — the young space's "Global by reason" — wraps within its
  section in a narrow window instead of running past its right edge.

  ![The heap now: the live words, the threshold, the carved and touched words, the collections and
  compactions with their pauses, and the low-space level with its episodes and least
  room](images/web-tools/system-heap.png)

- **Collections by trigger and pause** (since slice WS-E11; ADR-032 E, E.10; `RuntimeDiagnostics
  collections` read by `ToolSession >> triggersOver:` and `pausesOver:`), every global collection
  counted once in each part at its end, each part summing to the collections:
  - **By trigger**: the heap rule's threshold (an allocation found the space full), a request
    (`collectGarbage` and its siblings, the test runner's, GC stress), the idle trigger, an image's
    save, the idle trigger's memory backstop, and under `--low-latency` the young space's space 3
    full (a refill refused at the allocation bound asks a global stop);
  - **By pause**: below 1 ms, 1 to 10, 10 to 50, 50 to 100, 100 ms and more, and the hiccups, those
    of 50 ms and more — the timed holds' measure.

  ![Collections by trigger and pause: the global collections by what asked for them and by their
  pause](images/web-tools/system-collector.png)

- **The idle trigger** (since slice WS-E11; ADR-032 E.10; `RuntimeDiagnostics idleTrigger`): whether
  it is on (`--gc-idle`; on by default under `serve` and `mcp`), its collections and those a process
  waited for, the memory backstop's compactions and their waits, the quiet gaps it declined — not
  worthwhile, the predicted pause past the bound, an actor's turn pending —, the decisions a timer
  put off, and the last and the longest idle collection's predicted pause against the actual one.

  ![The idle trigger: its setting, its collections and waits, the gaps it declined and its predicted
  pauses](images/web-tools/system-idle-trigger.png)

- **The process-local young space** (since slice WS-Y4; ADR-037, the administrator's decision D193
  (6); `RuntimeDiagnostics localSpace` read by `ToolSession >> localSpaceDiagnostics`): without
  `--low-latency` one line, that it is not engaged — nothing of it is counted then —; with it:
  - **In force**: the budget (`--gc-local-budget`), the live bound (four budgets), the footprint
    bound and the size cut;
  - **Words**: the share of the words allocated locally, the words and objects allocated locally,
    and the words the local route left global, in all and by reason (an attempt's, the execution's,
    another tag, no domain, a `Freeze` row running, a weak format, a class kept global, past the
    size cut, space 3 full);
  - **Freezes by cause**: the footprint bound's first — a domain whose budget fragmentation
    exhausts, the pressure D193 (6) asks the page to show —, then the live bound's, an attempt's
    entry, an unaudited primitive, a native step, the escape walk's overflow and reflection, and the
    words frozen whole;
  - **Local collections**: their count, total and longest time, those over 1 ms, the words they
    marked and the frames their roots read;
  - **Escapes**: the walks, the objects and words escaped, the largest walk, the escapes at the
    runtime's crossings;
  - **The space now**: the domains alive, the words carved in space 3, the frozen words awaiting the
    next global stop, the free pool;
  - **Global stops**: the stops that took the space, the chunk words and the live local words they
    took out (copied, or evacuated by a compaction: what keeping a domain's survivors local across a
    stop would have saved);
  - **Freeze rows that froze the most**: the unaudited primitives' names with their freezes, at most
    five — the primitive audit's next candidates;
  - **Checks**: the foreign slow paths and the violations the checks found (0 unless they run).

  The Processes view's table gains **Local words** and **Local freezes**, each process's domain's
  chunk words and freezes, shown only under the switch.

  ![The process-local young space under --low-latency: in force, words, freezes by cause, local
  collections, escapes, the space now, global stops, the Freeze rows and the
  checks](images/web-tools/system-local-space.png)

- **The copy threads' count-up**: `RuntimeDiagnostics copyThreads` — the knee, V₀, the placement,
  the count-up's time and why it ended, its steps (threads, words, time), the threads the last
  collection copied with and was offered, the observer's comparison (ADR-032 D.3 to D.5). The
  start's knee stays reported when the copy threads are set at run time.

  ![The copy threads' count-up: the knee, V₀, the placement, the count-up's time and
  steps](images/web-tools/system-copy-threads.png)

- **Transactions over the session** (since slice WS-E11; ADR-019 N as amended; `RuntimeDiagnostics
  transactions`): the transactions committed; retried, a conflict's retries (nothing waited for
  beyond the backoff) and those that waited for a grant or a pending state apart; aborted, by an
  exception that crossed the boundary, a cancellation and a witness exhaustion — counted where an
  attempt ends, beside the Processes view's live *Provisional attempts*.

  ![Transactions over the session: committed, retried and aborted by
  cause](images/web-tools/system-transactions.png)

- **The JIT** (since slice WS-E11; ADR-036 as amended; `RuntimeDiagnostics jit` read by
  `ToolSession >> jitDiagnostics`):
  - **The code region**: the setting (`--jit`), the code table's entries — a method in a mode each —
    and those with code with their bytes, the code published in the region against its size now
    and its limit (`--jit-code-limit`), its flushes and growths, and whether it is full, waiting for
    its code to pay back;
  - **Exits to the interpreter by cause**: one row per cause while `MANYTALK_JIT_STATS` merges the
    workers' counts; otherwise a line saying so — an exit is counted on its worker alone, and the
    page adds no count to the exit path.

  ![The JIT: the code region and the exits to the interpreter by
  cause](images/web-tools/system-jit.png)

- **Counts**: the admission ledger's seventeen counts with their capacities, the actors' counts, the
  weak references the collections cleared and, under a Level 0 form, Level 0's counts.

  ![Counts: the admission ledger's counts, the actors and the weak
  references](images/web-tools/system-counts.png)

- **Tunables**: a row per parameter — its value in force, its allowed range, a field for a new value
  and **Apply** (`system.set`).

  ![Tunables: the copy threads and the compaction, each with its value in force, its range and
  Apply](images/web-tools/system-tunables.png)

The administrator chose two tunables on 2026-11-19, the collector's knobs:

- the copy threads, `--gc-threads`' meaning (1 to the processors the process may use less one, the
  count-up skipped; refused where a seed must repeat, under the reference executor with a Level 0
  form, the row saying why and its Apply disabled);
- and the compaction setting, `--gc-compact`'s (`auto` and `always` both ways, `never` where the
  heap holds what `never` from the start would: not switched, the ceiling at least twice the live
  words, the threshold within half the ceiling, no pages a compaction touched).

After either change `auto`'s switch is decided again. A new value applies from the next collection,
never inside one ([cli.md](cli.md) says how each option changes at run time); a refusal's reason
shows in the row.


## Reference

This part has the WebSocket protocol of `ToolSession`, the security headers, the process model (a
listener actor, one durable session of two processes per tab — since M8, the administrator's
decision D42 —, the `Transcript` service; ADR-017 J, ADR-011 H.5), the MCP workspaces and endpoint,
how `--assets-dir` works, how `--sources-dir` writes the browser's edits back to the Tonel files
(since M7), files changed on disk, how to add a tool and how the tools are verified.

### The tools

Each tool is a custom element in a file of its own, with its WebSocket operations and the
classification of what it shows:

| Tool | Element | File | WebSocket operations | Classification |
|---|---|---|---|---|
| Browser | `<mt-browser>` | `web/mt-browser.js` | read: `code.packages`, `code.classes`, `code.class`, `code.protocols`, `code.source`; since M7 the editing half — methods (WS-E8.1): `code.save`, `code.removeMethod`, `code.export`, `code.subscribe`/`code.unsubscribe` and the `code.changed` event (since WS-MV1 also `changes.subscribe`/`changes.unsubscribe`, the numbered stream, with `changes.changed` and `changes.gap`); classes and packages (WS-E8.2): `code.classify`, `code.defineClass`, `code.removeClass`, `code.definePackage`, `code.removePackage` (since WS-K45 also `code.package`, Edit package…'s record); since M8 the method menu (WS-E9.1): `code.implementors`, `code.senders`; the pane menus (WS-E10.1): `code.findClass`, `code.references`, `code.removeProtocol`; since WS-MV2 `changes.watch` (what the view shows, registered: its notices `changes.changed` and `changes.gap` with `view`), `changes.marks` and the editors' bases (`absent`, `base`) of `code.save` and `code.defineClass`; since WS-MV5 `code.diskChanges` and `code.loadFromDisk` (Load from disk…) | logical reflection (§28.1): the read side over `Smalltalk allClasses`, `Behavior`/`ClassDescription` accessors, `CompiledMethod` protocol and source, value descriptors and escape schemas; every change through `PackageManager`, the one writer of code modification (ADR-021 C.1): the method saves and removals through the §28.3 path (`Compiler compile:in:classified:`, `Behavior >> addSelector:withMethod:`/`removeSelector:`), class definitions, header changes classified per §28.6.1, new versions (§28.6.2) and removals over the class-definition primitives, the package registry; the change events over `SystemChangeNotifier`, the Tonel export over reflection; nothing written to disk (D2) unless `serve --sources-dir` grants a directory, whose Tonel files the `SourcesWriter` actor then rewrites after every change (`fileWrite`, an external effect; since WS-E8.4, for classes and packages since WS-E8.2) |
| Changes (since WS-MV2) | `<mt-changes>` | `web/mt-changes.js` | `changes.subscribe { since, life }` with `changes.changed` and `changes.gap` (the stream, no `view`), `changes.list`, `changes.versions` | logical reflection (§28.1): the records `SystemChangeNotifier` published, kept in its ring — who made a change (the change journal's writer), what and when, and the sources of the method it installed and of the one it replaced —; nothing changed |
| Approvals (since WS-MV3b) | `<mt-approvals>` | `web/mt-approvals.js` | `approvals.subscribe` with the `approval` events, `approvals.list`, `approvals.answer`, since WS-MV7 `approvals.revoke` (the standing grants); the banner over the tools (`#approvals-banner`) | *lifecycle* of the user's own approvals: the MCP endpoint's questions to the user (ADR-035 K.4 item 6 as amended; the administrator's decision D142), answered by the tab's own session, never by the model |
| Transcript | `<mt-transcript>` | `web/mt-transcript.js` | `transcript.subscribe`, `transcript.unsubscribe`; receives `transcript.output` events | logical: program output through the public `Transcript` protocol, offered by the `Transcript` service actor to the session's subscribed `SharedQueue` (§4.14; ADR-014 §5, ADR-017 J); under `serve`, also the report of a callback's unhandled error (ADR-021 D.5; since WS-E8.4) |
| Workspace | `<mt-workspace>` | `web/mt-workspace.js` | `eval.evaluate`, `eval.choose` | logical reflection (§28.1): `Compiler evaluate:` in a turn of the session's evaluator actor (since slice WS-E9.0; before it, in the connection's own task, §9), with the turn's authority and the actor's allocation domain; the compiler's boundary-capture warnings (`Compiler warningsFor:`, slice A13) listed below the status line; since M7 **Inspect it** (Ctrl/Cmd-I) opens the result's handle (`object`) in the Inspector, and a failed evaluation's logical stack — class, selector, block or not, of the evaluating process — is listed under the status line (ADR-021 D.5; since WS-E8.4); while the evaluation runs the workspace does not react and shows the busy cursor, and its text is kept across a reload (since WS-E9.0); with **Wait at errors** an evaluation may [wait at its error](#an-evaluation-that-waits-at-its-error) for a choice (D243) |
| Inspector | `<mt-inspector>` | `web/mt-inspector.js` | `inspect.object`, `inspect.fields`, `inspect.elements` (since WS-E9.2), `inspect.id`, `inspect.release`, `diag.owner` | two kinds, labelled on the page (ADR-021 D.3, since M7): *lifecycle* — what the session reads of an object it holds, in a turn of its evaluator actor under that turn's authority (since WS-E9.0), through the logical reflection of §28.1 (`class`, `printString`, `identityHash`, `hash`, `isValue`, `valueDescriptor`, `instVarAt:`, and since WS-E9.2 `basicSize` and `basicAt:` a page at a time; the object ID through `objectId` on request only, §2.5), never bypassing an authority rule (§28.2): an object it may not read is shown as not readable from this session; *diagnostics* — `RuntimeDiagnostics ownerOf:` (§31): the owning domain, with a pid or an actor's reference hash, never a worker, a tag or an address |
| Processes | `<mt-processes>` | `web/mt-processes.js` | `lifecycle.self`, `lifecycle.actors`, `lifecycle.closeActor`, `diag.processes`, `diag.workers`, `diag.attempts`, `diag.levelZero`, `diag.actors`, `diag.waitChains`, `diag.collections`, `server.stop`, `server.cancelConnection`, `server.evaluations`, `server.cancelEvaluation`; since WS-MV2 `activity.subscribe`, `activity.unsubscribe` and the `activity` event | two kinds, labelled on the page: *lifecycle* — the session's own front process's name and priority, facts it holds authority for (§8.11.7), and since WS-E9.2 the actors it holds a handle for as their holders see them (`ActorReference >> name` and `state`, the current turn's pid beside them) and their close through a control the session's process is the principal of (§15.7); *diagnostics* — `RuntimeDiagnostics processes` (since WS-E9.2 with each process's Workers count), `workers` (counts only, since WS-E9.2), `attempts` (since WS-E9.2 with restricted Level 0's speculative attempts beside the transactions), `levelZero` (the session's Level 0 mode and counts, since WS-E9.2), `ledgerCounts`, `actors`, `waitChains` and `collections` (§31, §31.1, §29.1): implementation observations, never lifecycle APIs; a transaction in progress is provisional state and appears only there (§4.16.7, ADR-019 N); `server.stop`, `server.cancelConnection` and, since WS-E9.0, `server.evaluations` and `server.cancelEvaluation` are controls of the server over its own listener, connection tasks and sessions' evaluations (ADR-008, ADR-021 D.5), not a debug authority: nothing of a cancelled process is read (§28.2) |
| Regions (the region and lease inspector) | `<mt-regions>` | `web/mt-regions.js` | `lifecycle.self`, `lifecycle.regions`, `diag.grants` | two kinds, labelled on the page (ADR-018 K, ADR-019 J.9): *lifecycle* — the ordinary authority state of the regions this session kept: the `OwnedRegion`s its task created, as their owner inspects them (`registeredFootprints`, `OwnedRegion >> grants`), and the `SharedRegion`s it manages, through the management capability (`control`, `SharedRegion >> grants`), or only holds, as any holder may know them (§4.16.7's second treatment: the ordinary state, without claiming that an access is available now); *diagnostics* — `RuntimeDiagnostics leases`, `scopes` and `ledgerCounts` across the image (§31): kinds, states, counts and pids, never contents |
| System (the System reporter) | `<mt-system>` | `web/mt-system.js` | `diag.system`, `system.collectGarbage`, `system.set` (since WS-E10.2) | *diagnostics* — `diag.system`, one reply built from `RuntimeDiagnostics workers`, `seed`, `levelZeroMode`, `speculationWindow`, `ledgerCounts`, `actorCounts`, `heap`, `collections`, `compactions`, `copyThreads`, `weakReferences` and `levelZero` and `Actor defaultMailboxCapacity` (§31, §29.1, §21.6): implementation observations, never facts to decide on; `system.collectGarbage` (`RuntimeDiagnostics collectGarbage`, `collectGarbageCompacting`; ADR-034 B.4) and `system.set` (`RuntimeDiagnostics copyThreads:`, `compactionSetting:`; ADR-032 B, D.4 and ADR-034 B.1 as amended) are the session's controls of the runtime, diagnostics as `collectGarbage` is: no lifecycle API, nothing of a process read |
| Main menu, connection status, token form, session notice and the way back to a waiting evaluation | (page glue) | `web/app.js` | `session.ping`; the pushes `session.attached`, `session.takenOver` and `eval.completed` (since WS-E9.0), `eval.waiting` | session housekeeping, neither lifecycle nor diagnostic: the session's id kept and presented, a takeover's notice with **Take it back** and **New session** |

Milestone M7's tools are complete (ADR-008, ADR-021 D): the editing half of the browser — methods in
slice WS-E8.1, classes and packages in slice WS-E8.2 —, the inspector in slice WS-E8.3, and the
collection diagnostics, the lease records' regions, `server.cancelConnection`, the error-report
viewer and `--sources-dir` in slice WS-E8.4 (above and below). Nothing of M7's tools is planned
beyond them; what 0.1 left out are the cuts below.

Milestone M8's are complete too (ADR-022 J rows 7 and 9, L.4 and L.5 as the administrator's
decisions D42 and D43 amend them): durable sessions in slice WS-E9.0, the browser's Implementors and
Senders in slice WS-E9.1, and in slice WS-E9.2 the cuts, the Workers column and Level 0's attempts
under *Provisional attempts*.

The administrator's cuts from 0.1 to a 0.1.x release (D37, question 6) ship with M8's release since
slice WS-E9.2 (ADR-022 J row 9):

- `diag.workers` — the executor, its pools with their worker counts, how many workers are busy,
  polling for work or asleep, counts only (the processes tool's line above its table);
- `lifecycle.actors` with `lifecycle.closeActor` — the session's actors, one row each with its
  current turn's pid, closed from the page where the session may (above);
- the inspector's pages of indexed elements (`inspect.elements`, the Elements section);
- and `tools/browser_check.py --cancel` (Verifying, below).

The rule for every operation: anything an application could not observe through the logical APIs is
a `diag.*` operation and is shown as such.

### Protocol

The protocol's parts:

- [Requests, replies and events](#requests-replies-and-events)
- [A callback's unhandled error under `serve`](#a-callbacks-unhandled-error-under-serve)
- [Durable sessions](#durable-sessions)
- [The processes tool's operations](#the-processes-tools-operations)
- [The workers and the session's actors](#the-workers-and-the-sessions-actors)
- [The provisional attempts](#the-provisional-attempts)
- [Restricted Level 0](#restricted-level-0)
- [The actor inspector and the server's stop](#the-actor-inspector-and-the-servers-stop)
- [The collections and the cancel of another tab](#the-collections-and-the-cancel-of-another-tab)
- [The region and lease inspector's operations](#the-region-and-lease-inspectors-operations)
- [The browser's read operations](#the-browsers-read-operations)
- [The browser's method editing](#the-browsers-method-editing)
- [The method menu's two lists](#the-method-menus-two-lists)
- [The pane menus' operations](#the-pane-menus-operations)
- [Saving and removing a method](#saving-and-removing-a-method)
- [Change events and the change stream](#change-events-and-the-change-stream)
- [Views that register](#views-that-register)
- [The editors' bases](#the-editors-bases)
- [The sessions' activity](#the-sessions-activity)
- [The approvals](#the-approvals)
- [Exporting Tonel](#exporting-tonel)
- [Replies under `--sources-dir`](#replies-under---sources-dir)
- [The browser's class and package editing](#the-browsers-class-and-package-editing)
- [The inspector's operations](#the-inspectors-operations)
- [Indexed elements a page at a time](#indexed-elements-a-page-at-a-time)
- [Error tags and frames](#error-tags-and-frames)
- [The System reporter's operations](#the-system-reporters-operations)
- [Tests in the running image](#tests-in-the-running-image)
- [Where the protocol lives](#where-the-protocol-lives)

#### Requests, replies and events

One WebSocket per browser tab, text frames carrying JSON (`corpus/Web-Server/Json`). The client
numbers its requests; the server answers each by id and pushes events without an id:

```json
{ "id": 1, "op": "transcript.subscribe", "args": {} }
{ "id": 1, "result": true }

{ "id": 2, "op": "eval.evaluate", "args": { "source": "Transcript show: 'hi'. 3 + 4" } }
{ "id": 2, "result": { "printString": "7", "className": "SmallInteger" } }
{ "event": "transcript.output", "data": { "text": "hi" } }

{ "id": 3, "op": "eval.evaluate", "args": { "source": "#(7) do: [ :x | x / 0 ]" } }
{ "id": 3, "error": { "tag": "evaluationFailed", "text": "division by zero",
                      "stack": [ { "className": "SmallInteger", "selector": "/", "isBlock": false },
                                 { "className": "UndefinedObject", "selector": "DoIt",
                                   "isBlock": true },
                                 { "className": "LiteralArray", "selector": "do:", "isBlock": false },
                                 { "className": "UndefinedObject", "selector": "DoIt",
                                   "isBlock": false } ] } }

{ "id": 4, "op": "session.ping", "args": {} }
{ "id": 4, "result": "pong" }
```

An `evaluationFailed` error's text is the exception's class name and message text (`Error: hi`), or its description
alone when it has no message of its own (`ToolSession >> failureText:`).

Since slice WS-E8.4 (ADR-021 D.5, the error-report viewer; no debugger, D37 question 2) it also
carries `stack`, the **logical stack** of the evaluation at the signal (§31: a debugger
distinguishes logical stacks; §28.1): from the exception's `signalerContext` outward through
`Context >> sender`, one `{ className, selector, isBlock }` per activation — the class name of the
activation's receiver (`Foo class` for a class-side method), the selector of its method (a block's
home method's, so the doit's blocks read `DoIt`), and whether the activation is a block's.

The stack has at most 64 frames (`ToolSession class >> stackLimit`), ending before the session's own
machinery (the doit's `Compiler evaluate:` and the session's frames are cut off). No argument,
temporary or receiver value and no address appears: it is the session's own process reflecting on
itself, never another's (§28.2). The workspace lists the frames under its status line,
`SmallInteger>>/` and `[] in UndefinedObject>>DoIt`.

Both an `eval.evaluate` result and its `evaluationFailed` error carry `"warnings"`, an Array of
Strings, when the compiler warns about the source (slice A13): a block literal sent to a boundary
operation that captures a `var` cell without a snapshot or a process-owned `self`. The workspace
lists them below the status line; the evaluation runs regardless.

```text
{ "id": 4, "op": "eval.evaluate", "args": { "source": "| var n | n := 1. [ n + 1 ] future value" } }
← { "id": 4, "error": { "tag": "evaluationFailed",
                        "text": "InvalidCapture: the block cannot be spawned: it captures the var cell n without a snapshot; …", "warnings": [ "line 1:19: the block of #future captures the var cell n without a snapshot (InvalidCapture at run time): …" ] } }
```

The reply comes from the session as soon as the evaluation has ended; the transcript event follows a
little later, because the text travels as a message to the `Transcript` service actor, whose turn
puts it on the session's queue (the process model below), so a client must not expect the event
before the reply.

#### A callback's unhandled error under `serve`

*Records: ADR-021 D.5, since slice WS-E8.4.*

When an error reaches no handler in its process — a callback of a `parallelCollect:` evaluated from
the workspace, say, `[ #(1 2) parallelCollect: [ :x | x / 0 ] ] on: Error do: [ :e | e class name
]`, whose callbacks fail in processes of their own before the collection reports the failure to the
evaluation — the runtime reports the exception the process is terminated for (§8.3; ADR-018's
report). Its first line says how the process ended and with what, its second who receives the error,
as far as that is certain at this moment: whether somebody handles it there, nobody knows yet.

| The process | The first line | The second |
|---|---|---|
| a `future` or a `Task` | `A future ended with ZeroDivide: division by zero` | `(the error arrives where its value is asked for)` |
| a child of a task scope | `A child of a task scope ended with …` | `(the scope receives the error)` |
| a call of a parallel collection's or reduction's block | `A call of a parallel operation's block ended with …` | `(the operation receives the error)` |
| an actor's turn for a `request:` | `A request to an actor ended with …` | `(the error arrives where the reply is asked for)` |
| an actor's turn for a `send:`, and the program itself | `Unhandled …` | none: nobody else learns of it |

Then follow the frames, the innermost first. The text after the class is the one that was signalled, or the one that
`ZeroDivide`, `MessageNotUnderstood`, `KeyNotFound` and `SubscriptOutOfBounds` make themselves. A class of a program
that makes its text in a `description` or `messageText` of its own is named alone, since the report runs no method.

`manytalk run` and `manytalk test` print that report on standard error; under `manytalk serve` it
goes to the `Transcript` service instead, so it appears in the Transcript tool of every subscribed
tab, where the user who started the work is, as a `transcript.output` event like any other output —
and so do the runtime's own reports of that kind (a structured operation's invocation that could not
start, an actor turn's end that failed).

The host queues the reports (at most 64 waiting, each cut at 16 KiB, a line counting those dropped
beyond them) and `serve` hands them to the service between two executor slices; a report still
queued when the server stops, or one the service could not be asked to show, is printed on standard
error as before, so none is lost. The report itself is unchanged.

#### Durable sessions

*Records: since slice WS-E9.0, the administrator's decision D42; ADR-008 as amended.*

The first frame on every connection is the push `session.attached`; a session that a newer
connection takes over gets `session.takenOver` before its connection closes; an evaluation answered
while no connection of the session that asked for it is attached reaches the next connection as
`eval.completed`; `server.evaluations` lists the sessions' running evaluations and
`server.cancelEvaluation` cancels one; an evaluation so cancelled answers the error
`evaluationCancelled` (see [an evaluation that does not
end](#a-cancelled-evaluation-that-does-not-end) for one whose cleanup goes on):

```text
→ GET /ws?token=<token>&session=<the id the tab keeps, if any>   (the upgrade)
← { "event": "session.attached", "data": { "session": "<the id>", "number": 3, "resumed": true,
                                           "evaluating": true,
                                           "evaluator": "session 3 evaluations",
                                           "graceMillis": 60000 } }
← { "event": "eval.completed", "data": { "purpose": "print",
                                         "result": { "printString": "'answered after the reload'",
                                                     "className": "String", "object": 4 } } }

{ "id": 5, "op": "server.evaluations", "args": {} }
{ "id": 5, "result": { "evaluations": [ { "pid": 72, "session": 1,
                                          "evaluator": "session 1 evaluations", "own": false } ] } }

{ "id": 6, "op": "server.cancelEvaluation", "args": { "pid": 72 } }
{ "id": 6, "result": true }
← (in session 1's tab) { "id": 9, "error": { "tag": "evaluationCancelled",
                                             "text": "the evaluation was cancelled (Cancel… in a Processes view): the session and its other objects go on" } }

← (in the older tab) { "event": "session.takenOver", "data": { "number": 3 } }
```

`session.attached { session, number, resumed, evaluating, evaluator, graceMillis, role, readOnly }`
(`readOnly` since slice WS-MV5: the process that writes the project when this server serves it
read-only, else null; see [files changed on disk](#files-changed-on-disk-and-a-second-process)):

- the session's id — 32 hex digits, which the page keeps in the tab's `sessionStorage` and presents
  as the `session` query parameter beside the token when it connects, never shown;
- its number (counted by the listener from 1, what the page and the processes view show);
- whether this connection reattached to a session that existed (`resumed`: a reload, a reconnection,
  a takeover) or is a new session's;
- whether an evaluation of the session runs (a reloaded page shows its workspace busy until
  `eval.completed`);
- the name of its evaluator actor and the grace period of a detached session in milliseconds;
- `waiting` and the evaluation's `purpose`, only while an evaluation of the session [waits at its
  error](#an-evaluation-that-waits-at-its-error).

`eval.completed { result | error, purpose }`: the reply an evaluation started by an earlier
connection of the session would have had — its `result` or its `error`, with the `purpose` the page
gave `eval.evaluate` (`do`, `print`, `inspect`, an optional argument the session hands back and
otherwise ignores) —, so that a reloaded page shows the outcome and an Inspect it's result opens in
the Inspector.

`session.takenOver { number }`: the last frame of a connection whose session a newer connection
presenting its id took over; the page shows that its session continues in another tab and does not
reconnect by itself.

`server.evaluations {}` answers `{ evaluations: [{ pid, session, evaluator, own }] }`: the turn each
session's evaluator actor runs now — read from `RuntimeDiagnostics actors`, an evaluator being named
after its session; for a moment it may be an inspector request's turn, which a cancel then answers
`notFound` —, `own` true for the asking session's.

`server.cancelEvaluation { pid }` answers `true` once it cancelled:

- this session's own evaluation through the request the session made;
- or another session's through the listener actor (`HttpServer >> cancelEvaluation:`), which hands
  that session the cancel;
- or since slice WS-MC1b an MCP workspace's on the same image (`manytalk mcp --web-port`), through
  the endpoint, which hands it to the workspace's session (`HttpServer >> cancelMcpEvaluation:`;
  ADR-035 C.4).

It refuses with `notFound` (no evaluation of a session or a workspace runs in `pid`), `unavailable`
(no listener actor, or none answering) or `badRequest` (no Integer `pid`). The session, its socket,
its other tools and the inspector's other objects go on; the cancelled evaluation's reply is
`evaluationCancelled`.

##### A cancelled evaluation that does not end

*Records: slice WS-LIM; ADR-035's notes of the slice; §8.3.*

The cleanup of an `ensure:` that has begun runs whole and cannot be cancelled, so a cancelled
evaluation ends only once its cleanups have run; and one goes on that handles the failure of a task
scope, a parallel collection or a transaction, where that failure took the cancellation's place
because a cleanup inside it failed (§8.7, §8.9). The session waits 5 seconds for the end
(`ToolSession class >> cancelGraceMillis`) and then answers itself, once:

```text
← { "id": 9, "error": { "tag": "evaluationCancelled",
                        "text": "the evaluation was asked to stop, but is still running as process 41 (session 3 evaluations), …",
                        "stillRunning": [ { "pid": 41, "process": "session 3 evaluations" } ] } }

{ "id": 10, "op": "eval.evaluate", "args": { "source": "3 + 4" } }
← { "id": 10, "error": { "tag": "evaluatorBusy", "text": "not run: …",
                         "stillRunning": [ { "pid": 41, "process": "session 3 evaluations" } ] } }
```

Nothing is ended inside its cleanup: the process goes on, in the processes tool and in
`server.evaluations`, until it ends by itself. `server.cancelEvaluation` asks it to stop again,
which ends one that went on after such a failure and has no effect on a cleanup. Until the end the
session refuses every operation that needs its evaluator — `eval.evaluate`, `test.run`, `inspect.*`,
`diag.owner` and `lifecycle.regions`, those already queued behind the evaluation too — with
`evaluatorBusy`, and answers every other one. Once it has ended the session evaluates again by
itself; the evaluation's own answer is dropped, and what it did is in the change journal as for
every cancelled evaluation: `cancelled`, with the text of the error when a cleanup failed after the
cancel. A session that has lost its connection does not wait for such a process: it ends with its
grace period.

##### An evaluation that waits at its error

*Records: the administrator's decisions D243 and D267; ADR-035's notes on a waiting evaluation; §§5.5, 18.*

With `waitAtError` true, `eval.evaluate` does not end at an error that leaves a choice. Its reply says that it
waits, and `eval.choose` says how it goes on:

```text
{ "id": 11, "op": "eval.evaluate",
  "args": { "source": "[ #(3 0) collect: [ :each | 6 / each ] ] withRestart: #skip report: 'Answer nothing' do: [ #() ]",
            "waitAtError": true } }
← { "id": 11, "result": { "waiting": {
      "number": 1, "text": "division by zero",
      "stack": [ { "className": "SmallInteger", "selector": "/", "isBlock": false }, … ],
      "restarts": [ { "name": "skip", "text": "Answer nothing", "parameterCount": 0 } ],
      "resumable": true, "sendAgain": false, "borrows": 0, "secondsLeft": 600 } } }

{ "id": 12, "op": "eval.choose", "args": { "number": 1, "choice": "value", "sources": [ "7" ] } }
← { "id": 12, "result": { "printString": "#(2 7)", "className": "Array", "object": 1 } }
```

The evaluation has not left the place of the error: nothing is unwound, and its own process carries out what is
chosen. `waitAtError` is off by default, and without it nothing is different.

`waiting` describes the error:

- `number` is what `eval.choose` names. Each wait of a session has its own.
- `text` and `stack` are those of `evaluationFailed`.
- `restarts` are the restarts around the error, the innermost first, at most 32; `restartsOmitted` counts the rest,
  which cannot be chosen.
- `resumable` says whether a value can take the place of what failed, as for a division by zero or a message that
  was not understood; an `Error signal:` is not resumable.
- `sendAgain` says whether the message can be sent again: the receiver's class has no method for it. Define the
  method first; browsing and saving go on while the evaluation waits. An object keeps the class it has, so a method
  of a new version of that class does not reach it.
- `borrows` counts what the evaluation has lent to parallel activities of its own that have not ended. They keep it, and
  everybody else who uses it meanwhile gets `AccessSuspended`.
- `secondsLeft` is the time after which the evaluation gives up by itself.
- `note` is there when the image's limit is no usable number.

`eval.choose { number, choice, restart?, sources?, handles? }` takes one of four choices:

| `choice` | What happens | Arguments |
|---|---|---|
| `restart` | the restart named `restart` runs, and its block's value is that of its `withRestart:do:` | as many as its `parameterCount` |
| `value` | the value takes the place of what failed | one |
| `sendAgain` | the message is sent once more, to the same receiver | none |
| `giveUp` | the evaluation ends as it does without `waitAtError` | none |

An argument is typed in or is an object that the workspace holds. `sources` holds literals, each of a number or of a
String as Smalltalk writes them: `42`, `-1.5`, `'a text'`. They are read and never evaluated, so a name or an expression
is refused and nobody sees a variable of the program that stands still. `handles` holds handles that `eval.evaluate`
or the inspector gave. Where both are used, `null` keeps the place of the other:
`"sources": [ "42", null ], "handles": [ null, 3 ]`.

The reply to `eval.choose` is the evaluation's next one: its value, its failure, or `waiting` again, under a new number,
when it meets another error. An evaluation waits 20 times at most; at the next error it ends, and `note` in its
`evaluationFailed` says so.

An error that is answered while the evaluation waits, whether to `eval.choose` or to another request, has `waiting` beside
`tag` and `text`, with the seconds that are left then: whoever has lost the first reply can still choose.

A choice that does not fit is a `badRequest`, and the evaluation waits as before: an unknown restart, a wrong number of
arguments, a value for an error that takes none, a handle that names nothing. A choice that comes too late is
`evaluationNotWaiting`. Only the session that evaluates can choose; another tab has no evaluation under the number.

**What ends a wait.** Exactly one of these does, whichever comes first:

- a choice that fits;
- the time, 600 seconds. It is a global of the image: evaluate `EvaluationWaitSeconds` in the workspace to read it, and
  `Smalltalk at: #EvaluationWaitSeconds put: 1800` to set it. An assignment, `EvaluationWaitSeconds := 1800`, is an
  `ImmutableError`, as for every global. A whole number from 1 to 86,400 counts; with anything else the wait lasts 600
  seconds, and `note` says so. The global is read when a wait begins, and a running wait keeps its own limit. A new value
  lives as long as the image runs;
- a cancel (`server.cancelEvaluation`), also in a cleanup block, and the end of the server;
- a page that has gone and has not come back within the session's grace period, a minute.

The evaluation then gives up, or is cancelled. Its call has had its reply, so the end arrives as `eval.completed`. An
evaluation gives up once: a cleanup block that fails on its way out asks nobody any more.

**An error with nothing to choose ends the evaluation at once**, as today: no restart, not resumable, no message to
send again.

**Inside a transaction** the handlers of the program are asked as always, with the transaction in progress, and what they
resume keeps its work (§18.1). What none of them takes leaves the transaction, and its work is undone before anybody outside
is asked, the workspace included (§18.2). So when the question comes the work is gone, the error is not resumable, and
the restarts outside the transaction are all there is to choose.

**An error in the body of a task scope** has ended the scope when the question comes: its children have settled, and what
there is to choose are the restarts outside it. Nothing is undone.

**While it waits**, until one of these ends the wait, the session refuses what needs its evaluator with `evaluationWaiting`: `eval.evaluate`,
`test.run`, `inspect.*`, `diag.owner` and `lifecycle.regions`, those that were queued behind the evaluation too.
What was sent before it has run and is answered as always. The session answers everything else. No worker is held.
After a reload `session.attached` carries `waiting` and the `purpose`, and the page can choose. A wait that begins, or goes on, after
the page that asked has gone reaches the next one as the push `eval.waiting { waiting, purpose }`.

Each choice that is taken is a line of the change journal, of kind `choice`, with what was chosen and the text of the
error; the evaluation's own line follows when it ends. A version of ManyTalk before this one does not know the kind and
stops reading the journal at such a line: what follows is not recovered there. Take care before you go back to one.

The page asks for it with [**Wait at errors**](#when-an-evaluation-fails-wait-at-errors), and counts the time down itself.
While it has no connection it shows no time, and after `graceMillis` it says that the evaluation has given up.
Over MCP a coding agent asks for it with `evaluate` and answers with `answer_evaluation`
([Claude Code](claude-code.md#an-evaluation-that-waits-at-its-error)). Such an evaluation belongs to the agent's workspace:
the page shows it among the processes and can cancel it, and cannot choose for it.

#### The processes tool's operations

The processes tool (one logical operation and, since M3, three diagnostic ones and the server's
stop):

```json
{ "id": 11, "op": "lifecycle.self", "args": {} }
{ "id": 11, "result": { "name": "connection 7", "priority": 1 } }

{ "id": 12, "op": "diag.processes", "args": {} }
{ "id": 12, "result": { "processes": [ { "pid": 7, "name": "connection 7", "band": 1,
                                         "pool": "default", "state": "running", "waitKind": null,
                                         "steps": 4120, "inTransaction": false,
                                         "workers": 1, "workerParts": { "running": 1, "attempts": 0,
                                                                        "members": 0 } },
                                       { "pid": 1, "name": "web server", "band": 1,
                                         "pool": "default", "state": "waiting",
                                         "waitKind": "service", "steps": 92734,
                                         "inTransaction": false,
                                         "workers": 0, "workerParts": { "running": 0, "attempts": 0,
                                                                        "members": 0 } },
                                       { "pid": 9, "name": "connection 9", "band": 1,
                                         "pool": "default", "state": "runnable", "waitKind": null,
                                         "steps": 1510325, "inTransaction": true,
                                         "workers": 0, "workerParts": { "running": 0, "attempts": 0,
                                                                        "members": 0 } } ],
                        "ledger": { "children": 3, "childrenCapacity": 65536, "endpoints": 0,
                                    "endpointsCapacity": 16384,
                                    "pendingEndpoints": 0, "readyEndpoints": 0,
                                    "abandonedEndpoints": 0, "discardedUnits": 0,
                                    "regions": 12, "sharedStorages": 20 } } }
```

`lifecycle.self` answers `{ name, priority }` of the session's own process (`name` is `null` for an
unnamed process).

`diag.processes` answers `{ processes, ledger }`:

- `processes` the records of `RuntimeDiagnostics processes` as `[{ pid, name, band, pool, state,
  waitKind, steps, inTransaction }]` (`pool` `default` or `secondary`; `state` one of `runnable`,
  `running`, `waiting`, `terminal`; `waitKind` a wait's logical kind or `null`; `inTransaction`
  `true` for a process that runs a transaction, inside an attempt or at its retry point, as
  `diag.attempts` lists it — ADR-019 N, since M5);
- `ledger` the first ten counts of `RuntimeDiagnostics ledgerCounts` under their names.

Since slice WS-E9.2 (the administrator's decision D43; ADR-022 L.5 as amended) every row also
carries `workers` — the workers active for the process now: the one running it, those running its
speculative attempts (Level 0's shells run under its pid) and those running the members of its
structured operations, at any depth (a fork's parent is its scope's owner, an invocation's its
operation's) — and `workerParts { running, attempts, members }`, the three it sums; the caller's own
row comes first.

And under the parallel executor a process another worker runs carries its name and steps (the
runtime reads the snapshot while the world is stopped for a moment whenever another worker runs
anything; each worker publishes the process it runs, a relaxed word the diagnostics alone read, and
its process's object and steps as it parks), where before the slice such a row's name was `null` and
its steps 0. They still are for a moment, while a worker takes the process up or waits to stop the
others, and for as long as the process waits in the operating system.

#### The workers and the session's actors

*Records: since slice WS-E9.2; ADR-021 D.7 as ADR-022 J row 9 ships them.*

```json
{ "id": 26, "op": "diag.workers", "args": {} }
{ "id": 26, "result": { "executor": "parallel", "total": 15, "busy": 15, "attempts": 0,
                        "spinning": 0, "sleeping": 0,
                        "pools": [ { "pool": "default", "workers": 15, "busy": 15, "attempts": 0,
                                     "spinning": 0, "sleeping": 0 } ] } }

{ "id": 27, "op": "lifecycle.actors", "args": {} }
{ "id": 27, "result": { "kept": 1, "limit": 16,
                        "actors": [ { "ref": null, "name": "session 1 evaluations",
                                      "role": "evaluator", "state": "accepting", "turn": 63,
                                      "control": true, "closable": false,
                                      "reason": "the session's own evaluator: …" },
                                    { "ref": null, "name": "web server", "role": "listener",
                                      "state": "accepting", "turn": 2324,
                                      "control": false, "closable": false,
                                      "reason": "the server's listener: Stop server… stops it" },
                                    { "ref": 1, "name": "counter", "role": "kept",
                                      "state": "accepting", "turn": null,
                                      "control": false, "closable": false,
                                      "reason": "this session holds only its reference — …" } ] } }

{ "id": 28, "op": "lifecycle.closeActor", "args": { "ref": 1 } }
{ "id": 28, "error": { "tag": "refused", "reason": "OwnershipError",
                       "text": "this session holds only its reference — …" } }
```

`diag.workers` answers `RuntimeDiagnostics workers` under its names:

- `executor` `reference` or `parallel`;
- `total` the worker threads;
- `busy` those running a process or a speculative attempt now (the asking session's own among them),
  `attempts` those of them running an attempt;
- `spinning` and `sleeping` the idle ones polling for work and asleep (0 under the reference
  executor);
- and `pools` the same counts per pool — `default`, and `secondary` under `--secondary-pool N`; the
  reference executor's one worker is the default pool's and serves the secondary one, which has none
  of its own —, read generically like `diag.collections` (an element a later runtime appends as
  `field8`).

Counts only (§31): never which worker runs what, never a worker's identity.

`lifecycle.actors` answers the actors the session holds a handle for — its evaluator actor (a
durable session's), the listener actor serving it, the sources writer under `--sources-dir`, then
the actors its evaluations answered, newest first (every `ActorControl` or `ActorReference` an
evaluation answers is kept, at most 16, the oldest dropped) — as `{ kept, limit, actors: [{ ref,
name, role, state, turn, control, closable, reason }] }`:

- `name` and `state` as `ActorReference >> name` and `state` answer them (`accepting`, `closing`,
  `terminated`);
- `role` `evaluator`, `listener`, `sourcesWriter` or `kept`;
- `ref` the handle `lifecycle.closeActor` takes (`null` for the first three);
- `turn` the pid of the turn the actor runs now — §31.1's pid, the process the table lists under the
  actor's name, a fresh one each turn — or `null` while it is idle;
- `control` whether the session holds the actor's `ActorControl`, `closable` whether
  `lifecycle.closeActor` would close it now and `reason` why not.

`lifecycle.closeActor { ref }` closes a kept actor through its control — §15.7's authorized
termination request, `ActorControl >> close`: new sends fail, queued messages never start, the
active turn's cancellation is requested — and answers `{ ref, state }` (`terminated` for an idle
actor; `closing` while its active turn settles).

It is authorized only for the control's principal, the process that spawned the actor (ADR-017 E.2):
a session evaluating in its own process (a test's, or a package's session over a connection of its
own) closes the actors its evaluations spawned; a durable session's evaluations run in turns of its
evaluator, each a fresh process, so an actor an earlier evaluation spawned can be closed only by
that evaluation or by the actor itself — its evaluator keeps the control and hands the front process
the reference, and the row says so.

Refusals, before any effect: `refused { reason, text }` — `OwnershipError` for an actor whose
control the session does not hold or whose principal its process is not, `ActorUnavailable` for one
already closing or terminated, and the session's own three actors —, `notFound` for a ref the
session does not keep, `badRequest` without an Integer `ref`. Both are answered by the session's
front process, an evaluation running or not.

#### The provisional attempts

*Records: ADR-019 N; one diagnostic operation, since M5.*

```json
{ "id": 19, "op": "diag.attempts", "args": { "limit": 50 } }
{ "id": 19, "result": { "total": 2, "byState": { "parked": 1, "retrying": 1 }, "retries": 1,
                        "families": 0, "members": 0, "byMember": {},
                        "attempts": [ { "pid": 133, "name": "attempt 1", "retries": 0,
                                        "state": "parked", "waitKind": "checkpoint",
                                        "reads": 2, "redo": 1, "undo": 0, "grants": 0, "layers": 0,
                                        "parent": null,
                                        "position": null, "mode": null, "member": null,
                                        "outcome": null,
                                        "reexecutions": null, "family": null, "depth": 0 },
                                      { "pid": 137, "name": "w", "retries": 1, "state": "retrying",
                                        "waitKind": "access",
                                        "reads": 0, "redo": 0, "undo": 0, "grants": 0, "layers": 0,
                                        "parent": null,
                                        "position": null, "mode": null, "member": null,
                                        "outcome": null,
                                        "reexecutions": null, "family": null, "depth": 0 } ] } }

{ "id": 20, "op": "diag.attempts", "args": {} }
{ "id": 20, "result": { "total": 2, "byState": { "parked": 2 }, "retries": 0,
                        "families": 1, "members": 1, "byMember": { "complete": 1 },
                        "attempts": [ { "pid": 82, "name": "family 1", "retries": 0,
                                        "state": "parked", "waitKind": "checkpoint",
                                        "reads": 0, "redo": 0, "undo": 0, "grants": 0, "layers": 0,
                                        "parent": null,
                                        "position": null, "mode": null, "member": null,
                                        "outcome": null,
                                        "reexecutions": null, "depth": 0,
                                        "family": { "owner": 82, "positions": 3, "frontier": 1,
                                                    "succeeded": 1, "failed": 0,
                                                    "cancelled": 0, "invalidations": 0,
                                                    "reexecutions": 0, "window": 0,
                                                    "unstarted": 1, "doomed": false,
                                                    "members": [ 84 ] } },
                                      { "pid": 84, "name": "member 1 2", "retries": 0,
                                        "state": "parked", "waitKind": "turn",
                                        "reads": 0, "redo": 0, "undo": 0, "grants": 1, "layers": 0,
                                        "parent": 82,
                                        "position": 1, "mode": "head", "member": "complete",
                                        "outcome": "succeeded",
                                        "reexecutions": 0, "family": null, "depth": 1 } ] } }
```

`diag.attempts` answers one snapshot of `RuntimeDiagnostics attempts` (WS-T1.3) — every live
transaction of a process the scheduler holds, oldest first (by the transaction's age, then the pid),
up to that snapshot's own bound of 1024 — as `{ total, byState, retries, attempts }`:

- `attempts` at most `limit` records (1 to 1000, default 50; an invalid `limit` is a `badRequest`)
  in the snapshot's order, each `{ pid, name, retries, state, waitKind, reads, redo, undo }`: the
  process's pid and name (`null` for an unnamed process), the attempts the transaction discarded so
  far, `state` `running`, `parked` (a wait, of kind `waitKind`), `committing` (held before its
  commit) or `retrying` (at its retry point between two attempts: rolled back, no log; `waitKind`
  `access` while it waits there for a grant's return, ADR-019 I.3), and the sizes of the read set,
  the redo buffer and the undo log;
- `total` counts the records, `byState` tallies them by state and `retries` sums their retries.

Counts and pids, never contents, locations or versions (§31). A process another worker runs at the
moment of the snapshot (the parallel executor) is not listed.

Since M6 (ADR-020 N.1, N.2; slice WS-E7.1) every record also carries `grants`, the transaction-local
grants its process holds, and `layers`, its open `atomicNested:` layers. The members of a
closed-child family are listed too — one whose candidate outcome is handed in and waits on `turn`
for its establishment, re-executes or abandons included — each with six fields, all six `null` for
an outer attempt:

- `parent`, the pid of the attempt that admitted its operation;
- `position` (0 for the first);
- `mode` (`head` or `candidate`);
- `member` (`running`, `complete`, `awaitingTurn`, `reexecuting`, `abandoning`);
- `outcome`, a complete member's candidate outcome (`succeeded`, `failed`, `cancelled`,
  `exhausted`), provisional until its establishment — after which the member is no longer listed;
- and `reexecutions`.

The record of a family's parent carries `family`: `{ owner, positions, frontier, succeeded, failed,
cancelled, invalidations, reexecutions, window, unstarted, doomed, members }` — the positions
established so far in logical order (the frontier) and their outcomes, the invalid contributions
discarded, the members' re-executions, the window (0 until M6b), the positions not started, whether
the transaction is doomed and the pids of the listed members.

The records come **as a tree**: each record whose parent is not listed, in the snapshot's order,
followed by its family's members in position order, depth first, each with its `depth`; `limit` cuts
that order. `families`, `members` and `byMember` (the members by state) count them all. A `String`
name is a copy.

The records are read generically, as `diag.grants` reads its records: an element a later runtime
appends past the twenty-one names (below) is answered as `field22`, …, a value that is not `nil`, a
Boolean, a number, a String, a Symbol or an Array of those as its class name.

**No lifecycle operation shows an attempt**: `lifecycle.self` answers only the session's own name
and priority and `lifecycle.regions` the ordinary authority state of its kept regions (§4.16.7's
second treatment; from M6 no transaction-local grant either) — a transaction in progress is
provisional state, observable only as these diagnostics.

#### Restricted Level 0

*Records: ADR-022 N.1, N.3; since slice WS-E9.2, the attempts' records since WS-L1.2.*

```json
{ "id": 29, "op": "diag.levelZero", "args": {} }
{ "id": 29, "result": { "mode": "restricted", "candidates": 12, "attempts": 10, "accepted": 7,
                        "dropped": 1,
                        "droppedByGuard": 1, "droppedByException": 0, "droppedByEpoch": 0,
                        "droppedByCancellation": 0, "droppedByPressure": 0, "helped": 3,
                        "waited": 2,
                        "rewinds": 1, "suppressed": 2, "liveAttempts": 1 } }

{ "id": 30, "op": "diag.attempts", "args": {} }
{ "id": 30, "result": { "total": 1, "byState": {}, "retries": 0, "families": 0, "members": 0,
                        "byMember": {},
                        "level0": 1, "level0ByState": { "issued": 1 },
                        "attempts": [ { "pid": 211, "name": "level0 1", "retries": 0,
                                        "state": "issued", "waitKind": null,
                                        "reads": 0, "redo": 0, "undo": 0, "grants": 0, "layers": 0,
                                        "parent": null,
                                        "position": null, "mode": null, "member": null,
                                        "outcome": null,
                                        "reexecutions": null, "family": null, "kind": "level0",
                                        "class": "Level0Fixture", "selector": "sumTo:", "slot": 0,
                                        "depth": 0 } ] } }
```

`diag.levelZero` answers `RuntimeDiagnostics levelZero` under its names: `mode` `restricted` under
`manytalk serve --level0` and `disabled` otherwise, then the session's counts:

- `candidates` the sends considered for an attempt, `attempts` those issued, `accepted`;
- `dropped` (the sum of its five causes: a guard, an exception, a moved code epoch, a cancellation,
  a resource refusal);
- `helped` and `waited` the observations that ran an attempt themselves or waited for one;
- `rewinds`, `suppressed` the predictor's suppressions and `liveAttempts`.

Every count is 0 without the flag, read generically (an element a later runtime appends as
`field16`).

Since slice M9.0 (ADR-028 R.1) the mode is also `broad` under `--level0=broad`, and broader Level
0's fifteen chain counts follow under their names — `segments`, `released`, `recovered`,
`recoveredByInterference`, `recoveredByDrop`, `recoveredByEpoch`, `recoveredByAuthority`,
`recoveredByCancellation`, `recoveredByExhaustion`, `storesLogged`, `sharedReads`, `sharedWrites`,
`writesReleased`, `resolvedByStepBound`, `resolvedAtPickEnd` —, counted since slice WS-L2.1 (the
last two apart since slice WS-K13, ADR-029 K row 10), a later element appearing as `field31`.

Counts only, implementation observations outside the refinement guarantee (§21.6): the page shows
them while the mode is `restricted` or, since slice WS-K12 (ADR-028 O.4), `broad` — the line opening
"Restricted Level 0 (serve --level0):" or "Broader Level 0 (serve --level0=broad):", the badge
*Level 0* beside *diagnostics* either way, the chain counts not yet on the line —, and decides
nothing with them. Asking is a barrier of the session's own process: its live attempts are resolved
first (ADR-022 E.1 row 12).

Since slice WS-L1.2 `diag.attempts` lists the live speculative attempts beside the transactions: a
record of `kind` `level0` holds a transaction's seventeen fields — the owner's pid and name (a shell
runs under its owner's pid), `retries` 0, `state` `issued` (a preempted or held attempt too),
`running`, `done` or `dropped`, `waitKind` `null`, the counts 0, the member part and `family` `null`
— and then `class` (the name of the method's class, `Foo` or `Foo class`), `selector` and `slot` (of
the owner's table); a transaction's record has no `kind`.

The asking process lists another process's attempts, its own being resolved before the snapshot.
`level0` counts them and `level0ByState` tallies their states, while `byState`, `retries`,
`families`, `members` and `byMember` count the transactions' records and `total` every record;
`limit` cuts them all in the tree's order.

Under `--level0=broad` the slots of a chain are listed so, the chain's own record left out
(ADR-028's notes of slice WS-L2.1, B.6's audit and departure 8): R.1's per-attempt segment state and
the per-process chain count were not built, so the chain shows in the counts alone.

#### The actor inspector and the server's stop

*Records: ADR-017 J; two diagnostic operations.*

```json
{ "id": 13, "op": "diag.actors", "args": {} }
{ "id": 13, "result": { "total": 6, "terminated": 0, "reclaimed": 41, "capacity": 4096,
                        "actors": [ { "name": "Transcript", "state": "accepting",
                                      "activeTurn": null, "queued": 0, "capacity": 1024,
                                      "pendingSenders": 0, "turns": 13, "failures": 0,
                                      "referenceHash": 3793061756 },
                                    { "name": "web server", "state": "accepting",
                                      "activeTurn": 2324, "queued": 0, "capacity": null,
                                      "pendingSenders": 0, "turns": 2261, "failures": 0,
                                      "referenceHash": 902745113 }, … ] } }

{ "id": 14, "op": "diag.waitChains", "args": { "limit": 10 } }
{ "id": 14, "result": { "total": 2, "cycles": 1,
                        "chains": [ { "cycle": true, "edges": [ { "pid": 2327, "actor": "A",
                                                                  "waitKind": "future",
                                                                  "request": "active",
                                                                  "target": "B", "targetPid": 2328,
                                                                  "known": true },
                                                                { "pid": 2328, "actor": "B",
                                                                  "waitKind": "future",
                                                                  "request": "queued",
                                                                  "target": "A", "targetPid": 2327,
                                                                  "known": true } ] },
                                    { "cycle": false, "edges": [ { "pid": 2324,
                                                                   "actor": "web server",
                                                                   "waitKind": "service",
                                                                   "request": null,
                                                                   "target": null,
                                                                   "targetPid": null,
                                                                   "known": false } ] } ] } }

{ "id": 15, "op": "server.stop", "args": {} }
{ "id": 15, "result": true }
```

Both diagnostic answers are **bounded**, because a session may hold as many actors as the actor
table admits at once (`--ledger-actors`, 4096 by default) and every answer is rendered as JSON by
the session's own task: at most `limit` records (an optional argument, 1 to 1000, default 50) — the
actors that are not terminated first, the cycles first —, with `total` (and `terminated`, `cycles`)
counting them all; an invalid `limit` is a `badRequest`.

`diag.actors` answers the records of `RuntimeDiagnostics actors` (§31.1, ADR-017 F.1) — the actors
whose records exist: a terminated actor's record is reclaimed once nothing refers to it (ADR-017
amendment "M4 slice 0"), after which `reclaimed` counts it — as `{ total, terminated, reclaimed,
capacity, actors: [{ name, state, activeTurn, queued, capacity, pendingSenders, turns, failures,
referenceHash }] }`:

- `reclaimed` and the top-level `capacity` from `RuntimeDiagnostics actorCounts` (the records
  reclaimed in this session and the actors that may exist at once);
- `state` `accepting`, `closing` or `terminated`, `activeTurn` a pid or `null`;
- `capacity` `null` for a mailbox declared `#unbounded`;
- `referenceHash` the identity hash of the actor's reference (no table index is exposed).

`diag.waitChains` answers `RuntimeDiagnostics waitChains` (ADR-017 F.2) as `{ total, cycles, chains:
[{ cycle, edges }] }` with `edges` `[{ pid, actor, waitKind, request, target, targetPid, known }]`:

- `actor` the actor whose turn the waiting process runs (or `null`);
- `request` `queued` or `active` for a request to an actor and `pending` for a sender waiting for
  mailbox room;
- `target` the actor waited on, `targetPid` the process the wait depends on;
- `known` `false` for the dependencies the runtime cannot follow (a service, a sleep, a checkpoint),
  which end their chain.

A waiting shared-storage access has `waitKind` `access`, no `actor`, `request` or `target`, and
`targetPid` a holder of an ordinary grant that suspends it (preferring one that waits itself) or,
while no grant suspends it and it waits for its turn, the access queued ahead of it (ADR-019 I.4,
§31); a transaction waiting at its retry point always depends on a holder (I.3).

`server.stop` answers `true` and then sends `#stop` to the listener actor that serves the
connection, which cancels every connection task — this one included, so the socket closes right
after the reply — and makes `manytalk serve` exit 0; a session that no listener actor serves (a
test's) answers the error `unavailable`.

#### The collections and the cancel of another tab

*Records: since slice WS-E8.4; ADR-021 D.5, D.7, E.1.*

```json
{ "id": 23, "op": "diag.collections", "args": {} }
{ "id": 23, "result": { "count": 2, "totalMillis": 7.831332, "maxMillis": 4.353791,
                        "lastLiveWords": 1376256, "lastRootsVisited": 2753 } }

{ "id": 24, "op": "server.cancelConnection", "args": { "pid": 174 } }
{ "id": 24, "result": true }

{ "id": 25, "op": "server.cancelConnection", "args": { "pid": 181 } }
{ "id": 25, "error": { "tag": "ownConnection",
                       "text": "process 181 serves this tab: a tab does not cancel its own connection (close the tab, or cancel it from another tab's Processes view)" } }
```

`diag.collections` answers `RuntimeDiagnostics collections` (§29.1, §31) under its names:

- `count` the stop-the-world collections so far;
- `totalMillis` and `maxMillis` their total and their longest pause in milliseconds (Floats: a pause
  is a fraction of a millisecond);
- `lastLiveWords` the words the last collection's survivors occupy (the words the copy counted,
  whatever threads copied them and whatever chunk tails they left, since slice WS-R1P.1; ADR-032
  C.3);
- `lastRootsVisited` the root slots it visited;
- and since slice WS-E11 (ADR-032 E, E.10) the collections by what asked for them — `byThreshold`,
  `byRequest`, `byIdle`, `bySave`, `byBackstop`, `byLocalSpaceFull` — and by their pause —
  `pausesBelow1Ms`, `pauses1To10Ms`, `pauses10To50Ms`, `pauses50To100Ms`, `pausesFrom100Ms` —, each
  set summing to `count`, which the System view groups ([The System
  reporter](#the-system-reporter)).

Counts only, read generically like `diag.grants`' records, so a counter a later runtime appends
appears as `field17`.

`server.cancelConnection { pid }` asks the listener actor serving the connection to cancel the
connection task whose process has `pid`, as `diag.processes` lists it (`HttpServer >>
cancelConnection:`): the listener finds the connection in its table — each connection task records
its own pid in its control cell when its session starts — and cancels the task through the
`CancellationCapability` the table keeps (ADR-017 J, ADR-011 B.4), and the session answers `true`.

The cancelled task unwinds at its next send, backward jump or park: an evaluation it was running
ends with the cancellation, its `ensure:` closes the socket — since slice WS-E9.0 the session's
`finish` closes its evaluator and its connection, with a close frame (status 1000) —, and that tab's
page reconnects with a new task.

The refusals, each before anything is cancelled:

- `ownConnection` for the asking session's own task (a tab does not cancel itself; `server.stop`
  ends every connection, its own included);
- `notFound` for a pid no connection of the server has (a turn, an evaluation's child, a connection
  that ended);
- `unavailable` without a listener actor (a test's session);
- `badRequest` without an Integer `pid`.

It is a **control of the server**, the `server.*` kind (ADR-008), not ADR-015 §5's debug authority:
the listener uses the capability its table already holds for `server.stop`, and nothing of the
cancelled process — its stack, its objects — is read or answered (§28.2; the inspector of slice E8.3
answers `OwnershipError` for another process's objects).

#### The region and lease inspector's operations

*Records: ADR-018 K, and since M5 ADR-019 J.9 for shared regions; one logical and one diagnostic
operation.*

```json
{ "id": 16, "op": "eval.evaluate",
  "args": { "source": "| region box items | region := OwnedRegion create. box := region allocateDuring: [ Array new: 4 ]. items := region allocateDuring: [ Array new: 8 ]. region registerSubregionContaining: { box }. region registerRangeOf: items from: 1 length: 4. region" } }
{ "id": 16, "result": { "printString": "an OwnedRegion(12)", "className": "OwnedRegion" } }

{ "id": 17, "op": "lifecycle.regions", "args": {} }
{ "id": 17, "result": { "kept": 1, "limit": 16,
                        "regions": [ { "id": 12, "kind": "owned", "sealed": false, "owner": true,
                                       "registrations": [ { "kind": "subregion", "valid": true,
                                                            "first": null, "length": null,
                                                            "target": null, "parts": null },
                                                          { "kind": "range", "valid": true,
                                                            "first": 1, "length": 4,
                                                            "target": "Array", "parts": null } ],
                                       "grants": [] } ] } }

{ "id": 20, "op": "eval.evaluate",
  "args": { "source": "| shared box | shared := SharedRegion create. box := shared allocateDuring: [ Array new: 4 ]. shared registerSubregionContaining: { box }. shared" } }
{ "id": 20, "result": { "printString": "a SharedRegion", "className": "SharedRegion" } }

{ "id": 21, "op": "eval.evaluate", "args": { "source": "[ SharedRegion create ] future value" } }
{ "id": 21, "result": { "printString": "a SharedRegion", "className": "SharedRegion" } }

{ "id": 22, "op": "lifecycle.regions", "args": {} }
{ "id": 22, "result": { "kept": 3, "limit": 16,
                        "regions": [ { "id": null, "kind": "shared", "sealed": false,
                                       "managed": false,
                                       "registrations": null, "grants": null },
                                     { "id": 31, "kind": "shared", "sealed": false, "managed": true,
                                       "registrations": [ { "kind": "subregion", "valid": true,
                                                            "first": null, "length": null,
                                                            "target": null, "parts": null } ],
                                       "grants": [] },
                                     { "id": 12, "kind": "owned", "sealed": false, "owner": true,
                                       "registrations": [ … ], "grants": [] } ] } }

{ "id": 18, "op": "diag.grants", "args": { "limit": 50 } }
{ "id": 18, "result": { "leases": { "total": 1, "byKind": { "exclusive": 1 },
                                    "byClass": { "ordinary": 1 }, "byState": { "active": 1 },
                                    "byCoverage": { "subtree": 1 }, "byDepth": { "0": 1 },
                                    "maxDepth": 0,
                                    "records": [ { "kind": "exclusive", "class": "ordinary",
                                                   "state": "active", "holderPid": 815,
                                                   "holderName": "borrower", "depth": 0,
                                                   "coverage": "subtree", "transaction": null,
                                                   "regionKind": "process", "regionId": 12 } ] },
                        "scopes": { "total": 1, "byKind": { "scope": 1 },
                                    "byState": { "settling": 1 }, "unsettled": 1,
                                    "records": [ { "kind": "scope", "state": "settling",
                                                   "ownerPid": 812, "ownerName": "connection 7",
                                                   "positions": 1, "unsettled": 1,
                                                   "cancelled": false } ] },
                        "ledger": { "leases": 1, "leasesCapacity": 16384, "temporaryFootprints": 0,
                                    "scopes": 1,
                                    "aggregatesCapacity": 4096, "offerChannels": 0, "offers": 0,
                                    "regions": 31 } } }
```

`lifecycle.regions` answers `{ kept, limit, regions }` for the regions the session keeps — every
`OwnedRegion` and `SharedRegion` an `eval.evaluate` answered, at most `limit` (16) of both kinds
together, the newest first —, each region with its `kind`.

An owned region is `{ id, kind: "owned", sealed, owner, registrations, grants }`:

- `id` the region's `RegionDescriptor >> regionId`;
- `sealed` whether a transfer unit seals it;
- `owner` whether the session's task still owns it (`false`, with `registrations` and `grants`
  `null`, once it belongs to another domain);
- `registrations` the valid registered footprints as `[{ kind, valid, first, length, target, parts
  }]` (`kind` `subregion`, `range` or `union`; `first`, `length` and `target` — the class name of
  the range's object — for a range, `parts` for a union, `null` otherwise);
- `grants` the ordinary grants lent from the region now as `OwnedRegion >> grants` answers them, `[{
  mode, footprintKind, holderPid, state }]` (`mode` `exclusive` or `readOnly`, `footprintKind`
  `subregion`, `range`, `union`, `region` or `sharedStorage`, `state` `active` or `returning`).

A shared region of ordinary objects (since M5; ADR-019 J.9) is `{ id, kind: "shared", sealed,
managed, registrations, grants }`:

- `sealed` always `false` (a shared region never becomes a transfer unit);
- `managed` whether the session's task manages the region — `SharedRegion >> control` answers it the
  region's `RegionControl`, which it does for the process that created the region;
- for a managed region `id` (the descriptor its control names), `registrations` and `grants` as for
  an owned region, read through the management capability (`grants` is `SharedRegion >> grants`,
  footprint kind `region` for the whole region lent);
- for a region the task only holds, `managed` is `false` and `id`, `registrations` and `grants` are
  `null` — what any holder may know, the descriptor, the registrations and the grants being the
  manager's to inspect.

No record carries an attempt, a tentative allocation or, from M6, a transaction-local grant.

`diag.grants` answers `{ leases, scopes, ledger }`:

- `leases` the records of `RuntimeDiagnostics leases` — `{ total, byKind, byClass, byState,
  byCoverage, byDepth, maxDepth, records: [{ kind, class, state, holderPid, holderName, depth,
  coverage, transaction, regionKind, regionId }] }`:
  - the tallies over every live lease (`maxDepth` `null` without one);
  - `transaction` the age of a transaction-local lease's transaction — class `transactionLocal`, a
    grant a plan makes inside a transaction, ADR-020 I.8 — and `null` for an ordinary one;
  - `holderName` the name `diag.processes` shows for the holder's pid (`null` for a process without
    a row, such as an invocation not started yet);
  - a lease over a shared region's footprint is among them, with the coverage an owned region's
    would have;
  - each record carries the lease's `regionKind` and `regionId` (ADR-021 D.7; recorded since slice
    WS-A11.1, named since WS-E8.4, before which they came as `field8` and `field9`) — the region's
    domain kind (`process`, `actor`, `shared`, `image` for region 0, `escrow`, `discarded`,
    `runtime`, or `retired` once it is gone) and its diagnostic id, the `id` of `lifecycle.regions`,
    never an address; both `null` for a borrow of shared storage, which has no region;
- `scopes` the rows of `RuntimeDiagnostics scopes` — `{ total, byKind, byState, unsettled, records:
  [{ kind, state, ownerPid, ownerName, positions, unsettled, cancelled }] }`, `kind` `scope`,
  `collect`, `do`, `collectTransfer`, `fold`, `fixedTree` or `associative`, `state` `open`,
  `settling`, `settled` or `exited`, `unsettled` summed over them all;
- and `ledger` the counts 9 and 11 to 17 of `RuntimeDiagnostics ledgerCounts` under their names.

It is **bounded** like `diag.actors`: at most `limit` records of each kind (1 to 1000, default 50;
an invalid `limit` is a `badRequest`), the active leases and the open scopes first, the totals
counting them all.

Both operations read the runtime's records generically, so a field a later runtime appends appears
without a change of the session: the n-th element of a record beyond the names above is answered as
`field<n>` (`count<n>` in `ledger`), and a value that is not `nil`, a Boolean, a number, a String, a
Symbol or an Array of those as its class name in angle brackets (`"<Foo>"`), never its print string
— a diagnostic answer reveals no contents.

#### The browser's read operations

The browser's read operations, `code.*` and all read-only:

```json
{ "id": 5, "op": "code.packages", "args": {} }
{ "id": 5, "result": [ { "name": "Kernel-Numbers", "classes": 6 }, { "name": "Kernel-Objects",
                                                                     "classes": 12 } ] }

{ "id": 6, "op": "code.classes", "args": { "package": "Kernel-Numbers" } }
{ "id": 6, "result": [ { "name": "Float", "superclass": "Number", "kind": "value",
                         "category": "Kernel-Numbers" },
                       { "name": "Integer", "superclass": "Number", "kind": "abstract",
                         "category": "Kernel-Numbers" } ] }

{ "id": 7, "op": "code.class", "args": { "name": "Fraction" } }
{ "id": 7, "result": { "name": "Fraction", "superclass": "Number", "package": "Kernel-Numbers",
                       "category": "Kernel-Numbers", "kind": "value", "comment": "I am …",
                       "instanceVariableNames": [], "classVariableNames": [],
                       "classInstanceVariableNames": [],
                       "fields": ["numerator", "denominator"], "equalityKey": ["numerator",
                                                                                "denominator"],
                       "constraints": {}, "domain": "numeric",
                       "definition": "Class {\n\t#name : #Fraction,\n\t#superclass : #Number,\n\t#kind : #value, …\n}" } }

{ "id": 8, "op": "code.protocols", "args": { "class": "Integer", "side": "instance" } }
{ "id": 8, "result": [ { "name": "arithmetic", "selectors": ["*", "+", "-", "/", "//", "\\\\",
                                                              "factorial", "gcd:", "lcm:", "quo:",
                                                              "rem:"] }, … ] }

{ "id": 9, "op": "code.source", "args": { "class": "Integer", "side": "instance",
                                          "selector": "+" } }
{ "id": 9,
  "result": { "source": "+ aNumber  \n\t<primitive: #integerArithmetic>\n\t^ aNumber adaptToInteger: self andSend: #+",
                       "category": "arithmetic", "primitive": "integerArithmetic", "pragmas": [] } }

{ "id": 10, "op": "code.class", "args": { "name": "Nope" } }
{ "id": 10, "error": { "tag": "notFound", "text": "no class named Nope" } }
```

`code.packages` answers `[{ name, classes }]` sorted by name, with the classes declared at run time
counted under `(unpackaged)` and, since slice WS-E8.2, every package `PackageManager`'s registry
holds — one defined at run time without a class among them, with `classes` 0 —; a package neither
the registry holds nor a class bound to its name names (one removed with its classes, which stay
linked as retired classes) is not listed.

`code.classes { package }` answers `[{ name, superclass, kind, category, retired, version }]` sorted
by name:

- `kind` being `identity`, `value` (a concrete value class) or `abstract` (a value class without a
  descriptor);
- `retired` whether the class's name is no longer bound to it (ADR-021 C.5's rule: a version a new
  one replaced, a removed class, a class declared at run time and never bound);
- `version` its number among the versions of its name (`PackageManager versionOf:`; 1 for a class
  the image was built with or first defined);
- since slice WS-E10.1 also `superclassPackage`, the package the browser lists the superclass under
  (`null` without one), which the classes' hierarchy shows for a superclass of another package; an
  older page ignores it;
- a retired class also answers `identityHash`, by which `code.class`, `code.protocols` and
  `code.source` reach it (an optional `identityHash` argument of each).

Under one name the class bound to it comes first, then its retired versions, the latest first; `[]`
for a package the registry holds without a class.

`code.class { name, identityHash? }` answers `{ name, superclass, package, category, comment, kind,
instanceVariableNames, classVariableNames, classInstanceVariableNames, definition, retired, version
}` (`identityHash` for a retired class) plus `fields`, `equalityKey`, `constraints` (field →
constraint, declared ones only) and `domain` (`numeric`, `text`, …, or `nominal`) for a value class
with a descriptor — of every representation field, the inherited ones first; `instanceVariableNames`
has those the class declares —, and `escapeSchema` `{ tag, delivery, version, fields, omissions, causalLimit, resumption, summary }`
for an exception class with one.

`definition` is the Tonel class header as `code.export` renders it from the image — since slice
WS-E8.4 with `#type` as `Behavior >> instanceShape` answers it (`#variableByte`, `#variableWord`,
`#weak`, `#ephemeron` since slice WS-W2.2, `#immediate`, `#compiledMethod`; ADR-023 B.2, D.1); the
runtime records neither a `#variable` pointer class apart from a `#normal` one nor an
`#exportDescriber`, which therefore appear only in an export under `--sources-dir`, taken from the
class's file (below). Of a value class it has the `#fields` and `#constraints` that the class
declares, without the inherited ones, and `#equalityKey` only when the key is not every field (§1.7.1;
ADR-004's amendment of 2026-12-25).

`code.protocols { class, side, identityHash? }` (`side` is `instance` or `class`) answers `[{ name,
selectors }]` sorted with sorted selectors.

`code.source { class, side, selector, identityHash? }` answers `{ source, category, primitive,
pragmas, epoch, generated }`:

- `source` `null` in an image built with `--no-sources`;
- `primitive` the `primitive:` name or `null`;
- `pragmas` as `[{ selector, arguments }]` with the arguments as printStrings;
- `epoch` the code-modification epoch read at the load, which `code.save` takes back;
- and `generated` (since slice WS-E8.2) whether the method is the class side's
  `initializeDeclaredBindings` the class header generates (ADR-021 F.1), which `code.save` and
  `code.removeMethod` refuse to change.

#### The browser's method editing

*Records: `code.*`, since M7; slice WS-E8.1, ADR-021 D.1, C.2, C.7; §28.3.*

The method editing's operations, with the change stream, the views, the activity and the export;
their shapes follow below:

```json
{ "id": 11, "op": "code.save", "args": { "class": "Integer", "side": "instance",
                                         "source": "double\n\t^ self + self",
                                         "category": "arithmetic", "epoch": 1240 } }
{ "id": 11, "result": { "selector": "double", "category": "arithmetic", "epoch": 1241,
                        "warnings": [] } }

{ "id": 12, "op": "code.save", "args": { "class": "Integer", "side": "instance",
                                         "source": "double ^", "category": "arithmetic" } }
{ "id": 12, "error": { "tag": "compileFailed", "line": 1, "column": 10,
                       "text": "expression expected, found end of input" } }

{ "id": 13, "op": "code.save", "args": { "class": "Integer", "side": "instance",
                                         "source": "double\n\t^ self * 2", "category": "arithmetic",
                                         "epoch": 1200 } }
{ "id": 13, "error": { "tag": "stale", "epoch": 1241,
                       "text": "the method changed in the image since its source was loaded: …" } }

{ "id": 14, "op": "code.removeMethod", "args": { "class": "Integer", "side": "instance",
                                                 "selector": "double" } }
{ "id": 14, "result": { "epoch": 1242 } }

{ "id": 15, "op": "code.subscribe", "args": {} }
{ "id": 15, "result": true }
{ "event": "code.changed", "data": { "kind": "methodRemoved", "class": "Integer",
                                     "side": "instance", "selector": "double", "epoch": 1242 } }

{ "id": 17, "op": "changes.subscribe", "args": { "since": 310, "life": 1795521000000 } }
{ "id": 17, "result": { "seq": 312, "life": 1795521000000 } }
{ "event": "changes.changed", "data": { "kind": "methodAdded", "class": "Integer",
                                        "side": "instance", "selector": "double", "epoch": 1241,
                                        "seq": 311, "package": "Kernel-Numbers",
                                        "origin": "browser session 3", "workspace": null,
                                        "time": 1795522432895 } }
{ "event": "changes.changed", "data": { "kind": "methodRemoved", "class": "Integer",
                                        "side": "instance", "selector": "double", "epoch": 1242,
                                        "seq": 312, "package": "Kernel-Numbers",
                                        "origin": "evaluation in workspace w3f1c09a2b4d5e6f7",
                                        "workspace": "w3f1c09a2b4d5e6f7", "time": 1795522433012 } }
{ "event": "changes.gap", "data": { "lost": 1 } }

{ "id": 18, "op": "changes.watch", "args": { "view": "browser", "items": [ { "kind": "packages" },
                                                                           { "kind": "classes",
                                                                             "package": "Kernel-Numbers" }, { "kind": "method", "class": "Integer", "side": "instance", "selector": "double" } ] } }
{ "id": 18, "result": { "view": "browser", "seq": 312, "count": 3 } }
{ "event": "changes.changed", "data": { "view": "browser", "aspect": { "kind": "method",
                                                                       "class": "Integer",
                                                                       "side": "instance",
                                                                       "selector": "double",
                                                                       "package": null },
                                                                       "kind": "methodChanged",
                                                                       "class": "Integer",
                                                                       "side": "instance",
                                                                       "selector": "double",
                                                                       "epoch": 1250, "seq": 313,
                                                                       "package": "Kernel-Numbers",
                                                                       "origin": "workspace w3f1c09a2b4d5e6f7", "workspace": "w3f1c09a2b4d5e6f7", "time": 1795522440120 } }
{ "event": "changes.gap", "data": { "view": "browser", "lost": 12 } }

{ "id": 19, "op": "code.save", "args": { "class": "Integer", "side": "instance",
                                         "source": "triple\n\t^ self * 3", "category": "arithmetic",
                                         "absent": true } }
{ "id": 19, "error": { "tag": "stale", "exists": true,
                       "text": "Integer >> triple exists in the image, and a new method's save expects none: nothing changed — compare the two" } }

{ "id": 20, "op": "code.defineClass", "args": { "package": "Shapes",
                                                "definition": "Class { #name : #Shape, … }",
                                                "comment": "Mine.",
                                                "base": { "definition": "Class { #name : #Shape, … }", "comment": "As loaded.", "state": "state:(#class #Shape 1 …)" } } }
{ "id": 20, "error": { "tag": "stale", "definition": "Class { #name : #Shape, … }",
                       "comment": "Changed by another writer.",
                       "state": "state:(#class #Shape 1 …)",
                       "text": "Shape changed in the image since the class pane loaded it: …" } }

{ "id": 21, "op": "changes.list", "args": { "limit": 2 } }
{ "id": 21, "result": { "seq": 313, "changes": [ { "seq": 313, "kind": "methodChanged", … },
                                                 { "seq": 312, "kind": "methodRemoved", … } ] } }
{ "id": 22, "op": "changes.versions", "args": { "seq": 313 } }
{ "id": 22, "result": { "seq": 313, "kind": "methodChanged", …, "source": "double\n\t^ self * 2",
                        "previous": "double\n\t^ self + self" } }
{ "id": 23, "op": "changes.marks", "args": {} }
{ "id": 23, "result": { "workspaces": [ "workspace w3f1c09a2b4d5e6f7" ],
                        "packages": { "Kernel-Numbers": [ "workspace w3f1c09a2b4d5e6f7" ] },
                        "classes": { "Integer": [ "workspace w3f1c09a2b4d5e6f7" ] },
                        "methods": { "Integer instance double": [ "workspace w3f1c09a2b4d5e6f7" ] },
                        "wholeClasses": [], "wholePackages": [] } }

{ "id": 24, "op": "activity.subscribe", "args": {} }
{ "id": 24, "result": true }
{ "event": "activity", "data": { "kind": "evaluationStarted", "session": 4, "role": "tab",
                                 "name": null, "time": 1795522441007 } }

{ "id": 16, "op": "code.export", "args": { "name": "Fraction" } }
{ "id": 16, "result": { "tonel": "\"I am …\"\nClass {\n\t#name : #Fraction, …",
                        "files": [ { "path": "Kernel-Numbers/Fraction.class.st",
                                     "tonel": "…" } ] } }
```

#### The method menu's two lists

*Records: since slice WS-E9.1; ADR-022 J row 7.*

```json
{ "id": 19, "op": "code.implementors", "args": { "selector": "printOn:", "limit": 2 } }
{ "id": 19, "result": { "selector": "printOn:", "kind": "ordinary", "note": null, "total": 131,
                        "from": 1, "limit": 2,
                        "methods": [ { "class": "ActorControl", "side": "instance",
                                       "selector": "printOn:",
                                       "package": "Kernel-Actors", "protocol": "printing" },
                                     { "class": "ActorFailureReport", "side": "instance",
                                       "selector": "printOn:",
                                       "package": "Kernel-Actors", "protocol": "printing" } ] } }

{ "id": 20, "op": "code.senders", "args": { "selector": "ifTrue:", "from": 1 } }
{ "id": 20, "result": { "selector": "ifTrue:", "kind": "inlined",
                        "note": "the compiler inlines #ifTrue: where its receiver or argument is a literal block: …",
                        "total": 3, "from": 1, "limit": 100, "methods": [ … ] } }
```

`code.implementors { selector, from?, limit? }` answers the classes bound to their names whose
instance side or class side defines the selector in its own method dictionary, sorted by class name,
the instance side first — `PackageManager implementorsOf:`, answered from the manager's **selector
index**, exact when it answers (the index is maintained by the manager at every change it applies
and built again by a walk after any other code modification; `PackageManager`'s class comment) —; a
retired class implements nothing, its name finding another class or none.

`code.senders { selector, from?, limit? }` answers the methods whose literal frame, or the literal
frame of one of their blocks, holds the selector — a selector they send, or the Symbol they push
(`perform: #foo`), which a frame does not tell apart; a Symbol inside a literal Array is data and is
not looked into —, sorted by class name, side and selector (`PackageManager sendersOf:`, every
method of the index read in the manager's turn).

Both answer `{ selector, kind, note, total, from, limit, methods: [{ class, side, selector, package,
protocol }] }`:

- `kind` is `special` for the fourteen selectors the instruction `sendSpecial` sends (`+ - * / // \\
  < > <= >= = ~= == ~~`, ADR-005: no literal names them, so their senders are not found by
  literals), `inlined` for those the compiler compiles inline where a literal block is their
  receiver or argument (`ifTrue:` and its kin, `and:`, `or:`, the `while` loops, `repeat`, `to:do:`, `to:by:do:`,
  a literal block's `value` family and `valueWithArguments:`, and since slice WS-K90 `ifNil:`,
  `ifNotNil:`, `ifNil:ifNotNil:` and `ifNotNil:ifNil:`; `ToolSession class >> inlinedSelectors`),
  `ordinary` otherwise;
- `note` the sentence the browser shows over the list for the first two and `null` for the third; for
  the implementors of a protected selector (§1.7.4) it says that no class defines `==`, `~~`, `~=` or
  `identityHash`, and that `=` and `hash` are methods of identity classes alone;
- `total` is how many methods there are and `methods` at most `limit` of them (100 when absent, 1
  to 1000) from the 1-based position `from` on (1 when absent; none past the last);
- each of `methods` is the browser's address of the method: its class, side and selector, the
  package the browser lists the class under and the protocol of the method (`as yet unclassified`
  for none), read through the logical reflection the other `code.*` operations read (§28.1), `null`
  for a method that went since the manager answered.

`badRequest` for a missing or empty selector or a mistyped `from` or `limit`; `refused { reason,
properties }` when the manager cannot be asked (inside a transaction, `TransactionEffectError`).

#### The pane menus' operations

*Records: since slice WS-E10.1.*

```json
{ "id": 21, "op": "code.findClass", "args": { "pattern": "OC", "limit": 3 } }
{ "id": 21, "result": { "pattern": "OC", "total": 40, "limit": 3, "classes": [
    { "name": "OrderedCollection", "package": "Kernel-Collections", "match": "capitals" },
    { "name": "OrderedCollectionIterableTest", "package": "Kernel-Tests", "match": "capitals" },
    { "name": "OrderedCollectionTest", "package": "Kernel-Tests", "match": "capitals" } ] } }

{ "id": 22, "op": "code.references", "args": { "name": "Fraction", "limit": 2 } }
{ "id": 22, "result": { "name": "Fraction", "total": 13, "from": 1, "limit": 2,
                        "methods": [ { "class": "Fraction", "side": "instance", "selector": "*",
                                       "package": "Kernel-Numbers", "protocol": "arithmetic" },
                                     { "class": "Fraction", "side": "instance", "selector": "+",
                                       "package": "Kernel-Numbers", "protocol": "arithmetic" } ] } }

{ "id": 23, "op": "code.removeProtocol", "args": { "class": "Shape", "side": "instance",
  "protocol": "geometry", "selectors": [ "area", "perimeter" ] } }
{ "id": 23, "result": { "protocol": "geometry", "removed": [ "area", "perimeter" ],
  "epoch": 1250 } }

{ "id": 24, "op": "code.removeProtocol", "args": { "class": "ClassSideFormsFixture",
  "side": "class", "protocol": "class initialization" } }
{ "id": 24, "error": { "tag": "refused", "reason": null,
  "properties": [ "initializeDeclaredBindings" ],
  "text": "the protocol class initialization holds initializeDeclaredBindings, …" } }
```

`code.findClass { pattern, limit? }` answers the classes bound to their names whose name matches the
pattern, its spaces trimmed, case-insensitively, in this order of `match` and then by name:

- `exact`;
- `prefix`;
- `capitals` (each part of the pattern that begins at an uppercase letter begins one of the name's
  humps — its first character or an uppercase letter —, in order, those between skipped; a capitals
  match from the name's first hump sorts before one further on);
- or `substring`.

It answers `{ pattern, total, limit, classes: [{ name, package, match }] }`: `total` how many match,
`classes` at most `limit` of them (50 when absent, 1 to 1000), each with the package the browser
lists it under. A retired version is never found, an empty pattern finds nothing; `badRequest` for a
missing pattern or a mistyped limit. The names are read in place, character by character, about 55
ms a query over 585 classes in a release build.

`code.references { name, from?, limit? }` answers the methods of the classes bound to their names
whose literal frame, or the literal frame of one of their blocks, holds the global binding of the
class bound to `name` (`Smalltalk bindingAt:`, the object a compiled method's frame holds for a
global, compared by identity; ADR-021 B.2, C.3), as `code.senders` finds a selector's Symbol, but by
a walk of the session's own bracketed by the code-modification epoch and repeated when a
modification came between: `{ name, total, from, limit, methods }`, sorted, paged and rendered as
`code.senders`' are.

The binding is the class's whichever side the browser shows; a name used as a Symbol (`#Foo`,
`Smalltalk at: #Foo`) is no reference.

Since slice WS-K43 (ADR-021 C.6; §28.6.2, §28.6.6) the walk — a primitive's over the class table,
`Behavior methodsHoldingBindingsNamed:`, which copies no method dictionary and no frame — answers
apart the methods whose frame holds a *retired* binding of the name instead: the binding of a class
removed since, which keeps its value for the code compiled against it, where a class defined again
under the name has a binding of its own (a new version rebinds the name's binding in place, so the
code compiled before it refers to the new version and is among `methods`).

They come, only when there are any, as `retired` — paged by the same `from` and `limit`, each a row
with `retiredVersion { name, version, identityHash }` of the removed class —, `retiredTotal` and
`retiredText`, which says that saving such a method again with its source rebinds it; nothing
rebinds it by itself.

`notFound` for a name no class is bound to and no method holds a retired binding of (a retired
version: its name finds another class or none), `badRequest` for a missing or empty name or a
mistyped `from` or `limit`.

`code.removeProtocol { class, side, protocol, selectors? }` removes every method of the side filed
under the protocol (`Behavior >> selectorsInProtocol:`; `as yet unclassified` the methods without a
category), in selector order, each one `PackageManager apply:` of a `MethodRemoval` as
`code.removeMethod` applies it — its `#methodRemoved` change record and `code.changed` event, and
under `serve --sources-dir` the class's files rewritten, the reply's `written` naming each file once
and `warnings` the files not written — and answers `{ protocol, removed, epoch }`, the last
removal's epoch.

Every check comes before the first removal, so that a refused protocol keeps all its methods:

- `refused { reason, properties }` for a retired version (`retired`), for a protocol holding the
  class side's generated `initializeDeclaredBindings` (`initializeDeclaredBindings`) and inside a
  transaction (`TransactionEffectError`);
- `stale { selectors }` when `selectors` — the methods the page counted for its confirmation — are
  not the protocol's methods now, `selectors` then answering them.

A protocol without a method exists only in a browser tab, so `notFound` answers one. The removals
are a turn of the manager each: a method another writer removed meanwhile is passed over, and a
removal refused once others were applied stops the walk with `refused`, its `removed` naming the
methods removed and its text those kept.

`code.classes`' entries gain `superclassPackage` (above).

#### Saving and removing a method

Under `manytalk serve --sources-dir <dir>` (slice WS-E8.4), the second reply a write the host
refused:

```json
{ "id": 17, "op": "code.save", "args": { "class": "Integer", "side": "instance",
                                         "source": "double\n\t^ self + self",
                                         "category": "arithmetic" } }
{ "id": 17, "result": { "selector": "double", "category": "arithmetic", "epoch": 1243,
                        "warnings": [],
                        "written": [ "Kernel-Numbers/Integer.class.st" ] } }

{ "id": 18, "op": "code.removeMethod", "args": { "class": "Integer", "side": "instance",
                                                 "selector": "double" } }
{ "id": 18, "result": { "epoch": 1244, "written": [],
                        "warnings": [ "Kernel-Numbers/Integer.class.st was not written: the host refused the write or could not complete it (manytalk serve --sources-dir grants the Tonel files of one directory); the image keeps the change" ] } }
```

`code.save { class, side, source, category?, epoch? }` is one `PackageManager apply:` of a
`MethodSave` (the one writer of code modification, ADR-021 C.1; since WS-C8.1), whose turn:

- compiles the source as a method of the class or metaclass (`Compiler compile:in:classified:`, the
  in-image `MethodCompiler` since slice WS-B6.3);
- checks the save against the method's last change by `epoch` (the one `code.source` answered; any
  writer's change the notifier announced);
- installs it through `Behavior >> addSelector:withMethod:` — the primitive advances the
  code-modification epoch and the extension announces `#methodAdded` or `#methodChanged`.

It answers `{ selector, category, epoch, warnings }` with the epoch read after the install,
`warnings` an Array of Strings:

- a method whose whole body is one block literal, which nothing evaluates — what a source in a Tonel
  file's brackets compiles to —; `code.defineClass` warns of its `methods` alike;
- since slice WS-E8.2 the saved method's boundary-capture warnings (`MethodCompiler
  warningsFor:in:`, the in-image compiler's analysis of slice A13's rule — a block literal sent to a
  boundary operation that captures a `var` cell without a snapshot or `self` of an identity class —,
  worded as `eval.evaluate` words its own, `line 1:13: the block of #future captures self; …`; only
  a source with a block literal is analysed, over the boundary declarations of the selectors it
  sends);
- and since slice WS-K43 the warning of a class-side method that overrides what the class says of
  itself (`name`, `package` and the others `code.defineClass` warns of, since slice WS-K44 the whole
  reflective protocol's: only the application's own code sees it).

Its error tags, each refusing before any effect:

- `compileFailed { line, column, text }` (the compiler's position and message; `line` and `column`
  `null` when the message carries no position);
- `stale { epoch }` (the method changed since the page loaded it; `epoch` is the epoch of that
  change, with which a second save overwrites deliberately);
- `refused { reason, properties }` (the refusing exception's class name and the selectors it
  concerns: `ProtectedSemanticsError` for `=` or `hash` of a value class, §1.10 (`==`, `~~`, `~=` and
  `identityHash` do not compile in any class, §1.7.4); `TransactionEffectError` inside a transaction, §28.3; since slice WS-E8.2 `reason` `null`
  with `properties` `["initializeDeclaredBindings"]` for the class side's generated method, which
  the header derives, and `["retired"]` for a method of a retired version — addressed by its
  `identityHash`, or a removed class whose name the class enumeration still finds: the browser edits
  the class bound to a name);
- `notFound` for an unknown class, `badRequest` for a missing or mistyped argument.

`code.removeMethod { class, side, selector }` — one `PackageManager apply:` of a `MethodRemoval` —
answers `{ epoch }` after `Behavior >> removeSelector:` (`#methodRemoved`), `notFound` for a method
the class does not define itself, `refused` for the generated method and a retired version's.

#### Change events and the change stream

`code.subscribe` and `code.unsubscribe` answer `true` and switch the `code.changed` events on and
off.

The session subscribes its own `SharedQueue` with `SystemChangeNotifier` (ADR-014 §5's first planned
subscriber) and pushes each `SystemChange` it offers, between two polls, as `code.changed { kind,
class, side, selector, epoch }` — the three method kinds, `#classDeclared` and `#globalBound`, and
since slice WS-E8.2 the class and package kinds `classDefined`, `classChanged`, `classVersioned`,
`classRemoved`, `packageDefined` and `packageRemoved`, and since slice WS-K42 `packageChanged`
(`class` the class's or the package's name, `side` and `selector` `null`) —, so every tab that
subscribed sees another tab's change.

Since slice WS-MV1 (ADR-035 K.3) `changes.subscribe { since?, life? }` subscribes the tab to the
image's ordered stream instead and answers `{ seq, life }`, the number `SystemChangeNotifier` gave
the change it published last and the stream's life, the run of the image it belongs to (`seq` goes
on from the saved image's in every run); with `since` the notifier first replays, in the same turn,
the changes after it that its ring of 1 024 still holds, and a `since` sent with another `life`
replays the whole ring after a gap.

Each change is pushed as `changes.changed { kind, class, side, selector, epoch, seq, package,
origin, workspace, time }`:

- `seq` its number, `package` the package it concerns (an extension method's own);
- `origin` who made it in the change journal's words (`workspace w…`, `browser session 3`,
  `evaluation in browser session 3`, `recovery`, `null` when nobody said);
- `workspace` the MCP workspace's handle it was made for, `time` when it was made (wall-clock
  milliseconds).

Every gap is pushed as `changes.gap { lost }`: changes the tab's queue had no room for (marked at
once, its last place kept for the mark), a `since` older than the ring or of another life, or a
change no record announced (the notifier's backstop, which the tab's pump asks for every second);
after a gap the page reads its views again.

`changes.unsubscribe` answers `true`; a mistyped `since` or `life` is a `badRequest`. The stream is
the tab's whole: every change, as with `code.subscribe`, which stays for an older page; the page's
Changes view and its Follow read it.

#### Views that register

Since slice WS-MV2 (ADR-035 K.2, K.3) a **view** of the page registers what it shows: `changes.watch
{ view, items }` answers `{ view, seq, count }`, where:

- `view` is a name of 1 to 40 letters, digits, `-` and `_` (the browser's is `browser`);
- `items` are the aspects it shows, each `{ kind, class?, side?, selector?, package? }` with the
  names its kind needs (`method`: class, side, selector; `protocols`: class, side; `definition`,
  `comment`, `references`, `class`: class; `implementors`, `senders`: selector; `classes`,
  `packageRecord`, `package`: package; `packages`: none).

The view's registrations are now those items, an item left out dropped and a new one registered from
`seq`, the stream's latest, taken before the reads the page makes next.

The view is a dependent of its own (`CodeDependent tab:view:notifying:`; ADR-035 K.2) with a queue
of 256 notices. A change of a registered aspect, by any writer but this tab — whose own changes, its
evaluations' included, re-base the view's registrations instead —, is pushed as `changes.changed`
with the stream's fields and `view` and `aspect`, the registered aspect it touched, once per change.

What the queue had no room for, and registrations the bounded registry dropped, come as `changes.gap
{ view, lost, dropped? }`, after which the view registers again and reloads what it shows. `items`
that are no array of such aspects, or a view that is no name, are a `badRequest`; the end of the
session releases every view's registrations.

`changes.list { limit? }` answers `{ seq, changes }`, the ring's latest `limit` records (200 by
default, at most 1 024) newest first as `changes.changed` describes them.

`changes.versions { seq }` answers one record with `source` and `previous`, the sources of the
method it installed and of the one it replaced or removed (`null` where there is none), `notFound`
for a `seq` the ring does not hold.

`changes.marks {}` answers what the MCP workspaces' registrations name, which the browser marks, a
method with its own owners and those of the whole class and the whole package covering it, each
once:

- `workspaces`, the owners;
- `packages`, `classes` and `methods` (`"Class side selector"`) from a name to its owners, a class's
  package counting for the package;
- `wholeClasses` and `wholePackages` from what a coarse registration covers whole to that
  registration's own owners (since slice WS-MV3b, WS-MV2's review: before it, the names alone, and a
  method under a whole class was marked with every owner of something in the class).

#### The editors' bases

The editors' **bases**:

- `code.save { …, absent: true }` — a New method pane's — is refused `stale { exists: true }` when
  the method exists by the time the manager applies it;
- `code.defineClass { …, absent: true }` — a New class pane's — is refused `stale { exists: true }`
  too when a class is bound to the header's name (both compared in `PackageManager`'s turn, as a
  journal replay's prior state is);
- `code.defineClass { …, base: { definition, comment, state } }` — the class pane over a class it
  loaded, `state` the class's deciding parts `code.class` answers — is refused `stale { definition,
  comment, state }`, theirs, when the class's header or comment is no longer the base (the header
  compared by the session, the state and the comment again in the manager's turn), and `stale {
  removed: true }` when no class is bound to the name any more;
- `absent` with an `epoch`, with `newVersion` or with a `base` is a `badRequest`.

A method's `stale { epoch }` carries theirs' epoch, which a deliberate replacement names after the
page showed both; since the review of slice WS-MV2 a new version of the class, its removal and its
definition under the name count as a change of each of its methods (`SystemChangeNotifier class >>
replacesMethods:`), so a save on an epoch read before is stale after them too.

`code.source` answers `retired`, whether its class is a retired version — what a name finds once the
class was removed —, which the browser takes for a method that is gone.

#### The sessions' activity

`activity.subscribe` hands the listener the session's queue (64 records) in a one-way message and
answers `true` at once: the listener subscribes it in its next turn, so what happens before that
turn is not heard, and from then on it puts on the queue a record of what happens to its sessions.

The session pushes each record as `activity { kind, session, role, name, time }` — `sessionOpened`,
`sessionClosed`, `workspaceOpened`, `workspaceClosed`, and `evaluationStarted`, `evaluationEnded`,
`evaluationCancelled` for an evaluation or a test run of a session — and as `activity { kind: gap,
lost }` for what the queue had no room for (since slice WS-MV3b, WS-MV2's review: the wording);
`unavailable` without a listener; `activity.unsubscribe` answers `true`.

#### The approvals

*Records: slice WS-MV3b; ADR-035 K.4 item 6 as amended; the administrator's decision D142.*

`approvals.subscribe {}` hands the listener the session's queue (64 changes) in a one-way message
and answers `{ approvals, grants }`:

- the approvals pending now, each `{ approval, kind, workspace, session, tool, message, choices: {
  yes, no, yesMeans, noMeans, grant?, grantMeans? }, askedAt, expiresAt, state, decision?,
  answeredBy? }` — `kind` `write` or `accept`, the times the wall clock's milliseconds, `state`
  `pending` or `answered`, `grant` the third choice of an overwrite asked for a Claude Code session
  (since slice WS-MV7, D145);
- and the grants in force, each `{ grant, client, session, by, at, approval, writer }` — the grant's
  number, the Claude Code session's id, the granting workspace's session number, who gave it (`the
  dialog`, `browser session 3`), when, the approval it came with and, since slice WS-MV8, the writer
  it is (`Claude Code session <id>`, or `Claude Code <name>` under one writer name for all of one's
  sessions, D146).

Every later change is pushed as one of:

- `approval { kind: asked, approval }`;
- `{ kind: answered, approval, decision: yes|no|grant, session }`;
- `{ kind: settled, approval, how }` (`applied`, `declined`, `expired`, `withdrawn`, `closed`,
  `dropped`);
- `{ kind: granted, grant }`;
- `{ kind: grantEnded, grant, how }` (`revoked`, `ended`, `closed`);
- or `{ kind: gap, lost }`.

`approvals.unsubscribe` answers `true`. `approvals.list {}` answers `{ approvals, grants }`.

`approvals.answer { approval, decision }`, `decision` one of the approval's choice words, answers `{
approval, decision }` once the listener took it — only from a live tab's session, whose id it
presents —, else `badRequest` (another word), `notFound` (no longer pending), `answered` (a tab
answered it already), `refused` (a session that is no live tab's, an MCP workspace's among them) or
`unavailable` (no listener, or no endpoint takes answers now).

The listener's records come from the MCP endpoint (`HttpServer >> approvalAsked:`,
`approvalSettled:how:`), which settles a taken answer by the one path of the dialog's
(`McpEndpoint >> settle:decision:answer:for:`).

`approvals.revoke { grant }` (since slice WS-MV7) answers `{ grant }` once the listener took the
revocation — only from a live tab's session, as an answer —, else `badRequest` (no number),
`notFound` (no such grant in force), `refused` or `unavailable`; the endpoint ends the grant
(`McpEndpoint >> revokeGrant:by:`), which `grantEnded` tells. The grants come from the endpoint too
(`HttpServer >> grantGiven:`, `grantEnded:how:`).

#### Exporting Tonel

`code.export { name }` or `{ package }` answers `{ tonel, files: [{ path, tonel }] }`: the Tonel
text of one class in the corpus's file form (the comment, the header, every own method under its
category, the class side first) or of every class of a package — the classes bound to their names,
since slice WS-E8.2: a retired version has no file of its own — with its extension methods on other
classes as `<Class>.extension.st`, `tonel` being the files joined by a blank line.

The user pastes it into `corpus/` — the sources stay the truth (D2). The export answers
`unavailable` in an image built with `--no-sources`.

Since slice WS-E8.4 the export reads back exactly through the Tonel reader of `manytalk build`: the
header carries `#type` (`Behavior >> instanceShape`, above) and, under `--sources-dir`, the `#type`
and `#exportDescriber` of the class's file, which the runtime does not record; and a class's
generated class-side `initializeDeclaredBindings` — the method the class header's `local`, `dynamic`
and `once` declarations generate (ADR-021 F.1), which the boot refuses in a source — is left out, as
it is of every file `--sources-dir` writes.

#### Replies under `--sources-dir`

Under `manytalk serve --sources-dir <dir>` (since slice WS-E8.4; ADR-021 D.6) a successful
`code.save` answers `written` besides, the paths of the Tonel files it rewrote relative to the
directory, and a successful `code.removeMethod` answers `written` and `warnings`.

A file that could not be written — the host refused it, the disk was full, the class belongs to no
package the image knows — adds a sentence naming it to `warnings`, and the reply is still a result:
**a failed write never undoes the image's change**, it only says that the file and the image now
differ (save again, or export the class and paste it). Without `--sources-dir` the replies are as
above, with no `written`.


#### The browser's class and package editing

*Records: `code.*`, since M7; slice WS-E8.2, ADR-021 D.1, D.2, D.6, C.3–C.7; §28.3, §28.6.1–28.6.6,
§1.10.*

```text
{ "id": 40, "op": "code.definePackage", "args": { "name": "Shapes", "requires": ["Kernel-Objects"],
                                                  "comment": "Points and their kin." } }
{ "id": 40, "result": { "name": "Shapes", "epoch": 1250 } }

{ "id": 41, "op": "code.defineClass", "args": { "package": "Shapes", "comment": "A point.",
    "definition": "Class { #name : #Point2, #superclass : #ValueObject, #kind : #value, #fields : [ #x ], #category : 'Shapes' }",
    "methods": [ { "side": "instance", "source": "x\n\t^ x", "category": "accessing" } ] } }
{ "id": 41, "result": { "name": "Point2", "kind": "value", "version": 1, "epoch": 1253,
                        "change": "classDefined", "package": "Shapes" } }

{ "id": 42, "op": "code.classify", "args": { "class": "Point2", "package": "Shapes",
    "definition": "Class { #name : #Point2, #superclass : #ValueObject, #kind : #value, #fields : [ #x, #y ], #equalityKey : [ #x ], #category : 'Shapes' }" } }
{ "id": 42, "result": { "kind": "descriptorChanging", "properties": ["fields"],
                        "newVersionPossible": true, "subclasses": [],
                        "text": "a descriptor-changing change of Point2 (fields): never applied to the existing class (§28.6.1); a new version applies it (§28.6.2)" } }

{ "id": 43, "op": "code.defineClass", "args": { "package": "Shapes", "comment": "A point.",
                                                "definition": "Class { #name : #Point2, … #fields : [ #x, #y ], … }" } }
{ "id": 43, "error": { "tag": "refused", "reason": null, "properties": ["fields"],
                       "text": "a descriptor-changing change of Point2 (fields): …",
                       "classification": { "kind": "descriptorChanging", "properties": ["fields"],
                                           "newVersionPossible": true, "subclasses": [],
                                           "text": "…" } } }

{ "id": 44, "op": "code.defineClass", "args": { "package": "Shapes", "comment": "A point.",
                                                "newVersion": true,
                                                "definition": "Class { #name : #Point2, … #fields : [ #x, #y ], … }" } }
{ "id": 44, "result": { "name": "Point2", "kind": "value", "version": 2, "epoch": 1258,
                        "change": "classVersioned", "package": "Shapes" } }

{ "id": 45, "op": "code.classes", "args": { "package": "Shapes" } }
{ "id": 45, "result": [ { "name": "Point2", "superclass": "ValueObject", "kind": "value",
                          "category": "Shapes", "retired": false, "version": 2 },
                        { "name": "Point2", "superclass": "ValueObject", "kind": "value",
                          "category": "Shapes", "retired": true, "version": 1,
                          "identityHash": 2381757 } ] }

{ "id": 46, "op": "code.removeClass", "args": { "name": "Point2" } }
{ "id": 46, "result": { "epoch": 1260, "retiredReferences": 0 } }

{ "id": 47, "op": "code.removePackage", "args": { "name": "Shapes" } }
{ "id": 47, "result": { "name": "Shapes", "epoch": 1260 } }
```

Every operation is one `PackageManager apply:` (the one writer, ADR-021 C.1), the session first
reading what it needs to know which change it is, and every refusal comes before any effect (D.2) as
`reply:refusal:` maps the manager's onto D.1's tags.

**Classifying.** `code.classify { definition, package?, class? }` is the dry run of a header edit
and changes nothing (`PackageManager classify:package:against:`, answered in the manager's turn):

- `definition` the Tonel class header as `code.class`'s `definition` renders it;
- `package` the package the class is to be in (absent or `null`: the header's `#package`, else the
  class's own);
- `class` the class the header edits (absent: the header's own name — so a header naming another
  class, sent as an edit of this one, is the rename it is, refused with `name`).

The answer is `{ kind, properties, newVersionPossible, subclasses, text }`:

- `kind` `noChange`, `ordinary`, `descriptorChanging` or `refused` (C.4's table, row by row against
  the class's reflective state);
- `properties` the deciding ones (`name`, `superclass`, `kind`, `type`, `instanceVariables`,
  `fields`, `equalityKey`, `constraints`, `domain`, `escapeSchema`, `exportProjection`,
  `classVariables`, `classInstanceVariables`, `package`, `category`, `comment`, in that order);
- `newVersionPossible` whether the new-version workflow may apply the header — not refused, no class
  of `Kernel-*`, `System` or `SUnit`, no subclass bound to its name (D37 question 12), no abstract
  value class with fields (ADR-021 C.3), every method's source in the image;
- `subclasses` the subclasses that prevent one, sorted, and `text` the classifier's sentence.

Its refusals: `compileFailed { line, column, text }` for a header that does not read (the header's
own line and column), `notFound` when no class is bound to the name (a header of a new class:
`code.defineClass` defines it), `refused` for an `Extension` header and inside a transaction,
`badRequest`.

**Defining.** `code.defineClass { package, definition, comment?, newVersion?, methods? }` answers
D.1's `{ name, kind, version, epoch }` — the class's name, its kind (`identity`, `value`,
`abstract`), its number among the versions of its name, the code-modification epoch after the change
— with `change`, what happened (`classDefined`, `classVersioned`, `classChanged`, `noChange`), and
`package`, the class's package after it.

Since slice WS-K43 a definition or a new version warns of a class side that overrides `name`,
`class`, `isClass`, `isMeta`, `instanceSide`, `package`, `category` or `comment`, and since slice
WS-K44 any other selector of `ToolSession class >> ownStateSelectors` (the superclass chain,
`subclasses`, `methodDictionary`, `selectors`, `compiledMethodAt:`, the protocols, the instance and
class variables, the class-side declarations, `instanceShape`, `isValueClass`, `valueDescriptor`,
`addSelector:withMethod:`, `removeSelector:` and a definition's private steps), that only the
application's own code sees the override.

Such an override is legal, never refused, and the tools read the class's state and change its code
without a message to it (`Behavior nameOf:`, `superclassOf:`, `methodDictionaryOf:`,
`in:addSelector:withMethod:` and kin). A definition or a new version also warns, with their count
and the fix, of the methods still bound to a removed class of the name, and of each of its `methods`
whose whole body is one block (as `code.save` does). `code.defineClass` works three ways:

- a header whose name no class is bound to **defines a class** of any kind — an identity, a value,
  an abstract value or an exception class — into `package` (a package of the registry, never
  `Kernel-*`, `System` or `SUnit`), with `methods`, `[{ side, source, category }]` (`side`
  `instance` or `class`, `category` a string or `null`), every one compiled in the image against the
  class that does not exist yet before anything is defined; the class-side `initialize` runs, the
  class is sealed and bound last (C.3);
- with `newVersion: true` it makes a **new version** of the class bound to the name (C.5): every
  method of the old class and metaclass recompiled from its source against the new definition —
  `methods` replace those of their side and selector —, a fresh descriptor and nominal domain for a
  value, a fresh schema for an exception, the name rebound; the old class is retired, its instances,
  descriptor, domain and methods kept (§28.6.6);
- a header of a bound name without `newVersion` is the **header change in place** (a `ClassUpdate`,
  C.4): classified first, `noChange` changes nothing, an ordinary change applies through `Class >>
  primUpdate:` (`classChanged`), and a descriptor-changing or refused header is refused with its
  `classification` and never applied to the class (§28.6.1). It takes no `methods` (`badRequest`;
  save them with `code.save`), and moves the class to another package only through the header's
  `#package` key, so `package` names the class's package then (or the header's).

The refusals of `code.defineClass`:

- `compileFailed` (a header that does not read, at its line and column; methods that do not compile,
  every one listed in `text` as `Point2>>x: 3:7: …`, `line` and `column` `null`);
- `notFound` (no such package, no superclass, no class bound to a new version's name);
- `refused { reason, properties }`:
  - with `reason` `null` for the manager's own rules — a kernel package (`package`), a bound name
    without `newVersion` (`name`), the subclasses that keep a class from a new version (named as the
    properties), a header change's properties with its `classification`;
  - or with the refusing exception's name: `ProtectedSemanticsError` for `=` or `hash` among a
    value class's methods, `BoundaryViolation` for a definition whose
    class-side `initialize` stored a fresh identity object (ADR-011 E.3, abandoned: the text adds
    that a class defined at run time holds only shareable data in its class-side bindings, C.8),
    `InvalidDeclaration` for a header the class-definition primitives refuse,
    `TransactionEffectError` inside a transaction;
- and `badRequest`.

**Removing a class.** `code.removeClass { name }` answers `{ epoch, retiredReferences }`: the name
is unbound (`Smalltalk removeKey:`, `classRemoved`) and the class retired, still linked, listed by
`code.classes` with its mark; `retiredReferences` counts the methods that still refer to it and keep
it (since slice WS-K43, §28.6.2), with a warning naming the fix when there are any. It is refused
with `package` for a class of the kernel's packages and with the subclasses' names for a class with
subclasses bound to their names; `notFound` for a name no class is bound to.

**Packages.** `code.definePackage { name, requires?, comment? }` answers `{ name, epoch }`: the
package joins the registry with the `#immutable` policies of code written in the image
(`packageDefined`) and is listed at once; refused for a name the registry holds or a requirement it
does not.

Since slice WS-K42 (ADR-035 K.4 item 3) `redefine: true` redefines a package the registry holds
instead and answers `{ name, epoch, change }`: its requirements and its comment replaced — an
argument absent keeps the record's value, `null` requires nothing or removes the comment —, its
policies kept (`packageChanged`, or `noChange` when the record stays as it is, nothing published),
its `package.st` written.

It is refused for a requirement the registry does not hold or one that would make the package
require itself (the cycle named), under a project for a package of the kernel (`kernel`), `notFound`
for a package the registry does not hold.

The browser's **New package…** sends no `redefine`, so a name the registry holds stays refused
there. Since slice WS-K45 its **Edit package…** sends `redefine` with `base { requires, comment,
state }`, the record as `code.package` answered it:

- a record whose requirements or comment are no longer the base's is refused `stale { requires,
  comment, state }` with theirs, the record now;
- a state the manager's turn finds changed meanwhile is `stale` too (the expectation `{ 'package
  <name>'. state }`, as a class pane's);
- a package removed since is `stale { removed: true }`;
- the MCP endpoint names no `base`, its own base checked and expected before.

`code.package { name }` (since slice WS-K45) answers the record the registry holds — `{ name,
requires, comment, temporaries, classVariables, classes, kernel, kernelText?, state }`, `kernel`
whether it is a package of the kernel under a project with the refusal a redefinition would meet,
`state` its state as the manager's turn compares it —, `notFound` for a package the registry does
not hold; under a project `code.packages`' entries carry `kernel` too.

`code.removePackage { name }` answers `{ name, epoch }`: the record leaves the registry
(`packageRemoved`); refused while a class bound to its name is in the package or another package
requires it, `notFound` for a name the registry does not hold. A package change advances no
code-modification epoch: its `epoch` is the epoch it was published at.

**Under `--sources-dir`.** Under `manytalk serve --sources-dir <dir>` every class and package change
writes its files, the reply gaining `written` and the writer's `warnings`, as a method's save does:

- a class definition, a header change and a new version rewrite the class's file (a file that does
  not exist yet rendered whole, an existing one with its header re-rendered and every method's chunk
  made the image's);
- a package definition writes its `package.st`;
- a class removal and a package removal write nothing and warn, naming the file or the directory to
  delete by hand (`fileWrite` deletes nothing);
- and a class moved to another package warns that its old file stays.

#### The inspector's operations

*Records: since M7; slice WS-E8.3, ADR-021 D.3; §28.1, §28.2, §2.1, §2.5, §31.*

`eval.evaluate`'s `object`, the `inspect.*` operations and `diag.owner`:

```json
{ "id": 30, "op": "eval.evaluate",
  "args": { "source": "OrderedCollection new add: 3; add: 4; yourself" } }
{ "id": 30, "result": { "printString": "an OrderedCollection(3 4)",
                        "className": "OrderedCollection", "object": 2 } }

{ "id": 31, "op": "inspect.object", "args": { "ref": 2 } }
{ "id": 31, "result": { "ref": 2, "className": "OrderedCollection",
                        "printString": "an OrderedCollection(3 4)", "kind": "identity",
                        "identityHash": 3815311619, "hash": 365155125, "isValue": false,
                        "retired": false } }

{ "id": 32, "op": "inspect.fields", "args": { "ref": 2 } }
{ "id": 32, "result": [ { "name": "array", "className": "Array",
                          "printString": "#(nil nil 3 4 nil nil nil nil)", "readable": true,
                          "ref": 3 },
                        { "name": "firstIndex", "className": "SmallInteger", "printString": "3",
                          "readable": true },
                        { "name": "lastIndex", "className": "SmallInteger", "printString": "4",
                          "readable": true } ] }

{ "id": 33, "op": "inspect.id", "args": { "ref": 2 } }
{ "id": 33, "result": { "id": 173005893771395 } }

{ "id": 34, "op": "eval.evaluate", "args": { "source": "3/4" } }
{ "id": 34, "result": { "printString": "(3/4)", "className": "Fraction", "object": 4 } }

{ "id": 35, "op": "inspect.object", "args": { "ref": 4 } }
{ "id": 35, "result": { "ref": 4, "className": "Fraction", "printString": "(3/4)", "kind": "value",
                        "identityHash": 3462587142,
                        "hash": 3462587142, "isValue": true, "retired": false,
                        "descriptor": { "version": 1, "fields": ["numerator", "denominator"],
                                        "equalityKey": ["numerator", "denominator"],
                                        "domain": "numeric" } } }

{ "id": 36, "op": "inspect.id", "args": { "ref": 4 } }
{ "id": 36, "error": { "tag": "refused", "reason": "MessageNotUnderstood",
                       "properties": ["objectId"], "text": "a value has no numeric object ID: …" } }

{ "id": 37, "op": "diag.owner", "args": { "ref": 2 } }
{ "id": 37, "result": { "domain": "process", "pid": 7, "actor": null, "referenceFree": false } }

{ "id": 38, "op": "inspect.object", "args": { "ref": 9 } }
{ "id": 38, "error": { "tag": "notReadable", "reason": "OwnershipError", "className": "Array",
                       "text": "not readable from this session: OwnershipError: no authority to access the protected contents" } }

{ "id": 39, "op": "inspect.release", "args": { "ref": 2 } }
{ "id": 39, "result": true }

{ "id": 40, "op": "inspect.object", "args": { "ref": 2 } }
{ "id": 40, "error": { "tag": "notFound", "text": "no inspected object under ref 2: …" } }
```

`eval.evaluate` answers, beside `printString` and `className`, `object` — the handle of its value
among the session's inspected objects — for a value with state, every value but a SmallInteger, a
Character, `nil`, `true` and `false`. A failed evaluation keeps nothing, and an evaluation whose
value the session's task may not print fails as before (`evaluationFailed`) — such an object is
reached as a field.

`inspect.object { ref }` answers `{ ref, className, printString, kind, identityHash, hash, isValue,
retired }` and, for a value of a class with a descriptor, `descriptor { version, fields,
equalityKey, domain }`:

- `kind` `identity`, `value`, `class` or `protocol` (an object of ADR-011 C.5's protocol classes,
  `ToolSession class >> protocolClassNames`);
- `printString` at most 1000 characters (cut with `...`; an error while printing shown in angle
  brackets);
- `identityHash` the definitive identity hash (§2.2); `hash` the semantic hash, `null` when
  computing it signals an error;
- `retired` whether the object's class — for a class, the class itself — is not the one its name is
  bound to (`(Smalltalk at: name ifAbsent: [ nil ]) ~~ class`, ADR-021 C.5: a version a new one
  replaced, or a class declared at run time and never bound);
- `domain` a privileged domain's name (`numeric`, `text`, `symbol`, `bytes`, `character`) or the
  number of a nominal one.

The numeric object ID is never in it. `inspect.fields { ref }` answers `[{ name, className,
printString, readable, ref? }]` for the named instance variables in slot order
(`allInstanceVariableNames`, `instVarAt:`): `ref` a new handle for a field with state, `readable`
`false` with `printString` `null` for a field whose value the session's task may not read.

`inspect.id { ref }` answers `{ id }`, the numeric object ID (`IdentityObject >> objectId`, §2.1),
on request only — observing an ID reserves it (§2.5) —, and `refused { reason: MessageNotUnderstood,
properties: [objectId] }` for a value, which has no allocation identity. `inspect.release { ref }`
answers `true`.

`diag.owner { ref }` answers `{ domain, pid, actor, referenceFree }`, the record of
`RuntimeDiagnostics ownerOf:` read generically (an element a later runtime appends as `field5`):
`domain` `process`, `actor`, `shared`, `image`, `value`, `runtime`, `readOnly`, `escrow`,
`discarded` or `retired`, `pid` the owning process's, `actor` the owning actor's reference hash,
`referenceFree` the header's mark.

Errors:

- `notReadable { reason, className }` for an object the session's task may not read — `reason`
  `OwnershipError`, or `AccessSuspended` while a live grant suspends the access — from
  `inspect.object`, `inspect.fields` and `inspect.id` (the session reserves no ID for an object it
  may not read; `diag.owner` answers, reading no contents);
- `notFound` for a ref the session keeps nothing under — released, dropped as the least recently
  handed out of 64, never handed out, or another connection's;
- `badRequest` for a missing or mistyped ref.

#### Indexed elements a page at a time

*Records: since slice WS-E9.2; ADR-021 D.3, the paging the administrator cut from 0.1.*

```json
{ "id": 41, "op": "inspect.elements", "args": { "ref": 4, "from": 65, "limit": 64 } }
{ "id": 41, "result": { "ref": 4, "size": 150, "from": 65, "limit": 64,
                        "elements": [ { "index": 65, "name": "65", "className": "SmallInteger",
                                        "printString": "65",
                                        "readable": true }, … ] } }
```

`inspect.elements { ref, from?, limit? }` answers `{ ref, size, from, limit, elements }`:

- `size` the object's indexed size (`basicSize`; 0 for an object without indexed slots, and for a
  protocol object, whose slots are its protocol's, §28.2);
- `elements` the indices `from` (1 by default) to at most `from + limit - 1` (`limit` 1 to 256, 64
  by default; none past the end), each read through `basicAt:` under the session's authority and
  described as a field — `{ index, name, className, printString, readable, ref? }`, `name` the
  index's text, `ref` a new handle for an element with state, `readable` `false` with `printString`
  `null` for one the session may not read.

Errors as `inspect.fields`', and `badRequest` for a `from` that is not a positive Integer or a
`limit` out of range.

#### Error tags and frames

Error tags:

- `badRequest` (not a JSON object, `op` not a string, `args` not an object, a missing or mistyped
  argument — the `id` is echoed when there was one, `null` otherwise);
- `unknownOperation`;
- `evaluationFailed` (the exception's class name and text, and since WS-E8.4 its logical `stack`);
- `notFound` (an unknown package, class or selector in a `code.*` request, a ref the inspector keeps
  nothing under, a pid no connection has in `server.cancelConnection`);
- `unavailable` (`server.stop` and `server.cancelConnection` without a listener actor);
- `ownConnection` (`server.cancelConnection` of the asking session's own task; since WS-E8.4);
- `evaluationCancelled` (an evaluation cancelled from a Processes view; since WS-E9.0; with
  `stillRunning` since slice WS-LIM when it has not ended);
- `evaluatorBusy` (an operation that needs the evaluator while a cancelled evaluation still runs,
  with `stillRunning`; since slice WS-LIM);
- `evaluationWaiting` (an operation that needs the evaluator while an evaluation waits at its error) and
  `evaluationNotWaiting` (an `eval.choose` for no such evaluation, or too late), D243;
- the editing refusals `compileFailed`, `stale` and `refused` (above, for methods, classes and
  packages; a refused header change carries its `classification`; `refused` also for `inspect.id` of
  a value, and since WS-E9.2 for `lifecycle.closeActor`, with its `reason`);
- and the inspector's `notReadable`.

Compile errors are `evaluationFailed` too: `Compiler evaluate:` signals `CompilationError`, whose
description names position and problem.

Binary frames are ignored; pings are answered; a close frame is answered and ends the connection —
since slice WS-E9.0 a served session then detaches and waits for a reattach (below), and only a
session that ends withdraws its transcript subscription.

A `WebSocketFrame` is a value of four fields — `fin`, `opcode`, the unmasked `payload` and the
`maskingKey` or nil, all of them values, so a frame is reference-free and crosses boundaries as data
— built by one factory (`fin:opcode:payload:maskingKey:` over `basicNew` and `complete`) that
`readFrom:timeout:`, the convenience constructors and `maskedWith:` (a new frame, not a mutation) go
through (ADR-021 F.7, slice C8.0).

#### The System reporter's operations

*Records: slice WS-E10.2; one diagnostic operation and two of the session's controls of the
runtime.*

```text
{ "id": 31, "op": "diag.system", "args": {} }
{ "id": 31, "result": { "wordBytes": 8,
    "options": { "executor": "reference", "workers": 1, "pools": [ { "pool": "default",
                                                                     "workers": 1 } ],
                 "secondaryPool": null, "seed": 1, "levelZero": "disabled", "speculationWindow": 16,
                 "ledgerCapacities": { "children": 65536, "endpoints": 16384, "actors": 4096,
                                       "leases": 16384,
                                       "aggregates": 4096 },
                 "mailboxCapacity": 1024, "ceilingWords": 4294967296, "fixedWords": null,
                 "copyThreads": 8,
                 "breakEvenWords": 9216, "knee": 8, "countedUp": true, "placement": "compact",
                 "compaction": "auto",
                 "methodCache": { "sets": 2048, "fixed": false, "methods": 10230 } },
    "heap": { "liveWords": 1376256, "thresholdWords": 4194304, "carvedWords": 1903104,
              "touchedWords": 5242880,
              "sideTableWords": 0, "switched": false, "collections": 3, "lastMillis": 1.94,
              "maxMillis": 2.31,
              "totalMillis": 5.87, "elapsedMillis": 61234, "pauseShare": 0.0000959,
              "compactions": 0,
              "compactionLastMillis": 0.0, "compactionMaxMillis": 0.0, "switches": 0 },
    "collections": { … }, "compactions": { … }, "copyThreads": { …, "steps": [ … ] },
    "ledger": { … },
    "actors": { … }, "weakReferences": { … }, "levelZero": null,
    "localSpace": { "on": false },
    "triggers": { "threshold": 2, "requested": 1, "idle": 0, "save": 0, "backstop": 0,
                  "localSpaceFull": 0 },
    "pauses": { "below1Ms": 0, "from1To10Ms": 3, "from10To50Ms": 0, "from50To100Ms": 0,
                "from100Ms": 0, "hiccups": 0 },
    "idleTrigger": { "on": true, "collections": 0, … , "longestMicros": 0 },
    "transactions": { "commits": 0, "retries": 0, "conflicts": 0, "waits": 0, "aborts": 0,
                      "abortsByException": 0, "abortsByCancellation": 0, "abortsByExhaustion": 0 },
    "jit": { "setting": "off", "entries": 0, "compiled": 0, … , "full": false, "exits": null },
    "tunables": [ { "name": "copyThreads", "value": 8, "kind": "integer", "min": 1, "max": 4096,
                    "settable": true, "reason": null, "option": "--gc-threads" },
                  { "name": "compaction", "value": "auto", "kind": "choice", "choices": [ "auto", "always", "never" ],
                    "settable": true, "reason": null, "option": "--gc-compact" } ] } }

{ "id": 32, "op": "system.collectGarbage", "args": { "compacting": true } }
{ "id": 32, "result": { "compacting": true, "compacted": true, "collections": 4,
                        "pauseMillis": 3.02,
    "before": { "liveWords": 1376256, "carvedWords": 1903104, "touchedWords": 5242880,
                "thresholdWords": 4194304,
                "sideTableWords": 0 },
    "after": { "liveWords": 1371840, "carvedWords": 1371840, "touchedWords": 1376256,
               "thresholdWords": 4194304,
               "sideTableWords": 0 } } }

{ "id": 33, "op": "system.set", "args": { "name": "copyThreads", "value": 2 } }
{ "id": 33, "result": { "name": "copyThreads", "value": 2, "previous": 8 } }

{ "id": 34, "op": "system.set", "args": { "name": "compaction", "value": "never" } }
{ "id": 34, "error": { "tag": "refused", "reason": "InvalidArgument", "text": "…" } }
```

`diag.system` answers one reply with every section of the System view, built by the session's front
process from `RuntimeDiagnostics` — `workers`, `seed`, `levelZeroMode`, `speculationWindow`,
`ledgerCounts`, `actorCounts`, `heap`, `collections`, `compactions`, `copyThreads`,
`weakReferences`, `levelZero`, `localSpace`, since slice WS-E11 `idleTrigger`, `transactions`
and `jit`, and since slice WS-M2 `methodCache` — and `Actor defaultMailboxCapacity`.

`options` holds what the session runs with:

- `executor`, `workers` (the worker threads) and `pools` as `diag.workers` answers them;
- `secondaryPool` the secondary pool's workers (`null` without `--secondary-pool`);
- `seed` the scheduler's seed (under the parallel executor a label);
- `levelZero` the mode (`disabled`, `restricted`, `broad`), `speculationWindow`;
- `ledgerCapacities` (`--ledger-children`, `--ledger-endpoints`, `--ledger-actors`,
  `--ledger-leases`, `--ledger-aggregates`), `mailboxCapacity`;
- `ceilingWords` (`null` under `--heap-fixed`) and `fixedWords` (`null` without it);
- `copyThreads` and `breakEvenWords` in force (V₀ 0 once the copy threads were set at run time:
  every collection at the count), `knee` and `countedUp` as the start chose them, `placement` and
  `compaction` in force;
- since slice WS-M2 `methodCache` (`RuntimeDiagnostics methodCache`; ADR-039 I): the `sets` in
  force of the method cache of the worker that answers, whether `--method-cache-sets` `fixed` them,
  and the image's `methods`, from which their number follows otherwise.

`heap` holds the heap now:

- `liveWords` (the last collection's), `thresholdWords` (the logical threshold);
- `carvedWords` (the active semispace's bump pointer), `touchedWords` (both semispaces, as the
  heap's marks hold them), `sideTableWords`;
- `switched` (`auto`'s switch, ADR-034 B.2);
- `collections` with `lastMillis`, `maxMillis` and `totalMillis`, `elapsedMillis` (the session's
  wall time) and `pauseShare` (the total over the wall time, `null` before any time passed);
- `compactions`, `compactionLastMillis`, `compactionMaxMillis` and `switches`;
- and since slice WS-LS2 `lowSpace` (`normal`, `low` or `critical`), `lowSpaceEpisodes`,
  `lowSpaceCriticals` and `lowestRoomWords` (`RuntimeDiagnostics lowSpace`; ADR-032 E.11).

`collections`, `compactions`, `copyThreads` (its `steps` as `{ threads, words, nanos }` records),
`ledger` (the seventeen counts of `ledgerCounts` under their names), `actors` (`{ existing, reclaimed,
capacity }`), `weakReferences` and `levelZero` (`null` without a Level 0 form) are those readers'
records under their names, read generically like `diag.collections` (an element a later runtime
appends as `field<n>`).

Since slice WS-E11 (the System view's pressure counters):

- `triggers` holds the collections by what asked for them, `{ threshold, requested, idle, save,
  backstop, localSpaceFull }`, and `pauses` those by their pause, `{ below1Ms, from1To10Ms,
  from10To50Ms, from50To100Ms, from100Ms, hiccups }` (`hiccups` the last two summed), both from the
  `collections` record of the same reply, whose elements 6 to 16 they are (`byThreshold` to
  `pausesFrom100Ms`, which `diag.collections` names too); each part sums to `collections`' `count`;
- `idleTrigger` is `RuntimeDiagnostics idleTrigger` under its thirteen names (`on` to
  `longestMicros`);
- `transactions` is `RuntimeDiagnostics transactions` — `{ commits, retries, conflicts, waits,
  aborts, abortsByException, abortsByCancellation, abortsByExhaustion }`;
- `jit` is `RuntimeDiagnostics jit` — `{ setting, entries, compiled, compiledBytes, usedBytes,
  budgetBytes, limitBytes, flushes, grows, full, exits }`, `exits` an array of `{ cause, count }`
  while `MANYTALK_JIT_STATS` merges the workers' counts and `null` otherwise.

`tunables` lists the parameters `system.set` takes, each `{ name, value, kind, min, max, choices,
settable, reason, option }`:

- `copyThreads` (`integer`, 1 to the processors the process may use less one, `RuntimeDiagnostics
  heap`'s `copyThreadsMaximum`, `--gc-threads`; `settable` false with its `reason` under the
  reference executor with a Level 0 form);
- and `compaction` (`choice` of `auto`, `always`, `never`, `--gc-compact`).

Counts, words and times only (§31): never an address, a worker's identity or another process's
contents.

`system.collectGarbage { compacting }` runs one collection led by the session's front process —
`RuntimeDiagnostics collectGarbage`, or with `compacting` true `collectGarbageCompacting` (ADR-034
B.4: a compaction in place that gives memory back; under `--gc-compact never` it copies).

It answers `{ compacting, compacted, collections, pauseMillis, before, after }`: whether a
compaction ran, the collection count, the pause it took and the heap around it, `before` and `after`
each `{ liveWords, carvedWords, touchedWords, thresholdWords, sideTableWords }`; `badRequest` for a
`compacting` that is not a Boolean.

`system.set { name, value }` changes a tunable parameter while the session runs — `copyThreads` to
an Integer from 1 to 4 096 (`RuntimeDiagnostics copyThreads:`), `compaction` to `auto`, `always` or
`never` (`RuntimeDiagnostics compactionSetting:`) — and answers `{ name, value, previous }`, the
value in force after the call and before it; the new value applies from the next collection, never
inside one ([cli.md](cli.md)).

Refusals, before any effect:

- `badRequest` for an unknown name or a value of the wrong kind or out of range;
- `refused { reason, text }` where the runtime refuses it — the copy threads above the processors
  less one but the start's count, or where a seed must repeat (the reference executor with a Level 0
  form); `never` while the heap is switched, under a ceiling below twice the live words, with the
  threshold past half the ceiling or with pages a compaction touched —, the text naming why.

After either change `auto`'s switch is decided again by one rule (ADR-034's notes of slice
WS-E10.2). Both are controls of the session over the runtime, diagnostics as `collectGarbage` is
(§31): no lifecycle API, nothing of another process read.

#### Tests in the running image

*Records: ADR-035 E.3; slice WS-MC2.*

`test.run { package?, class?, selector?, kernel?, timeoutMillis? }` runs SUnit tests in the live
image, in a turn of the session's evaluator actor — so that **Cancel…** in a Processes view and
`server.cancelEvaluation` cancel it as an evaluation —, each with `TestRunner isolated`, the fork of
a `TaskScope` of its own, under a time limit (`timeoutMillis`, 10 000 by default, `manytalk test`'s
under `--parallel`).

Between tests it keeps `manytalk test`'s hygiene: Level 0's predictor started afresh before each
test, and after it a schedule script the test installed uninstalled (never one installed before it
or by another process), the fault-injection scope cleared, the change journal's recorder the test
found put back and the `Transcript` service drained, also when the run is cancelled. The page has no
Tests view yet; the MCP tool `run_tests` is its client.

```text
{ "id": 30, "op": "test.run", "args": { "class": "ShapeTest" } }
{ "id": 30, "result": { "passed": 2, "failed": 1, "errors": 0, "skipped": 0, "selected": 3,
                        "listed": 3, "unlisted": 0, "limitMillis": 10000, "millis": 41,
                        "tests": [ { "name": "Shapes-Tests.ShapeTest>>testArea",
                                     "outcome": "failed", "message": "Expected 12 but was 13",
                                     "stack": [ "ShapeTest >> testArea" ], "millis": 3 }, … ] } }
```

The selection: by default the test classes of the application's packages (under `serve --project`;
none without a project, answered with a `note`); `package` or `class` names others, a kernel
package's or class's too; `selector` narrows the selected classes to that test method; and `kernel`
true adds every test class of the kernel's packages to the default.

Each test is named `Package.Class>>selector` as `manytalk test` names it; `outcome` is `passed`,
`failed`, `error` or `skipped`, `message` the failure's (cut at 1 000 characters), `stack` the
frames the failure was signalled from — the test's own first, the assertion machinery left out — as
text, `null` for a pass or a skip. An assertion that failed in a child of the test — a fork, a
callback, a future, a transaction — is a `failed` test too, and the message names the child, `in
child 2: Expected 3 but was 4`; the test is an `error` when something else failed beside it (the
administrator's decision D245). A test past its limit is an `error` naming the limit while the
run goes on. A test that has not ended 2 s after that is left: its `error` names the process that
still runs, and the result's `stillRunning: [{ test, pid, process }]`, there only then, lists it,
since a later test may fail because of what it still does. At most 1 000 tests are listed, every one
that did not pass first; the counts cover every test.

In an image served by `manytalk serve` or `manytalk mcp` (`TestCase beServed`), `TestCase >>
runSchedule:during:` skips: a schedule script would steer every process of the image, its listener
and every session among them, so such a test is `skipped` with the reason "schedule scripts steer
every process of a served image: run this test with manytalk test --project".

A run is not the conformance runner: kernel tests need `manytalk test`'s fresh process, and their
failures in a live image are expected. It uses the session's image with its changes, under its executor,
with no seeds, and what a test leaves behind stays in the image.

Refusals, before any test runs: `badRequest` for a mistyped argument, `notFound` for a class that is
no test class, a package the image lacks, a selector no selected test has. The run passes the change
journal's one seam as a `#testRun` entry with its selection and counts (ADR-035 J.9).

#### Where the protocol lives

`ToolSession` (`corpus/Web-Tools/ToolSession.class.st`) is the dispatcher — since slice WS-E9.0 a
served session's front process, which forwards the operations that read the session's objects to its
evaluator actor, a `ToolEvaluator`.

`ToolSessionTest` exercises every operation over a `RecordingConnection` without a network (the
transcript fan-out driven step by step, the test playing the server; a session the tests build over
a connection of their own evaluates in its own process, as before), and
`crates/manytalk/tests/serve.rs` exercises the same protocol over real sockets against the built
binary, two tabs at once.

### The server

`HttpServer` with `HttpRequestHandler` (`corpus/Web-Server`) speaks HTTP/1.1 and RFC 6455:

| Request | Answer |
|---|---|
| `GET /?token=…`, `GET /index.html?token=…` | `200`, the page |
| `GET /`, `GET /index.html` without the right token | `403` |
| `GET /web/app.js`, `/web/mt-transcript.js`, `/web/mt-workspace.js`, `/web/mt-browser.js`, `/web/mt-processes.js`, `/web/mt-regions.js`, `/web/mt-inspector.js`, `/web/mt-changes.js`, `/web/mt-approvals.js`, `/web/mt-system.js`, `/web/style.css` | `200`, the asset with its media type |
| `GET /ws?token=…` with the RFC 6455 headers | `101 Switching Protocols`, then frames, the first `session.attached` |
| `GET /ws?token=…&session=<id>` with the RFC 6455 headers | `101`, the socket handed to the live session the id names (a reload, a takeover), else a new session (since WS-E9.0) |
| `GET /ws` without the right token | `403` (checked first) |
| `GET /ws?token=…` without the upgrade headers | `400` |
| any request whose `Host` is not `127.0.0.1:<port>` or `localhost:<port>` | `403`, once the head is read, before the token and any body (since WS-MC3) |
| `POST /mcp` with the MCP token and a body above 1 MiB | `413` with JSON-RPC's parse error (-32700); the body is not read |
| `POST /mcp` with the MCP token and a request whose `id` is no string and no integer of at most 64 bits | JSON-RPC's error -32600 under `id` null |
| `POST /mcp` with the MCP token and a malformed `Content-Length` | `400` with JSON-RPC's parse error (since WS-MC3b) |
| a `GET` to any route but `/mcp` that declares a body (`Content-Length` other than 0, `Transfer-Encoding`) | `400`, before a byte of the body is read (since WS-MC3b) |
| `GET /ws` with an `Origin` other than the server's | `403`, before the token (since WS-MC3) |
| `POST /mcp` under `serve --mcp`, with `Authorization: Bearer <the MCP token>` | the MCP endpoint's reply: `200` with a JSON object or an event stream, `202` for a notification, `400`, `404` (since WS-MC3; below) |
| `DELETE /mcp` with the MCP token and a legacy `Mcp-Session-Id` | `200`, the session ended; `404` for one the endpoint does not hold |
| `POST /mcp` without the MCP token (the page's token among the wrong ones) | `401` with `WWW-Authenticate: Bearer` |
| `POST /mcp` with an `Origin` other than the server's | `403`, before the token |
| `GET /mcp` with the MCP token | `405` with `Allow: POST, DELETE` |
| `GET /favicon.ico` | `204`, no icon yet (keeps the browser console quiet) |
| any other path | `404` |
| any other method | `405` with `Allow: GET` (`/mcp` without `--mcp` among them), before any body is read (since WS-MC3b) |
| a malformed head | `400` |
| a head above 16 KiB | the connection closed unanswered |

Every ordinary response carries the tool-page security headers and closes the connection:

```
Content-Security-Policy: default-src 'self'; connect-src 'self' ws://127.0.0.1:* ws://localhost:*; base-uri 'none'; object-src 'none'; frame-ancestors 'none'
Cache-Control: no-store
X-Content-Type-Options: nosniff
Referrer-Policy: no-referrer
Connection: close
```

The page repeats the policy in a `<meta http-equiv>` element (without `frame-ancestors`, which only
works as a header). `default-src 'self'` forbids inline scripts and styles, which is why the custom
elements build light DOM styled by `style.css` instead of shadow DOM with inline style sheets; the
explicit `connect-src` exists because some browsers do not count `ws:` under `'self'`. No external
resource, no build step, no Node toolchain.

### Process model: a listener actor, a durable session of two processes per tab

*Records: ADR-017 J; D42.*

#### The listener actor

The server is an **actor** whose behaviour is the `HttpServer` (the M2 acceptor process became it in
M3). `manytalk serve` evaluates `WebTools spawnListenerOn:assetsDir:sourcesDir:` in a process of its
own: it binds the port there — a port that cannot be bound fails the command at once —, spawns the
`SourcesWriter` actor when `--sources-dir` was given (since WS-E8.4), and hands the bound listener
to a new actor named `web server` (`HttpServer >> spawnListener`).

The actor is built in its init turn from an `HttpListenerSpec`, values only: the listener's handle,
the port, the token text, the assets directory, the sources writer's reference or `nil`, the session
class.

Every later turn is one **serving slice**, `serveNext`: accept a connection if one arrives within
250 ms (`netAccept` parks the turn, ADR-011 B.3) and spawn one `Task` for it, forget finished tasks,
and end the turn by sending `serveNext` to the actor itself — a later-message continuation
(§15.9.4), so a message accepted meanwhile, such as `#stop`, is served between two slices.

Each turn is a fresh process named after the actor (§13.2), which is the `web server` row of the
processes tool. A slice that fails is reported on the Transcript and serving goes on.

#### The connection task

The task (`ConnectionTask`) stays a `Task`: it is built inside the child from the values that
crossed its boundary — the socket handle (a SmallInteger), the token text, the assets directory, the
`SharedReference` of the connection's control cell, the session class (`ToolSession`), the listener
actor's reference (an `ActorReference`, a protocol object) and the sources writer's reference or
`nil`, which it hands to its session.

It serves the connection to completion: it waits for the request head by polling the socket with
short reads (each a park of the task), lets an `HttpRequestHandler` answer the request or complete
the WebSocket upgrade, and runs the `ToolSession` until the connection ends, closing the socket
whatever happens.

Since slice WS-MV3b (its review's M1) the host binds every socket handle to the process that opened
or accepted it — the listener actor's turns as the actor — and refuses every other process's use of
it, so that no evaluation reaches the server's sockets:

- the listener hands each accepted socket to its task with a key (`NetSocket class >> handOver:`),
  which the task claims first (`claim:key:`);
- the spawning process hands the bound listener to the actor the same way;
- and a connection task that attaches its socket to a live durable session hands it over in the
  `#attach` request (`SessionRequest attach:key:`), the session claiming it
  ([PRIMITIVES.md](../../corpus/Web-Server/PRIMITIVES.md)).

The task's process is named `connection <handle>`. Nothing of the server crosses: not the server
object, not a block, not a socket object (`BoundaryViolation` otherwise) — the pattern of ADR-011
D.1/C.5 that the spec requires of every child, and of every turn (§14.3: a task created in a turn
receives no actor-exclusive authority).

`ToolSession run` is the task's loop: push the transcript text queued for the session, handle one
message if one is waiting within the poll slice (`hasInput:`, a short read that parks the task),
repeat. Until slice WS-E9.0 an evaluation ran inside the task, so one that did not return held up
its own tab — every tool of it — only; the other tabs, the listener and new connections kept going
(the exit criterion of ADR-011 I, checked by `tools/browser_check.py --two-tabs` and
`crates/manytalk/tests/serve.rs`).

#### Durable sessions: two processes per session

*Records: since slice WS-E9.0, the administrator's decision D42; ADR-008 as amended.*

A connection task that completed a WebSocket upgrade no longer just runs a session: it asks the
listener actor to attach it (`HttpServer >> attach:handle:queue:token:`, a request served between
two slices) with the id the page presented — the upgrade's `session` query parameter,
`HttpRequestHandler >> presentedSession`, or none —, its socket handle, the reference of a fresh
request queue and a fresh `SessionToken`. The listener compares the id with every live session's,
each in constant time (`ServerConnection >> presents:`):

- a live session presents it: the listener hands that session the socket — a `SessionRequest`
  `#attach` with the handle on the session's queue — and answers `#attached`; the asking task leaves
  the socket open and ends;
- no id, an unknown one, a retired one: the asking task's record becomes a new session under the
  next number with the fresh id (`ServerConnection >> beSession:number:queue:`), the number is the
  answer, and the task becomes the session's **front process**: it names itself `session <n>`,
  records its pid, and runs the `ToolSession` (`serveAs:token:queue:control:`, then `run`), which
  spawns the session's **evaluator actor**, `session <n> evaluations`, a `ToolEvaluator`.

The split's line is `ToolSession class >> evaluatorOperations`: `eval.evaluate`, `test.run`, `inspect.object`,
`inspect.fields`, `inspect.id`, `inspect.release`, `inspect.elements`, `diag.owner` and
`lifecycle.regions` — the evaluation and every operation that reads what it answered — are forwarded
to the evaluator, the request's text as it arrived, one actor request each.

The evaluator handles each in a turn of its own, in their order (its mailbox), and answers the
reply's JSON text, a String, which crosses back as a value: nothing of the session's objects
crosses.

Every other operation — the browser's `code.*`, the processes and regions views' `diag.*` and
`lifecycle.self`, the transcript, `session.ping`, `server.*` — is answered by the front process at
once, an evaluation running or not. So a request for the evaluator waits for the evaluation before
it, while everything else answers.

A turn's allocations are the evaluator actor's (ADR-017 A.3): what an evaluation answered stays
inspectable after its turn, the regions it creates are the actor's — `lifecycle.regions` describes
them as their owner, `SharedRegion create` makes the actor their manager —, and a later evaluation
reaches them as before, while a cancelled turn ends alone (ADR-017 D.2).

The front process's loop (`serveSlice`): push the transcript text and code changes queued for the
session, deliver the evaluator's answers that are ready in the order of the requests, take what the
listener handed over — a newer connection, a cancel —, and handle one message when one is waiting
within the poll slice.

When its connection ends — the tab reloads or closes, the network drops — the session **detaches**:
it keeps its subscriptions (the transcript's queue fills meanwhile, up to its capacity, and is
pushed on the next connection), and waits for a reattach for the **grace period**, `ToolSession
class >> detachedGraceMillis` (60 000 ms, a minute: a reload takes well under a second), and for as
long as an evaluation of it runs, then for the grace period again.

An evaluation that ends while no connection that asked for it is attached is kept and pushed as
`eval.completed` on the next connection.

A reattach — the listener's `#attach` while detached — adopts the new socket and pushes
`session.attached` (resumed) and then `eval.completed` when one waits.

A **takeover** — an `#attach` while attached: a second tab presenting the id, as Chrome's Duplicate
tab does, copying `sessionStorage` — pushes `session.takenOver` on the older socket, closes it and
adopts the newer one; the older page shows that its session continues in another tab and does not
reconnect by itself, its notice offering **Take it back** (connect again presenting the id: a
takeover the other way) and **New session**.

Once the grace period has passed with no connection and no evaluation, the session **retires**: it
asks the listener to forget its id (`HttpServer >> retireSession:`), so that a page presenting it
later starts a new session, closes what was handed over meanwhile — its page reconnects to a new
session —, closes its evaluator actor and ends.

`server.stop` and `server.cancelConnection` cancel a session's front process as before — the latter
forgets the session's id first —; its `ensure:` closes the evaluator actor, whose running evaluation
is cancelled with it (ADR-017 E.2), and its socket.

#### Cancelling an evaluation

This is `server.cancelEvaluation`. An evaluator's turn records its pid in the third cell of the
session's control cell while an evaluation runs. The front process holds the request it made, a
`Task` owner-bound to it (ADR-011 C.5), and cancels its own evaluation through it.

Another session's it asks of the listener actor (`HttpServer >> cancelEvaluation:`), which finds the
session by that cell and hands it a `SessionRequest` `#cancelEvaluation` on its queue, so that every
evaluation is cancelled by the session that started it, the authority staying where slice WS-E8.4
put it — the listener holds the connection tasks' capabilities, a session holds its requests', and
no session holds another's.

The turn unwinds at its next send, backward jump or park; the evaluator actor, its other objects and
the session go on, and the evaluation's reply is `evaluationCancelled`.

Under `manytalk mcp --web-port` (slice WS-MC1b) the MCP endpoint announces its workspaces to the
listener — each one's session number and control cell — and gives it a queue for their cancels. A
pid no connection runs but an announced workspace's control cell holds goes on that queue, and the
endpoint, the one that puts requests on the workspace's queue, hands the cancel to the workspace's
session, which cancels its own evaluation: the agent's call is answered with the tool error
`evaluationCancelled`.

#### Transcript fan-out

*Records: ADR-014 §5, ADR-017 J.*

`Transcript show:` from any process is a one-way message to the `Transcript` service actor; its turn
writes the text to the host device (which `serve` discards) and offers it to every subscriber.

`transcript.subscribe` creates the session's `SharedQueue` (256 pieces) and subscribes its reference
with the service — the service's turns are the queue's one producer, the session its one consumer —,
and `transcript.unsubscribe` and the end of the session withdraw it (a one-way message, safe while
the task unwinds). The latency is one poll slice (20 ms).

The service never waits for a subscriber: a session that does not drain its queue, because it is
evaluating, misses the pieces beyond the queue's capacity; output written while a session is not
subscribed never reaches it. M2's device round trip — the acceptor taking the text with
`transcriptTake` and feeding per-connection queues — is retired with its primitive (ADR-008).

#### The connection table

The connection table belongs to the listener actor (its behaviour's state) and only its turns read
and write it.

A `Task` is owner-bound to the process that created it (ADR-011 C.5), and each turn is a fresh
process, so the table keeps for each connection what any later turn may use: the task's observation
(a `Future`) and a `CancellationCapability` (`ServerConnection`), besides the handle and the control
cell the task writes — its state (`#request`, then `#session`) and, since slice WS-E8.4, its own pid
as the diagnostics name it, recorded when its session starts (`ConnectionTask class >>
activeProcessPid`).

`pruneFinished` forgets records whose task has ended (`Future >> isPending`, a Level 0 observation)
and reports a *failed* task — a bug, since network failures end a task normally — on the Transcript.

`#stop` runs `stop`: `shutDown` cancels every task through its capability (delivered at its park,
ADR-011 B.4; the task's `ensure:` closes the socket, a session's with a close frame since slice
WS-E9.0) and closes the listener; the `serveNext` queued behind it then closes the actor (`Actor
currentControl close`), so nothing queued is discarded and the actor reports nothing.

`#cancelConnection:` (since WS-E8.4; the `server.cancelConnection` operation) cancels one task the
same way, the one whose record holds the pid, and answers `#cancelled` or `#notFound`; the table is
the only place the capabilities live, so a session asks the listener and never holds another
connection's capability itself.

The CLI only drives the executor in slices and watches its standard input and the listener actor's
state in between (`crates/manytalk/src/serve.rs`), handing the queued reports of unhandled errors to
the `Transcript` service between two slices (since WS-E8.4): no connection, session or transcript
state lives in Rust, and Rust serves no bytes beyond the socket primitives and the transcript
device.

#### What follows from this

- Several tabs evaluate concurrently; a reload reattaches to its session (since slice WS-E9.0); an
  evaluation that never returns costs its own workspace and inspector only — cancel it from the
  Processes view, or let the session end with its tab: closed, it retires after the grace period,
  but not while its evaluation runs, so cancel that evaluation or the session's row.
- Every wait of the server is a short-timeout service operation (an accept of 250 ms per slice, a
  read poll of 20 ms per connection task), and an operation holds a thread of the blocking-service
  pool for its wait, so with 4 pool threads more than three idle connections queue behind each other
  for a slice; the latency grows by about 20 ms per three tabs. A peer that stalls inside a request
  or a frame is bounded by the ten-second head and frame timeouts of its own task. A stop waits for
  the slice in progress: at most 250 ms.
- A served request leaves no process behind: its connection task is a child, and the scheduler
  forgets a settled child (ADR-011 A.2); a slice leaves none either, since a turn's process is a
  child of its actor's message. The listener actor's record lives for the session (ADR-017 open
  question 4), one record, however many slices and connections it served. A tab's session leaves its
  front process and its evaluator actor until it retires or is cancelled; the evaluator's record is
  reclaimed once it is closed and nothing refers to it (ADR-017, M4 slice 0).
- `SystemClock sleepMillis:` lasts its duration, in an evaluation or in a child it forks: `serve`
  sleeps on the monotonic clock, with `--reference` too (ADR-011 notes "WS-K3"). Before WS-K3 it
  measured sleeps on the virtual clock of `manytalk test`, which advances only while no service
  operation is pending — and a served image nearly always has one, the listener's accept or a
  connection's read poll —, so a sleep lasted until the server stopped. After a clean stop, a task
  an evaluation left sleeping is abandoned when the grace period (5 s) ends.

### MCP workspaces: sessions with the role `mcp`

*Records: ADR-035 C.4; slice WS-MC1a.*

The image's MCP endpoint (`corpus/Mcp-Server`; carried over standard input and output by `manytalk
mcp`, slice WS-MC1b, and over HTTP at `/mcp` by `manytalk serve --mcp`, slice WS-MC3) opens each of
an agent's workspaces as a durable session of the two processes above, over an in-image channel
instead of a WebSocket.

Its front process is named `session <n> mcp <name>` — the Processes view shows the row as `session
<n> [mcp] <name>`, and an evaluation of it as that session's —, its evaluator `session <n>
evaluations`, as a tab's; its number is the listener's next (`HttpServer >> reserveSessionNumber`)
when tabs share the image, so a tab and a workspace never share one. `session.attached` carries
`role`, `tab` or `mcp`.

A workspace is the endpoint's, not a connection of the listener: its row has no Cancel… of
`server.cancelConnection`.

`eval.evaluate` takes two optional arguments the endpoint uses, which a tab may use too:

- `arguments`, an Array of handles of the session's inspected objects, which become the arguments of
  the block the source answers (`[:shape | shape area]`; `notFound` for a handle the table does not
  hold, `evaluationFailed` when the source answers no block taking that many);
- and `printLimit`, which cuts `printString` at that many characters with a mark saying how many
  were cut and adds `printStringSize`.

Since 0.11 an Integer of more than 100,000 digits is told by their number and not by the digits, "an Integer
of about 1,204,120 digits", in `eval.evaluate`'s `printString` and in the inspector's (`ToolSession >>
shownTextOf:`). Printing it could take hours without a step in which a cancellation is heard. A collection
or another object that prints such an Integer within its own text prints its digits.

Every evaluation, every test run (`test.run`, in the evaluator's turn as an evaluation; slice
WS-MC2), and every code change with the files the sources writer wrote for it, passes the change
journal's one seam (`ChangeJournal record:`, a no-op until WS-RJ1; ADR-035 J.9).

A workspace's evaluator writes a test run's progress — the tests done, the tests selected, the
running test's name — into its control cell, from which the endpoint reports `run_tests`' progress.
The count of tests done is written last — at a test's end after the name of the test that runs next
— and read first, so that a notification never names a test that already ended (slice WS-K31).

Claude Code's side — the plugin that starts the endpoint for a project, a project's `.mcp.json` that
attaches to `/mcp`, and the browser beside the agent on one image — is [Developing applications with
Claude Code](claude-code.md).

### The MCP endpoint at `/mcp`

*Records: ADR-035 C.5, D.3; slice WS-MC3.*

Under `manytalk serve --mcp` the listener routes `/mcp` beside the page and `/ws`. The handler
checks `Host`, then `Origin` (an MCP client sends none; another site's is `403`), then the MCP token
as `Authorization: Bearer` (`401` with `WWW-Authenticate: Bearer`), and hands a `POST` or a `DELETE`
to `McpHttpExchange`, which runs the exchange in the connection task, as every request is one
(`Connection: close`).

It reads the body — one JSON-RPC request or notification, 1 MiB at most —, checks a modern request's
`MCP-Protocol-Version`, `Mcp-Method` and `Mcp-Name` against it (`400` with `HeaderMismatch`, -32020)
or a legacy one's `Mcp-Session-Id` (`400` without, `404` for one not held), and puts it on the
endpoint's inbox (`McpHttpItem`, a value: the text, an exchange id of 16 hex digits of entropy, the
session, the reference of a reply queue of the task's own).

The inbox is a queue of many producers — the connection tasks and the listener, whose `stop` puts
the end of serving — and one consumer, the endpoint's carrier `McpHttp`, which runs in the process
`serve` re-armed after its setup doit (`McpHttp serveOn:…`).

`McpHttp` hands the message to the endpoint and puts what it sends for the exchange on the reply
queue:

- `#event` (a notification of the request: its progress);
- `#response` (the end);
- `#session` (a legacy session's id, before its `initialize`'s response, for the `Mcp-Session-Id`
  header);
- `#accepted`, `#unknownSession`, `#deleted`;
- `#ended` (a call its client cancelled: 202, no body);
- `#stopped` (the end of serving: 503);
- or `#failed` (the endpoint failed on the message: 500).

The task waits for those while it polls its socket every 20 ms (`NetSocket >> hasClosedWithin:`):
the response is a JSON object, unless a notification came first and the client's `Accept` takes
`text/event-stream` — then an event stream of `event: message` and one `data:` line each, the
response last, `X-Accel-Buffering: no`.

A modern client's closing of the stream is its request's cancellation (`#cancel`; the endpoint's
`cancelExchange:`); a legacy client's leaving is none (`#gone`). The carrier never waits on a task:
a reply queue that is full, or whose task is gone, drops what comes.

Each workspace an agent opens is a session row with the role `mcp` ([MCP
workspaces](#mcp-workspaces-sessions-with-the-role-mcp)), so a tab sees the agents' evaluations and
cancels one with **Cancel…**; **Stop server…** closes every workspace with the server.

### Developing the page: `--assets-dir`

The page, scripts and style sheet live in `web/` and are embedded into the image as the class-side
methods of `WebAssets` (`corpus/Web-Assets/WebAssets.class.st`, generated by `python3 web/embed.py`;
`--check` verifies that the generated file is current, `web/EMBED.md` explains the format).
Rebuilding the image after every edit is slow for UI work, so

```sh
target/release/manytalk serve --assets-dir web/
```


serves the files of that directory instead: `HttpRequestHandler>>assetAt:` maps the request path to
the file name through `WebAssets fileNameFor:` (only the paths of the asset table are ever read, so
a request cannot name a file) and reads it with `SystemFile read:` on every request — edit, reload,
done.

`SystemFile read:` is the `fileRead` primitive of `mt-net`, the image's way to the page's files;
the CLI host grants it the canonical `--assets-dir` directory, beside the directory of `--sources-dir` or the project's,
and refuses every other path and every read without a grant (`crates/manytalk/src/host.rs`).

When the page is finished, run `python3 web/embed.py`, rebuild the image and commit the regenerated
`WebAssets.class.st` together with `web/`.

### Writing the sources: `--sources-dir`

*Records: M7, slice WS-E8.4; ADR-021 D.6, D.8.*

Edits made in the browser live in the running image and vanish with it (no run-time save, ADR-021's
A7) — unless the server is given the working copy the image was built from:

```sh
target/release/manytalk build corpus -o build/kernel.mtimage
target/release/manytalk serve --image build/kernel.mtimage --sources-dir corpus/
# … define packages and classes, save headers and methods, make new versions in the browser:
#   git diff corpus/ shows each change …
target/release/manytalk build corpus -o build/kernel.mtimage
target/release/manytalk verify corpus build/kernel.mtimage
```


After every successful `code.save` and `code.removeMethod` the image rewrites the Tonel files of the
class in that directory, and since slice WS-E8.2 after every class and package change too —
`code.defineClass` (a new class, a header change in place, a new version), `code.definePackage` —,
so the sources stay the truth while the browser edits (D2): `git diff` shows the change, and
`manytalk build` and `manytalk verify` from the directory see it.

A removal (`code.removeClass`, `code.removePackage`) writes nothing: its reply's warning names the
file or the directory to delete by hand.

#### The grant

`serve` canonicalises the directory once — a directory that does not exist is an error before the
server starts — and grants it to the host as it grants `--assets-dir` (`HostSettings::sources_root`,
`crates/manytalk/src/host.rs`).

The image writes through `SystemFile write:contents:`, the `fileWrite` primitive of `mt-net`
(`corpus/Web-Server/PRIMITIVES.md`): a whole-file write of at most 16 MiB, an external effect
(§30.1) refused inside a transaction before effect (`TransactionEffectError`), written to a
temporary file beside the target and renamed over it, so a reader never sees half a file.

The host admits exactly the Tonel files of a package directory one level under the granted directory
— `<Package>/<Class>.class.st`, `<Package>/<Class>.extension.st` and `<Package>/package.st`, a
package name of ASCII letters, digits, `-` and `_`, a class name an ASCII letter followed by
letters, digits and `_` (`mt_net::sources`) —, the path canonicalised and confined: no `.` or `..`,
no deeper directory, no other file name, no symbolic link leading out of the directory, a missing
package directory (a package the image defined) created one level deep.

Every other path is refused, and so is every write without `--sources-dir`. `fileRead` may read the
same files back, which the writer needs to edit them in place.

#### The writer

`SourcesWriter` (`corpus/Web-Tools`), an actor named `sources writer`, is spawned over the directory
when the server starts; every connection task hands its reference to its session, which asks it, and
waits for its answer:

- after a successful save or removal — `syncMethod:side:className:categories:`;
- and since slice WS-E8.2 after a class definition, a header change or a new version
  (`syncClass:categories:`: the class's files made the image's, its header re-rendered), a package
  definition (`syncPackage:`: its `package.st` from `PackageManager`'s record) and the removals
  (`classRemoved:package:`, `packageRemoved:`: a warning each).

Its turns are the one writer of the files, so two tabs' saves of one class never write over each
other, and each turn renders what the image holds at that moment.

It writes only the packages `PackageManager` knows, loaded or defined (ADR-021 C.6): the class's own
file, and the `<Class>.extension.st` of a package whose extension category (`*Other-Package`) a
method of the class is filed under — a method moved between the class file and an extension file
leaves the one and joins the other.

#### In place

A file is edited, not regenerated: the writer cuts it into its header and its methods' chunks as
`manytalk build`'s Tonel reader does and replaces, adds or removes the chunk of the method that
changed, keeping every other byte — the comment, the header with its `#type`, `#exportDescriber` and
class-side forms, the file's formatting, the other methods in their order —, so a save shows in a
diff as that method alone, a new method after the last one.

The chunk is rendered by `code.export`'s rendering; a file that does not exist yet (a class or a
package the image defined) is rendered whole, without the generated `initializeDeclaredBindings`.

#### Failures

A file that cannot be written — the host refused it, the disk is full, the class belongs to no
package the image knows — is a sentence in the reply's `warnings`, and **the image keeps its
change**: the save succeeded, the file and the image now differ, and saving again or exporting the
class closes the gap (the protocol's shapes above). The browser lists the warnings under its editor
and names the written files on its status line.

#### Known limits of the writer

Only the browser's operations are written: a method compiled and installed by evaluating code in the
workspace changes the image alone.

`fileWrite` replaces files and deletes none, so removing a class or a package answers a warning
naming the file or the directory to delete by hand, and a class moved to another package (its
header's `#package`) is written into the new package's directory while its old file stays, with a
warning: delete it before the next `manytalk build`, which would find the class twice.

A file edited on disk while the image runs is never overwritten since slice WS-MV5 ([files changed
on disk](#files-changed-on-disk-and-a-second-process)). A package defined in the browser is written
with the requirements its definition names, each a package `manytalk build` then finds in the
directory (the registry accepts only packages it holds).

#### Security

*Records: ADR-021 D.8, `SECURITY.md`.*

The flag is opt-in, and the directory it names is the one place the image may write; whoever holds
the session token already controls the image by evaluating code (RCE by design), and with
`--sources-dir` can also write the Tonel files of that one directory — no other file, no other
directory. Point it at a working copy under version control.

#### Under an application project

*Records: ADR-035 B.4, B.5; the administrator's decision D119; slice WS-AP1.*

`manytalk serve --project <dir>` grants the project's sources root as `--sources-dir` grants a
directory, and hands the image the application's package names (`WebTools
spawnListenerOn:assetsDir:sourcesDir:applicationPackages:`). The writer then writes the files of
those packages and of the packages the browser defines, never a kernel package's.

Every `code.*` change that would alter what the kernel's corpus defines is refused before effect as
`refused` with the reason `kernel`:

- a kernel method saved over (under any category) or removed, a protocol holding one removed;
- a method filed into a kernel package;
- a class of a kernel package defined, moved, changed, versioned or removed, a kernel package
  removed;
- a class named like a bound global;
- an extension a kernel superclass already understands (an override in effect).

A new method on a kernel class — a selector it does not understand from the kernel — is saved under
an extension category of an application package (`*Shapes`) and written to that package's
`<Class>.extension.st`. [cli.md](cli.md#serving-a-project) lists the rules.

### Files changed on disk, and a second process

*Records: ADR-035 K.7, K.8; slice WS-MV5.*

Under `--sources-dir` and `--project` alike the host keeps each Tonel file's **base** — the bytes
the image last read there (every file when the server starts, right before the image is built),
wrote, or took in — and compares the file with it before every write: one that changed, appeared or
went since — a hand edit, a `git checkout`, Claude Code's own `Edit`, another process — is refused,
never overwritten, and the writer's warning says so and how to go on.

#### The poll

While a tab is connected its session has the writer poll the files every two seconds
(`SourcesWriter >> pollIfDue`, at most every two seconds per image whatever the tabs; the MCP
endpoint polls before each of its calls).

A poll is a listing of the root and of each package directory and a stamp per file (size, time and
on POSIX inode and change time), a file whose stamp differs read and hashed, its base's and its
disk's texts cut into chunks and compared with the image — once per file hash, base hash and
code-modification epoch, a few files a poll, in time linear in its methods.

Each method, class header or package record whose disk version differs from its base and from the
image is published once as a change of the writer `disk` — `changes.changed` with the kinds
`methodOnDisk`, `classOnDisk`, `packageOnDisk`, `origin` `disk`, the source on disk; the image did
not change —, so that the views that show it hear of it; a file whose bytes differ but whose code is
the image's is taken as its base.

#### The refusal

A code change of a class or package whose file changed on disk is refused before any effect: `{
"tag": "conflict", "text": …, "files": [ "Shapes/Square.class.st" ] }`. It goes on once the file is
taken in, or is the image's again.

#### Reading and loading the changes

`code.diskChanges { paths? }` answers `{ files: [{ path, hash, targets: [{ key, kind, class, side,
selector, state, disk, category, image, base }] }], readOnly }`: each file that differs, `hash` its
SHA-256 now (null when gone), each target's key (`Square >> area`, `Square class >> new`, `class
Square`, `package Shapes`), kind (`method`, `class`, `package`, `file` — a file the poll could not
hand over), `state` (`disk`: the image still holds the base's version; `both`: the image changed it
too) and its three versions; `unavailable` without a sources root.

`code.loadFromDisk { files: [{ path, hash, keep? }] }` takes the disk's versions in through
`PackageManager` under the session's rules — since slice WS-K45 a package's record first, then
classes defined or changed, then methods saved, then methods removed, then classes removed —, under
the writer `disk`, writing nothing, for a file still holding the bytes of `hash` (else that file's
state is `changedAgain` and nothing of it is taken).

`keep` lists the keys of targets changed in both whose image version stays and is then written over
the file. It answers `{ files: [{ path, state }], refused: [{ path, target, text }], remaining,
written, warnings }`, `state` `adopted`, `inSync`, `changedAgain` or `remaining`. A `file` target is
refused ("restart from the files").

#### A `package.st` changed on disk

Since slice WS-K45 (WS-K42's point 6 changed) the poll compares a `package.st` as the record it
declares (`ClassDefinitionReader readPackage:`, the mirror of `mt_syntax::tonel`'s reader), so that
a difference of formatting alone — the comment's lines, a requirement written as a string — is no
change, and a disk version declaring the image's record is the image's.

Taken in, its requirements and its comment redefine the package (one `PackageManager apply:` of
`PackageDefinition redefining:requires:comment:` under the writer `disk`, `packageChanged`), so that
a requirement the registry does not hold and a cycle are refused with the manager's own text and the
file left untaken, never half applied.

Not taken in, each with its sentence in `refused` and the file left differing:

- a `package.st` removed on disk — the package stays in the image;
- one of a package the registry does not hold, added on disk;
- one that does not read (the reader's message);
- one naming another package than its directory;
- one whose `#temporaries`, `#classVariables` or `#globals` changed — the build reads those, a
  running image keeps them;
- and under a project one of the kernel's.

A package added or removed on disk stays as before the slice: while its `package.st` differs, the
package's definition, redefinition and removal are refused `conflict` like any write of a file
changed on disk, and a class file in a directory new on disk is refused (no such package); a class
file removed with its directory is taken in as the class's removal, the package staying.

A restart from the files — **Reconnect**, or the server started again — builds the image from what
is on disk. Several `package.st` files of one load are taken in whatever their order: a record
refused is tried again after the others.

#### A file back at its base

A file back at its base on its own (a hand edit undone; since the review of slice WS-K45, a bug
since WS-MV5) is listed no more, and each of its targets announced is published once more, its disk
version the base's, so that the bar goes and a workspace told of the change hears it went.

Since slice WS-K45b such a record carries `returned: true` (`changes.changed`), and one of a file
the poll could not read `unread: true`; the Changes view shows the mark beside the kind.
`code.loadFromDisk` answers `returned` for a file back at its base since it differed, `inSync` for
one that never differed or whose differences the image caught up with.

The Load from disk… dialog says a file that does not read as Tonel cannot be loaded (fix it, or
restart from the files) and leaves it out of Load.

#### The page

A bar above the browser's status line names the files changed on disk and their targets, read again
whenever a change of the writer `disk` arrives; **Load from disk…** opens a dialog with each
target's difference from the image's version to the disk's, a target changed in both kept as the
image's when ticked, and **Load** sends `code.loadFromDisk`.

#### A second process

Every `serve --project` takes the project's lock, as `manytalk mcp --project` does; a server that
finds it held — another server or a Claude Code session writes the project — serves it read-only:
`session.attached` carries `readOnly`, the process that writes and how to reach it, the page shows a
banner, and every code change is refused `readOnly` before any effect. It still polls, so the
writer's writes reach it as changes on disk, which Load from disk… takes in (never with `keep`: it
writes nothing).

#### Taking writing over

*Records: ADR-035 K.7; slice WS-MV10.*

When the writer ends, the read-only server takes the project's lock over (it tries it every two
seconds) and writes from then on.

Each connected tab's session reads the sources writer's floor after its poll and pushes
`session.floor { readOnly, before }` when it changed — `readOnly` null once this server writes, else
the process that writes now (another reader took it first) —; the page's banner then says that this
server writes, naming the writer before, the bar of Load from disk… is read again, and saves are
written. Under `--mcp` the server's change journal opens first, and the saves wait for it.

**Low space** (ADR-032 E.11.10; the administrator's decision D200; slice WS-LS4). Each connected
tab's pump compares the heap's count of low-space level changes (`RuntimeDiagnostics
lowSpaceChanges`, a load, nothing allocated while it is unchanged) with the one it pushed last and
pushes `system.lowSpace { state, episodes, criticals, liveWords, boundWords, lowestRoomWords }` at
each change; `session.attached` carries `lowSpace`, the present state, when it is not `normal`, so
that a tab that reattaches learns it. While the state is `low` or `critical` the page shows a banner
over the tools (`#low-space-notice`, red while critical) — the share of the heap's bound live, and
on critical that a larger `--heap-limit` at the next start or less held in the image would help —,
gone when the state is back to `normal`. An MCP workspace's own session pushes nothing: the
endpoint tells its client (docs/use/claude-code.md).

### Adding a tool

1. **Operation.** Add the `op` to `ToolSession>>dispatch:args:id:` in its namespace (`eval.*`,
   `code.*`, `lifecycle.*`, `transcript.*`, `server.*` for the control of the server itself, or
   `diag.*` for anything the logical APIs do not expose), answering through `reply:result:` or
   `replyError:tag:text:`; push events with `pushEvent:data:`. Results must be what `Json render:`
   can write: `Dictionary` with string keys, `Array`/`OrderedCollection`, `String`, `Symbol`,
   `Integer`, `Float`, booleans, `nil`.

   Add a test to `ToolSessionTest` over a `RecordingConnection`. The operation runs in the session's
   front process — or, when it reads what the session's evaluations answered, add it to `ToolSession
   class >> evaluatorOperations` and it runs in a turn of the session's evaluator actor (since slice
   WS-E9.0) —: it may evaluate, park and allocate freely, and it must not reach for another
   session's objects (there is no path to them).
2. **Element.** Write `web/mt-<name>.js`: `import { client } from './app.js'`, a class extending
   `HTMLElement` that builds light DOM in `connectedCallback`, calls `client.request(op, args)` (a
   promise) and subscribes with `client.events.on(eventName, handler)` and
   `client.events.on('client.state', …)` for reconnects; `customElements.define`. No inline styles:
   add classes to `web/style.css`.
3. **Page.** Add `<mt-<name>>` inside a `<section class="mt-view" data-view="<name>">` panel with a
   matching `<button role="tab" data-view="<name>">` in the main menu, and `<script type="module"
   src="/web/mt-<name>.js">` to `web/index.html`, after `app.js`.
4. **Routing.** Add a row to `ROUTES` in `web/embed.py`, run it, rebuild the image; `HttpServerTest`
   checks the embedded assets are served.
5. **Documentation.** Add the tool to [the tools' table](#the-tools) with its classification, and
   its operations to `ToolSession`'s class comment; cite the specification sections and conformance
   IDs the operation implements.


### Verifying

```sh
target/release/manytalk serve --port 0 < /dev/null &  # prints serving http://127.0.0.1:PORT/?token=TOKEN
curl -i http://127.0.0.1:PORT/                       # HTTP/1.1 403 Forbidden
curl -i "http://127.0.0.1:PORT/?token=TOKEN"         # HTTP/1.1 200 OK, text/html, the security headers
curl -i http://127.0.0.1:PORT/web/app.js             # HTTP/1.1 200 OK, text/javascript
curl -i http://127.0.0.1:PORT/ws                     # HTTP/1.1 403 Forbidden
curl -i http://127.0.0.1:PORT/nope                   # HTTP/1.1 404 Not Found
kill %1                                              # standard input is /dev/null: only a signal stops it
```

#### The protocol over real sockets

`cargo test -p manytalk --test serve` starts the binary with `--port 0` and:

- performs the requests above, the RFC 6455 handshake and the exchange of the protocol section over
  a plain `TcpStream` (the `transcript.output` event and the reply in either order);
- opens a second tab while the first is connected;
- checks that nothing but the URL and the hint reached standard output;
- serves a modified `style.css` from `--assets-dir`;
- and — the exit criterion of ADR-011 I for the web stream — runs a long evaluation on one WebSocket
  while a short one on a second is answered at once, asks `diag.processes` from the second and finds
  both `connection <n>` tasks and the listener's `web server` turn listed.

Since M3 it also checks the actor inspector (`diag.actors` lists the `Transcript` service, the
`SystemChangeNotifier` and the `web server` listener with the totals, `reclaimed` and `capacity`
among them since M4 slice 0, and `diag.waitChains` the listener's accept as an unknown edge).

It checks the three clean stops too: a line `stop` and the end of standard input when it is a pipe,
and the `server.stop` operation from a WebSocket with standard input at `/dev/null`, which on its
own stops nothing — each time the open WebSocket is closed, the port refuses connections afterwards,
`manytalk serve: stopped` is on standard error and the exit status is 0.

Since M4 it checks the region and lease inspector too: `lifecycle.regions` describes the region one
WebSocket's evaluation answered (its kind, both registrations, nothing lent) — and since M5 a shared
region beside it, managed, and on a second WebSocket a shared region a future created, held without
managing it, with no id. `diag.grants`, asked from a second WebSocket while the first one's
evaluation holds a task scope open, lists that scope with the first connection's task as its owner
and one unsettled member — and no longer once the evaluation has answered.

Since M5 it checks the provisional attempts: while one WebSocket's evaluation holds a transaction at
a checkpoint inside its body (a `ScheduleScript` orders a second checkpoint before it),
`diag.attempts` from a second WebSocket lists it parked with its read and its buffered write,
`diag.processes` marks its process `inTransaction` and `lifecycle.self` shows nothing of it; the
second WebSocket's own evaluation arrives at the second checkpoint, the first evaluation answers
`'committed 1'`, and the attempt is gone.

Since M7 it saves a method and refuses a stale save (WS-E8.1), and checks the inspector (WS-E8.3):
`/web/mt-inspector.js` is served, `eval.evaluate` of `3/4` answers the value's handle under
`object`, `inspect.object` describes it on the same WebSocket (kind, class, hashes, descriptor, no
object ID unasked), and a second WebSocket — a session of its own — answers `notFound` for that
handle.

`tools/browser_check.py --two-tabs` does the same through the page and also checks that every row is
in the `default` pool.

#### The suites inside the image

`manytalk test --filter Web` runs the SUnit suites of `Web-Server` and `Web-Tools` inside the image
(use the release binary; the SHA-1 and asset tests are slow under a debug interpreter). Among them:

- the `ConnectionTask` over a `MemorySocket`;
- a real `Task` spawned by `HttpServer accepted:` for a handle no socket answers to (it ends on the
  network failure and `pruneFinished` forgets it; `shutDown` cancels it through the capability the
  table keeps);
- the listener actor bound to a free loopback port and stopped (`HttpServerTest >>
  testListenerActorServesUntilStopped`);
- the session's transcript subscription with the `Transcript` service, `diag.actors`,
  `diag.waitChains` and `server.stop` (`ToolSessionTest`);
- since M5 `diag.attempts` — an attempt held at a checkpoint listed with its fields and its process
  marked, the bound with the oldest transaction first, nothing of it under `lifecycle.*` — and the
  access edges of `diag.waitChains`: a task waiting in `awaitAt:put:` under a child's read-only
  borrow, and a transaction waiting at its retry point, each a known edge to the borrower, the cycle
  the borrower closes by waiting for the waiter answered first;
- and the shared regions under `lifecycle.regions` (ADR-019 J.9): one the session's task created,
  kept beside an owned region and described as its manager sees it, the grant listed while a scope's
  child borrows its subregion; one another process created, described as any holder sees it; the
  bound both kinds share; nothing of a transaction held over a shared region's objects; and
  `diag.grants` listing a read-only lease over a shared region's range with its holder;
- since M6 the families (ADR-020 N): a fork's transaction holding its collection's owner after the
  first member's establishment, `diag.attempts` answers the owner's attempt with its family and, one
  level deeper right after it, the second member complete with a candidate success and waiting on
  `turn`, marked by `diag.processes`. `diag.grants` lists the operation's transaction-local grant
  with its transaction's age, which `lifecycle.regions`, asked by the shared region's manager, does
  not list beside the fork's ordinary grant; and the tree order of synthetic records, nested
  families and a member whose parent is not listed among them;
- since M7 the inspector (ADR-021 D.3, `ToolSessionTest`):
  - `eval.evaluate`'s handle for a value with state only, `inspect.object` of a value with its
    descriptor and of an identity object, the navigation through its fields' handles, the four
    kinds;
  - `inspect.id` on request only and refused for a value, `inspect.release` with `notFound`
    afterwards, the bound of 64 with handles never reused;
  - another principal's object — the retained alias of a unit a keeper actor of
    `ToolSessionInspectFixture` took — `notReadable` with `OwnershipError` and none of its contents
    in a reply, a lent object `notReadable` with `AccessSuspended` while its borrow lasts, a shared
    region's object readable;
  - `retired` for an instance of a value class whose name was bound to a new version, and
    `diag.owner`'s record.

`StagedConformanceTest >> testToolsReachNoOtherProcessContext` (row `R-21.1-08`) asserts the
`notReadable` answers over a session of its own.

#### The cancel, the callback's error and the development loop

Since slice WS-E8.4 `serve.rs` also checks, over real sockets:

- the cancel of another tab (`a_tab_cancels_another_tabs_long_evaluation_and_that_tab_reconnects`):
  the second WebSocket finds the first one's session in `diag.processes` — since slice WS-E9.0 its
  front process `session <n>` while its evaluator's turn runs a long loop —, is refused
  `ownConnection` for its own task and `notFound` for a pid no connection has, cancels the first,
  whose socket closes without an answer and whose evaluation leaves no turn behind, and a new
  WebSocket — the reconnect — evaluates at once;
- a callback's unhandled error on the Transcript
  (`an_unhandled_callback_error_reaches_the_transcript_not_standard_error`): the report arrives as a
  `transcript.output` event and not on standard error;
- and the development loop
  (`a_save_under_the_sources_directory_rewrites_the_class_file_for_build_and_verify`).

The development loop takes a scratch copy of `corpus/` with a fixture class declaring a `#variable`
type, `local`, `dynamic` and `once` class variables and an `#exportDescriber`, an image built from
it and served with `--sources-dir` on the copy.

The class's export reads back through the Tonel reader exactly as the file does, a save into it and
one into `ToolSessionEditFixture` rewrite each file to the expected bytes — the new chunk after the
last one, the header kept —, writes outside the directory and of other file names are refused, and
`manytalk build` and `manytalk verify` from the copy pass, the rebuilt image running both saved
methods.

In the image, `HttpServerTest >> testCancelsAConnectionThroughTheTable` cancels a real connection
task through the table, and `ToolSessionTest` checks `diag.collections`, the lease records' names,
the stack's shape, the cancel's refusals and the writes after a save and a removal with their
warnings.

`SourcesWriterTest` checks the writer's in-place edits over a recording file access (a method's
chunk added, replaced and removed, a method moved between a class file and an extension file, a
missing file rendered whole, a refused write reported, `fileWrite` refused inside a transaction and
without a grant).

#### Class and package editing

Since slice WS-E8.2 `serve.rs` checks the class and package editing over real sockets under
`--sources-dir`
(`a_class_is_defined_versioned_and_removed_and_its_files_written_under_the_sources_directory`), on a
scratch copy of `corpus/`:

- a package defined and its `package.st` written;
- a value class defined with a method and its file written whole;
- the header with a field added classified descriptor-changing with a new version possible and
  refused in place with its classification;
- the new version made — version 2, a method of its own, the file rewritten —, `code.classes`
  listing version 2 bound and version 1 retired;
- a second class defined and removed with the warning naming its file;
- a watcher seeing the five change events in order;
- the files read back by the Rust Tonel reader, the class file as the image's own export reads, and
  `manytalk build` and `manytalk verify` from the copy passing, the rebuilt image running the new
  version.

In the image `ToolSessionTest` checks:

- `code.classify` of every kind and its refusals;
- a package and a value class defined with its methods;
- a header changed in place, refused with its classification and unchanged;
- a new version with the retired one listed, reached by its identity hash and read-only, its
  instances marked retired with their own descriptor;
- a class with subclasses refused a new version and a removal naming them;
- every refusal before effect, a removal leaving the class listed retired;
- a package defined, refused while it has a class and removed;
- the sources writer's files after every class and package change;
- `code.save`'s boundary-capture warnings, the generated method answered derived and refused;
- and the class and package kinds of `code.changed` in order.

#### Durable sessions, the cuts and Level 0

Since slice WS-E9.0 (the administrator's decision D42) every connection's first frame is
`session.attached`, which `serve.rs` reads with the upgrade, and `serve.rs` checks durable sessions
over real sockets (`a_reload_reattaches_to_its_session_and_a_newer_tab_takes_it_over`):

- a new session's id, number and evaluator;
- a request answered at once while the session's evaluation runs;
- the socket closed and a new one presenting the id reattached — resumed, the evaluation running —,
  the evaluation's outcome pushed as `eval.completed` with its purpose, the inspector's handle still
  answered;
- a third socket presenting the id taking the session over, the second receiving `session.takenOver`
  and closed;
- the next evaluation cancelled through `server.cancelEvaluation` and answering
  `evaluationCancelled` while the session goes on;
- an unknown id starting a new session with an id of its own;
- neither the token nor the id on standard error.

In the image `ToolSessionTest` checks a durable session driven by the test, which plays the listener
(`testADurableSessionAnswersWhileItsEvaluationRuns`, `testAReloadReattachesWhileAnEvaluationRuns`,
`testADetachedSessionLivesForItsGracePeriodAndWhileItEvaluates`,
`testANewerConnectionTakesTheSessionOver`, `testACancelOfTheEvaluationLeavesTheSessionAndItsObjects`
and `testCancelsAnotherSessionsEvaluationThroughTheListener`).

`HttpServerTest` checks the listener's side
(`testAttachesAPresentedSessionAndStartsANewOneOtherwise`,
`testHandsACancelOfAnEvaluationToItsSession`, `testAnUpgradePresentsItsSessionOnlyWithTheToken` — a
wrong token is still `403`, whatever id is presented — and `testASessionRequestIsAValue`).

Since slice WS-E9.2 `ToolSessionTest` checks the cuts, the Workers column and restricted Level 0 in
the tools: `testAnswersTheWorkersAsCountsOnly`, `testCountsTheWorkersOfAParallelCollect` (under both
executors), `testListsTheActorsItsEvaluationsAnswerAndClosesAnIdleOne`,
`testClosesABusyActorWhoseTurnThenSettles`, `testListsADurableSessionsActorsAndTheTurnsTheyRun`,
`testPagesTheIndexedElements`, `testAnswersLevelZeroAsCountsOnly` (with `--level0` and without) and
`testCountsTheLevelZeroAttemptsApart`.

### Verifying in a real browser

`tools/browser_check.py` drives the page in headless Google Chrome through the DevTools protocol
(standard library only, macOS path to Chrome in the script):

```sh
target/release/manytalk serve --port 8788 > build/serve.log 2>&1 < /dev/null &
python3 tools/browser_check.py 'http://127.0.0.1:8788/?token=…' build/first-light.png
python3 tools/browser_check.py --two-tabs 'http://127.0.0.1:8788/?token=…' build/two-tabs.png
python3 tools/browser_check.py --actor-cycle 'http://127.0.0.1:8788/?token=…' build/actor-cycle.png
python3 tools/browser_check.py --regions 'http://127.0.0.1:8788/?token=…' build/regions.png
python3 tools/browser_check.py --edit 'http://127.0.0.1:8788/?token=…' build/edit.png
python3 tools/browser_check.py --inspect 'http://127.0.0.1:8788/?token=…' build/inspect.png
python3 tools/browser_check.py --menus 'http://127.0.0.1:8788/?token=…' build/menus.png
python3 tools/browser_check.py --reload 'http://127.0.0.1:8788/?token=…' build/reload.png
python3 tools/browser_check.py --busy 'http://127.0.0.1:8788/?token=…' build/busy.png
python3 tools/browser_check.py --cancel-evaluation 'http://127.0.0.1:8788/?token=…' build/cancel-evaluation.png
python3 tools/browser_check.py --takeover 'http://127.0.0.1:8788/?token=…' build/takeover.png
python3 tools/browser_check.py --cancel 'http://127.0.0.1:8788/?token=…' build/cancel.png
python3 tools/browser_check.py --system 'http://127.0.0.1:8788/?token=…' build/system.png
python3 tools/browser_check.py --wait 'http://127.0.0.1:8788/?token=…' build/wait.png
kill %1
# the Workers column's leg wants the parallel executor (D43), which --parallel names here:
target/release/manytalk serve --parallel --port 8789 > build/serve-parallel.log 2>&1 < /dev/null &
python3 tools/browser_check.py --workers 'http://127.0.0.1:8789/?token=…' build/workers.png
kill %1
# the attempts leg's Level 0 step wants restricted Level 0 (ADR-022 N.3); its other steps run
# under the flag too:
target/release/manytalk serve --level0 --port 8789 > build/serve-level0.log 2>&1 < /dev/null &
python3 tools/browser_check.py --attempts 'http://127.0.0.1:8789/?token=…' build/attempts.png
kill %1
# the disk leg wants a server granted a scratch sources directory holding a copy of
# ToolSessionEditFixture's file, named to the check as MT_DISK_DIR (browser_legs.py makes both;
# slice WS-MV5):
mkdir -p build/disk-sources/Web-Tools
cp corpus/Web-Tools/ToolSessionEditFixture.class.st build/disk-sources/Web-Tools/
target/release/manytalk serve --sources-dir build/disk-sources --port 8789 > build/serve-disk.log 2>&1 < /dev/null &
MT_DISK_DIR=build/disk-sources python3 tools/browser_check.py --disk 'http://127.0.0.1:8789/?token=…' build/disk.png
kill %1
```

Every mode waits, once the page reports connected, until every tool element is defined: the modules
load beside the WebSocket, each asset one request to the image's server, so a page can connect
before its last module has run. Chrome's DevTools port is 9333 unless `MT_DEVTOOLS_PORT` names
another; the check refuses to start while something listens there already — another check's browser
—, so that it never drives or closes a browser it did not start.

A doit that holds something open in a served image waits on the monotonic clock with yields (`[
SystemClock monotonicMillis < until ] whileTrue: [ Processor yield ]`): written while a sleep in a
served image could last until the server stopped, it works on either clock, and since WS-K3
`SystemClock sleepMillis:` would serve as well (see [the process
model](#process-model-a-listener-actor-a-durable-session-of-two-processes-per-tab)).

The protocol-level tests cannot see a page that connects but renders nothing: the transcript
component once shadowed the DOM's `append` with its own text method, so its output element was never
attached, and only this check caught it.

#### The single-tab check

The single-tab check waits for the connection, records that the Browser is the selected menu item,
and then:

- switches to the Workspace view with a real click on the menu item, evaluates through the workspace
  component and through a real click on "Do it", waits for the transcript pane to show the output;
- opens the Processes view with real clicks on the menu item and on **Refresh** and checks the
  Actors section (the `Transcript`, `SystemChangeNotifier` and `web server` actors are listed, the
  wait chains list is there, and the totals line counts the reclaimed actors and names the capacity,
  M4 slice 0; `actors.ok`);
- clicks the Browser menu item, selects `Kernel-Numbers`, `Integer`, `arithmetic` and `+` through
  clicks on the list items and checks that the source pane shows the class definition and then the
  method source;
- since slice WS-MV3b opens the Approvals view with a real click on its menu item and checks that
  nothing waits — the list says so, the banner is hidden and the menu item has no count, since slice
  WS-MV7 no standing grant listed (`approvals.ok`; a plain `serve` asks no approval);
- collects console errors, exceptions and log entries, and saves a screenshot.

#### The two-tab check

The two-tab check opens two tabs on the same server, starts a busy loop of a few seconds in the
first through the workspace without waiting for it, evaluates `6 * 7` in the second while the first
is still busy, and opens the Processes view in the second with real clicks on the menu item and on
**Refresh**.

It checks that both sessions' front processes (`session <n>`, one marked as this connection; since
slice WS-E9.0), the first tab's evaluation — the turn of its evaluator actor, with a **Cancel…** of
another session's evaluation — and the listener's `web server` turn are listed before the first
evaluation finishes; its summary's `two_tabs.ok` says whether every check held (observed 2026-10-17:
the second tab answered after 16 ms while the first took 3.4 s; observed again with the listener
actor on 2026-10-18: 57 ms against 3.6 s).

#### The actor-cycle check

The actor-cycle check (`--actor-cycle`) evaluates in the workspace a doit that spawns two actors of
the test fixture `ActorTestRecorder` and starts the request cycle of F-34.3-114 between them
(§15.9.1), then refreshes the Processes view until `diag.waitChains` reports it, and checks that the
chain is marked a cycle and highlighted together with both actors' rows (`actor_cycle.ok`; the
screenshot shows the Actors section). The two actors stay deadlocked for the server's lifetime: run
it against a throw-away server only.

#### The regions check

The regions check (`--regions`, ADR-018 K) opens two tabs. The first evaluates a doit answering a
region with a registered subregion and range and finds it under *lifecycle* in its own Regions view
(`build/regions-lifecycle.png`).

The view then renders synthetic answers — an allocation lease and a grant carrying fields the page
does not know by name — through its own refresh with the page's client stubbed for those two
operations, and the check finds every row and the unknown fields as columns.

Then the first tab starts a doit that lends a subregion exclusively to a scope's child (`fork:under:
(BorrowRequest exclusive: footprint)`), which holds the lease for three seconds, returns it and
lives three more, and the second tab finds the lease under *diagnostics* with its holder and the
scope with its owner (the screenshot), the lease gone while the scope lives, and both gone after the
answer.

Plans with borrow requests arrived with ADR-018's round 2 (WS-F3.6), under which the lending doit
answers `'lent and returned'` on both executors; an image before it refuses the doit (`refused:
InvalidCapture`), and the check says so (`regions.complete` false, `regions.lease.reason`) and
watches a plain scope whose child holds instead.

Since M5 the synthetic answers include a shared region its connection manages, lending one grant,
one it only holds and a region of a kind the page does not know, each found in its kind's group, and
a shared-region leg follows (ADR-019 J.9, `regions.shared`):

- the first tab evaluates a doit that creates a `SharedRegion`, allocates two objects into it,
  registers a subregion and a range and binds the region to a global `SharedRegionCheck<n>`, and
  finds it under *lifecycle* among the shared regions, apart from the owned one — managed, with its
  id and both registrations, nothing lent (`build/regions-shared.png`);
- the second tab evaluates the global and keeps the same region as any holder sees it, managed
  elsewhere, without id (`build/regions-shared-held.png`);
- then the first tab lends the subregion exclusively to a scope's child for four seconds, and the
  second tab finds the lease under *diagnostics* with its holder (`build/regions-shared-lease.png`).

The lending tab's session answers no request while its evaluation runs, so the doit itself takes the
session's lifecycle description of the region while the child holds — `ToolSession >>
regionsDescription` in the manager's task, which is what `lifecycle.regions` answers — and answers
it as JSON. The check finds the grant there with the holder pid the diagnostics showed, renders that
answer through the first tab's view, the grant row in the shared region's card
(`build/regions-shared-lent.png`), and refreshes for real once the lease has returned, nothing lent.

The global stays bound and shared regions do not retire in M5: a throw-away server. `regions.ok`
summarises the checks that ran.

#### The attempts check

The attempts check (`--attempts`, ADR-019 N and I.4) opens two tabs too. The first starts a doit
that installs a `ScheduleScript` and runs a transaction, in a future named `attempt <n>`, whose body
writes a `SharedStorage` cell and arrives at a checkpoint the script holds until a second checkpoint
has been arrived at.

The second tab refreshes its Processes view until the attempt is listed under *Provisional attempts*
(badge *diagnostics*: parked on the checkpoint, no retry, one read, one buffered write) and its row
in the processes table is marked, the two connection tasks not, while `lifecycle.self` and
`lifecycle.regions` answer nothing of it (the screenshot). Then the second tab releases the hold
from its own workspace (`Checkpoint reach:` the second checkpoint), the first doit answers
`'committed 1'`, and the attempt and the mark are gone.

The view then renders synthetic answers through its own refresh — attempts in every state, one with
a field the page does not know by name, and a cycle through an access edge — and the check finds the
rows, the unknown field as a column, the totals line, the edges' sentences and the highlights.

Last, the first tab lends a `SharedStorage` read-only to a task scope's child named `holder <n>` and
runs, in a task named `waiter <n>`, a transaction whose `awaitAt:put:` the borrow suspends, so it
waits at its retry point; the holder is handed the waiter's observation and waits for it.

The second tab finds the waiter listed `retrying` on `access`, its access edge to the holder in a
chain marked a cycle and highlighted with both processes and the attempt
(`build/attempts-access.png`), and releases the doit through a checkpoint; the doit cancels the
waiter at its retry point and answers `'#cancelled, cell 0'`, and chain and attempt are gone. Each
doit gives up after a minute and releases its hold itself.

Since M6 a family leg follows (ADR-020 N.2, `attempts.families`): the view renders a synthetic tree
— a family with a head and a candidate member, both complete and provisional, a nested family under
a member, a re-executing member and one whose parent is not listed — and checks the rows' order,
depths, badges and the family rows (`attempts.families_rendering`).

Then the first tab runs a transaction whose collection lends each of its three members a fresh
`SharedStorage`, the third admitting a nested collection of its own, and is held after the first
member's establishment.

Under the server's speculation window (ADR-020 J.2; 16 by default) the later members have run ahead
as candidates by then — the doit's script holds the first member until the second has completed
(ADR-020 K.2's forced order; since slice WS-E8.3: unforced, a second member still running at the
first establishment was promoted to the head at its turn, J.3, and the leg failed on its mode
whenever the scheduler ran it late, in 8 of 12 runs measured), and the leg waits for that state, up
to 45 s, recording the reason when it does not come.

The second tab finds the owner's row, the family's row (three positions, one established, the
window, none left unstarted) and the members' rows indented under it — the second a *candidate*,
complete with a candidate success marked *provisional* and waiting on `turn`, the third a
*candidate* awaiting its turn at its nested admission, each one's transaction-local grant counted —,
the members marked in the processes table, their grants in `diag.grants` with their transaction's
age, nothing under `lifecycle.*` (`build/attempts-family.png`).

It releases the hold from its workspace (`'committed 60'`) and finds the family gone.

Under `--speculation-window 0` (M6a's serial readiness) the leg expects the second member as the
head and the third not started. `attempts.ok` summarises the checks, `attempts.complete` says
whether the access leg could be set up.

#### The inspect check

The inspect check (`--inspect`, ADR-021 D.3, D.9; slice WS-E8.3) uses one tab; the Inspector is the
eighth menu item:

- a real click on **Inspect it** opens `3/4` there — kind value, its hash equal to its identity
  hash, its descriptor's line, its two fields, the owner section under *diagnostics* saying a value
  has no owner, no object ID — and **Observe ID** shows the refusal for a value;
- Ctrl-I opens an OrderedCollection — kind identity, its three fields, the internal Array's
  **Inspect** opening the Array and **Back** returning —, and Observe ID shows the numeric ID, the
  one `inspect.id` answers again;
- a collection a future allocated into a SharedRegion is readable, its owner the shared domain;
- a holder (`ToolSessionInspectFixture`) of the retained alias of a unit a keeper actor took lists
  that field as not readable from this session, and opening it shows the object not readable
  (`OwnershipError`, class Array), nothing of its state, Observe ID off, the owner an actor, while
  `inspect.object`, `inspect.fields` and `inspect.id` through the page's client answer `notReadable`
  and nothing of the unit reaches the page (`build/inspect-foreign.png`);
- Back to the holder and **Release** leave its handle `notFound`;
- and the view renders synthetic answers — a retired value with a nominal domain, fields the page
  does not know by name, a field not readable, an observed ID, an object not readable through
  `AccessSuspended` — with the page's client stubbed for the inspector's operations.

`inspect.ok` summarises; a console problem fails it. The keeper actor lives on: a throw-away server.

#### The edit check

The edit check (`--edit`, ADR-021 D.1, D.4, D.9; slices WS-E8.1 and WS-E8.2) uses two tabs and real
clicks throughout.

**Packages.** New package… defines `BrowserCheck<n>` (its requirements prefilled), which the second
tab's list gains from its view's notice (the `code.changed` event before slice WS-MV2). Since slice
WS-K45 Edit package… opens the pane on its record, saves a requirement and a comment, shows the
manager's refusal of an unknown requirement, and compares a save over the second tab's change of the
comment (the compare view of kind `package`; Take theirs, Put mine back and the save over theirs).

Since slice WS-K45b it reads a clean pane again on the second tab's change, brings typed text back
after the package was left, and keeps the text of a stale save over a package the second tab removed
(Keep mine, Take theirs and Merge, a round each).

**A class and its divider.** New class… opens the package's header template, and a value class
`BrowserPoint<n>` with the field `x` and a comment is saved, which the second tab's list gains too.
The class pane's divider (slice WS-K9) is checked with the viewport 1000 pixels high so that every
move has room:

- a separator, horizontal, a tab stop controlling the header, its cursor `row-resize`, neither pane
  with a grip;
- a drag through input events puts the boundary where the pointer goes, the focus staying in the
  header;
- Shift+Tab from the comment reaches the divider, and Up, Enter, Enter again, End and Home move it,
  then a last drag — each move assessed: the header's and the comment's heights changed in opposite
  directions, the header where `divider_split` puts it, each pane within its minimum, the class bar
  where it was, the ARIA value following.

**Methods.**

- New method…'s template;
- Ctrl-I on `3/4` in the editor opening the Inspector;
- a method that does not compile marked at its line and column;
- a method saved into the protocol `accessing` and re-read through `code.source` with its epoch —
  the editor without a grip, 150 pixels taller in a window 150 pixels taller and back, the edit bar
  as high as before, right under it and as far from the window's bottom, and every text area's grip
  as the style sheet means it, the package pane's comment the only one with a grip;
- the second tab's protocols and selectors gaining it;
- a change saved from the second tab reloaded and marked "changed elsewhere" in the first.

**The method menu** (since slice WS-E9.1, `edit.references`):

- a method sending the saved method's selector from a block and a class-side method of it saved;
- a click on **Method ▾** showing the menu with its entries (Implementors and Senders, and since
  slice WS-E10.1 New method… and Remove method…, which the leg chooses there as it chooses New
  package…, New class…, Export as Tonel and the removals in the other menus) and the focus on the
  first;
- Implementors listing the instance side and the class side and a click on the class side's line
  browsing it;
- Down on the button, Down and Enter choosing Senders, which lists the sending method found through
  its block's literals, Enter in the list browsing it;
- then a right click on `PackageManager >> printOn:` opening the menu as the selector's context
  menu, Implementors answering a page of 100 with More, More the rest, a line of another package
  browsed there (`build/edit-references.png`) and Close.

**Several writers** (since slice WS-MV2, `edit.writers`; ADR-035 K.3):

- unsaved text in the first tab over the second tab's save opens the compare view — base, theirs and
  yours, who changed it named, the editor's text kept, the image theirs (`build/edit-compare.png`);
- Take theirs and Put mine back, Keep mine over another change with theirs left in view;
- a save refused stale (the view's registrations dropped, so that it hears nothing) opening the
  compare view and Merge saving the merge;
- a synthetic gap registering the view again, the Protocol field counting as unsaved text;
- a New method pane's text kept across a reload of its page and its save refused once the other tab
  made the method (the base absent);
- the gap — the first tab's connection closed while the second floods the class's protocols with 300
  added and removed methods and changes the method, its reconnection and its `changes.gap` comparing
  the unsaved text with the newer version;
- the Changes view listing the second tab's save with who made it and its difference, Follow opening
  the method the followed writer saves and, of a burst of three saves, the last;
- a workspace's registration (made by an evaluation) marking the method in the selectors list, the
  Processes view's Activity having heard the second tab's evaluation;
- and, since the slice's review, a new version of a class of the run's made by the second tab under
  unsaved text in a method of it compared and a removal of that class under a modified class pane
  compared, theirs removed.

**Derived methods, classification, versions and removals.**

- Remove method… taking the saved method from both tabs;
- the second tab opens `ClassSideFormsFixture class >> initializeDeclaredBindings`, shown derived
  and read-only, the method menu offered for it too;
- an instance of the class kept by the workspace's Inspect it;
- the class pane shown again with the divider's split kept (`edit.panes` summarises the panes);
- the class pane's header gains the field `y` and Save classifies it — descriptor-changing
  (`fields`), never applied, Create new version offered (`build/edit-classify.png`; the protocol's
  own refusal of the header change, with its classification, checked through the page's client);
- the page renders synthetic classifications of every kind through its own `renderClassification`,
  compared with the check's mirror of `classificationView`;
- Create new version makes version 2, listed beside version 1 marked retired
  (`build/edit-version.png`);
- the retired version opens read-only;
- `inspect.object` shows the two descriptor versions — the old instance retired with the field `x`,
  a new one with `x` and `y`, their nominal domains apart;
- Export as Tonel of the class and of the package (one file, the bound version's;
  `build/edit-export.png`);
- Remove class…, both versions then listed retired, and Remove package…, the package gone from both
  tabs.

`edit.ok` summarises and `edit.complete` is true (D.9's leg whole); a console problem fails it. An
instance and the retired classes stay: a throw-away server.

#### The menus check

The menus check (`--menus`, slice WS-E10.1) uses one tab and a package of its own with three classes
— a shape and a class beside it under `IdentityObject`, a circle under the shape — and three
methods, two of the circle's in the protocol `geometry`, one naming the shape from its frame, and
one of the class beside naming it from a block.

**The menus.** Each list's ▾ button, a real click, shows its menu (role `menu`, the button's
`aria-haspopup` and `aria-expanded`) with its entries in order, each enabled exactly as the check's
mirror of the page's `menuEnabled` says for the selection, the focus on the first; a disabled entry
clicked leaves the menu open and the selection as it was; Escape closes it, the focus back on the
button.

Down on **Protocol ▾** opens it on its first entry, Up on **Class ▾** on its last, a letter moves to
the entry it begins, a click outside closes it, Shift+F10 on the classes list opens **Class ▾** at
the selected class and Escape gives the focus back to the list, and the right button on a protocol
selects it and opens its menu there.

**Find class…**, on the class side: the dialog in the page (`window.prompt` watched and never
called), `OC` typed listing `OrderedCollection` of `Kernel-Collections` (`build/menus-find.png`),
Down to it and Enter browsing it in its package with the side kept and the focus on the classes
list, a lowercase part of the circle's name finding it first.

**Hierarchy**: the rows the check's mirror of `classTree` gives for `code.classes`' answer —
`IdentityObject` greyed with its package and not selectable, the shape and the class beside under
it, the circle under the shape — with the class menu open over them (`build/menus-hierarchy.png`),
and a reload keeping the view and the selection.

**Class references** of the shape: the class beside's `shapes` and the circle's `area`
(`build/menus-references.png`), the same on the class side, a line browsing its method.

**New protocol…** on the class beside: the dialog's hint that Tonel stores no empty protocol,
`drafts` listed empty, selected and kept in `sessionStorage` (`build/menus-protocol.png`), New
method…'s template taking it and its Save making it the image's, no longer kept; an empty `scratch`
added with **Add** and removed by **Remove protocol…** at once, without a confirmation.

**Remove protocol…** of the circle's `geometry`: the confirmation naming its 2 methods, both gone;
of `ClassSideFormsFixture class`'s `class initialization`: refused before any removal, the refusal
in the status line and every method kept. `menus.ok` summarises; a console problem fails it; what
the leg made is removed again.

#### The durable sessions' checks

Durable sessions (since slice WS-E9.0, the administrator's decision D42) have four legs, each with a
throw-away server of its own in the release gate; none of them reads or prints a session id
(`session_state` says whether the tab keeps one).

**The reload check** (`--reload`) selects Integer >> + in the browser, opens an OrderedCollection in
the Inspector, types two lines into the workspace and starts the second, an evaluation that holds
six seconds, and reloads the page while it runs: the session attaches again — resumed, the same
number and evaluator —, the workspace is busy with its text restored, the browser shows Integer >> +
again, the evaluation's answer appears in the workspace's status line afterwards and the workspace
reacts again, and the Inspector reopens the object under its handle (`reload.ok`).

**The busy check** (`--busy`) starts an evaluation that holds eight seconds and finds the workspace
busy — marked busy, its editor read-only, its buttons disabled, the element under the pointer the
workspace itself with the cursor `wait` —, a real click on Do it and typed text changing nothing,
the browser answering (a class shown), the processes view answering with the tab's own evaluation
listed and its Cancel…, the Inspector busy too, and the workspace reacting again with the answer
(`busy.ok`).

**The cancel check** (`--cancel-evaluation`) uses two tabs. The first:

- keeps an object in its Inspector and starts an evaluation that would hold two minutes, cancels it
  with a real click on Cancel… in its own Processes view (the confirmation accepted: "this tab's
  evaluation") — its workspace says the evaluation was cancelled and reacts, its session goes on,
  the object still inspectable, `3 + 4` answering 7 —,
- starts another, which the second tab's Processes view lists as session 1's evaluation and cancels
  — the first tab's workspace says so, its session goes on, `6 * 7` answering 42 —
- and finds no evaluation left listed (`cancel_evaluation.ok`).

**The takeover check** (`--takeover`) opens the page again from a tab with a user gesture
(`window.open`, which copies the tab's `sessionStorage` as Chrome's Duplicate tab does): the new tab
reattaches to the session with the workspace's text, the first shows its notice and stays taken
over, not reconnecting by itself, while the new tab answers; **Take it back** in the first tab takes
the session back, the new tab then taken over, and **New session** there gives it a session of its
own while the first keeps its (`takeover.ok`).

#### The legs of slice WS-E9.2

Since slice WS-E9.2 (ADR-022 J row 9; the administrator's decision D43) two more legs, and one more
step of `--inspect`.

**The cancel check** (`--cancel`; the leg D37 cut from 0.1) uses two tabs: the first starts an
evaluation that would hold two minutes, and the second tab's Processes view lists the first's front
process, `session <n>`, with its **Cancel…**, clicks it (the confirmation accepted and read: "Cancel
session <n>?") — `server.cancelConnection` —: the first tab's session ends, its evaluation with it —
its workspace says so —, the tab reconnects to a new session, which answers `3 + 4` with 7, and the
second tab's session goes on and lists `session <n>` no more (`cancel.ok`).

**The workers check** (`--workers`) wants a server under the parallel executor (`manytalk serve
--parallel`; `tools/browser_legs.py` starts this leg's server so, `SERVER_OPTIONS`): the first tab
evaluates a `parallelCollect:` over one member fewer than the server's workers, each member naming
itself `workers check <i>` and busy for eight seconds. The second tab's Processes view is read until
one reading holds every check:

- the line "Workers: B of T busy" over the parallel executor;
- the **Workers** column after **Steps**;
- the evaluation's row (`session <n> evaluations`, waiting on its operation) counting as many
  workers as members run, its parts the members alone, its cell's title saying so;
- every running member listed with its name and steps and one worker of its own;
- and busy above the evaluation's count.

Then the screenshot; the evaluation answers (`workers.ok`; `workers.complete` false, with its note,
against a server under the reference executor).

**The inspect check's sixth step** pages the indexed elements of `(1 to: 150) asArray` — the first
page 1–64, **Next** 65–128, **Next** 129–150 (the end, Next off), **Previous** 65–128, each through
a real click — and opens the `OrderedCollection` at index 1 of `{ OrderedCollection new. 7 }`
through its **Inspect** (`inspect.elements`).

**The attempts check** (`--attempts`) gains a fifth step, `attempts.level0_rendering` (ADR-022 N.3):
the view renders stubbed `diag.attempts` and `diag.levelZero` answers of a session under `--level0`
— a transaction and two speculative attempts, the session's counts — and the check finds the badge
*Level 0* beside *diagnostics*, the line of the session's counts, the totals line with the
transaction and the two Level 0 attempts apart, and each attempt's row marked *Level 0* in the
**Kind** column with its method (`Class>>selector`) and slot, no field shown as unknown.

Then the same session without the flag: no badge, no line, the transaction alone; and since slice
WS-K12 a third stubbed session, under `broad`: its badge and the line opening "Broader Level 0
(serve --level0=broad):".

Its sixth step, `attempts.level0`, wants a server under Level 0 (`manytalk serve --level0`, or
`--level0=broad` since slice WS-K12; `tools/browser_legs.py` starts the attempts leg's server under
`--level0`, `SERVER_OPTIONS`, and every other step of the leg runs under the flag too). The first
tab starts a doit whose future, named `level0 <n>`, sends `Level0Fixture sumTo: 1000`, its attempt
held at its completion (`#level0Completed`, a `ScheduleScript` bound to the owner's name) until a
second checkpoint has been arrived at.

The second tab refreshes until the attempt is listed `issued` with its owner waiting on `level0`,
and finds its record — the owner's pid and name, the method's class and selector, its slot, the
counts 0 —, its row marked *Level 0*, the badge beside *diagnostics*, the session's counts (an
attempt issued, one live) and the totals line counting it, while `lifecycle.self` and
`lifecycle.regions` answer nothing of it (`build/attempts-level0.png`).

It releases the hold from its own workspace, the doit answers `'answered 500500'` and the record is
gone. Against a server without the flag the step is skipped with its reason and `attempts.complete`
is false.

#### The wait check

The wait check (`--wait`; D243, D267) uses two tabs, real clicks and real keys. It begins without the box: the request
holds `source` and `purpose` alone, no answer tells of a wait, and the workspace shows the failure and nothing else. Then,
with **Wait at errors**:

- each choice: a number and a text typed in, the Inspector's object, restarts with no, one and two arguments, the message
  sent again, giving up, which ends in the same words as without the box; an entry that is refused beside its field,
  while the wait goes on and no control has moved;
- two waits in one evaluation, in the same place; **Print it** and **Inspect it**, the second across a reload, which shows
  the wait again, and both after another tab had the session and where the error came while the page was away;
- an evaluation that runs on after the choice, busy as ever; a connection that is lost during the wait, for a moment, for
  longer than the image waits, and together with the reply to a choice;
- somebody who types as the evaluation ends, or presses Return twice: the text in the editor stays, and so does the
  class editor in the Browser;
- the next key: Tab after a value leads to the button that sends it, Shift-Tab and Return after the end replace
  nothing and can be undone, Ctrl-D works on the status line, and a screen reader is given the end once;
- twenty waits, an error of 20,000 characters, markup in a program's texts, loans, a double click, an empty entry and an
  object that the session has dropped;
- the ends without a choice: the time, set to 2 seconds, seen in the Workspace, from another view and by a page whose
  workspace loads only after the end; and a cancel from the second tab;
- the missing method, written in the Browser while the evaluation waits, with what **Do it**, the Browser's own evaluation,
  the Inspector and the Regions view say meanwhile, and the notice that leads back;
- the keyboard alone: the box, the choices in their order, a value sent with Return, the focus on the status line;
- the look: at 1,280 and at 400 pixels every control within reach, nothing moving while the time runs, no request sent
  meanwhile, and four screenshots, light and dark (`build/wait-light-1280.png` and its like).

`wait.ok` summarises. The leg writes a method and changes the limit for a while: a throw-away server.

#### The System check

The System check (`--system`, slice WS-E10.2) opens the System view with a real click on its menu
item and checks that the menu reaches it from the keyboard too (ArrowRight from the Inspector). It
reads its five sections, each under the badge *diagnostics*:

- the options in effect (the executor, the seed, the copy threads in force, the compaction setting,
  the heap's ceiling with its MiB);
- the heap now (live, threshold and touched words with their MiB, the pauses in ms and their share
  in per cent);
- the count-up's steps as `diag.system` lists them;
- the counts — Level 0's part shown exactly under a Level 0 form;
- and the tunables' rows with their values in force.

**Collect garbage**, pressed for real, adds a collection and shows its pause and the heap before and
after; **Collect garbage, compacting** adds a compaction (under `--gc-compact never` the check finds
it disabled with its reason).

Then the tunables through their rows, each value typed and **Apply** clicked:

- the copy threads to 2 and back (where a seed must repeat, the row's reason and its Apply
  disabled), 0 refused with the page's error and the value in force unchanged;
- the compaction setting to `always` — `compactions` reporting it — and back to `auto`;
- and `never`, either accepted — the compacting button then disabled with its reason — and set back,
  or refused with the image's reason in the row.

The view settings — auto-refresh on, its interval 5 s, the count-up's section hidden — survive a
reload of the tab. Screenshots of the view (`build/system.png`) and of its tunables
(`build/system-tunables.png`); `system.ok` summarises the checks.
