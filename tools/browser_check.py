#!/usr/bin/env python3
"""Drive the ManyTalk tool page in a real browser (headless Google Chrome on macOS) through the
DevTools protocol, with the Python standard library only.

    manytalk serve --port 8788            # prints serving http://127.0.0.1:8788/?token=...
    python3 tools/browser_check.py 'http://127.0.0.1:8788/?token=...' build/first-light.png
    python3 tools/browser_check.py --two-tabs 'http://127.0.0.1:8788/?token=...' build/two-tabs.png
    python3 tools/browser_check.py --actor-cycle 'http://127.0.0.1:8788/?token=...' build/actor-cycle.png
    python3 tools/browser_check.py --regions 'http://127.0.0.1:8788/?token=...' build/regions.png
    python3 tools/browser_check.py --attempts 'http://127.0.0.1:8788/?token=...' build/attempts.png
    python3 tools/browser_check.py --edit 'http://127.0.0.1:8788/?token=...' build/edit.png
    python3 tools/browser_check.py --inspect 'http://127.0.0.1:8788/?token=...' build/inspect.png
    python3 tools/browser_check.py --menus 'http://127.0.0.1:8788/?token=...' build/menus.png
    python3 tools/browser_check.py --reload 'http://127.0.0.1:8788/?token=...' build/reload.png
    python3 tools/browser_check.py --busy 'http://127.0.0.1:8788/?token=...' build/busy.png
    python3 tools/browser_check.py --cancel-evaluation 'http://127.0.0.1:8788/?token=...' build/cancel-evaluation.png
    python3 tools/browser_check.py --takeover 'http://127.0.0.1:8788/?token=...' build/takeover.png
    python3 tools/browser_check.py --cancel 'http://127.0.0.1:8788/?token=...' build/cancel.png
    manytalk serve --parallel --port 8789     # the Workers column's leg wants the parallel executor
    python3 tools/browser_check.py --workers 'http://127.0.0.1:8789/?token=...' build/workers.png
    python3 tools/browser_check.py --system 'http://127.0.0.1:8788/?token=...' build/system.png
    python3 tools/browser_check.py --wait 'http://127.0.0.1:8788/?token=...' build/wait.png

Single tab (the default): loads the page, waits for the status element to report "connected",
records which main-menu item is selected (the Browser opens first), switches to the Workspace
view with a real click on the menu item (DevTools input events), evaluates `Transcript show: 'hi
from the browser'; cr. 3 + 4` through the workspace component's doIt(), waits for the transcript
pane to show the output (it travels as a message to the Transcript service actor, whose turn
puts it on the session's SharedQueue, ADR-017 J), evaluates `6 * 7` through a real click on "Do it",
evaluates `1 / 0` to see the error reported, opens the Processes view with real clicks on the
menu item and on "Refresh" and checks its Actors section (ADR-017 J: the actors table lists the
Transcript service, the SystemChangeNotifier and the listener actor `web server`, the wait
chains list is there, and the totals line counts the reclaimed actors — terminated actors whose
records were freed, ADR-017 M4 slice 0 — and the table's capacity), then clicks the Browser menu
item, selects the
package Kernel-Numbers, the class Integer, the protocol arithmetic and the selector + through
clicks on the list items, reads the source pane after each step and checks that it holds the
class definition and then the method source. It collects console errors, exceptions and log
entries (a CSP violation or a 404 would show here; since slice WS-K12 a resource that failed to
load is named by its path, and every report has the session token redacted, ADR-028 O.4 item 8),
saves a screenshot and prints a JSON summary.
Exit status 0 does not mean success: read the summary (connection_state, initial_view, doIt,
click, error_case, actors.ok, browser, browser_problems). The transcript output travels through
the Transcript service actor and the session's SharedQueue (ADR-017 J). This is the check that found the transcript
component not rendering in a browser while every protocol-level test passed (docs/maintain/web-tools.md).

Two tabs (--two-tabs; the exit criterion of ADR-011 I for WS-E): opens two tabs on the same
server, starts a long evaluation in the first through the workspace (a busy loop of several
seconds, not awaited), evaluates `6 * 7` in the second while the first is still busy, opens the
Processes view in the second with real clicks on the menu item and on "Refresh", reads the table
and checks that both sessions' front processes (`session <n>` rows, one of them marked as this
connection; slice WS-E9.0) and the listener actor's turn (`web server`) are listed, every row in
the `default` pool, and the first tab's evaluation — the turn of its evaluator actor, `session <n>
evaluations` — with a Cancel… of another session's evaluation, then
waits for the long evaluation to finish. The summary's `two_tabs.ok` is true when every one of those checks held; the screenshot
shows the Processes view of the second tab.

Actor cycle (--actor-cycle; ADR-017 J, §31.1): evaluates in the workspace a doit that spawns two
actors of the test fixture ActorTestRecorder and lets the first request the second to ask the
first back — a request cycle no turn can leave (§15.9.1) — then opens the Processes view and
refreshes until diag.waitChains reports a chain whose cycle is true; it checks that the chain is
highlighted, that both actors' rows are marked as on a cycle, and saves a screenshot of the
Actors section. The two actors stay deadlocked for the server's lifetime: run it against a
throw-away server, never against one you keep. `actor_cycle.ok` summarises the checks.

Regions (--regions; ADR-018 K, ADR-019 J.9, the region and lease inspector): opens two tabs, the
owner and the observer, on a throw-away server. (1) Lifecycle: the owner evaluates in the workspace
a doit answering a fresh OwnedRegion with a registered subregion and a registered range, opens the
Regions view with real clicks on the menu item and on "Refresh", and checks that the region is
listed under *lifecycle*, in the group of owned regions, with its id, both registrations (kinds,
the range's bounds and target class, valid) and nothing lent; a second screenshot
(<name>-lifecycle.png) shows it. (2) Rendering: the view renders synthetic answers — diag.grants
with an allocation lease carrying two fields the page does not know by name and a
temporary-footprint count, lifecycle.regions with an owned region lending two grants, one of them
with an unknown field, a shared region its connection manages lending one, a shared region it only
holds and a region of a kind the page does not know — through its own refresh with the page's
client stubbed for those two operations, and the check finds every lease and grant row, the
unknown fields as columns of their own, the counts and each region in its kind's group (WS-A8's
allocation leases appear without a change of the page); the view then refreshes for real. (3)
Diagnostics: the owner starts (not awaited) a doit that lends a subregion exclusively to a child
of a task scope (`fork:under: (BorrowRequest exclusive: footprint)`) which names itself, holds the
lease for three seconds on the monotonic clock, returns it explicitly and lives three seconds more;
the observer refreshes its Regions view until the lease appears under *diagnostics* with its holder
(pid and name) and the owner's scope with its unsettled member, takes the screenshot, then finds
the lease gone while the scope still lives (the return), and both gone once the owner's evaluation
has answered. Plans with borrow requests arrive with ADR-018's round 2 (WS-F3.6): where the image
refuses the lending doit (InvalidCapture), the check records the lease leg as unavailable
(`regions.complete` false, `regions.lease.reason`) and holds a plain scope instead, checking that
the observer sees it with the owner's connection as owner and that it is gone after the answer.
A hold waits on the monotonic clock with yields: written while `SystemClock sleepMillis:` in a
served image ended only on the reference executor's virtual clock — advanced only while no service
operation is pending, which a served image always has —, it works on either clock (since WS-K3
`serve` sleeps on the monotonic clock, ADR-011 notes "WS-K3"). (4) Shared regions (ADR-019 J.9):
the owner evaluates a doit answering a fresh SharedRegion — two objects allocated into it by
selection, one registered as a subregion and four slots of the other as a range by the region's
manager, the owner's connection task — which it also binds to the global `SharedRegionCheck<n>`,
and finds it under *lifecycle* in the group of shared regions, apart from the owned region of (1):
managed, its id, never sealed, both registrations, nothing lent (<name>-shared.png). The observer
evaluates the global and keeps the same region as any holder sees it: managed elsewhere, without
id, registrations or grants (<name>-shared-held.png). Then the owner starts a doit that lends the
subregion exclusively to a scope's child named `shared borrower <n>`, which holds it for four
seconds, and the observer finds the lease under *diagnostics* with its holder
(<name>-shared-lease.png). A tab's session answers no request while its own evaluation runs, and
only the manager inspects a shared region's grants, so the lending doit itself takes the session's
lifecycle description of the region while the child holds — ToolSession's regionsDescription in
the manager's task, what lifecycle.regions answers — and answers it as JSON; the check finds the
grant there with the holder pid diagnostics showed, renders that answer through the owner's view
(the grant row in the shared region's card, <name>-shared-lent.png), finds the lease gone from the
observer's diagnostics once the doit has answered, and refreshes the owner's view for real:
nothing lent. The global stays bound and the region lives for the server's lifetime (shared
regions do not retire in M5): a throw-away server. `regions.shared.ok` summarises that leg;
`regions.ok` summarises the checks that ran.

Attempts (--attempts; ADR-019 N, I.4, the provisional-attempts view of the processes tool): opens
two tabs, the owner and the observer. (1) Held: the owner starts (not awaited) a doit that installs
a ScheduleScript and runs a transaction in a future named `attempt <suffix>` whose body writes a
SharedStorage cell and then arrives at a checkpoint the script holds until a second checkpoint has
been arrived at; the observer refreshes its Processes view until the attempt is listed under
*Provisional attempts* (badge *diagnostics*) — parked on the checkpoint, no retry, one read and one
buffered write — and its process is marked in the processes table, the owner's and the observer's
connection tasks not, while lifecycle.self and lifecycle.regions answer nothing of it; then the
screenshot, and the observer releases the hold by arriving at the second checkpoint from its own
workspace: the owner's doit answers 'committed 1', and the observer finds the attempt and the mark
gone. (2) Rendering: the view renders synthetic answers through its own refresh, the page's client
stubbed for diag.processes, diag.attempts and diag.waitChains — attempts in every state, one with a
field the page does not know by name, and a wait cycle through an access edge — and the check finds
the rows, the unknown field as a column of its own, the totals line, the access edge's sentence and
the cycle highlighted with its processes and attempt; the view then refreshes for real. (3) Access:
the owner starts a doit that lends a SharedStorage read-only to a task scope's child named
`holder <suffix>` and runs, in a task named `waiter <suffix>`, a transaction whose `awaitAt:put:`
the borrow suspends, so that it waits at its retry point (ADR-019 I.3), then hands the waiter's
observation to the holder, which waits for it: a wait cycle through the access edge. The observer
refreshes until the waiter is listed retrying on access and the wait chains show its access edge
to the holder, the chain a cycle, highlighted with both processes (a second screenshot,
<name>-access.png); it releases the doit through a checkpoint, the doit cancels the waiter at its
retry point and answers '#cancelled, cell 0', and the observer finds the chain and the attempt gone.
Each doit gives up after a minute and releases its hold itself. `attempts.ok` summarises the
checks; `attempts.complete` is false when the access leg could not be set up (its reason recorded).
(4) Families (ADR-020 N.2, `attempts.families`; slice WS-E7.1, and the window since M6's round 3):
the owner starts a doit whose future, named `family <suffix>`, lends three fresh SharedStorages,
one to each member, inside a transaction whose `parallelCollect:` has three members (`member
<suffix> <i>`), the third admitting a nested `parallelCollect:` of its own before it answers, and a
ScheduleScript holds the transaction's owner after the first member's establishment
(`#childEstablished`, its first). Under the server's speculation window (ADR-020 J.2; the family
entry's `window`, 16 by default) the later members have run ahead as candidates by then: the script
holds the first member until the second has arrived at `#childCompleted` (ADR-020 K.2's forced
order, slice WS-E8.3: unforced, a second member still running at the first establishment was
promoted to the head at its turn, J.3, and the leg failed on its mode whenever the scheduler ran it
late), so the second has completed ahead of the frontier and waits on `#turn` for its
establishment, and the third waits for its turn at its nested admission (`#awaitingTurn`, J.3).
Under a window of 0 (M6a's serial readiness) nothing is forced: the second runs as the head after
the first's establishment and the third has not started. The observer refreshes — up to
FAMILY_WAIT_S, until the state it asserts holds (family_reason), the reason recorded when it does
not — until the family is listed under *Provisional attempts* as a tree: the owner's row, the
family's row (three positions, one established, a success, the window, the positions not started),
the waiting members' rows indented under it in position order — each marked head or candidate as
the window decides, the second complete with a candidate success marked *provisional*, the third
awaiting its turn, each one's transaction-local grant counted —, the members' processes marked in
the processes table, diag.grants listing their grants as `transactionLocal` with their
transaction's age under `transaction`, and lifecycle.self and lifecycle.regions answering nothing
of it; then a screenshot (<name>-family.png), the release from the observer's workspace, the
owner's doit answering 'committed 60' and the family gone. The synthetic family rendering
(`attempts.families_rendering`: a family with a head and a candidate member, both complete and
provisional, a nested family under a member, a re-executing member and one whose parent is not
listed) checks the page's marks with stubbed answers. (5) Restricted Level 0 (ADR-022 N.1, N.3;
slice WS-E9.2): `attempts.level0_rendering` renders, from stubbed diag.attempts and diag.levelZero
answers, a session under `serve --level0` — a transaction and two speculative attempts, the
session's counts — and finds the badge *Level 0* beside *diagnostics* in the heading, the line of
the session's counts (LEVEL0_LINE), the count line with the transaction and the two Level 0
attempts apart, each attempt's row marked *Level 0* in the Kind column with its method
(`Class>>selector`) and slot, no field shown as unknown; then the same session without the flag:
no badge, no line, the transaction alone; and since slice WS-K12 (ADR-028 O.4) the session under
`serve --level0=broad`, the mode `broad`: the badge and the line, which names the form
(LEVEL0_LINE_BROAD) (assess_level0_rendering). (6) The live Level 0 leg
(`attempts.level0`; ADR-022 N.3, F.4): against a server under `serve --level0` (which
`tools/browser_legs.py` starts for `--attempts`, `SERVER_OPTIONS`) the owner starts a doit that
resets the predictor and whose future, named `level0 <suffix>`, sends `Level0Fixture sumTo: 1000`,
its attempt held at its completion (`#level0Completed`, a ScheduleScript bound to the owner's
name) until
`#level0Released<suffix>` has been arrived at; the observer refreshes until the attempt is listed
`issued` with its owner waiting on `level0`, and finds its record (the owner's pid and name, the
method's class and selector, a slot, the counts 0), its row marked *Level 0* in the Kind column,
the badge *Level 0* beside *diagnostics*, the session's counts (an attempt issued, one live) and
the totals line counting it, while lifecycle.self and lifecycle.regions answer nothing of it
(assess_level0_held); then a screenshot (<name>-level0.png), the release from the observer's
workspace, the owner's doit answering 'answered 500500' and the record gone. Against a server
without the flag the leg is skipped with its reason and `attempts.complete` is false.

Disk (--disk; ADR-035 K.7, K.8, the administrator's decision D140, K7 (a); slice WS-MV5): a server
with --sources-dir over a directory holding a copy of ToolSessionEditFixture's file (MT_DISK_DIR,
which tools/browser_legs.py makes and names): the browser's bar of files changed on disk hidden; the
file edited on disk (^ #original made ^ #fromDisk); the bar shown within the poll's two seconds and
the stream's delay, naming the file and ToolSessionEditFixture >> original; Load from disk… (a real
click on the bar's button) opening the dialog with the target changed on disk and its difference;
Load (a real click) taking it in — the dialog closed, the status saying it, the bar hidden —; the
method then browsed through the lists showing ^ #fromDisk; since slice WS-K45 (disk_package_steps) a
package BrowserDisk<n> defined through the page's client, its package.st written into the directory,
then edited there — a comment and Kernel-Collections more —, the bar naming it and its target package
BrowserDisk<n>, Load from disk… and Load taking it in (the status "taken in", the dialog closed,
code.package answering the file's record), a package.st naming a package the image does not hold
refused with the manager's text, the dialog left open and the record as it was, and the file put
back, code.diskChanges then answering no file and the bar hidden again; a class of that package
given a new instance variable, its file written and named in the status line (disk_variable_steps); then
(disk_header_steps; §28.3, D274) two files at once of which one calls a variable something else and the other
leaves one out that has a value: the dialog asks for one file after the other (<name>-question.png). With both
cancelled, once by the button and once by Escape, nothing is loaded and both are listed as before; Yes for the
one loads it alone, with the values under the new name and the method of a class below rewritten in its
file; Remove loads the other; a variable without values goes unasked, and No asks about the values;
screenshots of the dialog (<name>-dialog.png)
and of the browser after. Without MT_DISK_DIR the
leg is skipped with its reason and `disk.complete` is false.

Edit (--edit; ADR-021 D.1, D.2, D.4, D.9, the editing half of the browser — slices WS-E8.1 and
WS-E8.2): two tabs, every step through real clicks on the page's buttons, menu entries (since slice
WS-E10.1 New package…, New class…, New method…, Remove method…, Export as Tonel and the removals are
entries of the pane menus, choose_menu) and list items. (1) New
package…: the first tab's package pane, its requirements prefilled with Kernel-Objects, defines
BrowserCheck<n> (code.definePackage), which is selected with no class yet; the second tab's package
list gains it from the code.changed event, without a click, and the second tab selects it. (1b) Edit
package… (slice WS-K45; edit_package_steps): the pane in its edit mode on the record — the name
read-only, the requirements and the comment the package's, Save and Cancel —; a requirement and a
comment saved (Saved package …, code.package reading them back); a requirement the registry does not
hold refused with the manager's text, nothing changed; the second tab's redefinition of the comment
under the first tab's edit, the first tab's Save then opening the compare view of kind package — base,
theirs and yours as packageText writes them, Keep mine, Take theirs, Merge and Close —; Take theirs
filling the pane with theirs and offering Put mine back, which puts the first tab's text back, and
Save then saving it over theirs. (1c) Since slice WS-K45b (edit_package_followups) the review's
points 3 to 5: a clean pane read again when the second tab changes the comment (reloaded); text typed
and the package left for Kernel-Objects, then Edit package… again bringing it back (are back); and
three rounds on a package BrowserGone<Round><n> the second tab defines and, under the first tab's
typed text, removes — the pane keeping the text and the compare view showing theirs absent, then
Keep mine defining it again with the text, Take theirs closing the pane (the package gone), and
Merge making the pane New package…'s with the text, Define defining it. (2) New
class…: the class pane opens on the package's header template (new_class_template), and a value
class BrowserPoint<n> with the field x and a comment is saved (code.defineClass); the second tab's
class list gains it from the event. The class pane's divider (slice WS-K9, divider_steps), with the
viewport PANES_HEIGHT high so that every move has room: a separator, horizontal, a tab stop that
controls the header, the cursor row-resize, neither text area with a grip; a drag through input
events while the header has the focus, Shift+Tab from the comment reaching the divider, Up, Enter
(the header's minimum), Enter again (back), End, Home and a last drag, each move checked by
assess_divider_move against divider_split's place (mt-browser.js's dividerSplit): the header's and
the comment's heights changed in opposite directions, each within its minimum, the class bar where
it was, the ARIA value following, and the focus left in the header by the drag. (3) The method
half, on that class: New method…'s template;
Ctrl-I on `3/4` selected in the editor opens the Inspector on the Fraction (D.4); a method that does
not compile is saved and the compile error is marked under the editor at its line and column
(compile_error_marker spells the marker the page shows), nothing installed; then a method of this
run's own (edit_method_source) is saved into the protocol accessing: the reply selects it, the
editor shows the source the image re-read through code.source with its epoch, and the second tab's
protocols and then selectors gain it from the event; the editor, alone above its tool bar, has no
grip and, the window PANES_TALLER pixels taller and back, fills the space while the edit bar keeps
its height right under it, as far from the window's bottom (lone_editor_steps, assess_lone_editor),
and every text area's grip is TEXT_AREA_GRIPS' (the package pane's comment the only one with a
grip). (4) The second tab saves a new body, and the
first — showing the method, unmodified — reloads it and marks it "changed elsewhere". (4b) The
method menu (ADR-022 J row 7, slice WS-E9.1; `edit.references`): a method of the run's class sending
the leg's selector from a block (edit_caller_source) and a class-side method of the selector are
saved; a real click on Method ▾ shows the menu (role menu, the entries Implementors and Senders and,
since slice WS-E10.1, New method… and Remove method…, the focus on the first, the button's
aria-expanded true); Implementors lists the instance side and the
class side, the instance side first (reference_label, references_heading mirror the page), and a
click on the class side's row browses it — the side switched, the method's source shown —, the list
staying open with the row selected; ArrowDown on the button opens the menu, ArrowDown and Enter
choose Senders, which lists the sending method, found through its block's literals, the focus back
on the button; Enter in the list browses it; a right click on PackageManager >> printOn: in the
selectors list opens the menu as the selector's context menu, Implementors answers a page of
REFERENCES_PAGE methods with More, More the next page, and a click on a method of another package
browses it there (<name>-references.png); Close closes the list. The leg's two methods are removed
again, and the first tab shows browserCheck<n> as before. (4c) Several writers (ADR-035 K.3; slice WS-MV2;
`edit.writers`, writers_steps): unsaved text over the second tab's save opens the compare view —
base, theirs and yours, who changed it named, the editor's text kept, the image theirs
(<name>-compare.png) —; Take theirs and Put mine back; Keep mine over another change, theirs left
in view; a save refused stale (the view's registrations dropped, so that it hears nothing) opening
the compare view, Merge saving the merge, a synthetic changes.gap registering the view again; the
Protocol field counting as unsaved text; a New method pane's save refused once the second tab made
the method (the base absent); the gap — the first tab's connection closed while the second floods
the class's protocols (flood_doit, FLOOD_TIMES added and removed methods, more notices than a view's
queue holds) and changes the method, its reconnection and its changes.gap resyncing it, the unsaved
text kept and compared —; the Changes view listing the second tab's save with who made it
(origin_label) and its difference (line_diff); Follow opening the method the followed writer saves;
a workspace's registration (marks_doit) marking the method in the selectors list; the Processes
view's Activity having heard the second tab's evaluation (activity_text); since the slice's review
a New method pane's text kept across a reload (the second tab's, reload_page), Follow's burst of
three saves opening the last, a new version under unsaved method text and a class removed under a
modified class pane compared (edit.writers.class_changes). The second tab's derived method (step 6)
has the menu too, a read-only method's.
(5) Remove
method… (the confirmation accepted): both lists lose it. (6) The second tab opens
ClassSideFormsFixture class >> initializeDeclaredBindings, which the class header generates: shown
derived, read-only, without Save, Remove method… off. (7) The workspace's Inspect it keeps an
instance of the class; the class pane, shown again, keeps the divider's split (`edit.panes`
summarises the panes). (8) The class pane's header gains the field y and Save classifies it first
(code.classify): descriptor-changing (fields, equalityKey), never applied — the protocol's own refusal of the
header change checked through the page's client, with its classification —, and Create new version
is offered (<name>-classify.png); the page also renders synthetic classifications of every kind
through its own renderClassification (SYNTHETIC_CLASSIFICATIONS, compared with classification_view).
Create new version makes version 2 (code.defineClass newVersion): the list shows the class bound to
the name and version 1 marked retired (class_detail; <name>-version.png). (9) The retired version
opens read-only; Inspect it makes an instance of version 2, and inspect.object shows the two
descriptor versions — the old instance retired with the field x, the new one not with x and y, two
nominal domains — and the Inspector's lead names the retired version. Then a class with 1,205
objects, one of them open in the Inspector, gets a new instance variable (variable_leg; §28.3,
D274): Save says "Saved …: 1,205 objects have the new variable" (<name>-variable.png), the Inspector
shows the field without being asked, and the class keeps its version; a class-side
instance variable is not saved, and the class pane says so and offers Create new version
(<name>-variable-refused.png). Then a class whose only objects are lent to a child, sealed by a
task and waiting to be claimed (variable_held_steps): three objects in the dry run and in Save's
line, and who holds them goes on with them. (10) Export as Tonel of the
class and of the package: one file, the bound version's (<name>-export.png). (11) Remove class… the
class (confirmed): unbound, both versions listed retired; Remove package…: gone from both tabs.
`edit.ok` summarises the checks and `edit.complete` is true: D.9's leg is whole. What the leg made is
removed again whatever happened, but an instance and the retired classes stay: a throw-away server.
Under `manytalk serve --sources-dir` the status lines also name the files written.

Removing (--removing; slice WS-LY6; §28.3, D274): one tab, a class with three objects and a class below it,
both with methods that use the variable `limit`. Save without it asks: how many objects have a value, and the
methods to correct (<name>.png). Cancel and Escape change nothing, and neither does Remove as long as a method
doesn't compile, whose error the question shows; corrected, both methods are saved with the class. A variable
that holds nil everywhere goes without a question, another order says what it is, and an edit of the header
closes an open question. What was written into a method is there again after Escape, and after an edit of the
header, and the question says so. While it is open the image goes on: another object gets a value, somebody else
saves one of the methods, and a new one uses the variable. Each time Remove changes nothing, and the question has
the new number, their text beneath one's own (<name>-theirs.png), or the method more. It stays open as well where
nobody answers. At 400 pixels the field is there to be written in (<name>-narrow.png), Ctrl-S in it goes to
Remove and doesn't press it, and after Remove the header has the focus.

Renaming (--renaming; the same slice): `limit` in the place of `ceiling`: Save asks whether it is the new name.
Cancel changes nothing; Yes keeps the values, and the methods of both classes have the new name
(<name>.png); No asks about the values, with Cancel and Remove. Two that go and three that come are one
question with a choice for each (<name>-several.png), none of which is made beforehand. A method that can't take the name by itself is shown
to be corrected.

Menus (--menus; slice WS-E10.1, ADR-021 D): one tab, a package BrowserMenus<n> of the run's own
with three classes — BrowserMenuShape<n> and BrowserMenuAlone<n> under IdentityObject, and
BrowserMenuCircle<n> under the shape — and three methods (menus_methods: two of the circle's in the
protocol geometry, area naming the shape from its frame, and the class beside's shapes naming it
from a block), made through the page's client — and, since a tab's own changes reach none of its views
(slice WS-MV2), the browser refreshed —. (1) Each list's ▾ button (Package ▾, Class ▾,
Protocol ▾, Method ▾), a real click: the menu (role menu, the button's aria-haspopup and
aria-expanded), its entries in MENU_ENTRIES' order, each enabled exactly as menu_enabled (the page's
menuEnabled) says for the selection, the focus on the first; a disabled entry clicked leaves the
menu open and the selection as it was; Escape closes it, the focus back on the button. (2) The keys:
Down on Protocol ▾ opens it on its first entry, Up on Class ▾ on its last, a letter moves to the
entry it begins, a click outside closes it; Shift+F10 on the classes list opens Class ▾ at the
selected class, Escape gives the focus back to the list; the right button on the protocol geometry
selects it and opens Protocol ▾ there, both entries enabled. (3) Find class… on the class side: the
dialog in the page (window.prompt watched, never called), its hint naming OC for
OrderedCollection, the focus in its field; OC typed lists OrderedCollection with Kernel-Collections
(<name>-find.png); Down to it and Enter browse it in its package, the side kept, the focus on the
classes list; a lowercase part of the circle's name finds it first and Enter browses it. (4)
Hierarchy in the classes' head: the rows class_tree (the page's classTree) gives for code.classes'
answer — IdentityObject greyed with its package, not selectable (a click leaves the selection), the
shape and the class beside under it, the circle under the shape —, the flat list all at depth 0;
the Class menu over it (<name>-hierarchy.png); a reload keeps the hierarchy and the selection
(sessionStorage). (5) Class references of the shape (code.references): the class beside's shapes
and the circle's area, the heading references_heading spells (<name>-references.png); on the class
side the same list; a row browses its method. (6) New protocol… on the class beside: the dialog
saying Tonel stores no empty protocol, drafts typed and Enter: listed empty (0), selected and kept
in sessionStorage; New method…'s template takes it as its protocol and Save makes it the image's,
no longer kept; New protocol… scratch with Add, then Remove protocol… removes it at once, without a
confirmation (<name>-protocol.png). (7) Remove protocol… of the circle's geometry: the confirmation
names its 2 methods, both gone (code.source notFound); Remove protocol… of ClassSideFormsFixture
class's class initialization, which holds the generated initializeDeclaredBindings, is refused
before any removal, the refusal in the status line and every method kept. `menus.ok` summarises the
checks; what the leg made is removed again whatever happened.

Inspect (--inspect; ADR-021 D.3, D.9, the inspector — slice WS-E8.3): one tab. The Inspector is
the eighth menu item and shows nothing before the first Inspect it. (1) A value: the workspace holds
`3/4` and a real click on Inspect it opens it in the Inspector view — kind value with its badge,
class Fraction, a value, not retired, its hash equal to its identity hash, its descriptor (fields
numerator and denominator, the numeric domain) on the page's one line (inspector_descriptor_text
mirrors mt-inspector.js), its two fields readable and without handles, the owner section under the
badge diagnostics saying a value has no owner (inspector_owner_sentence), no object ID shown —; a
real click on Observe ID shows the refusal: a value has no object ID. (2) An identity object
through Ctrl-I: an OrderedCollection of 3 and 4 — kind identity, no descriptor, its three fields in
slot order, the internal Array with a handle and an Inspect button —; Inspect on that field opens
the Array (the trail), Back returns, and Observe ID shows the numeric ID, the same that inspect.id
answers when asked again. (3) A shared region's object — a collection a future allocated into a
SharedRegion it created —: readable, every field readable, the owner the shared domain. (4) Another
principal's object (foreign_holder_doit): a holder, readable, whose field `held` is the retained
alias of the root of a unit a keeper actor took — listed as not readable from this session, with a
handle —; Inspect on it shows the object not readable (OwnershipError, class Array), nothing of its
state, Observe ID off, and the owner an actor (a diagnostic, which reads no contents);
inspect.object, inspect.fields and inspect.id through the page's client answer notReadable with
OwnershipError, and none of the unit's contents reaches the page (<name>-foreign.png). (5) Back to
the holder and Release: the view says released, and inspect.object on its handle answers notFound.
(6) Rendering: synthetic answers through the component's own inspect(), the page's client stubbed
for the inspector's operations (SYNTHETIC_INSPECT: a retired value with a nominal domain, a field
the page does not know by name in the object and in the owner, a field not readable, Observe ID),
then a field not readable (SYNTHETIC_NOT_READABLE, AccessSuspended), and Back. Since slice WS-E9.2
the sixth step pages the indexed elements (inspect.elements): `(1 to: 150) asArray` — the first page
1–64, Next 65–128, Next 129–150 (Next off at the end), Previous 65–128, each through a real click —
and `{ OrderedCollection new. 7 }`, whose first element opens through its Inspect
(assess_elements_pages, `inspect.elements`); the sections' badges are INSPECTOR_BADGES. `inspect.ok`
summarises; a console problem fails it. The keeper actor lives on: a throw-away server.

Durable sessions (the owner's decision D42, slice WS-E9.0): a tab's session has an id the page keeps
in the tab's sessionStorage, which reattaches a reload to it; it is two processes, the front
process that serves the socket and every tool and the evaluator actor whose turns run the
evaluations and hold the inspector's objects. Four legs check it; none of them reads or prints the
session id (session_state reports whether the tab keeps one). Reload (--reload): one tab selects
Integer >> + in the browser, opens an OrderedCollection in the Inspector, types two lines into the
workspace (an input event, as typing) and starts the second, an evaluation that holds
RELOAD_HOLD_MS; the page is reloaded while it runs (Page.reload): the session attaches again,
resumed, under the same number and evaluator, the workspace is busy with the text restored, the
browser shows Integer >> + again, the evaluation's answer appears in the workspace's status line
afterwards, the workspace reacts again, and the Inspector reopens the object under its handle
(`reload.ok`). Busy (--busy): one tab starts an evaluation that holds BUSY_HOLD_MS; the workspace is
busy — marked, its editor read-only, its buttons disabled, the element under the pointer the
workspace itself with the busy cursor —, a real click on Do it and typed text change nothing, the
browser answers (Kernel-Numbers and Integer selected, the class shown), the processes view answers
and lists the tab's own evaluation with its Cancel… (<name>.png), the inspector is busy too, and once
the answer is shown the workspace reacts again (`busy.ok`). Cancel (--cancel-evaluation): two tabs;
the first keeps an OrderedCollection in its Inspector and starts an evaluation that holds
CANCELLED_HOLD_MS; Cancel… on its own evaluation's row in its Processes view (the confirmation
accepted and read) ends it: the workspace says it was cancelled and reacts, the session goes on —
the same number, the object still inspectable, `3 + 4` answering 7 —; then the first starts another
such evaluation and the second tab's Processes view lists it as session <n>'s evaluation
(<name>-other.png) and cancels it: the first tab's workspace says so, its session goes on (`6 * 7`
answering 42), the second's too, and no evaluation is left listed (`cancel_evaluation.ok`). Takeover
(--takeover): the first tab types text; the page is opened again from it with a user gesture
(window.open, which copies the tab's sessionStorage as Chrome's Duplicate tab does): the new tab
reattaches to the session — resumed, the same number, the text copied —, the first shows the
notice that its session continues in another tab and stays so, not reconnecting by itself
(<name>.png), while the new tab answers; Take it back in the first tab attaches it again and the
new tab is taken over (<name>-back.png); New session in the new tab gives it a session of its own,
the first keeping its (`takeover.ok`).

The 0.1.x cuts and the Workers column (ADR-022 J row 9, the owner's decision D43; slice WS-E9.2).
Cancel (--cancel; the leg D37 cut from 0.1): two tabs; the first starts an evaluation that would hold
CANCELLED_HOLD_MS, and the second tab's Processes view lists the first's front process `session <n>`
with its Cancel… (server.cancelConnection), clicked, the confirmation accepted and read: the first
tab's session ends with its evaluation — its workspace says so —, the tab reconnects to a new session
(another number, not resumed), which answers `3 + 4`, and the second tab's session goes on and lists
`session <n>` no more (`cancel.ok`). Workers (--workers), against a server under the parallel
executor (`manytalk serve --parallel`; tools/browser_legs.py starts this leg's server so): the first
tab evaluates a parallelCollect: over one member fewer than the server's workers, each member named
`workers check <i>` and busy for WORKERS_BUSY_MS without a wait; the second tab's Processes view is
read until one reading holds every check of assess_workers — the line "Workers: B of T busy" over the
parallel executor, the Workers column after Steps, the evaluation's row (the first tab's evaluator's
turn, waiting on its operation) counting as many workers as members run and its parts the members
alone, each running member listed with its name and steps and one worker of its own, busy above the
evaluation's count —; the screenshot; the evaluation answers (`workers.ok`; `workers.complete` false
with a note against a server under the reference executor).

The System reporter (--system; slice WS-E10.2): one tab opens the System view with a real click on
its main-menu item — and checks that the menu reaches it from the keyboard too (ArrowRight from the
Inspector) —, refreshes it and reads its five sections, each under the diagnostics badge: the
options in effect (the executor, the seed, the copy threads in force, the compaction setting, the
heap's ceiling with its MiB), the heap now (live, threshold, touched words, the pauses and their
share), the count-up and the counts, Level 0's part shown exactly when the session runs a Level 0
form. Collect garbage, pressed for real, adds a collection and shows its pause and the heap before
and after; Collect garbage, compacting adds a compaction (disabled with its reason under
`--gc-compact never`). The tunables are applied through their rows for real: the copy threads set
to 2 and back (or, where a seed must repeat, the row's reason shown and Apply disabled), 0 refused
by the page and a count above the row's maximum refused by the image itself (`refused`, naming the
processors), the value in force unchanged, the compaction setting to always and back to auto, and
never — which a fresh server's small heap holds, so the image must take it: the compacting button
then disabled with its reason — and set back. The view settings — auto-refresh, its interval, a
section hidden — survive a reload of the tab (sessionStorage). Screenshots of the view
(<name>.png) and of its tunables (<name>-tunables.png); `system.ok` summarises the checks.

An evaluation that waits at its error (--wait; the administrator's decisions D243 and D267): two tabs.
Without the workspace's box "Wait at errors" the request, its answer and the page are as ever. With it:
each choice (a value typed in, the Inspector's object, restarts with their arguments, the message sent
again once its method is written in the Browser, giving up), a refused entry, two waits in one
evaluation, Print it and Inspect it, a reload, an evaluation that runs on after the choice, a lost
connection, the ends without a choice (the time, set to 2 s, and a cancel from the second tab), what
the other views say meanwhile and the notice that leads back, the keyboard alone, and the look at 1,280
and at 400 pixels, light and dark (<name>-light-1280.png and its like, <name>-browser.png). The leg
writes a method and changes the limit for a while: a throw-away server (`wait.ok`).

Chrome is expected at CHROME; the DevTools port is PORT (MT_DEVTOOLS_PORT, default 9333): the
check refuses to start while something listens there already — another check's browser —, so that
it never drives or closes a browser it did not start; a throw-away profile is used. On Windows
(ADR-024 C.2, item 3; slice WS-N1.2) the browser is Microsoft Edge, Windows' own, or Google Chrome,
both of which speak the DevTools protocol; MT_BROWSER names another on any platform. The browser
starts as a process tree (tools/proctree.py: a process group on POSIX, a Job Object on Windows),
which a browser left running after its leg is stopped with, and its throw-away profile is removed
once every process of the tree has ended — a browser's child that outlives it keeps the profile
locked on Windows.
"""
import base64, json, os, re, shutil, socket, struct, subprocess, sys, tempfile, threading, time, urllib.parse, urllib.request
from http.client import HTTPConnection
from http.server import BaseHTTPRequestHandler
from socketserver import ThreadingTCPServer

import proctree

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
# ADR-024 C.2, item 3: the browsers looked for on Windows, in this order (Edge first: Windows' own).
WINDOWS_BROWSERS = (r"%ProgramFiles(x86)%\Microsoft\Edge\Application\msedge.exe",
                    r"%ProgramFiles%\Microsoft\Edge\Application\msedge.exe",
                    r"%ProgramFiles%\Google\Chrome\Application\chrome.exe",
                    r"%LocalAppData%\Google\Chrome\Application\chrome.exe")
PORT = int(os.environ.get("MT_DEVTOOLS_PORT", "9333"))

def browser_path(windows=proctree.WINDOWS, environ=os.environ, exists=os.path.isfile):
    """The browser the check drives: MT_BROWSER where set; on Windows the first of WINDOWS_BROWSERS
    that exists (Edge's path where none does, so that the failure names it); CHROME elsewhere."""
    if environ.get("MT_BROWSER"):
        return environ["MT_BROWSER"]
    if not windows:
        return CHROME
    expand = lambda path: re.sub(r"%([^%]+)%", lambda m: environ.get(m.group(1), m.group(0)), path)
    candidates = [expand(path) for path in WINDOWS_BROWSERS]
    return next((path for path in candidates if exists(path)), candidates[0])

def remove_profile(profile, seconds=10.0):
    """Removes the throw-away profile, retrying while Windows keeps a file of it open after the
    browser's tree has ended (a scanner or the browser's last child closing its handles)."""
    deadline = time.monotonic() + seconds
    while True:
        shutil.rmtree(profile, ignore_errors=True)
        if not os.path.exists(profile) or time.monotonic() >= deadline:
            return
        time.sleep(0.2)

class WebSocketClient:
    def __init__(self, url):
        assert url.startswith("ws://")
        rest = url[5:]
        hostport, _, path = rest.partition("/")
        host, _, port = hostport.partition(":")
        self.sock = socket.create_connection((host, int(port or 80)), timeout=30)
        key = base64.b64encode(os.urandom(16)).decode()
        req = (f"GET /{path} HTTP/1.1\r\nHost: {hostport}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
               f"Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n")
        self.sock.sendall(req.encode())
        head = b""
        while b"\r\n\r\n" not in head:
            chunk = self.sock.recv(4096)
            if not chunk:
                raise RuntimeError("handshake closed")
            head += chunk
        status = head.split(b"\r\n", 1)[0]
        if b" 101 " not in status:
            raise RuntimeError(f"handshake failed: {status!r}")
        self.buf = head.split(b"\r\n\r\n", 1)[1]

    def _exact(self, n):
        while len(self.buf) < n:
            chunk = self.sock.recv(65536)
            if not chunk:
                raise RuntimeError("socket closed")
            self.buf += chunk
        out, self.buf = self.buf[:n], self.buf[n:]
        return out

    def send_text(self, text):
        payload = text.encode()
        header = bytearray([0x81])
        n = len(payload)
        if n < 126:
            header.append(0x80 | n)
        elif n < 65536:
            header.append(0x80 | 126); header += struct.pack(">H", n)
        else:
            header.append(0x80 | 127); header += struct.pack(">Q", n)
        mask = os.urandom(4)
        header += mask
        masked = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
        self.sock.sendall(bytes(header) + masked)

    def recv_text(self):
        fragments = b""
        while True:
            b0, b1 = self._exact(2)
            fin, opcode = b0 & 0x80, b0 & 0x0F
            n = b1 & 0x7F
            if n == 126:
                n = struct.unpack(">H", self._exact(2))[0]
            elif n == 127:
                n = struct.unpack(">Q", self._exact(8))[0]
            if b1 & 0x80:
                mask = self._exact(4)
                data = bytes(b ^ mask[i % 4] for i, b in enumerate(self._exact(n)))
            else:
                data = self._exact(n)
            if opcode == 0x9:  # ping -> pong
                self.sock.sendall(bytes([0x8A, 0x80]) + b"\x00\x00\x00\x00")
                continue
            if opcode == 0x8:
                raise RuntimeError("closed by peer")
            if opcode in (0x1, 0x0):
                fragments += data
                if fin:
                    return fragments.decode()
            # binary / pong frames ignored

class Cdp:
    def __init__(self, url):
        self.ws = WebSocketClient(url)
        self.next_id = 1
        self.events = []

    def call(self, method, **params):
        msg_id = self.next_id; self.next_id += 1
        self.ws.send_text(json.dumps({"id": msg_id, "method": method, "params": params}))
        while True:
            msg = json.loads(self.ws.recv_text())
            if msg.get("id") == msg_id:
                if "error" in msg:
                    raise RuntimeError(f"{method}: {msg['error']}")
                return msg.get("result", {})
            if "method" in msg:
                self.events.append(msg)

    def evaluate(self, expression, await_promise=False):
        result = self.call("Runtime.evaluate", expression=expression, awaitPromise=await_promise, returnByValue=True)
        if "exceptionDetails" in result:
            raise RuntimeError(f"evaluate failed: {result['exceptionDetails'].get('text')} {result['result'].get('description')}")
        return result["result"].get("value")

    def drain(self, seconds):
        self.ws.sock.settimeout(seconds)
        try:
            while True:
                msg = json.loads(self.ws.recv_text())
                if "method" in msg:
                    self.events.append(msg)
        except (socket.timeout, TimeoutError):
            pass
        finally:
            self.ws.sock.settimeout(30)

def wait_until(cdp, expression, seconds=10.0):
    """Polls the JavaScript expression until it is truthy; answers its value (None on timeout)."""
    deadline = time.time() + seconds
    while time.time() < deadline:
        value = cdp.evaluate(expression)
        if value:
            return value
        time.sleep(0.1)
    return None

def click_element(cdp, selector_js, count=1):
    """Clicks the centre of the element the JavaScript expression answers, through input events; `count`
    is which click in a row it is, 2 for a double click's second."""
    rect = json.loads(cdp.evaluate(f"""
      (() => {{ const el = {selector_js}; if (!el) return 'null';
               el.scrollIntoView({{block: 'nearest'}});
               const r = el.getBoundingClientRect();
               return JSON.stringify({{x: r.x + r.width / 2, y: r.y + r.height / 2, w: r.width, h: r.height}}); }})()
    """))
    if rect is None or rect["w"] == 0:
        raise RuntimeError(f"nothing to click for {selector_js}")
    for kind in ("mousePressed", "mouseReleased"):
        cdp.call("Input.dispatchMouseEvent", type=kind, x=rect["x"], y=rect["y"], button="left", clickCount=count)

def select_in_browser(cdp, list_name, value):
    """Waits for the list item and clicks it (a DOM click on the <li>); answers the pane state."""
    item = f"document.querySelector('mt-browser .mt-list[data-list=\"{list_name}\"] .mt-list-item[data-value=\"{value}\"]')"
    if wait_until(cdp, f"!!{item}") is None:
        raise RuntimeError(f"{value} never appeared in the {list_name} list")
    cdp.evaluate(f"{item}.click()")
    wait_until(cdp, f"{item}.getAttribute('aria-selected') === 'true' && document.querySelector('mt-browser .mt-browser-status').dataset.kind !== 'busy'")

def browser_pane(cdp):
    """The source pane: the heading, the text (the method editor's while a method is shown, the
    class pane's header while a class is — since the editing half of M7 —, the read-only pane's
    otherwise), its kind, the status and the list counts."""
    return json.loads(cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser');
               const editor = b.querySelector('.mt-browser-editor');
               const classPane = b.querySelector('.mt-browser-classpane');
               const pre = b.querySelector('.mt-browser-text');
               return JSON.stringify({ heading: b.querySelector('.mt-browser-heading').textContent,
                                       text: editor && !editor.hidden ? editor.value
                                             : classPane && !classPane.hidden ? b.querySelector('.mt-browser-header').value
                                             : pre.textContent,
                                       kind: pre.dataset.kind,
                                       status: b.querySelector('.mt-browser-status').textContent,
                                       counts: [...b.querySelectorAll('.mt-list[data-list]')].map(l => Number(l.dataset.count || 0)) }); })()
    """))

SHOWN_HEADER = ("(() => { const pane = document.querySelector('mt-browser .mt-browser-classpane'); "
                "return pane && !pane.hidden ? document.querySelector('mt-browser .mt-browser-header').value : ''; })()")

def run_browser_steps(cdp, summary):
    # the Browser menu item, through a real click
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"browser\"]')")
    wait_until(cdp, "document.querySelector('.mt-menu [aria-selected=\"true\"]').dataset.view === 'browser' && !document.getElementById('view-browser').hidden")
    result = {"view": cdp.evaluate("document.querySelector('.mt-menu [aria-selected=\"true\"]').dataset.view")}
    select_in_browser(cdp, "packages", "Kernel-Numbers")
    select_in_browser(cdp, "classes", "Integer")
    wait_until(cdp, f"{SHOWN_HEADER}.includes('#name : #Integer')")
    pane = browser_pane(cdp)
    result["definition_head"] = pane["text"][:80]
    result["definition_ok"] = "#name : #Integer" in pane["text"] and "#superclass : #Number" in pane["text"]
    result["class_heading"] = pane["heading"]
    select_in_browser(cdp, "protocols", "arithmetic")
    select_in_browser(cdp, "selectors", "+")
    wait_until(cdp, "document.querySelector('mt-browser .mt-browser-text').dataset.kind === 'method'")
    pane = browser_pane(cdp)
    result["method_heading"] = pane["heading"]
    result["source_head"] = pane["text"][:60]
    result["source_ok"] = pane["text"].startswith("+ aNumber") and "integerArithmetic" in pane["text"]
    result["heading_ok"] = "Integer >> +" in pane["heading"] and "arithmetic" in pane["heading"]
    result["list_counts"] = pane["counts"]
    result["selection"] = json.loads(cdp.evaluate("JSON.stringify(document.querySelector('mt-browser').selection)"))
    result["remembered_view"] = cdp.evaluate("sessionStorage.getItem('manytalk.view')")
    summary["browser"] = result

def refresh_processes(cdp):
    """Opens the Processes view (a real click on the menu item) and clicks Refresh; waits for the
    refresh to finish."""
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"processes\"]')")
    wait_until(cdp, "!document.getElementById('view-processes').hidden")
    click_element(cdp, "[...document.querySelectorAll('mt-processes button')].find(b => b.textContent === 'Refresh')")
    wait_until(cdp, "document.querySelector('mt-processes .mt-processes-status').dataset.kind !== 'busy'", 10.0)

def actors_view(cdp):
    """The Actors section as the processes tool shows it."""
    return json.loads(cdp.evaluate("""
      (() => { const p = document.querySelector('mt-processes');
               return JSON.stringify({ actors: p.actors, chains: p.waitChains, totals: p.actorTotals,
                                       note: p.querySelector('.mt-actors-count').textContent,
                                       section: !!p.querySelector('.mt-actors .mt-actors-table'),
                                       rows: Number(p.querySelector('.mt-actors-rows').dataset.count),
                                       highlightedRows: p.querySelectorAll('.mt-actors-rows tr[data-cycle="true"]').length,
                                       highlightedChains: p.querySelectorAll('.mt-chain[data-cycle="true"]').length,
                                       chainTexts: [...p.querySelectorAll('.mt-chain')].map(c => c.textContent),
                                       problem: p.querySelector('.mt-actors-problem').hidden ? null : p.querySelector('.mt-actors-problem').textContent }); })()
    """))

def run_actor_steps(cdp, summary):
    """The Actors section of the processes tool (ADR-017 J): the system services and the listener
    actor are listed, the wait chains list is there, and the totals count the reclaimed actors and
    name the capacity (M4 slice 0)."""
    refresh_processes(cdp)
    wait_until(cdp, "Number(document.querySelector('mt-processes .mt-actors-rows').dataset.count) > 0", 10.0)
    view = actors_view(cdp)
    names = [a["name"] for a in view["actors"]]
    expected = ["Transcript", "SystemChangeNotifier", "web server"]
    totals = view["totals"] or {}
    counted = (isinstance(totals.get("reclaimed"), int) and totals["reclaimed"] >= 0
               and isinstance(totals.get("capacity"), int) and totals["capacity"] >= len(names)
               and "reclaimed" in view["note"])
    summary["actors"] = {
        "names": names,
        "section": view["section"],
        "chains": len(view["chains"]),
        "totals": totals,
        "note": view["note"],
        "problem": view["problem"],
        "ok": view["section"] and all(name in names for name in expected) and counted
              and view["problem"] is None,
    }

def run_steps(cdp, summary):
    # 0. the page opens on the Browser; switch to the Workspace view through a real menu click
    summary["initial_view"] = cdp.evaluate("(document.querySelector('.mt-menu [aria-selected=\"true\"]') || {}).dataset?.view ?? null")
    first_pane = "document.querySelector('mt-browser .mt-browser-text').textContent"
    wait_until(cdp, first_pane + ".includes('packages.')", 10.0)
    begin = cdp.evaluate(first_pane)
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"workspace\"]')")
    wait_until(cdp, "!document.getElementById('view-workspace').hidden")
    summary["workspace_view"] = cdp.evaluate("document.querySelector('.mt-menu [aria-selected=\"true\"]').dataset.view")
    # 1. the component's own entry point, as the keyboard shortcut uses it
    summary["doIt"] = json.loads(cdp.evaluate("""
      (async () => {
        const ws = document.querySelector('mt-workspace');
        const ta = ws.querySelector('textarea');
        ta.value = "Transcript show: 'hi from the browser'; cr. 3 + 4";
        ta.focus(); ta.setSelectionRange(0, ta.value.length);
        await ws.doIt();
        const st = ws.querySelector('.mt-workspace-status');
        return JSON.stringify({ result: st.textContent, kind: st.dataset.kind });
      })()
    """, await_promise=True))
    # the transcript output arrives after the reply: Transcript service turn -> session queue
    wait_until(cdp, "document.querySelector('mt-transcript pre').textContent.includes('hi from the browser\\n')", 5.0)
    summary["doIt"]["transcript"] = cdp.evaluate("document.querySelector('mt-transcript pre').textContent")
    # the browser's line on where to begin is there until somebody has worked
    after = cdp.evaluate(first_pane)
    summary["begin"] = {"before": begin, "after": after,
                        "ok": "New here? Press Workspace" in begin and "packages." in after and "New here?" not in after}
    # 2. a real click on the "Do it" button through input events
    rect = json.loads(cdp.evaluate("""
      (() => { const ws = document.querySelector('mt-workspace');
               const ta = ws.querySelector('textarea');
               ta.value = '6 * 7'; ta.focus(); ta.setSelectionRange(0, ta.value.length);
               const b = [...ws.querySelectorAll('button')].find(b => b.textContent === 'Do it');
               const r = b.getBoundingClientRect();
               return JSON.stringify({x: r.x + r.width / 2, y: r.y + r.height / 2}); })()
    """))
    for kind in ("mousePressed", "mouseReleased"):
        cdp.call("Input.dispatchMouseEvent", type=kind, x=rect["x"], y=rect["y"], button="left", clickCount=1)
    time.sleep(0.8)
    summary["click"] = json.loads(cdp.evaluate("""
      (() => { const st = document.querySelector('mt-workspace .mt-workspace-status');
               return JSON.stringify({ result: st.textContent, kind: st.dataset.kind }); })()
    """))
    # 3. an evaluation error is reported, not fatal
    summary["error_case"] = json.loads(cdp.evaluate("""
      (async () => { const ws = document.querySelector('mt-workspace'); const ta = ws.querySelector('textarea');
                     ta.value = '1 / 0'; ta.setSelectionRange(0, ta.value.length); await ws.doIt();
                     await new Promise(r => setTimeout(r, 400));
                     const st = ws.querySelector('.mt-workspace-status');
                     return JSON.stringify({ result: st.textContent, kind: st.dataset.kind }); })()
    """, await_promise=True))
    # an example pasted with its answer in a comment: Print it where the cursor stands, after the comment
    summary["comment_line"] = comment_line_steps(cdp)
    # 4. the Actors section of the processes tool
    run_actor_steps(cdp, summary)
    # 5. the system browser: menu, lists and the source pane
    run_browser_steps(cdp, summary)
    # 6. the Approvals view (slice WS-MV3b; D142): a server without an MCP endpoint asks nothing
    run_approvals_steps(cdp, summary)
    # 7. what somebody typed before their first work in the page stays (the page is loaded again for it)
    summary["first_work"] = first_work_steps(cdp)

def comment_line_steps(cdp):
    """Print it without a selection, the cursor in a line that holds only comments: where that is an example's answer,
    "=> 70", or the last line of its paragraph, the lines above it are evaluated, up to an empty one. Where it heads the
    code below it, and below a method's header, nothing is evaluated, and the status line says to select. A comment
    with nothing above it, and a line with more than a comment, are evaluated alone."""
    example = '3 + 4\n\n| sum |\nsum := 50.\nsum + 20\n"=> 70"'
    out = {"wrong": []}
    for name, text, at, answer in (("example", example, len(example), "70"), ("alone", '3 + 4\n\n"a ""note"" alone"', 9, "nil"),
                                   ("more", '1 + 1\n"a" 3 + 4 "b"', 8, "7"), ("first", '3 + 4\n"=> 7"', 2, "7"),
                                   ("between", '3 + 4\n"=> 7"\n5 + 6', 9, "7"), ("last", '3 + 4\n"a sum"\n\n5 + 6', 9, "7"),
                                   ("two", '3 + 4\n"=> 7" "a sum"', 9, "7")):
        set_workspace_text(cdp, text, at, at)
        click_element(cdp, "[...document.querySelectorAll('mt-workspace button')].find(b => b.textContent === 'Print it')")
        wait_until(cdp, f"document.querySelector('mt-workspace textarea').value !== {json.dumps(text)}", 5.0)
        out[name] = cdp.evaluate("document.querySelector('mt-workspace textarea').value")
        end = text.find("\n", at)
        end = len(text) if end < 0 else end
        if out[name] != f"{text[:end]} {answer}{text[end:]}":
            out["wrong"].append(name)
    for name, text, at in (("heads", '1 + 1\n"and now"\n3 + 4', 9), ("method", 'balance\n\t"Answer it."\n\n\t^ 3', 12)):
        for button in ("Do it", "Print it", "Inspect it"):
            set_workspace_text(cdp, "0", 0, 0)
            run_doit(cdp, "0")
            set_workspace_text(cdp, text, at, at)
            click_element(cdp, f"[...document.querySelectorAll('mt-workspace button')].find(b => b.textContent === '{button}')")
            said = wait_until(cdp, "document.querySelector('mt-workspace .mt-workspace-status').textContent.endsWith('Select what to evaluate.')", 5.0)
            if not said or cdp.evaluate("document.querySelector('mt-workspace textarea').value") != text:
                out["wrong"].append(f"{name}, {button}")
    out["ok"] = out["wrong"] == []
    return out

def first_work_steps(cdp):
    """The line on where to begin goes as somebody first works, and only the line: a form that is open by
    then stays, with what was typed. Three first works, each in a page loaded as if nobody had worked: a
    New package… whose Define is refused, a New method… whose Save does not compile (its class found by
    Find class…, so that no list's pane came between), and an evaluation in the Workspace beside an open
    New package…. And a refused Save says that nothing was saved."""
    text_pane = "document.querySelector('mt-browser .mt-browser-text')"
    package_pane = "document.querySelector('mt-browser .mt-browser-packagepane')"
    worked = "localStorage.getItem('manytalk.worked') !== null"
    typed = {"name": "First-Work", "requires": "Kernel-Stream"}
    value_class = "ToolSessionValueFixture"

    def begin_anew():
        # Forgotten: the work, and the browser's selection and unsaved texts, which the page that goes
        # would write once more.
        cdp.evaluate("""
          (() => { localStorage.removeItem('manytalk.worked');
                   Object.keys(sessionStorage).filter((key) => key.startsWith('manytalk.browser')).forEach((key) => sessionStorage.removeItem(key));
                   Storage.prototype.setItem = () => {}; return 'forgotten'; })()
        """)
        reload_page(cdp)
        show_browser(cdp)
        if not wait_until(cdp, f"!{text_pane}.hidden && {text_pane}.textContent.includes('New here?')", 15.0):
            raise RuntimeError("no line on where to begin after the page was loaded anew")

    def type_package():
        choose_menu(cdp, "packages", "New package…")
        wait_until(cdp, f"!{package_pane}.hidden", 5.0)
        cdp.evaluate(f"{package_pane}.querySelector('.mt-browser-package-name').value = {json.dumps(typed['name'])}; "
                     f"{package_pane}.querySelector('.mt-browser-package-requires').value = {json.dumps(typed['requires'])}; 'typed'")

    def package_kept():
        if not wait_until(cdp, worked, 10.0):
            return {"ok": False, "why": "the page noted no work"}
        cdp.drain(0.5)
        state = json.loads(cdp.evaluate(f"""
          JSON.stringify({{ shown: !{package_pane}.hidden, line: !{text_pane}.hidden,
                           name: {package_pane}.querySelector('.mt-browser-package-name').value,
                           requires: {package_pane}.querySelector('.mt-browser-package-requires').value,
                           status: document.querySelector('mt-browser .mt-browser-status').textContent }})"""))
        state["ok"] = state["shown"] and not state["line"] and state["name"] == typed["name"] and state["requires"] == typed["requires"]
        return state

    result = {}
    begin_anew()
    type_package()
    click_element(cdp, pane_button("packagepane", "Define"))
    result["refused_package"] = package_kept()
    result["refused_package"]["ok"] = result["refused_package"]["ok"] and "Kernel-Stream" in result["refused_package"]["status"]

    begin_anew()
    choose_menu(cdp, "packages", "Find class…")
    wait_until(cdp, "document.querySelector('mt-browser').dialog !== null", 5.0)
    type_text(cdp, value_class)
    dialog_settled(cdp)
    for _ in range([row["name"] for row in menus_state(cdp)["dialogRows"]].index(value_class)):
        press_key(cdp, "ArrowDown", "ArrowDown", 40, modifiers=0)
    press_key(cdp, "Enter", "Enter", 13, modifiers=0)
    browser_idle(cdp, f"document.querySelector('mt-browser').selection.klass === {json.dumps(value_class)}")
    choose_menu(cdp, "selectors", "New method…")
    wait_until(cdp, "document.querySelector('mt-browser').editing !== null && !document.querySelector('mt-browser .mt-browser-editor').hidden", 5.0)
    source = broken_method_source("First")
    set_editor(cdp, source)
    click_element(cdp, browser_button("Save"))
    noted = bool(wait_until(cdp, worked, 10.0))
    cdp.drain(0.5)
    state = editor_state(cdp)
    result["broken_method"] = {"shown": state["editorShown"], "source": state["source"], "marker": state["marker"], "noted": noted,
                               "ok": noted and state["editorShown"] and state["source"].startswith(source.split("\n")[0])
                                     and "undeclared variable bar" in state["source"] + (state["marker"] or "")}

    # In the same pane a save that is refused before effect: a value class has no = of its own (§1.10).
    set_editor(cdp, "= anObject\n\t^ true", select_all=True)
    click_element(cdp, browser_button("Save"))
    wait_until(cdp, "document.querySelector('mt-browser .mt-browser-status').textContent.includes('ProtectedSemanticsError')", 10.0)
    state = editor_state(cdp)
    result["refused_method"] = {"status": state["status"], "tag": state["statusTag"],
                                "ok": state["status"].startswith("Not saved: ProtectedSemanticsError")}

    begin_anew()
    type_package()
    show_workspace(cdp)
    cdp.evaluate("""
      (async () => { const ws = document.querySelector('mt-workspace'); const ta = ws.querySelector('textarea');
                     ta.value = '3 + 4'; ta.focus(); ta.setSelectionRange(0, ta.value.length); await ws.doIt(); return 'done'; })()
    """, await_promise=True)
    show_browser(cdp)
    result["evaluation_beside"] = package_kept()
    result["ok"] = all(each["ok"] for each in result.values())
    return result

def run_approvals_steps(cdp, summary):
    """The Approvals view through a real click on its menu item (slice WS-MV3b; ADR-035 K.4 item 6
    as amended, D142): shown, its list saying that nothing waits, the banner over the tools hidden
    and the menu item without a count — a plain serve asks no approval —, and since slice WS-MV7
    (D145) no standing grant listed, the grants' heading hidden."""
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"approvals\"]')")
    wait_until(cdp, "!document.getElementById('view-approvals').hidden && document.querySelector('mt-approvals .mt-approvals-empty') !== null")
    result = json.loads(cdp.evaluate("""
      (() => JSON.stringify({ shown: !document.getElementById('view-approvals').hidden,
                              empty: (document.querySelector('mt-approvals .mt-approvals-empty') || {}).textContent || null,
                              banner_hidden: document.getElementById('approvals-banner').hidden,
                              menu: document.getElementById('menu-approvals').textContent,
                              pending: document.querySelector('mt-approvals').shown.length,
                              grants: document.querySelector('mt-approvals').shownGrants.length,
                              grants_hidden: document.querySelector('mt-approvals .mt-approvals-grants-heading').hidden }))()
    """))
    result["ok"] = (result["shown"] and result["empty"] == "Nothing waits for your approval."
                    and result["banner_hidden"] is True and result["menu"] == "Approvals" and result["pending"] == 0
                    and result["grants"] == 0 and result["grants_hidden"] is True)
    summary["approvals"] = result

def wait_for_devtools():
    deadline = time.time() + 20
    while True:
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{PORT}/json/version", timeout=2) as r:
                json.load(r); return
        except Exception:
            if time.time() > deadline:
                raise RuntimeError("chrome did not expose the devtools port")
            time.sleep(0.25)

def open_tab(page_url):
    """Opens page_url in a new tab and answers a Cdp session on it with the domains enabled."""
    conn = HTTPConnection("127.0.0.1", PORT, timeout=10)
    conn.request("PUT", "/json/new?" + page_url)
    resp = conn.getresponse()
    body = resp.read()
    if resp.status != 200:
        raise RuntimeError(f"/json/new -> {resp.status}: {body[:200]!r}")
    target = json.loads(body)
    cdp = Cdp(target["webSocketDebuggerUrl"])
    cdp.call("Runtime.enable"); cdp.call("Log.enable"); cdp.call("Page.enable")
    return cdp

ELEMENTS = ["mt-transcript", "mt-workspace", "mt-browser", "mt-changes", "mt-processes", "mt-regions", "mt-inspector",
            "mt-system", "mt-approvals"]

def wait_connected(cdp, seconds=15):
    """Polls the page's status element until it reports connected, then waits until every tool
    element is defined — the tool modules load beside the WebSocket (each asset is one request
    to the image's server), so the page may connect before a later module has run and a view be
    clicked before its element exists; answers the last state seen."""
    state = None
    deadline = time.time() + seconds
    while time.time() < deadline:
        try:
            state = cdp.evaluate("(document.getElementById('status') || {}).dataset?.state ?? null")
        except RuntimeError:
            state = None
        if state == "connected":
            break
        time.sleep(0.3)
    if state == "connected":
        wait_until(cdp, "%s.every((name) => customElements.get(name) !== undefined)" % json.dumps(ELEMENTS), seconds)
    return state

def redact_token(text):
    """`text` with the value of every `token=` parameter replaced by `<redacted>` (the session
    token of `manytalk serve`'s page URL; ADR-028 O.4 item 8): a report names a URL, never the
    token in it."""
    return re.sub(r"(token=)[^&#\s\"']*", r"\1<redacted>", text)

def resource_of(url):
    """The path and query of a resource's URL, its token redacted (ADR-028 O.4 item 8): what a
    report of a resource that failed to load names — `/mt-processes.js`, not the scheme and the
    host, which are the page's."""
    parts = urllib.parse.urlsplit(url)
    if not parts.scheme:
        return redact_token(url)
    return redact_token(parts.path + ("?" + parts.query if parts.query else ""))

def problems_of_events(events):
    """The console problems among DevTools events: exceptions, console errors and warnings, and
    log entries of level error or warning; since slice WS-K12 (ADR-028 O.4 item 8) a log entry
    with a URL — a resource that failed to load — names the resource's path, and every problem
    has its token redacted."""
    problems = []
    for ev in events:
        m = ev["method"]
        if m == "Runtime.exceptionThrown":
            problems.append("exception: " + ev["params"]["exceptionDetails"].get("text", ""))
        elif m == "Runtime.consoleAPICalled" and ev["params"]["type"] in ("error", "warning"):
            problems.append("console." + ev["params"]["type"] + ": " + " ".join(str(a.get("value", a.get("description"))) for a in ev["params"]["args"]))
        elif m == "Log.entryAdded" and ev["params"]["entry"]["level"] in ("error", "warning"):
            entry = ev["params"]["entry"]
            problem = "log." + entry["level"] + ": " + entry["text"]
            if entry.get("url"):
                problem += " (" + resource_of(entry["url"]) + ")"
            problems.append(problem)
    return [redact_token(problem) for problem in problems]

def problems_of(cdp):
    return problems_of_events(cdp.events)

def early_problems_of(events):
    """The raw events of the console problems seen while the page loaded, each as JSON cut at 300
    characters, its token redacted (ADR-028 O.4 item 8)."""
    return [redact_token(json.dumps(e))[:300] for e in events if e["method"] in ("Runtime.exceptionThrown", "Log.entryAdded") or (e["method"] == "Runtime.consoleAPICalled" and e["params"]["type"] in ("error", "warning"))]

def screenshot(cdp, shot_path):
    # ADR-024 (slice WS-N2.1): on Windows headless Edge draws no frame for a tab that another tab
    # covers, and Page.captureScreenshot waits for one until the DevTools socket's 30 s pass; the
    # --regions, --edit and --takeover legs shoot a tab the other covers. So the tab comes to the
    # front first there; macOS's legs shoot as they did.
    if proctree.WINDOWS:
        cdp.call("Page.bringToFront")
    shot = cdp.call("Page.captureScreenshot", format="png")
    with open(shot_path, "wb") as f:
        f.write(base64.b64decode(shot["data"]))

def single_tab(page_url, shot_path):
    """The default check: one tab through the workspace, the transcript and the browser."""
    summary = {}
    cdp = open_tab(page_url)
    summary["connection_state"] = wait_connected(cdp)
    summary["status_text"] = cdp.evaluate("document.getElementById('status').textContent")
    summary["title"] = cdp.evaluate("document.title")
    summary["dom"] = json.loads(cdp.evaluate("""
      JSON.stringify({
        defined: [customElements.get('mt-workspace') != null, customElements.get('mt-transcript') != null,
                  customElements.get('mt-browser') != null, customElements.get('mt-processes') != null,
                  customElements.get('mt-regions') != null],
        browser: !!document.querySelector('mt-browser .mt-browser-text'),
        menu: [...document.querySelectorAll('.mt-menu [role="tab"]')].map(b => b.dataset.view),
        workspace: !!document.querySelector('mt-workspace'),
        textarea: !!document.querySelector('mt-workspace textarea'),
        workspaceStatus: !!document.querySelector('mt-workspace .mt-workspace-status'),
        transcript: !!document.querySelector('mt-transcript'),
        transcriptPre: !!document.querySelector('mt-transcript pre'),
        transcriptHtml: (document.querySelector('mt-transcript') || {}).innerHTML?.slice(0, 200) ?? null,
        processes: !!document.querySelector('mt-processes .mt-table'),
        scripts: [...document.scripts].map(s => s.src)
      })"""))
    cdp.drain(0.5)
    summary["early_problems"] = early_problems_of(cdp.events)
    try:
        run_steps(cdp, summary)
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        summary["error"] = str(e)
    summary["connection_state_after"] = cdp.evaluate("document.getElementById('status').dataset.state")
    cdp.drain(1.0)
    screenshot(cdp, shot_path)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(cdp)
    try:
        cdp.call("Browser.close")
    except Exception:
        pass
    return summary

# Busy by the clock, not by a count of steps: compiled code runs any count in no time.
LONG_DOIT = (
    "| end | end := SystemClock monotonicMillis + 5000. "
    "[ SystemClock monotonicMillis < end ] whileTrue: [ 1 to: 1000 do: [ :i | i * i ] ]. 'long done'"
)

def show_workspace(cdp):
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"workspace\"]')")
    wait_until(cdp, "!document.getElementById('view-workspace').hidden")

def workspace_status(cdp):
    return json.loads(cdp.evaluate("""
      (() => { const st = document.querySelector('mt-workspace .mt-workspace-status');
               return JSON.stringify({ result: st.textContent, kind: st.dataset.kind }); })()
    """))

def two_tabs(page_url, shot_path):
    """The exit criterion of ADR-011 I for WS-E: two tabs evaluate concurrently and the
    processes tool, opened in the second, lists both connection tasks while the first is busy."""
    summary = {"two_tabs": {}}
    result = summary["two_tabs"]
    first = open_tab(page_url)
    result["first_state"] = wait_connected(first)
    second = open_tab(page_url)
    result["second_state"] = wait_connected(second)
    try:
        # 1. the first tab starts a long evaluation and does not wait for it
        show_workspace(first)
        first.evaluate("""
          (() => { const ws = document.querySelector('mt-workspace'); const ta = ws.querySelector('textarea');
                   ta.value = %s; ta.focus(); ta.setSelectionRange(0, ta.value.length);
                   ws.doIt(); return 'started'; })()
        """ % json.dumps(LONG_DOIT))
        started = time.time()
        wait_until(first, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind === 'busy'", 5.0)
        # 2. the second tab evaluates while the first is busy
        show_workspace(second)
        result["second_doIt"] = json.loads(second.evaluate("""
          (async () => { const ws = document.querySelector('mt-workspace'); const ta = ws.querySelector('textarea');
                         ta.value = '6 * 7'; ta.focus(); ta.setSelectionRange(0, ta.value.length); await ws.doIt();
                         const st = ws.querySelector('.mt-workspace-status');
                         return JSON.stringify({ result: st.textContent, kind: st.dataset.kind }); })()
        """, await_promise=True))
        result["second_answered_after_s"] = round(time.time() - started, 3)
        result["first_still_busy"] = workspace_status(first)["kind"] == "busy"
        # 3. the Processes view in the second tab, through real clicks on the menu item and Refresh
        click_element(second, "document.querySelector('.mt-menu [data-view=\"processes\"]')")
        wait_until(second, "!document.getElementById('view-processes').hidden")
        click_element(second, "[...document.querySelectorAll('mt-processes button')].find(b => b.textContent === 'Refresh')")
        wait_until(second, "document.querySelector('mt-processes .mt-processes-status').dataset.kind === 'idle' && Number(document.querySelector('mt-processes tbody').dataset.count) > 0", 10.0)
        rows = json.loads(second.evaluate("JSON.stringify(document.querySelector('mt-processes').processes)"))
        result["self_name"] = second.evaluate("document.querySelector('mt-processes').selfName")
        result["self_line"] = second.evaluate("document.querySelector('mt-processes .mt-processes-self').textContent")
        result["rows"] = rows
        # Each tab's session runs in a front process named session <n> (slice WS-E9.0); the first
        # tab's evaluation runs in a turn of its evaluator actor, a row with Cancel….
        connection_rows = [row for row in rows if re.fullmatch(r"session \d+", row["name"] or "")]
        result["connection_rows"] = len(connection_rows)
        result["self_row_marked"] = any(row["self"] for row in connection_rows)
        result["evaluation_rows"] = [row for row in rows if row.get("evaluation") == "other"]
        result["evaluation_listed"] = any(row.get("control") == "evaluation" for row in result["evaluation_rows"])
        result["acceptor_listed"] = any(row["name"] == "web server" for row in rows)
        # every process of a server started without --secondary-pool is in the default pool (§6.6)
        result["pools"] = sorted({row.get("pool") for row in rows}, key=str)
        result["kinds_labelled"] = json.loads(second.evaluate(
            "JSON.stringify([...document.querySelectorAll('mt-processes .mt-kind')].map(k => k.dataset.kind))"))
        result["ledger_keys"] = json.loads(second.evaluate(
            "JSON.stringify([...document.querySelectorAll('mt-processes .mt-processes-ledger dd')].map(d => d.dataset.key))"))
        # 4. the long evaluation finishes on its own connection
        finished = wait_until(first, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 180.0)
        result["first_doIt"] = workspace_status(first)
        result["first_answered_after_s"] = round(time.time() - started, 3) if finished else None
        result["ok"] = (result["second_doIt"]["kind"] == "result" and result["second_doIt"]["result"] == "42"
                        and result["first_still_busy"] and result["connection_rows"] >= 2 and result["self_row_marked"]
                        and result["evaluation_listed"]
                        and result["acceptor_listed"] and result["pools"] == ["default"]
                        and result["first_doIt"]["kind"] == "result"
                        and result["first_doIt"]["result"] == "'long done'")
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
    second.drain(1.0)
    first.drain(0.5)
    screenshot(second, shot_path)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(first) + problems_of(second)
    try:
        second.call("Browser.close")
    except Exception:
        pass
    return summary

def cycle_doit(suffix):
    """A workspace doit that spawns two ActorTestRecorder actors and starts the request cycle of
    F-34.3-114: A's turn requests B to ask A back while A's turn waits (§15.9.1)."""
    return ("| a b | "
            f"a := (Actor spawn: ActorTestRecorder with: (ActorSpec named: 'cycleA{suffix}')) reference. "
            f"b := (Actor spawn: ActorTestRecorder with: (ActorSpec named: 'cycleB{suffix}')) reference. "
            "a send: #relayTo: with: b. "
            "'cycle started'")

def actor_cycle(page_url, shot_path):
    """--actor-cycle: an actor wait cycle created from the workspace, shown highlighted in the
    Actors section of the processes tool (§31.1)."""
    summary = {"actor_cycle": {}}
    result = summary["actor_cycle"]
    cdp = open_tab(page_url)
    result["state"] = wait_connected(cdp)
    suffix = str(int(time.time()))
    names = [f"cycleA{suffix}", f"cycleB{suffix}"]
    try:
        show_workspace(cdp)
        result["doIt"] = json.loads(cdp.evaluate("""
          (async () => { const ws = document.querySelector('mt-workspace'); const ta = ws.querySelector('textarea');
                         ta.value = %s; ta.focus(); ta.setSelectionRange(0, ta.value.length); await ws.doIt();
                         const st = ws.querySelector('.mt-workspace-status');
                         return JSON.stringify({ result: st.textContent, kind: st.dataset.kind }); })()
        """ % json.dumps(cycle_doit(suffix)), await_promise=True))
        view = None
        deadline = time.time() + 20
        while time.time() < deadline:
            refresh_processes(cdp)
            view = actors_view(cdp)
            if any(chain["cycle"] for chain in view["chains"]):
                break
            time.sleep(0.3)
        cycle_chains = [chain for chain in view["chains"] if chain["cycle"]]
        marked = [a["name"] for a in view["actors"] if a["cycle"]]
        result["cycle_chains"] = len(cycle_chains)
        result["chain_texts"] = [text for text in view["chainTexts"] if "cycleA" in text or "cycleB" in text]
        result["marked_actors"] = marked
        result["highlighted_rows"] = view["highlightedRows"]
        result["highlighted_chains"] = view["highlightedChains"]
        result["ok"] = (result["doIt"]["kind"] == "result" and len(cycle_chains) >= 1
                        and all(name in marked for name in names)
                        and view["highlightedRows"] >= 2 and view["highlightedChains"] >= 1)
        cdp.evaluate("document.querySelector('mt-processes .mt-actors').scrollIntoView({block: 'start'})")
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
    cdp.drain(0.5)
    screenshot(cdp, shot_path)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(cdp)
    try:
        cdp.call("Browser.close")
    except Exception:
        pass
    return summary

# --regions (ADR-018 K) ------------------------------------------------------------------------

REGION_DOIT = ("| region box items | "
               "region := OwnedRegion create. "
               "box := region allocateDuring: [ Array new: 4 ]. "
               "items := region allocateDuring: [ Array new: 8 ]. "
               "region registerSubregionContaining: { box }. "
               "region registerRangeOf: items from: 1 length: 4. "
               "region")

def hold(variable, millis):
    """Statements that wait `millis` on the monotonic clock, yielding: a hold that ends on time in
    a served image under any clock (before WS-K3, `SystemClock sleepMillis:` there ended on the
    reference executor's virtual clock, advanced only while no service operation is pending)."""
    return (f"{variable} := SystemClock monotonicMillis + {millis}. "
            f"[ SystemClock monotonicMillis < {variable} ] whileTrue: [ Processor yield ]")

def lend_doit(holder):
    """The owner lends a subregion of a fresh region exclusively to a child of a task scope
    (ADR-018 B.3, `fork:under:` of WS-F3.6), which names itself `holder`, holds the lease for 3 s,
    returns it explicitly (`BorrowLease >> return`, B.6) and lives 3 s more. A scope that fails
    answers 'refused: <the cause's class>' — before WS-F3.6 the plan's request is refused with
    InvalidCapture, which the scope's boundary turns into a ScopeFailure whose cause it is."""
    return ("| region box footprint | "
            "region := OwnedRegion create. "
            "box := region allocateDuring: [ Array new: 4 ]. "
            "footprint := region registerSubregionContaining: { box }. "
            "[ TaskScope run: [ :scope | "
            "scope fork: [ :authority | | lent returned | "
            f"Processor activeProcess name: '{holder}'. "
            f"{hold('lent', 3000)}. "
            "authority leases do: [ :lease | lease return ]. "
            f"{hold('returned', 3000)} ] "
            "under: (BorrowRequest exclusive: footprint). "
            "scope join ]. "
            "'lent and returned' ] "
            "on: ScopeFailure "
            "do: [ :failure | 'refused: ', (failure cause ifNil: [ 'no cause' ] ifNotNil: [ :cause | cause class name asString ]) ]")

def scope_doit(holder):
    """A task scope whose one child, named `holder`, holds for 4 s: the round-1 stand-in for the
    lending doit (no plan with requests before WS-F3.6)."""
    return ("TaskScope run: [ :scope | "
            "scope fork: [ | until | "
            f"Processor activeProcess name: '{holder}'. "
            f"{hold('until', 4000)} ]. "
            "scope join ]. "
            "'scope held'")

SYNTHETIC_GRANTS = {
    "leases": {"total": 3, "byKind": {"allocation": 1, "exclusive": 1, "readOnly": 1}, "byClass": {"ordinary": 3},
               "byState": {"active": 3}, "byCoverage": {"fresh": 1, "range": 1, "subtree": 1},
               "byDepth": {"0": 2, "1": 1}, "maxDepth": 1,
               "records": [
                   {"kind": "allocation", "class": "ordinary", "state": "active", "holderPid": 9001,
                    "holderName": "synthetic grower", "depth": 0, "coverage": "fresh", "field7": 4096,
                    "field8": "region 77"},
                   {"kind": "exclusive", "class": "ordinary", "state": "active", "holderPid": 9002,
                    "holderName": None, "depth": 1, "coverage": "range"},
                   {"kind": "readOnly", "class": "ordinary", "state": "active", "holderPid": 9003,
                    "holderName": "synthetic reader", "depth": 0, "coverage": "subtree"}]},
    "scopes": {"total": 0, "byKind": {}, "byState": {}, "unsettled": 0, "records": []},
    "ledger": {"regions": 3, "leases": 3, "leasesCapacity": 16384, "scopes": 0, "aggregatesCapacity": 4096,
               "temporaryFootprints": 2, "count18": 5},
}

SYNTHETIC_REGIONS = {
    "kept": 4, "limit": 16,
    "regions": [{"id": 79, "kind": "actor", "sealed": False, "owner": True, "registrations": [], "grants": []},
                {"id": None, "kind": "shared", "sealed": False, "managed": False, "registrations": None,
                 "grants": None},
                {"id": 78, "kind": "shared", "sealed": False, "managed": True,
                 "registrations": [{"kind": "range", "valid": True, "first": 1, "length": 4, "target": "Array",
                                    "parts": None}],
                 "grants": [{"mode": "readOnly", "footprintKind": "range", "holderPid": 9003, "state": "active"}]},
                {"id": 77, "kind": "owned", "sealed": False, "owner": True,
                 "registrations": [{"kind": "subregion", "valid": True, "first": None, "length": None,
                                    "target": None, "parts": None}],
                 "grants": [{"mode": "exclusive", "footprintKind": "subregion", "holderPid": 9002, "state": "active"},
                            {"mode": "allocation", "footprintKind": "fresh", "holderPid": 9001, "state": "active",
                             "field5": 4096}]}],
}

def start_doit(cdp, source):
    """Starts an evaluation through the workspace component without waiting for its answer."""
    cdp.evaluate("""
      (() => { const ws = document.querySelector('mt-workspace'); const ta = ws.querySelector('textarea');
               ta.value = %s; ta.focus(); ta.setSelectionRange(0, ta.value.length);
               ws.doIt(); return 'started'; })()
    """ % json.dumps(source))
    wait_until(cdp, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind === 'busy'", 5.0)

def run_doit(cdp, source):
    """Evaluates through the workspace component and answers its status."""
    return json.loads(cdp.evaluate("""
      (async () => { const ws = document.querySelector('mt-workspace'); const ta = ws.querySelector('textarea');
                     ta.value = %s; ta.focus(); ta.setSelectionRange(0, ta.value.length); await ws.doIt();
                     const st = ws.querySelector('.mt-workspace-status');
                     return JSON.stringify({ result: st.textContent, kind: st.dataset.kind }); })()
    """ % json.dumps(source), await_promise=True))

def open_regions(cdp):
    """Opens the Regions view (a real click on the menu item) and clicks Refresh; waits for the
    refresh to finish."""
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"regions\"]')")
    wait_until(cdp, "!document.getElementById('view-regions').hidden")
    click_element(cdp, "[...document.querySelectorAll('mt-regions button')].find(b => b.textContent === 'Refresh')")
    wait_until(cdp, "document.querySelector('mt-regions .mt-processes-status').dataset.kind !== 'busy'", 10.0)

def regions_view(cdp, refresh=False):
    """The Regions view as the component shows it, after one more refresh when `refresh`."""
    return json.loads(cdp.evaluate("""
      (async () => { const r = document.querySelector('mt-regions');
                     if (%s) { await r.refresh(); }
                     const text = (selector) => (r.querySelector(selector) || {}).textContent ?? null;
                     return JSON.stringify({ selfName: r.selfName, evaluatorName: r.evaluatorName, regions: r.regions, leases: r.leases, scopes: r.scopes,
                                             groups: r.regionGroups,
                                             leaseTotals: r.leaseTotals, scopeTotals: r.scopeTotals, ledger: r.ledger,
                                             status: text('.mt-processes-status'),
                                             kinds: [...r.querySelectorAll('.mt-kind')].map(k => k.dataset.kind),
                                             cards: r.querySelectorAll('.mt-region').length,
                                             leaseRows: r.querySelectorAll('.mt-leases-table tbody tr').length,
                                             scopeRows: r.querySelectorAll('.mt-scopes-table tbody tr').length,
                                             notes: { regions: text('.mt-regions-count'), leases: text('.mt-leases-count'),
                                                      scopes: text('.mt-scopes-count') } }); })()
    """ % ("true" if refresh else "false"), await_promise=True))

def synthetic_rendering(cdp):
    """Renders SYNTHETIC_GRANTS and SYNTHETIC_REGIONS through the component's own refresh, the
    page's client stubbed for diag.grants and lifecycle.regions alone, and refreshes for real
    afterwards."""
    script = """
      (async () => {
        const { client } = await import('/web/app.js');
        const view = document.querySelector('mt-regions');
        const synthetic = { 'diag.grants': %s, 'lifecycle.regions': %s };
        const real = Object.getPrototypeOf(client).request;
        client.request = (op, args) => (op in synthetic ? Promise.resolve(synthetic[op]) : real.call(client, op, args));
        const texts = (table, selector) => (table ? [...table.querySelectorAll(selector)].map((cell) => cell.textContent) : []);
        try {
          await view.refresh();
          const table = view.querySelector('.mt-leases-table');
          const grants = view.querySelector('.mt-region[data-region-id="77"] .mt-grants');
          return JSON.stringify({
            rows: view.leases.length,
            kinds: view.leases.map((lease) => lease.kind),
            heads: texts(table, 'th'),
            extraHeads: texts(table, 'th.mt-table-extra'),
            cells: table ? [...table.querySelectorAll('tbody tr')].map((tr) => [...tr.children].map((td) => td.textContent)) : [],
            note: view.querySelector('.mt-leases-count').textContent,
            ledger: view.ledger,
            ledgerText: view.querySelector('.mt-regions-ledger').textContent,
            grantRows: grants ? grants.querySelectorAll('tbody tr').length : 0,
            grantExtraHeads: texts(grants, 'th.mt-table-extra'),
            grantModes: grants ? [...grants.querySelectorAll('tbody tr')].map((tr) => tr.dataset.mode) : [],
            regionSummary: (view.querySelector('.mt-region[data-region-id="77"] .mt-region-summary') || {}).textContent ?? null,
            groups: view.regionGroups,
            groupHeadings: texts(view, '.mt-regions-group-heading'),
            sharedNote: (view.querySelector('.mt-regions-group[data-kind="shared"] .mt-regions-group-note') || {}).textContent ?? null,
            sharedGrantPids: [...view.querySelectorAll('.mt-region[data-region-id="78"] .mt-grants tbody tr')].map((tr) => tr.dataset.holderPid),
            sharedSummary: (view.querySelector('.mt-region[data-region-id="78"] .mt-region-summary') || {}).textContent ?? null,
            elsewhere: [...view.querySelectorAll('.mt-region[data-kind="shared"][data-managed="false"]')].map((card) => card.textContent),
            regionsNote: view.querySelector('.mt-regions-count').textContent });
        } finally {
          delete client.request;
          await view.refresh();
        }
      })()
    """ % (json.dumps(SYNTHETIC_GRANTS), json.dumps(SYNTHETIC_REGIONS))
    shown = json.loads(cdp.evaluate(script, await_promise=True))
    first = shown["cells"][0] if shown["cells"] else []
    groups = {group["kind"]: group for group in shown["groups"]}
    ids = lambda kind: [card.get("regionId") for card in groups.get(kind, {}).get("cards", [])]
    shared_note = shown["sharedNote"] or ""
    shown["ok"] = (shown["rows"] == 3 and shown["kinds"] == ["allocation", "exclusive", "readOnly"]
                   and shown["extraHeads"] == ["field7", "field8"] and "4096" in first and "region 77" in first
                   and "9001 'synthetic grower'" in first and (shown["ledger"] or {}).get("temporaryFootprints") == 2
                   and "temporary footprints" in shown["ledgerText"] and "count18" in shown["ledgerText"]
                   and "3 live leases" in shown["note"]
                   and shown["grantRows"] == 2 and shown["grantExtraHeads"] == ["field5"]
                   and shown["grantModes"] == ["exclusive", "allocation"]
                   and "2 grants lent now" in (shown["regionSummary"] or "")
                   # each region in its kind's group, the known kinds first, an unknown kind after them
                   and [group["kind"] for group in shown["groups"]] == ["owned", "shared", "actor"]
                   and ids("owned") == ["77"] and ids("shared") == ["", "78"] and ids("actor") == ["79"]
                   and shown["groupHeadings"][:2] == ["Owned regions", "Shared regions"]
                   and "allocate" in shared_note and "read and write" in shared_note and "manager" in shared_note
                   and shown["sharedGrantPids"] == ["9003"] and "managed by this connection" in (shown["sharedSummary"] or "")
                   and "1 grant lent now" in (shown["sharedSummary"] or "")
                   and len(shown["elsewhere"]) == 1 and "managed elsewhere" in shown["elsewhere"][0]
                   and "1 owned, 2 shared, 1 actor" in shown["regionsNote"])
    return shown

def owned_scope(view, owner_name):
    """The scope row of the view owned by the task named owner_name, or None."""
    return next((s for s in view["scopes"] if s.get("ownerName") == owner_name and s.get("kind") == "scope"), None)

def held_lease(view, holder):
    """The lease row of the view held by the process named holder, or None."""
    return next((lease for lease in view["leases"] if lease.get("holderName") == holder), None)

def poll_view(cdp, predicate, seconds):
    """Refreshes the view until predicate(view) holds; answers (view, held)."""
    deadline = time.time() + seconds
    view = regions_view(cdp, refresh=True)
    while not predicate(view) and time.time() < deadline:
        time.sleep(0.2)
        view = regions_view(cdp, refresh=True)
    return view, predicate(view)

# The shared-region leg (ADR-019 J.9) ----------------------------------------------------------

def shared_region_doit(suffix):
    """A fresh shared region of ordinary objects (ADR-019 J.1; §4.14.5) with two objects allocated
    into it by selection (J.2), one registered as a subregion and four slots of the other as a
    range by its manager — this tab's connection task, which creates it (J.6) —, bound to the
    global `SharedRegionCheck<suffix>` so that the lending doit and the observer reach it, and
    answered: the session keeps it."""
    return ("| shared box counters | "
            "shared := SharedRegion create. "
            "box := shared allocateDuring: [ Array new: 4 ]. "
            "counters := shared allocateDuring: [ Array new: 8 ]. "
            "shared registerSubregionContaining: { box }. "
            "shared control registerRangeOf: counters from: 1 length: 4. "
            f"Smalltalk at: #SharedRegionCheck{suffix} put: shared. "
            "shared")

def shared_lend_doit(suffix, holder):
    """The manager lends the registered subregion of the shared region bound to
    `SharedRegionCheck<suffix>` exclusively to a child of a task scope (`fork:under:
    (BorrowRequest exclusive: footprint)`; ADR-019 J.6), which names itself `holder` and holds the
    lease for 4 s on the monotonic clock. While the child holds it, the doit takes the session's
    own lifecycle description of the region — `ToolSession >> regionsDescription` run in this
    task, the manager's, which is what lifecycle.regions answers: the tab's session serves no
    request while its evaluation runs — and answers it as JSON once the scope has joined."""
    return ("| shared footprint answer | "
            f"shared := Smalltalk at: #SharedRegionCheck{suffix}. "
            "footprint := shared registeredFootprints detect: [ :each | each kind == #subregion ]. "
            "answer := TaskScope run: [ :scope | | flag seen | "
            "flag := SharedStorage size: 1 initial: 0. "
            "scope fork: [ | until | "
            f"Processor activeProcess name: '{holder}'. "
            "flag at: 1 put: 1. "
            f"{hold('until', 4000)} ] "
            "under: (BorrowRequest exclusive: footprint). "
            "[ (flag at: 1) = 0 ] whileTrue: [ Processor yield ]. "
            "seen := (ToolSession on: nil) keepIfRegion: shared; regionsDescription. "
            "scope join. "
            "seen ]. "
            "Json render: answer")

def shared_regions_of(view):
    """The shared regions of a view's lifecycle part, newest first."""
    return [r for r in view["regions"] if r.get("kind") == "shared"]

def group_ids(view, kind):
    """The region ids of the cards in a view's group of `kind` ('' for a card without an id)."""
    group = next((g for g in view["groups"] if g["kind"] == kind), None)
    return None if group is None else [card.get("regionId") for card in group["cards"]]

def smalltalk_string(text):
    """The contents of a Smalltalk String's printString: the quotes stripped, doubled quotes undone."""
    if len(text) >= 2 and text[0] == "'" and text[-1] == "'":
        return text[1:-1].replace("''", "'")
    return text

def render_lifecycle_answer(cdp, answer):
    """Renders a lifecycle.regions answer through the view's own refresh (the page's client stubbed
    for that operation alone) and answers what the lifecycle part shows; the caller refreshes for
    real afterwards."""
    script = """
      (async () => {
        const { client } = await import('/web/app.js');
        const view = document.querySelector('mt-regions');
        const answer = %s;
        const real = Object.getPrototypeOf(client).request;
        client.request = (op, args) => (op === 'lifecycle.regions' ? Promise.resolve(answer) : real.call(client, op, args));
        try {
          await view.refresh();
          const cards = [...view.querySelectorAll('.mt-regions-group[data-kind="shared"] .mt-region')];
          return JSON.stringify({
            groups: view.regionGroups,
            cards: cards.map((card) => ({ id: card.dataset.regionId, managed: card.dataset.managed,
              heading: (card.querySelector('.mt-region-heading') || {}).textContent ?? null,
              summary: (card.querySelector('.mt-region-summary') || {}).textContent ?? null,
              grants: [...card.querySelectorAll('.mt-grants tbody tr')].map((tr) => ({ mode: tr.dataset.mode,
                holderPid: tr.dataset.holderPid, state: tr.dataset.state })) })) });
        } finally {
          delete client.request;
        }
      })()
    """ % json.dumps(answer)
    return json.loads(cdp.evaluate(script, await_promise=True))

def shared_leg(owner, observer, suffix, owned_id, shot_path):
    """(4) of --regions: a shared region kept and described under lifecycle in the manager's tab
    and in a holder's, and its lending seen under lifecycle (the description the lending doit
    takes in the manager's task) and under diagnostics (the observer's tab)."""
    stem, ext = os.path.splitext(shot_path)
    shots = {"lifecycle": f"{stem}-shared{ext or '.png'}", "held": f"{stem}-shared-held{ext or '.png'}",
             "lease": f"{stem}-shared-lease{ext or '.png'}", "lent": f"{stem}-shared-lent{ext or '.png'}"}
    holder = f"shared borrower {suffix}"
    leg = {"holder": holder, "screenshots": shots}

    # (a) the manager's tab keeps the region it created and describes it as its manager
    show_workspace(owner)
    leg["doIt"] = run_doit(owner, shared_region_doit(suffix))
    open_regions(owner)
    view = regions_view(owner)
    managed = next((r for r in shared_regions_of(view) if r.get("managed") is True), None)
    registrations = (managed or {}).get("registrations") or []
    kinds = sorted(r.get("kind") for r in registrations)
    range_ = next((r for r in registrations if r.get("kind") == "range"), None)
    leg["managed"] = managed
    leg["groups"] = view["groups"]
    leg["note"] = view["notes"]["regions"]
    shared_ids = group_ids(view, "shared") or []
    leg["managed_ok"] = bool(leg["doIt"]["kind"] == "result" and leg["doIt"]["result"] == "a SharedRegion"
                             and managed is not None and isinstance(managed.get("id"), int)
                             and managed.get("sealed") is False and managed.get("grants") == []
                             and kinds == ["range", "subregion"] and all(r.get("valid") is True for r in registrations)
                             and range_ is not None and range_.get("first") == 1 and range_.get("length") == 4
                             and range_.get("target") == "Array"
                             and shared_ids == [str(managed.get("id"))]
                             and str(owned_id) in (group_ids(view, "owned") or [])
                             and "1 shared" in (leg["note"] or ""))
    # both groups: the owned region of (1) above, the shared region apart from it
    owner.evaluate("document.querySelector('mt-regions .mt-regions-group[data-kind=\"owned\"]').scrollIntoView({block: 'start'})")
    screenshot(owner, shots["lifecycle"])

    # (b) a holder that does not manage it: the observer's tab keeps it as any holder sees it
    show_workspace(observer)
    leg["holderDoIt"] = run_doit(observer, f"Smalltalk at: #SharedRegionCheck{suffix}")
    open_regions(observer)
    view = regions_view(observer)
    held = shared_regions_of(view)
    leg["held"] = held
    leg["held_ok"] = bool(leg["holderDoIt"]["kind"] == "result" and leg["holderDoIt"]["result"] == "a SharedRegion"
                          and len(held) == 1 and held[0].get("managed") is False and held[0].get("id") is None
                          and held[0].get("registrations") is None and held[0].get("grants") is None
                          and held[0].get("sealed") is False and group_ids(view, "shared") == [""])
    observer.evaluate("document.querySelector('mt-regions .mt-regions-group[data-kind=\"shared\"]').scrollIntoView({block: 'start'})")
    screenshot(observer, shots["held"])

    # (c) the manager lends the subregion: the lease under diagnostics in the observer's tab...
    show_workspace(owner)
    start_doit(owner, shared_lend_doit(suffix, holder))
    view, seen = poll_view(observer, lambda v: held_lease(v, holder) is not None
                           or workspace_status(owner)["kind"] != "busy", 20.0)
    lease = held_lease(view, holder)
    leg["lease"] = lease
    if lease is not None:
        observer.evaluate("document.querySelector('mt-regions .mt-leases').scrollIntoView({block: 'start'})")
        screenshot(observer, shots["lease"])
    # ... and the grant in the lifecycle description the doit took while the child held it
    wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
    leg["lendDoIt"] = workspace_status(owner)
    try:
        answer = json.loads(smalltalk_string(leg["lendDoIt"]["result"]))
    except ValueError:
        answer = None
    lent = next((r for r in (answer or {}).get("regions", []) if r.get("kind") == "shared"), None)
    grants = (lent or {}).get("grants") or []
    leg["lifecycle_while_lent"] = lent
    view, gone = poll_view(observer, lambda v: held_lease(v, holder) is None, 10.0)
    leg["lease_gone_after_answer"] = gone
    lease = lease or {}
    leg["lent_ok"] = bool(seen and lease.get("kind") == "exclusive" and lease.get("class") == "ordinary"
                          and lease.get("state") == "active" and lease.get("coverage") == "subtree"
                          and isinstance(lease.get("holderPid"), int)
                          and leg["lendDoIt"]["kind"] == "result" and lent is not None
                          and lent.get("managed") is True and lent.get("id") == (managed or {}).get("id")
                          and len(grants) == 1 and grants[0].get("mode") == "exclusive"
                          and grants[0].get("footprintKind") == "subregion"
                          and grants[0].get("holderPid") == lease.get("holderPid")
                          and grants[0].get("state") == "active" and gone)

    # (d) that description rendered by the manager's view: the grant row in the shared region's card;
    #     then the view refreshed for real, nothing lent
    open_regions(owner)
    shown = render_lifecycle_answer(owner, answer) if answer is not None else {"groups": [], "cards": []}
    leg["rendered"] = shown
    owner.evaluate("document.querySelector('mt-regions .mt-regions-group[data-kind=\"shared\"]').scrollIntoView({block: 'start'})")
    screenshot(owner, shots["lent"])
    card = next((c for c in shown["cards"] if c["id"] == str((managed or {}).get("id"))), None)
    view = regions_view(owner, refresh=True)
    after = next((r for r in shared_regions_of(view) if r.get("id") == (managed or {}).get("id")), None)
    leg["after"] = after
    leg["rendered_ok"] = bool(card is not None and card["managed"] == "true"
                              and [g["mode"] for g in card["grants"]] == ["exclusive"]
                              and card["grants"][0]["holderPid"] == str(lease.get("holderPid"))
                              and "1 grant lent now" in (card["summary"] or "")
                              and after is not None and after.get("grants") == [])
    leg["ok"] = bool(leg["managed_ok"] and leg["held_ok"] and leg["lent_ok"] and leg["rendered_ok"])
    return leg

def regions(page_url, shot_path):
    """--regions (ADR-018 K): the region and lease inspector in two tabs."""
    summary = {"regions": {}}
    result = summary["regions"]
    owner = open_tab(page_url)
    result["owner_state"] = wait_connected(owner)
    observer = open_tab(page_url)
    result["observer_state"] = wait_connected(observer)
    suffix = str(int(time.time()))
    holder = f"borrower {suffix}"
    stem, ext = os.path.splitext(shot_path)
    lifecycle_shot = f"{stem}-lifecycle{ext or '.png'}"
    try:
        # 1. lifecycle: a region with a subregion and a range, kept by the owner's session
        show_workspace(owner)
        lifecycle = {"doIt": run_doit(owner, REGION_DOIT)}
        match = re.search(r"OwnedRegion\((\d+)\)", lifecycle["doIt"]["result"])
        region_id = int(match.group(1)) if match else None
        open_regions(owner)
        view = regions_view(owner)
        # The owner's evaluations run in the turns of its session's evaluator actor (slice
        # WS-E9.0), which own the scopes its doits open.
        owner_name = view["evaluatorName"] or view["selfName"]
        region = next((r for r in view["regions"] if r.get("id") == region_id), None)
        registrations = (region or {}).get("registrations") or []
        subregion = next((r for r in registrations if r.get("kind") == "subregion"), None)
        range_ = next((r for r in registrations if r.get("kind") == "range"), None)
        lifecycle.update(region_id=region_id, owner_name=owner_name, region=region, cards=view["cards"],
                         kinds=view["kinds"], note=view["notes"]["regions"], groups=view["groups"])
        lifecycle["ok"] = (lifecycle["doIt"]["kind"] == "result" and region is not None and region.get("owner") is True
                           and region.get("kind") == "owned" and group_ids(view, "owned") == [str(region_id)]
                           and group_ids(view, "shared") == []
                           and region.get("sealed") is False and region.get("grants") == []
                           and subregion is not None and subregion.get("valid") is True
                           and range_ is not None and range_.get("valid") is True
                           and range_.get("first") == 1 and range_.get("length") == 4 and range_.get("target") == "Array"
                           and "lifecycle" in view["kinds"] and "diagnostics" in view["kinds"])
        result["lifecycle"] = lifecycle
        screenshot(owner, lifecycle_shot)
        result["lifecycle_screenshot"] = lifecycle_shot

        # 2. rendering: lease kinds and fields the page does not know by name
        result["rendering"] = synthetic_rendering(owner)

        # 3. diagnostics: a lease held in the owner's tab, seen from the observer's
        show_workspace(owner)
        start_doit(owner, lend_doit(holder))
        open_regions(observer)
        lease = {"holder": holder}
        result["lease"] = lease
        view, seen = poll_view(observer, lambda v: held_lease(v, holder) is not None
                               or workspace_status(owner)["kind"] != "busy", 20.0)
        answered = workspace_status(owner)
        if held_lease(view, holder) is not None:
            lease["available"] = True
            lease["row"] = held_lease(view, holder)
            lease["scope_while_held"] = owned_scope(view, owner_name)
            lease["totals"] = view["leaseTotals"]
            observer.evaluate("document.querySelector('mt-regions .mt-leases').scrollIntoView({block: 'start'})")
            screenshot(observer, shot_path)
            view, returned = poll_view(observer, lambda v: held_lease(v, holder) is None, 10.0)
            lease["returned_while_scope_lives"] = returned and owned_scope(view, owner_name) is not None
            wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
            lease["doIt"] = workspace_status(owner)
            view, gone = poll_view(observer, lambda v: held_lease(v, holder) is None
                                   and owned_scope(v, owner_name) is None, 10.0)
            lease["gone_after_answer"] = gone
            row = lease["row"]
            scope = lease["scope_while_held"] or {}
            lease["ok"] = (row.get("kind") == "exclusive" and row.get("class") == "ordinary"
                           and row.get("state") == "active" and isinstance(row.get("holderPid"), int)
                           and row.get("coverage") == "subtree" and scope.get("unsettled") == 1
                           and lease["returned_while_scope_lives"] and gone
                           and lease["doIt"]["kind"] == "result" and lease["doIt"]["result"] == "'lent and returned'")
            result["complete"] = True
        else:
            # Round 1 (before WS-F3.6): the image refuses a plan with a borrow request, which is
            # the one acceptable reason for not seeing the lease.
            lease["available"] = False
            lease["reason"] = answered["result"] if answered["kind"] != "busy" else "the lease never appeared"
            lease["ok"] = answered["kind"] == "result" and "refused: InvalidCapture" in answered["result"]
            result["complete"] = False
            if answered["kind"] == "busy":
                wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
            standin = {"holder": holder}
            result["scope"] = standin
            start_doit(owner, scope_doit(holder))
            view, seen = poll_view(observer, lambda v: owned_scope(v, owner_name) is not None, 20.0)
            standin["row"] = owned_scope(view, owner_name)
            standin["totals"] = view["scopeTotals"]
            standin["ledger"] = view["ledger"]
            observer.evaluate("document.querySelector('mt-regions .mt-scopes').scrollIntoView({block: 'start'})")
            screenshot(observer, shot_path)
            wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
            standin["doIt"] = workspace_status(owner)
            view, gone = poll_view(observer, lambda v: owned_scope(v, owner_name) is None, 10.0)
            standin["gone_after_answer"] = gone
            row = standin["row"] or {}
            standin["ok"] = (seen and row.get("state") in ("open", "settling") and row.get("unsettled") == 1
                             and row.get("positions") == 1 and isinstance(row.get("ownerPid"), int)
                             and (standin["ledger"] or {}).get("scopes", 0) >= 1 and gone
                             and standin["doIt"]["kind"] == "result" and standin["doIt"]["result"] == "'scope held'")
        diagnostics_ok = result["lease"]["ok"] and (result["complete"] or result["scope"]["ok"])

        # 4. shared regions (ADR-019 J.9): kept and described in the manager's tab and in a
        #    holder's, the lending seen under lifecycle and under diagnostics
        result["shared"] = shared_leg(owner, observer, suffix, region_id, shot_path)
        result["ok"] = bool(result["lifecycle"]["ok"] and result["rendering"]["ok"] and diagnostics_ok
                            and result["shared"]["ok"])
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
        try:
            screenshot(observer, shot_path)
        except Exception:
            pass
    owner.drain(0.5)
    observer.drain(0.5)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(owner) + problems_of(observer)
    try:
        observer.call("Browser.close")
    except Exception:
        pass
    return summary

# --attempts (ADR-019 N, I.4) -----------------------------------------------------------------

def held_attempt_doit(suffix):
    """A transaction held at a checkpoint inside its body (ADR-019 N's browser check), as
    TransactionTest holds one: a ScheduleScript binds the checkpoint `#held<suffix>` to the process
    named `attempt <suffix>` and orders `#released<suffix>` before it, so the attempt — which has
    read a SharedStorage cell and buffered a write — stays parked there until some process arrives
    at `#released<suffix>` (the observer's workspace). The doit waits for the transaction's future
    on the monotonic clock and, after a minute, uninstalls the script, which releases the hold."""
    return ("| cell script task until waited | "
            "cell := SharedStorage size: 1 initial: 0. "
            f"script := ScheduleScript named: #heldAttempt{suffix}. "
            f"script checkpoint: #held{suffix} for: 'attempt {suffix}'. "
            f"script checkpoint: #released{suffix}. "
            f"script order: #released{suffix} before: #held{suffix}. "
            "script install. "
            f"task := [ Processor activeProcess name: 'attempt {suffix}'. "
            "Transaction atomic: [ "
            "cell at: 1 put: (cell at: 1) + 1. "
            f"Checkpoint reach: #held{suffix}. "
            "cell at: 1 ] ] future. "
            "until := SystemClock monotonicMillis + 60000. "
            "waited := [ [ task isPending and: [ SystemClock monotonicMillis < until ] ] "
            "whileTrue: [ SystemClock sleepMillis: 20 ]. task isPending ] "
            "ensure: [ script uninstall ]. "
            "(waited ifTrue: [ 'timed out, ' ] ifFalse: [ '' ]), 'committed ', task value printString")

def access_cycle_doit(suffix):
    """A transaction waiting at its retry point for a borrow's return (ADR-019 I.3), and a wait
    cycle through its access edge (I.4), as AwaitAccessTest builds them: a task scope's child
    named `holder <suffix>` holds a read-only borrow of a SharedStorage; a task named
    `waiter <suffix>` runs `Transaction atomic: [ ref awaitAt: 1 put: #w ]`, which the borrow
    suspends, so the attempt rolls back and waits at its retry point; the holder is then handed
    the waiter's observation and waits for it. A ScheduleScript declares `#accessReleased<suffix>`
    only, so that its status says when someone (the observer) has arrived there; the doit then
    cancels the waiter at its retry point and joins the scope. After a minute it goes on by
    itself."""
    waiting = (f"(RuntimeDiagnostics processes anySatisfy: [ :row | (row at: 2) = 'waiter {suffix}' "
               "and: [ (row at: 5) == #access ] ])")
    released = "((ScheduleScript status at: 1) or: [ SystemClock monotonicMillis >= until ])"
    return ("| control ref handoff script until | "
            "control := SharedStorage managedSize: 1 initial: 0. "
            "ref := control readWrite. "
            "handoff := SharedStorage size: 3 initial: nil. "
            f"script := ScheduleScript named: #accessCycle{suffix}. "
            f"script checkpoint: #accessReleased{suffix}. "
            "script install. "
            "until := SystemClock monotonicMillis + 60000. "
            "[ TaskScope run: [ :scope | | w | "
            "scope "
            "fork: [ "
            f"Processor activeProcess name: 'holder {suffix}'. "
            "handoff at: 2 put: #holding. "
            "[ (handoff at: 1) isNil ] whileTrue: [ Processor yield ]. "
            "handoff at: 3 put: ([ (handoff at: 1) value. #completed ] on: Error do: [ :e | e return: #cancelled ]) ] "
            "under: (BorrowRequest readOnly: control footprint). "
            "[ (handoff at: 2) = #holding ] whileFalse: [ Processor yield ]. "
            f"w := Task execute: [ Processor activeProcess name: 'waiter {suffix}'. "
            "Transaction atomic: [ ref awaitAt: 1 put: #w ] ]. "
            f"[ {waiting} or: [ {released} ] ] whileFalse: [ SystemClock sleepMillis: 10 ]. "
            "handoff at: 1 put: w observation. "
            f"[ {released} ] whileFalse: [ SystemClock sleepMillis: 20 ]. "
            "w cancel. "
            "w awaitOutcome. "
            "scope join ] ] "
            "ensure: [ script uninstall ]. "
            "(handoff at: 3) printString, ', cell ', (ref at: 1) printString")

def processes_view(cdp, refresh=False):
    """The Processes view as the component shows it, after one more refresh when `refresh`."""
    return json.loads(cdp.evaluate("""
      (async () => { const p = document.querySelector('mt-processes');
                     if (%s) { await p.refresh(); }
                     const text = (selector) => (p.querySelector(selector) || {}).textContent ?? null;
                     const section = p.querySelector('.mt-attempts');
                     return JSON.stringify({ selfName: p.selfName, processes: p.processes, attempts: p.attempts,
                                             attemptTotals: p.attemptTotals, chains: p.waitChains,
                                             status: text('.mt-processes-status'),
                                             attemptsNote: text('.mt-attempts-count'),
                                             attemptsBadge: section ? (section.querySelector('.mt-kind') || {}).dataset?.kind ?? null : null,
                                             attemptsHeading: section ? (section.querySelector('.mt-processes-heading') || {}).textContent ?? null : null,
                                             attemptsProblem: p.querySelector('.mt-attempts-problem').hidden ? null : text('.mt-attempts-problem'),
                                             attemptRows: [...p.querySelectorAll('.mt-attempts-table tbody tr:not(.mt-family-row)')].map((tr) => ({ name: tr.dataset.name, state: tr.dataset.state, cycle: tr.dataset.cycle })),
                                             families: p.families,
                                             familyRows: [...p.querySelectorAll('.mt-attempts-table .mt-family-row')].map((tr) => ({ owner: tr.dataset.owner, depth: tr.dataset.depth, text: tr.textContent })),
                                             memberRows: [...p.querySelectorAll('.mt-attempts-table .mt-member-row')].map((tr) => ({ name: tr.dataset.name, pid: tr.dataset.pid, depth: tr.dataset.depth, member: tr.dataset.member, mode: tr.dataset.mode, outcome: tr.dataset.outcome, provisional: tr.dataset.provisional, parent: tr.dataset.parent, badges: [...tr.querySelectorAll('.mt-kind')].map((b) => b.textContent), grants: (tr.querySelector('.mt-table-grants') || {}).textContent ?? null, memberText: (tr.querySelector('.mt-table-member') || {}).textContent ?? null })),
                                             rowOrder: [...p.querySelectorAll('.mt-attempts-table tbody tr')].map((tr) => tr.classList.contains('mt-family-row') ? 'family ' + tr.dataset.owner : 'pid ' + tr.dataset.pid),
                                             attemptHeads: [...p.querySelectorAll('.mt-attempts-table th')].map((th) => th.textContent),
                                             attemptExtraHeads: [...p.querySelectorAll('.mt-attempts-table th.mt-table-extra')].map((th) => th.textContent),
                                             lifecycle: text('.mt-processes-self'),
                                             chainTexts: [...p.querySelectorAll('.mt-chain')].map((c) => c.textContent),
                                             accessEdgeTexts: [...p.querySelectorAll('.mt-chain-edge[data-wait-kind="access"]')].map((e) => e.textContent),
                                             highlightedChains: p.querySelectorAll('.mt-chain[data-cycle="true"]').length,
                                             levelZero: p.levelZero,
                                             level0Rows: [...p.querySelectorAll('.mt-attempts-table tr.mt-level0-row')].map((tr) => ({ name: tr.dataset.name, pid: Number(tr.dataset.pid), state: tr.dataset.state, kindText: (tr.querySelector('.mt-table-kind') || {}).textContent ?? null, badges: [...tr.querySelectorAll('.mt-kind')].map((b) => b.textContent) })),
                                             markedProcesses: p.querySelectorAll('.mt-table-rows tr[data-transaction="true"]').length }); })()
    """ % ("true" if refresh else "false"), await_promise=True))

def poll_processes(cdp, predicate, seconds):
    """Refreshes the Processes view until predicate(view) holds; answers (view, held)."""
    deadline = time.time() + seconds
    view = processes_view(cdp, refresh=True)
    while not predicate(view) and time.time() < deadline:
        time.sleep(0.25)
        view = processes_view(cdp, refresh=True)
    return view, predicate(view)

def named(rows, name):
    """The row of rows whose name is name, or None."""
    return next((row for row in rows if row.get("name") == name), None)

def lifecycle_keys(cdp):
    """The keys of lifecycle.self's and lifecycle.regions' answers, asked through the page's client."""
    return json.loads(cdp.evaluate("""
      (async () => { const { client } = await import('/web/app.js');
                     const self = await client.request('lifecycle.self');
                     const regions = await client.request('lifecycle.regions');
                     return JSON.stringify({ self: Object.keys(self).sort(), regions: Object.keys(regions).sort(),
                                             regionCount: (regions.regions || []).length }); })()
    """, await_promise=True))

def release(cdp, checkpoint):
    """Arrives at `checkpoint` from this tab's own session (eval.evaluate through the page's
    client, not the workspace: a best-effort release after a failure)."""
    try:
        cdp.evaluate("""
          (async () => { const { client } = await import('/web/app.js');
                         await client.request('eval.evaluate', { source: %s }); return 'released'; })()
        """ % json.dumps(f"Checkpoint reach: #{checkpoint}. 'released'"), await_promise=True)
    except Exception:
        pass

def release_from_workspace(cdp, checkpoint):
    """Arrives at `checkpoint` through this tab's workspace (the Workspace view, a real click on the
    menu item), and comes back to the Processes view; answers the workspace's status."""
    show_workspace(cdp)
    status = run_doit(cdp, f"Checkpoint reach: #{checkpoint}. 'released'")
    refresh_processes(cdp)
    return status

# ADR-019 N's eight fields as the Provisional attempts table titles them, in their order (ADR-020
# N.2's Member column stands after Name since WS-E7.1).
ATTEMPT_HEADS = ["Pid", "Name", "State", "Wait", "Retries", "Read set", "Redo buffer", "Undo log"]

SYNTHETIC_PROCESSES = {
    "processes": [
        {"pid": 9101, "name": "synthetic parked", "band": 1, "pool": "default", "state": "waiting",
         "waitKind": "checkpoint", "steps": 10, "inTransaction": True},
        {"pid": 9102, "name": "synthetic retrying", "band": 1, "pool": "default", "state": "waiting",
         "waitKind": "access", "steps": 20, "inTransaction": True},
        {"pid": 9103, "name": None, "band": 1, "pool": "default", "state": "waiting",
         "waitKind": "checkpoint", "steps": 30, "inTransaction": True},
        {"pid": 9104, "name": "synthetic holder", "band": 1, "pool": "default", "state": "waiting",
         "waitKind": "future", "steps": 40, "inTransaction": False}],
    "ledger": {"children": 4, "childrenCapacity": 65536, "endpoints": 0, "endpointsCapacity": 16384,
               "pendingEndpoints": 0, "readyEndpoints": 0, "abandonedEndpoints": 0, "discardedUnits": 0,
               "regions": 3, "sharedStorages": 2},
}

SYNTHETIC_ATTEMPTS = {
    "total": 4, "byState": {"committing": 1, "parked": 1, "retrying": 1, "running": 1}, "retries": 4,
    "attempts": [
        {"pid": 9101, "name": "synthetic parked", "retries": 0, "state": "parked", "waitKind": "checkpoint",
         "reads": 2, "redo": 1, "undo": 3},
        {"pid": 9102, "name": "synthetic retrying", "retries": 3, "state": "retrying", "waitKind": "access",
         "reads": 0, "redo": 0, "undo": 0, "field9": 2},
        {"pid": 9103, "name": None, "retries": 1, "state": "committing", "waitKind": "checkpoint",
         "reads": 5, "redo": 2, "undo": 0}],
}

SYNTHETIC_CHAINS = {
    "total": 1, "cycles": 1,
    "chains": [{"cycle": True, "edges": [
        {"pid": 9102, "actor": None, "waitKind": "access", "request": None, "target": None, "targetPid": 9104,
         "known": True},
        {"pid": 9104, "actor": None, "waitKind": "future", "request": None, "target": None, "targetPid": 9102,
         "known": True}]}],
}

def synthetic_attempts_rendering(cdp):
    """Renders SYNTHETIC_PROCESSES, SYNTHETIC_ATTEMPTS and SYNTHETIC_CHAINS through the processes
    tool's own refresh, the page's client stubbed for those three operations alone, and refreshes
    for real afterwards."""
    script = """
      (async () => {
        const { client } = await import('/web/app.js');
        const view = document.querySelector('mt-processes');
        const synthetic = { 'diag.processes': %s, 'diag.attempts': %s, 'diag.waitChains': %s };
        // A refresh the view starts meanwhile (an activity event's, after the access leg's doits,
        // or its timer's) supersedes the script's own (the view's generation), which then renders
        // nothing: wait until no refresh is in flight, the last one answered by the stub too.
        const settledRefresh = async () => {
          await view.refresh();
          const status = view.querySelector('.mt-processes-status');
          for (let i = 0; i < 200 && status && status.dataset.kind === 'busy'; i++) {
            await new Promise((resolve) => setTimeout(resolve, 50));
          }
        };
        const real = Object.getPrototypeOf(client).request;
        client.request = (op, args) => (op in synthetic ? Promise.resolve(synthetic[op]) : real.call(client, op, args));
        try {
          await settledRefresh();
          const table = view.querySelector('.mt-attempts-table');
          return JSON.stringify({
            rows: view.attempts.map((row) => ({ pid: row.pid, state: row.state, cycle: row.cycle })),
            heads: table ? [...table.querySelectorAll('th')].map((th) => th.textContent) : [],
            extraHeads: table ? [...table.querySelectorAll('th.mt-table-extra')].map((th) => th.textContent) : [],
            cells: table ? [...table.querySelectorAll('tbody tr')].map((tr) => [...tr.children].map((td) => td.textContent)) : [],
            note: view.querySelector('.mt-attempts-count').textContent,
            totals: view.attemptTotals,
            marked: view.processes.filter((row) => row.inTransaction).map((row) => row.pid),
            markText: [...view.querySelectorAll('.mt-table-rows tr[data-transaction="true"] .mt-table-inTransaction')].map((td) => td.textContent),
            cycleProcesses: view.processes.filter((row) => row.cycle).map((row) => row.pid),
            highlightedChains: view.querySelectorAll('.mt-chain[data-cycle="true"]').length,
            edges: [...view.querySelectorAll('.mt-chain-edge')].map((e) => e.textContent),
            accessEdges: [...view.querySelectorAll('.mt-chain-edge[data-wait-kind="access"]')].map((e) => e.textContent) });
        } finally {
          delete client.request;
          await view.refresh();
        }
      })()
    """ % (json.dumps(SYNTHETIC_PROCESSES), json.dumps(SYNTHETIC_ATTEMPTS), json.dumps(SYNTHETIC_CHAINS))
    shown = json.loads(cdp.evaluate(script, await_promise=True))
    access = shown["accessEdges"][0] if shown["accessEdges"] else ""
    by_pid = {row["pid"]: row for row in shown["rows"]}
    unnamed = shown["cells"][2] if len(shown["cells"]) > 2 else []
    shown["ok"] = (len(shown["rows"]) == 3 and [row["state"] for row in shown["rows"]] == ["parked", "retrying", "committing"]
                   and shown["extraHeads"] == ["field9"]
                   and [h for h in shown["heads"] if h in ATTEMPT_HEADS] == ATTEMPT_HEADS
                   and "(unnamed)" in unnamed
                   and "4 live transactions" in shown["note"] and "1 retrying" in shown["note"]
                   and "4 attempts discarded so far" in shown["note"] and "showing 3, the oldest first" in shown["note"]
                   and (shown["totals"] or {}).get("total") == 4
                   and shown["marked"] == [9101, 9102, 9103] and shown["markText"] == ["attempt"] * 3
                   and sorted(shown["cycleProcesses"]) == [9102, 9104]
                   and by_pid.get(9102, {}).get("cycle") is True and by_pid.get(9101, {}).get("cycle") is False
                   and shown["highlightedChains"] == 1
                   and "process 9102 'synthetic retrying', a transaction at its retry point," in access
                   and "shared storage" in access and "process 9104 'synthetic holder'" in access
                   and "process 9104 'synthetic holder' waits on a future produced by process 9102 'synthetic retrying'"
                       in shown["edges"])
    return shown

# The Level 0 legs (ADR-022 N.1, N.3; slice WS-E9.2) -------------------------------------------

# A diag.attempts answer with a transaction and two speculative attempts of restricted Level 0, as
# ToolSession answers it since slices WS-L1.2 (the records) and WS-E9.2 (their names, counted
# apart), and a diag.levelZero record of a session under --level0.
SYNTHETIC_LEVEL0_ATTEMPTS = {
    "total": 3, "byState": {"parked": 1}, "retries": 0, "families": 0, "members": 0, "byMember": {},
    "level0": 2, "level0ByState": {"issued": 1, "running": 1},
    "attempts": [
        {"pid": 9301, "name": "synthetic transaction", "retries": 0, "state": "parked", "waitKind": "checkpoint",
         "reads": 1, "redo": 1, "undo": 0, "grants": 0, "layers": 0, "parent": None, "position": None, "mode": None,
         "member": None, "outcome": None, "reexecutions": None, "family": None, "depth": 0},
        {"pid": 9302, "name": "synthetic issuer", "retries": 0, "state": "issued", "waitKind": None,
         "reads": 0, "redo": 0, "undo": 0, "grants": 0, "layers": 0, "parent": None, "position": None, "mode": None,
         "member": None, "outcome": None, "reexecutions": None, "family": None,
         "kind": "level0", "class": "Level0Fixture", "selector": "sumTo:", "slot": 0, "depth": 0},
        {"pid": 9302, "name": "synthetic issuer", "retries": 0, "state": "running", "waitKind": None,
         "reads": 0, "redo": 0, "undo": 0, "grants": 0, "layers": 0, "parent": None, "position": None, "mode": None,
         "member": None, "outcome": None, "reexecutions": None, "family": None,
         "kind": "level0", "class": "Level0Fixture class", "selector": "fixture", "slot": 1, "depth": 0}],
}
SYNTHETIC_LEVEL0 = {
    "mode": "restricted", "candidates": 12, "attempts": 10, "accepted": 7, "dropped": 1, "droppedByGuard": 1,
    "droppedByException": 0, "droppedByEpoch": 0, "droppedByCancellation": 0, "droppedByPressure": 0,
    "helped": 3, "waited": 2, "rewinds": 1, "suppressed": 2, "liveAttempts": 2,
}
# The same session without the flag: the transaction alone, the mode disabled, every count 0.
SYNTHETIC_LEVEL0_OFF = {key: (0 if key != "mode" else "disabled") for key in SYNTHETIC_LEVEL0}
SYNTHETIC_TRANSACTION_ONLY = {
    "total": 1, "byState": {"parked": 1}, "retries": 0, "families": 0, "members": 0, "byMember": {},
    "level0": 0, "level0ByState": {}, "attempts": SYNTHETIC_LEVEL0_ATTEMPTS["attempts"][:1],
}
# The Level 0 line the page says for SYNTHETIC_LEVEL0 (mt-processes.js's describeLevelZero).
LEVEL0_LINE = ("Restricted Level 0 (serve --level0): 12 candidate sends, 10 attempts issued, 7 accepted, 1 dropped "
               "(1 by a guard), 3 observations helped, 2 observations waited, 1 rewind, 2 suppressed by the "
               "predictor, 2 live — the session's counts, implementation observations outside the refinement "
               "guarantee.")
# How the line names each form of the flag (mt-processes.js's LEVEL0_FORMS; ADR-028 A.2): since
# slice WS-K12 (O.4) the page shows the line under `serve --level0=broad` too.
LEVEL0_LINE_PREFIXES = {"restricted": "Restricted Level 0 (serve --level0): ",
                        "broad": "Broader Level 0 (serve --level0=broad): "}
# The same session under `serve --level0=broad` (until slice WS-L2.1 it speculates as restricted).
SYNTHETIC_LEVEL0_BROAD = dict(SYNTHETIC_LEVEL0, mode="broad")
LEVEL0_LINE_BROAD = LEVEL0_LINE.replace(LEVEL0_LINE_PREFIXES["restricted"], LEVEL0_LINE_PREFIXES["broad"], 1)

# What one stubbed refresh of the processes view shows of Level 0 (the --attempts leg's Level 0
# steps): the heading's badges, the Level 0 line, the count line, the attempts' rows with their
# kind, method, slot and badges, the table's heads, the view's levelZero and attemptTotals.
LEVEL0_VIEW_JS = """
  (() => {
    const view = document.querySelector('mt-processes');
    const section = view.querySelector('.mt-attempts');
    const line = view.querySelector('.mt-level0-line');
    const table = view.querySelector('.mt-attempts-table');
    return {
      badges: [...section.querySelectorAll('.mt-processes-heading .mt-kind')].map((b) => ({ text: b.textContent, kind: b.dataset.kind, hidden: b.hidden })),
      line: line ? { text: line.textContent, hidden: line.hidden } : null,
      note: view.querySelector('.mt-attempts-count').textContent,
      rows: table ? [...table.querySelectorAll('tbody tr')].map((tr) => ({ pid: Number(tr.dataset.pid), name: tr.dataset.name, state: tr.dataset.state, kind: tr.dataset.kind, selector: tr.dataset.selector ?? null, methodClass: tr.dataset.methodClass ?? null, slot: tr.dataset.slot ?? null, kindText: (tr.querySelector('.mt-table-kind') || {}).textContent ?? null, badges: [...tr.querySelectorAll('.mt-kind')].map((b) => b.textContent), title: tr.title })) : [],
      heads: table ? [...table.querySelectorAll('th')].map((th) => th.textContent) : [],
      extraHeads: table ? [...table.querySelectorAll('th.mt-table-extra')].map((th) => th.textContent) : [],
      empty: (view.querySelector('.mt-attempts-host .mt-attempts-empty') || {}).textContent ?? null,
      levelZero: view.levelZero,
      totals: view.attemptTotals };
  })()
"""


def synthetic_level0_rendering(cdp):
    """Renders SYNTHETIC_LEVEL0_ATTEMPTS and SYNTHETIC_LEVEL0 through the processes tool's own
    refresh (the page's client stubbed for diag.attempts and diag.levelZero alone), then the same
    session without the flag (SYNTHETIC_TRANSACTION_ONLY, SYNTHETIC_LEVEL0_OFF) and, since slice
    WS-K12, under `--level0=broad` (SYNTHETIC_LEVEL0_BROAD), and refreshes for real afterwards;
    assess_level0_rendering judges the three renderings (`attempts.level0_rendering`, ADR-022 N.3,
    ADR-028 O.4)."""
    script = """
      (async () => {
        const { client } = await import('/web/app.js');
        const view = document.querySelector('mt-processes');
        // A refresh the view starts meanwhile (an activity event's, after the access leg's doits,
        // or its timer's) supersedes the script's own (the view's generation), which then renders
        // nothing: wait until no refresh is in flight, the last one answered by the stub too.
        const settledRefresh = async () => {
          await view.refresh();
          const status = view.querySelector('.mt-processes-status');
          for (let i = 0; i < 200 && status && status.dataset.kind === 'busy'; i++) {
            await new Promise((resolve) => setTimeout(resolve, 50));
          }
        };
        const shown = (synthetic) => {
          const real = Object.getPrototypeOf(client).request;
          client.request = (op, args) => (op in synthetic ? Promise.resolve(synthetic[op]) : real.call(client, op, args));
          return settledRefresh().then(() => %s);
        };
        try {
          const restricted = await shown({ 'diag.attempts': %s, 'diag.levelZero': %s });
          const disabled = await shown({ 'diag.attempts': %s, 'diag.levelZero': %s });
          const broad = await shown({ 'diag.attempts': %s, 'diag.levelZero': %s });
          return JSON.stringify({ restricted, disabled, broad });
        } finally {
          delete client.request;
          await view.refresh();
        }
      })()
    """ % (LEVEL0_VIEW_JS.strip(), json.dumps(SYNTHETIC_LEVEL0_ATTEMPTS), json.dumps(SYNTHETIC_LEVEL0),
           json.dumps(SYNTHETIC_TRANSACTION_ONLY), json.dumps(SYNTHETIC_LEVEL0_OFF),
           json.dumps(SYNTHETIC_LEVEL0_ATTEMPTS), json.dumps(SYNTHETIC_LEVEL0_BROAD))
    shown = json.loads(cdp.evaluate(script, await_promise=True))
    shown["ok"], shown["checks"] = assess_level0_rendering(shown)
    return shown


def assess_level0_rendering(shown):
    """Whether the two stubbed renderings of synthetic_level0_rendering show Level 0 as ADR-022
    N.3 has it, and each check by name: under the flag the badge *Level 0* beside *diagnostics*
    in the heading, the session's counts line, the count line with the transactions and the Level
    0 attempts apart, each attempt's row marked Level 0 in the Kind column with its method and
    slot — no field shown as unknown —, the transaction's row a transaction; without it no badge,
    no line and no Level 0 in the count line; under `--level0=broad` (slice WS-K12, ADR-028 O.4)
    the badge and the line naming the broader form, the view's mode broad."""
    restricted, disabled = shown.get("restricted") or {}, shown.get("disabled") or {}
    broad = shown.get("broad") or {}
    broad_zero = broad.get("levelZero") or {}
    badges = restricted.get("badges") or []
    rows = restricted.get("rows") or []
    level0_rows = [row for row in rows if row.get("kind") == "level0"]
    transaction_rows = [row for row in rows if row.get("kind") == "transaction"]
    level_zero = restricted.get("levelZero") or {}
    totals = restricted.get("totals") or {}
    line = restricted.get("line") or {}
    off_badges = disabled.get("badges") or []
    off_line = disabled.get("line") or {}
    checks = {
        "badge": ([(b.get("text"), b.get("kind"), b.get("hidden")) for b in badges]
                  == [("diagnostics", "diagnostics", False), ("Level 0", "level0", False)]),
        "line": line.get("hidden") is False and line.get("text") == LEVEL0_LINE,
        "note": ("1 live transaction: 1 parked" in (restricted.get("note") or "")
                 and "2 live Level 0 attempts: 1 issued, 1 running" in (restricted.get("note") or "")),
        "rows": ([row.get("kind") for row in rows] == ["transaction", "level0", "level0"]
                 and [row.get("kindText") for row in level0_rows]
                 == ["Level 0 Level0Fixture>>sumTo:, slot 0", "Level 0 Level0Fixture class>>fixture, slot 1"]
                 and all(row.get("badges") == ["Level 0"] for row in level0_rows)
                 and [(row.get("methodClass"), row.get("selector"), row.get("slot")) for row in level0_rows]
                 == [("Level0Fixture", "sumTo:", "0"), ("Level0Fixture class", "fixture", "1")]
                 and all("speculative attempt of restricted Level 0" in (row.get("title") or "") for row in level0_rows)),
        "transaction": (len(transaction_rows) == 1 and transaction_rows[0].get("kindText") == "transaction"
                        and "Level 0" not in (transaction_rows[0].get("badges") or [])),
        "columns": "Kind" in (restricted.get("heads") or []) and restricted.get("extraHeads") == [],
        "view": (level_zero.get("mode") == "restricted" and level_zero.get("badge") is True
                 and level_zero.get("text") == LEVEL0_LINE
                 and totals.get("level0") == 2 and totals.get("level0ByState") == {"issued": 1, "running": 1}
                 and totals.get("total") == 3),
        "off": ([(b.get("text"), b.get("hidden")) for b in off_badges] == [("diagnostics", False), ("Level 0", True)]
                and off_line.get("hidden") is True and off_line.get("text") == ""
                and "Level 0" not in (disabled.get("note") or "")
                and "1 live transaction: 1 parked" in (disabled.get("note") or "")
                and [row.get("kind") for row in disabled.get("rows") or []] == ["transaction"]
                and (disabled.get("levelZero") or {}).get("badge") is False),
        "broad": ([(b.get("text"), b.get("hidden")) for b in broad.get("badges") or []]
                  == [("diagnostics", False), ("Level 0", False)]
                  and (broad.get("line") or {}).get("hidden") is False
                  and (broad.get("line") or {}).get("text") == LEVEL0_LINE_BROAD
                  and broad_zero.get("mode") == "broad" and broad_zero.get("badge") is True
                  and broad_zero.get("text") == LEVEL0_LINE_BROAD),
    }
    return all(checks.values()), checks


# How long the observer waits for the Level 0 leg's held attempt to be listed (ADR-022 N.3).
LEVEL0_WAIT_S = 20.0


def level0_held_doit(suffix):
    """A speculative attempt of restricted Level 0 held at its completion (ADR-022 N.3's browser
    leg, F.4's helper checkpoint), as Level0DiagnosticsTest holds one. The doit first starts the
    predictor afresh (ADR-028 R.1, as `Level0Case >> forgetPredictions` does): the release gate's
    run on 00e6d5a7 found this send suppressed although no server had made it before, in every
    run, what the session's own sends taught the predictor being the likely cause, and the reset
    made it a candidate again. A ScheduleScript binds the first arrival at `#level0Completed` to
    the process named `level0 <suffix>` — a shell runs in its owner's name (C.2) — and orders
    `#level0Released<suffix>` before it. The future named so allocates first (a process issues
    attempts once its home region exists, C.1 item 3) and then sends `Level0Fixture sumTo: 1000`:
    the attempt completes and is held there, the owner waiting on it (`level0`), until some
    process arrives at `#level0Released<suffix>` (the
    observer's workspace); then it is accepted and the future answers 500500. The doit waits for
    the future on the monotonic clock and, after a minute, uninstalls the script, which releases
    the hold."""
    return ("| script task until waited | "
            "RuntimeDiagnostics resetLevelZeroPredictor. "
            f"script := ScheduleScript named: #heldLevel0{suffix}. "
            f"script checkpoint: #level0Completed for: 'level0 {suffix}' occurrence: 1. "
            f"script checkpoint: #level0Released{suffix}. "
            f"script order: #level0Released{suffix} before: #level0Completed. "
            "script install. "
            f"task := [ Array new: 1. Processor activeProcess name: 'level0 {suffix}'. "
            "Level0Fixture sumTo: 1000 ] future. "
            "until := SystemClock monotonicMillis + 60000. "
            "waited := [ [ task isPending and: [ SystemClock monotonicMillis < until ] ] "
            "whileTrue: [ SystemClock sleepMillis: 20 ]. task isPending ] "
            "ensure: [ script uninstall ]. "
            "(waited ifTrue: [ 'timed out, ' ] ifFalse: [ '' ]), 'answered ', task value printString")


def level0_record(view, name):
    """The record of kind level0 the processes view lists under the owner's name, or None."""
    return next((row for row in view.get("attempts") or []
                 if row.get("name") == name and row.get("kind") == "level0"), None)


def level0_held_seen(view, name):
    """Whether the processes view shows the Level 0 leg's attempt held: its record listed issued (a
    held attempt is), its owner's row waiting on level0."""
    record = level0_record(view, name) or {}
    row = named(view.get("processes") or [], name) or {}
    return record.get("state") == "issued" and row.get("waitKind") == "level0"


def assess_level0_held(view, name):
    """Whether one processes view shows the Level 0 leg's held attempt as ADR-022 N.1 and N.3 have
    it, and each check by name: its record — the owner's pid and name, the state issued, the
    method Level0Fixture's sumTo: and a slot, no retry, the counts 0, no member part or family —;
    the owner's row waiting on level0 under the record's pid, not in a transaction; its row in the
    table marked Level 0 in the Kind column with its method; the badge Level 0 beside diagnostics;
    the session's counts under the mode restricted — or since slice WS-K12 broad, its line naming
    that form —, an attempt issued and one live; the totals counting it among the Level 0
    attempts."""
    record = level0_record(view, name) or {}
    row = named(view.get("processes") or [], name) or {}
    level_zero = view.get("levelZero") or {}
    totals = view.get("attemptTotals") or {}
    table_row = named(view.get("level0Rows") or [], name) or {}
    kind_text = table_row.get("kindText") or ""
    checks = {
        "record": (record.get("state") == "issued" and record.get("selector") == "sumTo:"
                   and record.get("class") in ("Level0Fixture class", "Level0Fixture")
                   and isinstance(record.get("slot"), int) and isinstance(record.get("pid"), int)
                   and record.get("retries") == 0 and record.get("reads") == 0 and record.get("redo") == 0
                   and record.get("undo") == 0 and record.get("member") is None and record.get("family") is None),
        "owner": (row.get("waitKind") == "level0" and row.get("pid") == record.get("pid")
                  and row.get("inTransaction") is False),
        "row": (table_row.get("badges") == ["Level 0"] and kind_text.startswith("Level 0 Level0Fixture")
                and ">>sumTo:, slot " in kind_text),
        "badge": level_zero.get("badge") is True,
        "counts": (level_zero.get("mode") in LEVEL0_LINE_PREFIXES and (level_zero.get("attempts") or 0) >= 1
                   and (level_zero.get("liveAttempts") or 0) >= 1
                   and (level_zero.get("text") or "").startswith(LEVEL0_LINE_PREFIXES.get(level_zero.get("mode"), "?"))),
        "totals": ((totals.get("level0") or 0) >= 1
                   and (totals.get("level0ByState") or {}).get("issued", 0) >= 1),
    }
    return all(checks.values()), checks


def level0_leg(owner, observer, suffix, shot_path):
    """(6) The live Level 0 leg (`attempts.level0`; ADR-022 N.3): see the module documentation.
    Answers its result — `skipped`, with the reason, against a server that does not run restricted
    Level 0."""
    stem, ext = os.path.splitext(shot_path)
    level0_shot = f"{stem}-level0{ext or '.png'}"
    name = f"level0 {suffix}"
    leg = {"name": name}
    mode = (processes_view(observer, refresh=True).get("levelZero") or {}).get("mode")
    leg["mode"] = mode
    if mode not in LEVEL0_LINE_PREFIXES:
        leg["skipped"] = f"the server does not run Level 0 (the mode {mode}): serve --level0"
        leg["ok"] = None
        return leg
    show_workspace(owner)
    start_doit(owner, level0_held_doit(suffix))
    released = False
    try:
        refresh_processes(observer)
        view, seen = poll_processes(observer, lambda v: level0_held_seen(v, name)
                                    or workspace_status(owner)["kind"] != "busy", LEVEL0_WAIT_S)
        seen = level0_held_seen(view, name)
        leg["seen"] = seen
        leg["record"] = level0_record(view, name)
        leg["owner_row"] = named(view["processes"], name)
        leg["levelZero"] = view.get("levelZero")
        leg["totals"] = view.get("attemptTotals")
        leg["note"] = view.get("attemptsNote")
        leg["table_row"] = named(view.get("level0Rows") or [], name)
        leg["lifecycle_keys"] = lifecycle_keys(observer)
        leg["lifecycle_text"] = view["lifecycle"]
        ok, checks = assess_level0_held(view, name) if seen else (False, {})
        leg["checks"] = checks
        if not seen:
            answered = workspace_status(owner)
            leg["reason"] = (f"the held attempt was not listed within {LEVEL0_WAIT_S:.0f} s"
                             if answered["kind"] == "busy" else
                             f"the owner's doit answered before its attempt was listed ({answered['result']})")
        elif not ok:
            leg["reason"] = "the held attempt was listed, but these checks failed: " + ", ".join(
                check for check, passed in checks.items() if not passed)
        observer.evaluate("document.querySelector('mt-processes .mt-attempts').scrollIntoView({block: 'start'})")
        screenshot(observer, level0_shot)
        leg["screenshot"] = level0_shot
        leg["release"] = release_from_workspace(observer, f"level0Released{suffix}")
        released = True
        wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
        leg["doIt"] = workspace_status(owner)
        view, gone = poll_processes(observer, lambda v: level0_record(v, name) is None, 10.0)
        leg["gone_after_acceptance"] = gone
        keys = leg["lifecycle_keys"]
        leg["ok"] = bool(ok and keys["self"] == ["name", "priority"] and keys["regions"] == ["kept", "limit", "regions"]
                         and "attempt" not in (leg["lifecycle_text"] or "")
                         and leg["release"]["kind"] == "result" and leg["release"]["result"] == "'released'"
                         and leg["doIt"]["kind"] == "result" and leg["doIt"]["result"] == "'answered 500500'"
                         and gone)
    finally:
        if not released:
            release(observer, f"level0Released{suffix}")
            wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 70.0)
    return leg


# The family leg (ADR-020 N.2; WS-E7.1) --------------------------------------------------------

def family_doit(suffix):
    """A transaction held with members waiting for their turn (ADR-020 N.2's browser leg, J.2–J.3):
    a future named `family <suffix>` creates three SharedStorages — it manages them — and, inside
    Transaction atomic:, lends one to each of the three members of a parallelCollect:
    (`BorrowRequest exclusiveEach:`, a per-position transaction-local grant), each naming itself
    `member <suffix> <i>` and answering i * 10, the third after a nested parallelCollect: of its
    own, which a candidate admits only at its turn. A ScheduleScript holds the owner after the first
    member's establishment (`#childEstablished`, its first arrival) until `#familyReleased<suffix>`
    has been arrived at (the observer's workspace). Under a window above 0 the script also forces
    ADR-020 K.2's schedule, as ToolSessionTest's family test does: the first member (position 0)
    holds at `#familyFirstHeld<suffix>`, which its callback reaches after naming its process, until
    the second member has arrived at `#childCompleted`, so the second completes ahead of the
    frontier — a candidate — before position 0 is established. Without that order the second
    member's mode was a race (slice WS-E8.3): when it had not completed by the first
    establishment, the frontier reached it as a running candidate and promoted it to the head
    (J.3), and the leg saw `head`. Then the second member waits on #turn, complete; the third,
    under a window above 0 a candidate too, waits for its turn at its nested admission, and under a
    window of 0 has not started (M6a's serial readiness, where the second runs as the head after
    the first's establishment and nothing is forced). The doit waits for the future on the
    monotonic clock and, after a minute, uninstalls the script, which releases every hold; it
    answers 'committed ' and the members' sum, 60."""
    return ("| script task until waited | "
            f"script := ScheduleScript named: #familyHeld{suffix}. "
            f"script checkpoint: #childEstablished for: 'family {suffix}' occurrence: 1. "
            f"script checkpoint: #familyReleased{suffix}. "
            f"script order: #familyReleased{suffix} before: #childEstablished. "
            "RuntimeDiagnostics speculationWindow > 0 ifTrue: [ "
            f"script checkpoint: #familyFirstHeld{suffix} for: 'member {suffix} 1' occurrence: 1. "
            f"script checkpoint: #childCompleted for: 'member {suffix} 2' occurrence: 1. "
            f"script order: #childCompleted before: #familyFirstHeld{suffix} ]. "
            "script install. "
            "task := [ | storages plan | "
            f"Processor activeProcess name: 'family {suffix}'. "
            "storages := (1 to: 3) collect: [ :k | SharedStorage managedSize: 1 initial: 0 ]. "
            "plan := BorrowRequest exclusiveEach: (storages collect: [ :each | each footprint ]). "
            "Transaction atomic: [ "
            "(#(1 2 3) parallelCollect: [ :i | "
            f"Processor activeProcess name: 'member {suffix} ' , i printString. "
            f"(i = 1 and: [ RuntimeDiagnostics speculationWindow > 0 ]) ifTrue: [ Checkpoint reach: #familyFirstHeld{suffix} ]. "
            "i = 3 ifTrue: [ #(1 2) parallelCollect: [ :j | j ] ]. "
            "i * 10 ] under: plan) inject: 0 into: [ :sum :each | sum + each ] ] ] future. "
            "until := SystemClock monotonicMillis + 60000. "
            "waited := [ [ task isPending and: [ SystemClock monotonicMillis < until ] ] "
            "whileTrue: [ SystemClock sleepMillis: 20 ]. task isPending ] "
            "ensure: [ script uninstall ]. "
            "(waited ifTrue: [ 'timed out, ' ] ifFalse: [ '' ]), 'committed ', task value printString")

# How long the family leg waits for the held state it asserts (the doit itself gives up after 60 s).
FAMILY_WAIT_S = 45.0

def family_reason(view, owner_name, member_name, next_name):
    """Why the processes view does not (yet) show the family leg's held state, or None when it does:
    the owner's attempt with its family at a frontier of 1, the member named member_name complete,
    waiting on turn and marked as the family's window decides — a candidate under a window above 0,
    which the doit's forced order makes it (family_doit), the head under a window of 0 —, and,
    under a window above 0, the member named next_name awaiting its turn at its nested admission
    (ADR-020 J.3); under a window of 0 that member has not started. The leg polls until this is
    None, under FAMILY_WAIT_S, and reports the last reason when the bound passes."""
    owner = named(view["attempts"], owner_name)
    if owner is None:
        return f"the owner's attempt '{owner_name}' is not listed"
    family = owner.get("family") if isinstance(owner.get("family"), dict) else None
    if family is None:
        return f"the owner's attempt '{owner_name}' carries no family"
    if family.get("frontier") != 1:
        return f"the family's frontier is {family.get('frontier')}, not 1 (the first establishment is not done)"
    window = family.get("window")
    member = named(view["attempts"], member_name)
    if member is None:
        return f"'{member_name}' is not listed"
    if member.get("member") != "complete" or member.get("waitKind") != "turn":
        return f"'{member_name}' is {member.get('member')} waiting on {member.get('waitKind')}, not complete waiting on turn"
    mode = "candidate" if isinstance(window, int) and window > 0 else "head"
    if member.get("mode") != mode:
        return (f"'{member_name}' is {member.get('mode')} where a {mode} is expected under window {window}"
                + (": it did not complete before position 0's establishment, so its turn promoted it (ADR-020 J.3)"
                   if mode == "candidate" else ""))
    if window == 0:
        return None
    following = named(view["attempts"], next_name)
    if following is None:
        return f"'{next_name}' is not listed"
    if following.get("member") != "awaitingTurn" or following.get("waitKind") != "turn":
        return f"'{next_name}' is {following.get('member')} waiting on {following.get('waitKind')}, not awaiting its turn"
    return None

def family_seen(view, owner_name, member_name, next_name):
    """Whether the processes view lists the family leg's held state (family_reason answers None)."""
    return family_reason(view, owner_name, member_name, next_name) is None

def assess_family(view, owner_name, member_name, next_name, local_leases):
    """The family leg's checks over one processes view (ADR-020 N.1, N.2, J.2–J.3): the owner's
    record and its family entry, the waiting members' records, the rows the page drew — the
    owner's, the family's and the members', in that order, the members indented, each marked head
    or candidate as the family's window decides, the second complete and marked provisional, each
    one's grant counted —, the members' processes marked, and their transaction-local leases in
    diag.grants (`local_leases`: the records of class transactionLocal). Under a window of 0 (M6a)
    the second member is the head and the third has not started; under a wider one both have run
    ahead as candidates, the third awaiting its turn at its nested admission. Answers (ok,
    details)."""
    owner = named(view["attempts"], owner_name) or {}
    member = named(view["attempts"], member_name) or {}
    following = named(view["attempts"], next_name) or {}
    family = owner.get("family") if isinstance(owner.get("family"), dict) else {}
    window = family.get("window")
    ahead = isinstance(window, int) and window > 0
    mode = "candidate" if ahead else "head"
    owner_pid, member_pid, next_pid = owner.get("pid"), member.get("pid"), following.get("pid")
    rows = {r.get("name"): r for r in view.get("memberRows", [])}
    row, next_row = rows.get(member_name, {}), rows.get(next_name, {})
    family_row = next((r for r in view.get("familyRows", []) if r.get("owner") == str(owner_pid)), {})
    family_text = family_row.get("text") or ""
    processes = {r.get("name"): r for r in view.get("processes", [])}
    order = view.get("rowOrder", [])
    at = lambda entry: order.index(entry) if entry in order else -1
    waiting = [(member_name, member_pid), (next_name, next_pid)] if ahead else [(member_name, member_pid)]
    leases = lambda pid: [lease for lease in local_leases if lease.get("holderPid") == pid]
    checks = {
        "family": isinstance(window, int) and window >= 0
                  and {key: family.get(key) for key in ("positions", "frontier", "succeeded", "failed", "cancelled",
                                                         "invalidations", "reexecutions", "unstarted", "doomed")}
                  == {"positions": 3, "frontier": 1, "succeeded": 1, "failed": 0, "cancelled": 0,
                      "invalidations": 0, "reexecutions": 0, "unstarted": 0 if ahead else 1, "doomed": False},
        "family_members": family.get("members") == [pid for _, pid in waiting] and family.get("owner") == owner_pid,
        "owner": owner.get("depth") == 0 and owner.get("member") is None and owner.get("state") == "parked",
        "member": (member.get("parent") == owner_pid and member.get("position") == 1 and member.get("mode") == mode
                   and member.get("member") == "complete" and member.get("outcome") == "succeeded"
                   and member.get("state") == "parked" and member.get("waitKind") == "turn"
                   and member.get("grants") == 1 and member.get("depth") == 1 and member.get("reexecutions") == 0),
        "next_member": (not following) if not ahead else (
                   following.get("parent") == owner_pid and following.get("position") == 2
                   and following.get("mode") == "candidate" and following.get("member") == "awaitingTurn"
                   and following.get("outcome") is None and following.get("state") == "parked"
                   and following.get("waitKind") == "turn" and following.get("grants") == 1
                   and following.get("depth") == 1 and following.get("reexecutions") == 0),
        "tree_rows": (owner_pid is not None and at(f"pid {owner_pid}") >= 0
                      and at(f"family {owner_pid}") == at(f"pid {owner_pid}") + 1
                      and at(f"pid {member_pid}") == at(f"family {owner_pid}") + 1
                      and (not ahead or at(f"pid {next_pid}") == at(f"pid {member_pid}") + 1)),
        "family_row": (family_row.get("depth") == "1" and "Family of 3 positions, 1 established" in family_text
                       and (f"window {window}: candidates may run ahead of the frontier" if ahead
                            else "window 0: one member after another") in family_text
                       and ("0 not started" if ahead else "1 not started") in family_text),
        "member_row": (row.get("depth") == "1" and row.get("mode") == mode and row.get("provisional") == "true"
                       and "provisional" in row.get("badges", []) and mode in row.get("badges", [])
                       and row.get("grants") == "1" and "complete: succeeded" in (row.get("memberText") or "")),
        "next_row": (not next_row) if not ahead else (
                       next_row.get("depth") == "1" and next_row.get("mode") == "candidate"
                       and "candidate" in next_row.get("badges", []) and "provisional" not in next_row.get("badges", [])
                       and next_row.get("grants") == "1" and "awaiting its turn" in (next_row.get("memberText") or "")),
        "marked": all(processes.get(name, {}).get("inTransaction") is True for name, _ in waiting),
        "local_grant": all(len(leases(pid)) == 1 and isinstance(leases(pid)[0].get("transaction"), int)
                           for _, pid in waiting),
    }
    return all(checks.values()), checks

def local_grants(cdp):
    """The transaction-local lease records diag.grants answers, asked through the page's client."""
    return json.loads(cdp.evaluate("""
      (async () => { const { client } = await import('/web/app.js');
                     const grants = await client.request('diag.grants', { limit: 1000 });
                     return JSON.stringify(((grants.leases || {}).records || []).filter((r) => r.class === 'transactionLocal')); })()
    """, await_promise=True))

def family_leg(owner, observer, suffix, shot_path):
    """(4) The family leg (ADR-020 N.2): see the module documentation. Answers its result."""
    stem, ext = os.path.splitext(shot_path)
    family_shot = f"{stem}-family{ext or '.png'}"
    owner_name, member_name, next_name = f"family {suffix}", f"member {suffix} 2", f"member {suffix} 3"
    leg = {"owner": owner_name, "member": member_name, "next": next_name}
    show_workspace(owner)
    start_doit(owner, family_doit(suffix))
    released = False
    try:
        refresh_processes(observer)
        view, seen = poll_processes(observer, lambda v: family_seen(v, owner_name, member_name, next_name)
                                    or workspace_status(owner)["kind"] != "busy", FAMILY_WAIT_S)
        reason = family_reason(view, owner_name, member_name, next_name)
        seen = reason is None
        leg["seen"] = seen
        if not seen:
            answered = workspace_status(owner)
            leg["reason"] = (f"the held state was not reached within {FAMILY_WAIT_S:.0f} s: {reason}"
                             if answered["kind"] == "busy" else
                             f"the owner's doit answered before the held state was reached ({answered['result']}): {reason}")
        leg["owner_record"] = named(view["attempts"], owner_name)
        leg["member_record"] = named(view["attempts"], member_name)
        leg["next_record"] = named(view["attempts"], next_name)
        family = (leg["owner_record"] or {}).get("family") or {}
        leg["window"] = family.get("window")
        # ADR-020 J.2–J.3, round 3: a live candidate's marking under the server's window.
        leg["candidate"] = {"window": leg["window"],
                            "modes": [(r or {}).get("mode") for r in (leg["member_record"], leg["next_record"])],
                            "states": [(r or {}).get("member") for r in (leg["member_record"], leg["next_record"])]}
        leg["family_rows"] = view["familyRows"]
        leg["member_rows"] = [r for r in view["memberRows"] if r.get("name", "").startswith(f"member {suffix}")]
        leg["row_order"] = view["rowOrder"]
        leg["note"] = view["attemptsNote"]
        local = local_grants(observer)
        leg["local_grants"] = local
        leg["lifecycle_keys"] = lifecycle_keys(observer)
        leg["lifecycle_text"] = view["lifecycle"]
        ok, checks = assess_family(view, owner_name, member_name, next_name, local) if seen else (False, {})
        leg["checks"] = checks
        if seen and not ok:
            leg["reason"] = "the held state was reached, but these checks failed: " + ", ".join(
                name for name, held in checks.items() if not held)
        observer.evaluate("document.querySelector('mt-processes .mt-attempts').scrollIntoView({block: 'start'})")
        screenshot(observer, family_shot)
        leg["screenshot"] = family_shot
        leg["release"] = release_from_workspace(observer, f"familyReleased{suffix}")
        released = True
        wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
        leg["doIt"] = workspace_status(owner)
        view, gone = poll_processes(observer, lambda v: named(v["attempts"], owner_name) is None
                                    and not any(r.get("name", "").startswith(f"member {suffix}") for r in v["attempts"]), 10.0)
        leg["gone_after_commit"] = gone
        keys = leg["lifecycle_keys"]
        leg["ok"] = bool(ok and keys["self"] == ["name", "priority"] and keys["regions"] == ["kept", "limit", "regions"]
                         and keys["regionCount"] == 0 and "member" not in (leg["lifecycle_text"] or "")
                         and ("1 family, 2 members: 1 awaitingTurn, 1 complete" if (leg["window"] or 0) > 0
                              else "1 family, 1 member: 1 complete") in (leg["note"] or "")
                         and leg["release"]["kind"] == "result" and leg["release"]["result"] == "'released'"
                         and leg["doIt"]["kind"] == "result" and leg["doIt"]["result"] == "'committed 60'"
                         and gone)
    finally:
        if not released:
            release(observer, f"familyReleased{suffix}")
            wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 70.0)
    return leg

SYNTHETIC_FAMILY_ATTEMPTS = {
    "total": 6, "byState": {"parked": 5, "running": 1}, "retries": 0, "families": 2, "members": 5,
    "byMember": {"complete": 2, "reexecuting": 1, "running": 2},
    "attempts": [
        {"pid": 9201, "name": "synthetic owner", "retries": 0, "state": "parked", "waitKind": "scope",
         "reads": 1, "redo": 0, "undo": 0, "grants": 1, "layers": 0, "parent": None, "position": None, "mode": None,
         "member": None, "outcome": None, "reexecutions": None, "depth": 0,
         "family": {"owner": 9201, "positions": 4, "frontier": 1, "succeeded": 1, "failed": 0, "cancelled": 0,
                    "invalidations": 1, "reexecutions": 1, "window": 2, "unstarted": 0, "doomed": False,
                    "members": [9211, 9212, 9213]}},
        {"pid": 9211, "name": "synthetic head", "retries": 0, "state": "parked", "waitKind": "turn",
         "reads": 2, "redo": 1, "undo": 0, "grants": 1, "layers": 0, "parent": 9201, "position": 1, "mode": "head",
         "member": "complete", "outcome": "failed", "reexecutions": 0, "family": None, "depth": 1},
        {"pid": 9212, "name": "synthetic candidate", "retries": 0, "state": "parked", "waitKind": "turn",
         "reads": 1, "redo": 1, "undo": 0, "grants": 0, "layers": 0, "parent": 9201, "position": 2,
         "mode": "candidate", "member": "complete", "outcome": "succeeded", "reexecutions": 0, "family": None,
         "depth": 1, "field18": 7},
        {"pid": 9213, "name": "synthetic nester", "retries": 0, "state": "parked", "waitKind": "scope",
         "reads": 0, "redo": 0, "undo": 0, "grants": 0, "layers": 1, "parent": 9201, "position": 3,
         "mode": "candidate", "member": "running", "outcome": None, "reexecutions": 1, "depth": 1,
         "family": {"owner": 9213, "positions": 2, "frontier": 0, "succeeded": 0, "failed": 0, "cancelled": 0,
                    "invalidations": 0, "reexecutions": 0, "window": 0, "unstarted": 1, "doomed": False,
                    "members": [9221]}},
        {"pid": 9221, "name": "synthetic nested", "retries": 0, "state": "running", "waitKind": None,
         "reads": 0, "redo": 0, "undo": 0, "grants": 0, "layers": 0, "parent": 9213, "position": 0, "mode": "head",
         "member": "reexecuting", "outcome": None, "reexecutions": 2, "family": None, "depth": 2},
        {"pid": 9231, "name": "synthetic stray", "retries": 0, "state": "parked", "waitKind": "checkpoint",
         "reads": 0, "redo": 0, "undo": 0, "grants": 0, "layers": 0, "parent": 9299, "position": 0, "mode": "head",
         "member": "running", "outcome": None, "reexecutions": 0, "family": None, "depth": 0}],
}

def synthetic_family_rendering(cdp):
    """Renders SYNTHETIC_FAMILY_ATTEMPTS (ADR-020 N.2: a family of a head and a candidate member,
    both complete and provisional, and of a member that is the parent of a nested family whose
    member re-executes; a member whose parent is not listed; a field the page does not know)
    through the processes tool's own refresh, the page's client stubbed for diag.attempts alone,
    and refreshes for real afterwards."""
    script = """
      (async () => {
        const { client } = await import('/web/app.js');
        const view = document.querySelector('mt-processes');
        const synthetic = { 'diag.attempts': %s };
        // A refresh the view starts meanwhile (an activity event's, after the access leg's doits,
        // or its timer's) supersedes the script's own (the view's generation), which then renders
        // nothing: wait until no refresh is in flight, the last one answered by the stub too.
        const settledRefresh = async () => {
          await view.refresh();
          const status = view.querySelector('.mt-processes-status');
          for (let i = 0; i < 200 && status && status.dataset.kind === 'busy'; i++) {
            await new Promise((resolve) => setTimeout(resolve, 50));
          }
        };
        const real = Object.getPrototypeOf(client).request;
        client.request = (op, args) => (op in synthetic ? Promise.resolve(synthetic[op]) : real.call(client, op, args));
        try {
          await settledRefresh();
          const table = view.querySelector('.mt-attempts-table');
          const rows = table ? [...table.querySelectorAll('tbody tr')] : [];
          return JSON.stringify({
            order: rows.map((tr) => tr.classList.contains('mt-family-row') ? 'family ' + tr.dataset.owner : 'pid ' + tr.dataset.pid),
            depths: rows.map((tr) => tr.dataset.depth),
            families: view.families.map((f) => ({ owner: f.owner, depth: f.depth, members: f.members, text: f.text })),
            provisional: rows.filter((tr) => tr.dataset.provisional === 'true').map((tr) => tr.dataset.pid),
            badges: rows.map((tr) => [...tr.querySelectorAll('.mt-kind')].map((b) => b.textContent)),
            modes: table ? [...table.querySelectorAll('.mt-mode[data-mode="candidate"]')].length : 0,
            memberTexts: rows.map((tr) => (tr.querySelector('.mt-table-member') || {}).textContent ?? null),
            extraHeads: table ? [...table.querySelectorAll('th.mt-table-extra')].map((th) => th.textContent) : [],
            heads: table ? [...table.querySelectorAll('th')].map((th) => th.textContent) : [],
            note: view.querySelector('.mt-attempts-count').textContent,
            totals: view.attemptTotals });
        } finally {
          delete client.request;
          await view.refresh();
        }
      })()
    """ % json.dumps(SYNTHETIC_FAMILY_ATTEMPTS)
    shown = json.loads(cdp.evaluate(script, await_promise=True))
    texts = dict(zip(shown["order"], shown["memberTexts"]))
    by_owner = {f["owner"]: f for f in shown["families"]}
    shown["ok"] = (shown["order"] == ["pid 9201", "family 9201", "pid 9211", "pid 9212", "pid 9213", "family 9213",
                                      "pid 9221", "pid 9231"]
                   and shown["depths"] == ["0", "1", "1", "1", "1", "2", "2", "0"]
                   and shown["provisional"] == ["9211", "9212"] and shown["modes"] == 2
                   and "provisional" in shown["badges"][2] and "candidate" in shown["badges"][3]
                   and "provisional" not in shown["badges"][4]
                   and "C1 · complete: failed" in (texts.get("pid 9211") or "")
                   and "C2 · complete: succeeded" in (texts.get("pid 9212") or "")
                   and shown["badges"][2] == ["head", "provisional"] and shown["badges"][3] == ["candidate", "provisional"]
                   and "re-executing · re-executed 2 times" in (texts.get("pid 9221") or "")
                   and "member of process 9299" in (texts.get("pid 9231") or "")
                   and shown["extraHeads"] == ["field18"]
                   and {"Layers", "Local grants", "Member"} <= set(shown["heads"])
                   and "window 2: candidates may run ahead of the frontier" in by_owner.get(9201, {}).get("text", "")
                   and "1 invalidation, 1 re-execution" in by_owner.get(9201, {}).get("text", "")
                   and by_owner.get(9213, {}).get("depth") == 2 and by_owner.get(9213, {}).get("members") == [9221]
                   and "2 families, 5 members: 2 complete, 1 reexecuting, 2 running" in shown["note"]
                   and (shown["totals"] or {}).get("families") == 2)
    return shown

def attempts(page_url, shot_path):
    """--attempts (ADR-019 N, I.4; ADR-020 N.2): the provisional-attempts view, the access edges and
    the families in two tabs."""
    summary = {"attempts": {}}
    result = summary["attempts"]
    owner = open_tab(page_url)
    result["owner_state"] = wait_connected(owner)
    observer = open_tab(page_url)
    result["observer_state"] = wait_connected(observer)
    suffix = str(int(time.time()))
    stem, ext = os.path.splitext(shot_path)
    access_shot = f"{stem}-access{ext or '.png'}"
    pending = []  # the checkpoints still to release should a step fail
    try:
        # The owner's connection task, before its tab is busy evaluating.
        refresh_processes(owner)
        owner_name = processes_view(owner)["selfName"]
        result["owner_name"] = owner_name

        # 1. an attempt held at a checkpoint in the owner's tab, listed in the observer's
        name = f"attempt {suffix}"
        held = {"name": name}
        result["held"] = held
        show_workspace(owner)
        start_doit(owner, held_attempt_doit(suffix))
        pending.append(f"released{suffix}")
        refresh_processes(observer)
        view, seen = poll_processes(observer, lambda v: named(v["attempts"], name) is not None
                                    or workspace_status(owner)["kind"] != "busy", 20.0)
        record = named(view["attempts"], name)
        held["record"] = record
        held["totals"] = view["attemptTotals"]
        held["note"] = view["attemptsNote"]
        held["badge"] = view["attemptsBadge"]
        held["heading"] = view["attemptsHeading"]
        held["problem"] = view["attemptsProblem"]
        held["lifecycle_text"] = view["lifecycle"]
        held["lifecycle_keys"] = lifecycle_keys(observer)
        row = next((r for r in view["processes"] if record and r["pid"] == record.get("pid")), None)
        owner_row = named(view["processes"], owner_name)
        self_row = next((r for r in view["processes"] if r["self"]), None)
        held["process_row"] = row
        held["owner_marked"] = owner_row["inTransaction"] if owner_row else None
        held["self_marked"] = self_row["inTransaction"] if self_row else None
        held["table_row"] = named(view["attemptRows"], name)
        # the processes table with the attempt's mark, the Provisional attempts section below it
        observer.evaluate("document.querySelector('mt-processes .mt-processes-section[data-kind=\"diagnostics\"]').scrollIntoView({block: 'start'})")
        screenshot(observer, shot_path)
        held["release"] = release_from_workspace(observer, f"released{suffix}")
        pending.remove(f"released{suffix}")
        wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
        held["doIt"] = workspace_status(owner)
        view, gone = poll_processes(observer, lambda v: named(v["attempts"], name) is None
                                    and not any(r["inTransaction"] for r in v["processes"] if r["name"] == name), 10.0)
        held["gone_after_commit"] = gone
        keys = held["lifecycle_keys"]
        # reads 2: the cell, and the state of the grants of the storage that the attempt has written
        # a cell of (ADR-019's amendment on refusals and grants).
        held["ok"] = bool(seen and record is not None and record.get("state") == "parked"
                          and record.get("waitKind") == "checkpoint" and record.get("retries") == 0
                          and record.get("reads") == 2 and record.get("redo") == 1 and record.get("undo") == 0
                          and isinstance(record.get("pid"), int)
                          and row is not None and row["inTransaction"] is True
                          and held["owner_marked"] is False and held["self_marked"] is False
                          and held["table_row"] is not None and held["badge"] == "diagnostics"
                          and "Provisional attempts" in (held["heading"] or "") and held["problem"] is None
                          and "attempt" not in (held["lifecycle_text"] or "")
                          and keys["self"] == ["name", "priority"] and keys["regions"] == ["kept", "limit", "regions"]
                          and (held["totals"] or {}).get("total", 0) >= 1
                          and held["release"]["kind"] == "result" and held["release"]["result"] == "'released'"
                          and held["doIt"]["kind"] == "result" and held["doIt"]["result"] == "'committed 1'"
                          and gone)

        # 2. rendering: every state, a field the page does not know by name, a cycle through an
        #    access edge
        result["rendering"] = synthetic_attempts_rendering(observer)

        # 3. a transaction waiting at its retry point for a borrow's return, its access edge and
        #    the cycle the holder closes
        waiter, holder = f"waiter {suffix}", f"holder {suffix}"
        access = {"waiter": waiter, "holder": holder}
        result["access"] = access
        show_workspace(owner)
        start_doit(owner, access_cycle_doit(suffix))
        pending.append(f"accessReleased{suffix}")
        refresh_processes(observer)

        def access_seen(v):
            w, h = named(v["processes"], waiter), named(v["processes"], holder)
            if w is None or h is None:
                return False
            edge = next((e for c in v["chains"] if c["cycle"] for e in c["edges"]
                         if e.get("pid") == w["pid"] and e.get("waitKind") == "access"), None)
            return edge is not None and edge.get("targetPid") == h["pid"] and named(v["attempts"], waiter) is not None

        view, seen = poll_processes(observer, lambda v: access_seen(v) or workspace_status(owner)["kind"] != "busy", 20.0)
        seen = access_seen(view)
        access["available"] = seen
        if seen:
            w, h = named(view["processes"], waiter), named(view["processes"], holder)
            record = named(view["attempts"], waiter)
            chain = next(c for c in view["chains"] if c["cycle"] and any(e.get("pid") == w["pid"] for e in c["edges"]))
            access["waiter_row"] = w
            access["holder_row"] = h
            access["record"] = record
            access["chain"] = chain
            access["edge_texts"] = [t for t in view["accessEdgeTexts"] if waiter in t]
            access["highlighted_chains"] = view["highlightedChains"]
            access["attempt_row"] = named(view["attemptRows"], waiter)
            observer.evaluate("document.querySelector('mt-processes .mt-chains').scrollIntoView({block: 'center'})")
            screenshot(observer, access_shot)
            result["access_screenshot"] = access_shot
            access["release"] = release_from_workspace(observer, f"accessReleased{suffix}")
            pending.remove(f"accessReleased{suffix}")
            wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
            access["doIt"] = workspace_status(owner)
            view, gone = poll_processes(observer, lambda v: named(v["attempts"], waiter) is None
                                        and not any(waiter in text for text in v["accessEdgeTexts"]), 10.0)
            access["gone_after_cancel"] = gone
            texts = access["edge_texts"]
            access["ok"] = bool(record.get("state") == "retrying" and record.get("waitKind") == "access"
                                and record.get("retries", 0) >= 1 and record.get("reads") == 0
                                and w["inTransaction"] is True and w["waitKind"] == "access" and w["cycle"] is True
                                and h["inTransaction"] is False and h["cycle"] is True
                                and access["attempt_row"] is not None and access["attempt_row"]["cycle"] == "true"
                                and access["highlighted_chains"] >= 1
                                and any("a transaction at its retry point" in t and "shared storage" in t
                                        and f"process {h['pid']} '{holder}'" in t for t in texts)
                                and access["release"]["kind"] == "result"
                                and access["doIt"]["kind"] == "result" and access["doIt"]["result"] == "'#cancelled, cell 0'"
                                and gone)
            result["complete"] = True
        else:
            answered = workspace_status(owner)
            access["reason"] = answered["result"] if answered["kind"] != "busy" else "the access edge never appeared"
            access["ok"] = False
            result["complete"] = False
            release(observer, f"accessReleased{suffix}")
            pending.remove(f"accessReleased{suffix}")
            wait_until(owner, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 70.0)
            access["doIt"] = workspace_status(owner)
        # 4. families (ADR-020 N.2): the synthetic tree, then a transaction held with a member
        #    waiting for its turn
        result["families_rendering"] = synthetic_family_rendering(observer)
        result["families"] = family_leg(owner, observer, suffix, shot_path)
        # 5. restricted Level 0 (ADR-022 N.3; slice WS-E9.2): the badge, the session's counts and
        #    the speculative attempts' rows, rendered from stubbed answers with the flag and without
        result["level0_rendering"] = synthetic_level0_rendering(observer)
        # 6. a speculative attempt held at its completion, listed from the second tab (serve
        #    --level0; skipped, and the leg incomplete, against a server without the flag)
        result["level0"] = level0_leg(owner, observer, suffix, shot_path)
        level0_ran = "skipped" not in result["level0"]
        result["complete"] = bool(result.get("complete")) and level0_ran
        result["ok"] = bool(result["held"]["ok"] and result["rendering"]["ok"] and result["access"]["ok"]
                            and result["families_rendering"]["ok"] and result["families"]["ok"]
                            and result["level0_rendering"]["ok"]
                            and (result["level0"]["ok"] if level0_ran else True))
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
        for checkpoint in pending:
            release(observer, checkpoint)
        try:
            screenshot(observer, shot_path)
        except Exception:
            pass
    owner.drain(0.5)
    observer.drain(0.5)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(owner) + problems_of(observer)
    try:
        observer.call("Browser.close")
    except Exception:
        pass
    return summary

# --edit (ADR-021 D.1, D.4, D.9; slices WS-E8.1 and WS-E8.2: the editing half) -----------------

METHOD_KINDS = ("methodAdded", "methodChanged", "methodRemoved")
CLASS_KINDS = ("classDeclared", "classDefined", "classChanged", "classRemoved", "classVersioned", "packageDefined", "packageChanged", "packageRemoved")
PACKAGE_KINDS = ("packageDefined", "packageChanged", "packageRemoved")
NEW_CLASS_NAME = "MyClass"
CLASS_COMMENT_HINT = "What the class is for, what it holds, who uses it"
EDIT_PROTOCOL = "accessing"
EDIT_REQUIRES = "Kernel-Objects"
DERIVED_PACKAGE, DERIVED_CLASS, DERIVED_PROTOCOL = "Kernel-Tests", "ClassSideFormsFixture", "class initialization"

def edit_package_name(suffix):
    """The package the --edit leg defines: a name of this run's own."""
    return f"BrowserCheck{suffix}"

def edit_removed_package_name(suffix, round_name):
    """The scratch package of one of --edit's removed-package rounds (slice WS-K45b): keep, theirs or
    merge, a name of this run's own each."""
    return f"BrowserGone{round_name.capitalize()}{suffix}"

def edit_class_name(suffix):
    """The value class the --edit leg defines in its package, versions and removes."""
    return f"BrowserPoint{suffix}"

def value_class_header(name, package, fields):
    """The header the --edit leg writes into New class…'s template: a value class of `fields`."""
    return ("Class {\n"
            f"\t#name : #{name},\n"
            "\t#superclass : #ValueObject,\n"
            "\t#kind : #value,\n"
            f"\t#fields : [ {', '.join('#' + field for field in fields)} ],\n"
            f"\t#category : '{package}'\n"
            "}")

def edit_method_source(suffix, body="checked"):
    """The method the --edit leg saves into its class: a selector of this run's own."""
    return f"browserCheck{suffix}\n\t\"saved from the browser check\"\n\t^ '{body} {suffix}'"

def broken_method_source(suffix):
    """A method that does not compile: `bar` is undeclared on line 2, column 4 (a tab, the caret,
    a space, then the name)."""
    return f"browserBroken{suffix}\n\t^ bar baz"

def compile_error_marker(source, line, column, text):
    """The marker the page shows under the editor for a compileFailed error (mt-browser.js's
    compileErrorMarker): the position and message, the offending line as written, and a caret under
    its column with the line's own tabs copied, so that it aligns at any tab size; the message alone
    without a usable position."""
    lines = str(source or "").split("\n")
    if not isinstance(line, int) or line < 1 or line > len(lines):
        return f"compile error: {text}"
    shown = lines[line - 1]
    where = min(column, len(shown) + 1) if isinstance(column, int) and column >= 1 else 1
    caret = "".join("\t" if c == "\t" else " " for c in shown[:where - 1]) + "^"
    return f"line {line}, column {where}: {text}\n{shown}\n{caret}"

def edit_refresh_plan(selection, event, own=False, dirty=False):
    """What a code.changed event asks the browser to refresh, given its selection (mt-browser.js's
    refreshPlan; ADR-021 C.7): `lists` is 'protocols' (the shown class and side) for a method change
    there, 'tree' (the packages, the selected package's classes, the shown class's protocols — the
    pane kept) for a class or package change, None otherwise; `source` is 'reload' when the shown
    method changed under an unmodified editor, 'mark' when the editor holds unsaved text, 'removed'
    when the shown method was removed, and for the shown class 'class' when it changed or got a new
    version under an unmodified pane, 'classMark' when the pane holds unsaved text, 'classRemoved'
    when it was removed; None otherwise. A method change the tab made itself (`own`) refreshes the
    lists only, a class or package change it made nothing; a retired version shown (its
    `classHash`) takes no event."""
    kind = str(event.get("kind", ""))
    retired = selection.get("classHash") is not None
    if kind in METHOD_KINDS:
        if retired or event.get("class") != selection.get("klass") or event.get("side") != selection.get("side"):
            return {"lists": None, "source": None}
        shown = selection.get("selector") is not None and selection.get("selector") == event.get("selector")
        if not shown or own:
            return {"lists": "protocols", "source": None}
        if kind == "methodRemoved":
            return {"lists": "protocols", "source": "removed"}
        return {"lists": "protocols", "source": "mark" if dirty else "reload"}
    if kind in CLASS_KINDS:
        if own:
            return {"lists": None, "source": None}
        shown = (kind not in PACKAGE_KINDS and not retired and selection.get("klass") is not None
                 and event.get("class") == selection.get("klass"))
        if not shown:
            return {"lists": "tree", "source": None}
        if kind == "classRemoved":
            return {"lists": "tree", "source": "classRemoved"}
        return {"lists": "tree", "source": "classMark" if dirty else "class"}
    return {"lists": None, "source": None}

def classification_view(classification, comment_changed=False):
    """What the class pane shows for a code.classify answer and what Save does with it
    (mt-browser.js's classificationView; ADR-021 C.4, C.5): apply for an ordinary change — the
    comment, edited apart from the header, counting as one — and for other instance variables, offer for a descriptor-changing one a
    new version may apply, neither otherwise, nor where the page asks first whether a new variable is an old one (open); the
    label the pane shows."""
    classification = classification or {}
    kind = str(classification.get("kind") or "")
    properties = [str(each) for each in classification.get("properties") or []]
    subclasses = [str(each) for each in classification.get("subclasses") or []]
    possible = classification.get("newVersionPossible") is True
    text = str(classification.get("text") or "")
    reason = classification.get("reason") if isinstance(classification.get("reason"), str) else None
    changes = classification.get("changes") or {}
    if changes.get("open") is True:
        return {"kind": "open", "apply": False, "offer": False, "properties": properties, "label": ""}
    if kind == "layoutChanging":
        return {"kind": kind, "apply": True, "offer": False, "properties": properties,
                "label": "A new variable holds nil in every object that existed, until something is stored there." if changes.get("added") else ""}
    if kind in ("noChange", "ordinary"):
        changed = properties + ["comment"] if comment_changed and "comment" not in properties else properties
        if not changed:
            return {"kind": "noChange", "apply": False, "offer": False, "properties": changed,
                    "label": "No change: the header reads as the class is."}
        return {"kind": "ordinary", "apply": True, "offer": False, "properties": changed,
                "label": f"An ordinary change ({', '.join(changed)}): applied in place."}
    if kind == "descriptorChanging":
        head = (f"The existing class can't take this change ({', '.join(properties)})" if reason is None
                else f"The existing class can't take this change: {reason}")
        if possible:
            return {"kind": kind, "apply": False, "offer": True, "properties": properties,
                    "label": f"{head}. Create new version makes a new class of this name with this header; "
                             "the old one is retired, and its objects keep it."}
        if reason is not None:
            return {"kind": kind, "apply": False, "offer": False, "properties": properties, "label": f"{text[:1].upper()}{text[1:]}."}
        if subclasses:
            why = (f"a new version of a class with subclasses is refused — {', '.join(subclasses)} "
                   "would stay under the retired class")
        else:
            why = text[text.rindex("; ") + 2:] if "; " in text else text
        return {"kind": kind, "apply": False, "offer": False, "properties": properties, "label": f"{head}, and there is no new version: {why}."}
    if kind == "refused":
        return {"kind": kind, "apply": False, "offer": False, "properties": properties,
                "label": f"Refused ({', '.join(properties)}): {text}"}
    return {"kind": kind, "apply": False, "offer": False, "properties": properties,
            "label": f"Not classified ({kind or 'no kind'}): {text}"}

def count_text(count, what="object"):
    """1 object, 12,408 objects (mt-browser.js's countText)."""
    return f"{count:,} {what}{'' if count == 1 else 's'}"

def names_text(names):
    """`a`, `b` and `c` (mt-browser.js's namesText)."""
    quoted = [f"`{name}`" for name in names]
    return " and ".join([", ".join(quoted[:-1]), quoted[-1]]) if len(quoted) > 1 else "".join(quoted)

def loss_text(removed):
    """What goes with the variables removed, as the question before a save says it, or None where no
    object has a value in them (mt-browser.js's lossText; D274)."""
    held = [each for each in removed if each.get("objects") != 0]
    if not held:
        return None
    parts = [f"{count_text(each['objects'])} {'has' if each['objects'] == 1 else 'have'} a value in `{each['name']}`"
             if isinstance(each.get("objects"), int) else f"objects may have a value in `{each['name']}`" for each in held]
    text = " and ".join([", ".join(parts[:-1]), parts[-1]]) if len(parts) > 1 else parts[0]
    value = "value is" if len(held) == 1 and held[0].get("objects") == 1 else "values are"
    return f"{text[:1].upper()}{text[1:]}. Remove {'it' if len(held) == 1 else 'them'}, and the {value} gone."

def users_text(users):
    """Which methods have to come along corrected (mt-browser.js's usersText; D274)."""
    name = lambda each: f"{each['class']}{' class' if each['side'] == 'class' else ''} >> {each['selector']}"
    gone = [each for each in users if not each.get("why")]
    stuck = [each for each in users if each.get("why")]
    parts = []
    if gone:
        count = len({name(each) for each in gone})
        parts.append(f"{count_text(count, 'method')} {'uses' if count == 1 else 'use'} {names_text(list(dict.fromkeys(each['variable'] for each in gone)))}.")
    if stuck:
        parts.append(f"{count_text(len(stuck), 'method')} can't take the new name without you.")
    parts.append("Correct it here, and it is saved together with the class." if len({name(each) for each in users}) == 1
                 else "Correct them here, and they are saved together with the class.")
    return " ".join(parts)

def new_class_template(package):
    """The header New class… opens for the selected package (mt-browser.js's newClassTemplate)."""
    quoted = "'" + str(package).replace("'", "''") + "'"
    return "\n".join(["Class {", f"\t#name : #{NEW_CLASS_NAME},", "\t#superclass : #IdentityObject,",
                      "\t#instVars : [ ],", f"\t#category : {quoted}", "}"])

def class_detail(entry):
    """The detail beside a class in the classes list (mt-browser.js's classDetail): its kind when it
    is no identity class, its version when it is not the first, retired with its version."""
    parts = []
    if entry.get("kind") and entry.get("kind") != "identity":
        parts.append(str(entry["kind"]))
    version = entry.get("version") if isinstance(entry.get("version"), int) and not isinstance(entry.get("version"), bool) else 1
    if entry.get("retired") is True:
        parts.append(f"v{version} retired")
    elif version > 1:
        parts.append(f"v{version}")
    return " · ".join(parts)

def class_key(name, class_hash=None):
    """The value a classes list item carries (mt-browser.js's classKey)."""
    return str(name) if class_hash is None else f"{name}@{class_hash}"

SYNTHETIC_CLASSIFICATIONS = [
    ("noChange", {"kind": "noChange", "properties": [], "newVersionPossible": True, "subclasses": [],
                  "text": "the header of SyntheticPoint changes nothing"}, False),
    ("comment", {"kind": "noChange", "properties": [], "newVersionPossible": True, "subclasses": [],
                 "text": "the header of SyntheticPoint changes nothing"}, True),
    ("ordinary", {"kind": "ordinary", "properties": ["category"], "newVersionPossible": True, "subclasses": [],
                  "text": "an ordinary change of SyntheticPoint (category): applied in place"}, False),
    ("layout", {"kind": "layoutChanging", "properties": ["instanceVariables"], "newVersionPossible": True, "subclasses": [],
                "text": "applied in place: `colour` comes and holds nil", "reason": None, "objects": 12408,
                "changes": {"open": False, "added": ["colour"], "removed": []}}, False),
    ("layoutMoved", {"kind": "layoutChanging", "properties": ["instanceVariables"], "newVersionPossible": True, "subclasses": [],
                     "text": "applied in place: the order of the variables changes", "reason": None, "objects": 3,
                     "changes": {"open": False, "added": [], "removed": []}}, False),
    ("open", {"kind": "refused", "properties": ["instanceVariables"], "newVersionPossible": False, "subclasses": [],
              "text": "SyntheticPoint loses `x` and gets `z`, and nobody has said ...", "reason": None, "objects": 3,
              "changes": {"open": True, "added": ["z"], "removed": [{"name": "x", "objects": 3}]}}, False),
    ("behind", {"kind": "descriptorChanging", "properties": ["instanceVariables"], "newVersionPossible": False, "subclasses": ["SyntheticChild"],
                "reason": "write colour after radius, for the objects that exist get a new variable behind those that they have", "objects": None,
                "text": "the existing class can't take this change: write colour after radius, for the objects that exist get a new variable behind "
                        "those that they have; a new version of a class with subclasses is refused (SyntheticChild)"}, False),
    ("offer", {"kind": "descriptorChanging", "properties": ["fields"], "newVersionPossible": True, "subclasses": [],
               "text": "a descriptor-changing change of SyntheticPoint (fields): never applied to the existing class (§28.6.1); a new version applies it (§28.6.2)"}, False),
    ("subclasses", {"kind": "descriptorChanging", "properties": ["instanceVariables"], "newVersionPossible": False,
                    "subclasses": ["SyntheticChild", "SyntheticOther"],
                    "text": "a descriptor-changing change of SyntheticParent (instanceVariables): never applied to the existing class (§28.6.1); a new version of a class with subclasses is refused (SyntheticChild, SyntheticOther)"}, False),
    ("refused", {"kind": "refused", "properties": ["name"], "newVersionPossible": False, "subclasses": [],
                 "text": "a rename is refused: define the class under its new name and remove the old one"}, False),
]

def class_state(cdp):
    """The browser's class pane and lists as the page shows them."""
    return json.loads(cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser');
               const items = (list) => [...b.querySelectorAll('.mt-list[data-list="' + list + '"] .mt-list-item')]
                 .map((li) => ({ value: li.dataset.value, name: li.dataset.name ?? null, retired: li.dataset.retired ?? null,
                                 version: li.dataset.version ?? null, classHash: li.dataset.classHash ?? null,
                                 detail: (li.querySelector('.mt-list-detail') || {}).textContent ?? '',
                                 selected: li.getAttribute('aria-selected') === 'true' }));
               const pane = b.querySelector('.mt-browser-classpane');
               const box = b.querySelector('.mt-browser-classification');
               const pre = b.querySelector('.mt-browser-text');
               const newVersion = [...pane.querySelectorAll('button')].find((button) => button.textContent === 'Create new version');
               return JSON.stringify({ selection: b.selection, classEditing: b.classEditing, classDirty: b.isClassDirty,
                                       paneShown: !pane.hidden, header: b.querySelector('.mt-browser-header').value,
                                       comment: b.querySelector('.mt-browser-comment').value,
                                       commentHint: b.querySelector('.mt-browser-comment').placeholder,
                                       classification: box.hidden ? null : box.textContent, classificationKind: box.dataset.kind ?? null,
                                       newVersionShown: !newVersion.hidden,
                                       text: pre.hidden ? null : pre.textContent,
                                       heading: b.querySelector('.mt-browser-heading').textContent,
                                       marker: b.querySelector('.mt-browser-marker').hidden ? null : b.querySelector('.mt-browser-marker').textContent,
                                       warnings: [...b.querySelectorAll('.mt-browser-warnings li')].map((li) => li.textContent),
                                       status: b.querySelector('.mt-browser-status').textContent,
                                       statusKind: b.querySelector('.mt-browser-status').dataset.kind,
                                       packages: items('packages'), classes: items('classes'),
                                       protocols: items('protocols').map((item) => item.value),
                                       selectors: items('selectors').map((item) => item.value) }); })()
    """))

def editor_state(cdp):
    """The browser's method editor and lists as the page shows them."""
    return json.loads(cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser');
               const shown = (selector) => { const el = b.querySelector(selector); return el && !el.hidden ? el.textContent : null; };
               const values = (list) => [...b.querySelectorAll('.mt-list[data-list="' + list + '"] .mt-list-item')].map((li) => li.dataset.value);
               const editor = b.querySelector('.mt-browser-editor');
               const heading = b.querySelector('.mt-browser-heading');
               const bar = b.querySelector('.mt-browser-editbar');
               const save = [...bar.querySelectorAll('button')].find((button) => button.textContent === 'Save');
               return JSON.stringify({ selection: b.selection, editing: b.editing, dirty: b.isDirty,
                                       editorShown: !editor.hidden, readOnly: editor.readOnly, source: editor.value,
                                       saveShown: !bar.hidden && !save.hidden, note: shown('.mt-browser-editnote'),
                                       protocol: b.querySelector('.mt-browser-protocol input').value,
                                       heading: heading.textContent, changed: heading.dataset.changed ?? null,
                                       marker: shown('.mt-browser-marker'),
                                       warnings: [...b.querySelectorAll('.mt-browser-warnings li')].map((li) => li.textContent),
                                       status: b.querySelector('.mt-browser-status').textContent,
                                       statusKind: b.querySelector('.mt-browser-status').dataset.kind,
                                       statusTag: b.querySelector('.mt-browser-status').dataset.tag,
                                       packages: values('packages'), classes: values('classes'),
                                       protocols: values('protocols'), selectors: values('selectors'),
                                       exportShown: !b.querySelector('.mt-browser-export').hidden,
                                       exportFiles: [...b.querySelectorAll('.mt-browser-export-files option')].map((o) => o.textContent),
                                       exportText: b.querySelector('.mt-browser-export-text').value,
                                       removeMethodEnabled: b.querySelector('.mt-browser-menu[data-menu="selectors"] [data-action="removeMethod"]').getAttribute('aria-disabled') !== 'true' }); })()
    """))

def browser_button(label, column=None):
    """The mt-browser button labelled `label` (in the list column `column` when given), as a
    JavaScript expression."""
    scope = f"document.querySelector('mt-browser .mt-browser-column[data-list=\"{column}\"]')" if column else "document.querySelector('mt-browser')"
    return f"[...{scope}.querySelectorAll('button')].find((b) => b.textContent === {json.dumps(label)})"

# The pane menus (slice WS-E10.1): each list's ▾ button (mt-browser.js's MENU_BUTTONS) and its menu.
MENU_BUTTONS = {"packages": "Package ▾", "classes": "Class ▾", "protocols": "Protocol ▾", "selectors": "Method ▾"}

def pane_menu(pane):
    """The menu of the list `pane` (packages, classes, protocols, selectors), as a JavaScript expression."""
    return f"document.querySelector('mt-browser .mt-browser-menu[data-menu=\"{pane}\"]')"

def pane_menu_entry(pane, label):
    """The entry labelled `label` of the menu of the list `pane`, as a JavaScript expression."""
    return f"[...{pane_menu(pane)}.querySelectorAll('[role=\"menuitem\"]')].find((li) => li.textContent === {json.dumps(label)})"

def choose_menu(cdp, pane, label):
    """Opens the menu of the list `pane` by a real click on its ▾ button and chooses `label` by a real
    click (slice WS-E10.1: the tool bars' buttons are menu entries now); answers whether the entry
    was enabled."""
    click_element(cdp, browser_button(MENU_BUTTONS[pane], pane))
    wait_until(cdp, f"!{pane_menu(pane)}.hidden", 5.0)
    enabled = cdp.evaluate(f"{pane_menu_entry(pane, label)}.getAttribute('aria-disabled') !== 'true'")
    click_element(cdp, pane_menu_entry(pane, label))
    return enabled

def pane_button(pane, label):
    """A button of the class pane ('classpane') or the package pane ('packagepane'), as a JavaScript expression."""
    return f"[...document.querySelectorAll('mt-browser .mt-browser-{pane} button')].find((b) => b.textContent === {json.dumps(label)})"

def browser_idle(cdp, extra="true", seconds=10.0):
    """Waits until the browser's status is not busy (and `extra` holds)."""
    return wait_until(cdp, f"document.querySelector('mt-browser .mt-browser-status').dataset.kind !== 'busy' && ({extra})", seconds)

def show_browser(cdp):
    """Opens the Browser view through a real click on its menu item."""
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"browser\"]')")
    wait_until(cdp, "!document.getElementById('view-browser').hidden")

def open_browser_on(cdp, package, klass, protocol=None):
    """Opens the Browser view (a real click on the menu item) and selects a package, a class and a
    protocol through clicks on the list items."""
    show_browser(cdp)
    select_in_browser(cdp, "packages", package)
    if klass is not None:
        select_in_browser(cdp, "classes", klass)
    if protocol is not None:
        select_in_browser(cdp, "protocols", protocol)

def set_editor(cdp, text, select_all=False):
    """Puts `text` into the browser's method editor, as typing would (selected with `select_all`)."""
    cdp.evaluate("""
      (() => { const ta = document.querySelector('mt-browser .mt-browser-editor'); ta.value = %s; ta.focus();
               if (%s) { ta.setSelectionRange(0, ta.value.length); } return 'set'; })()
    """ % (json.dumps(text), "true" if select_all else "false"))

def set_class_pane(cdp, header, comment=None):
    """Puts `header` (and `comment`) into the class pane, as typing would."""
    cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser');
               b.querySelector('.mt-browser-header').value = %s;
               if (%s !== null) { b.querySelector('.mt-browser-comment').value = %s; }
               b.querySelector('.mt-browser-header').focus(); return 'set'; })()
    """ % (json.dumps(header), json.dumps(comment), json.dumps(comment)))

def request_through_client(cdp, op, args):
    """A request through the page's client; the answer, or { error, text, details } when it fails."""
    return json.loads(cdp.evaluate("""
      (async () => { const { client } = await import('/web/app.js');
                     try { return JSON.stringify({ result: await client.request(%s, %s) }); }
                     catch (error) { return JSON.stringify({ error: error.tag, text: error.message, details: error.details ?? null }); } })()
    """ % (json.dumps(op), json.dumps(args)), await_promise=True))

def method_source_of(cdp, klass, selector):
    """code.source of a method, asked through the page's client; the error's tag when it fails."""
    answer = request_through_client(cdp, "code.source", {"class": klass, "side": "instance", "selector": selector})
    return answer["result"] if "result" in answer else {"error": answer["error"]}

def save_through_client(cdp, klass, source, category):
    """code.save through the page's client (another tab's save, as far as the first tab can tell)."""
    answer = request_through_client(cdp, "code.save", {"class": klass, "side": "instance", "source": source, "category": category})
    return answer["result"] if "result" in answer else {"error": answer["error"], "text": answer["text"]}

def has_item(list_name, value):
    """A JavaScript expression: whether the browser's list `list_name` holds an item of `value`."""
    return (f"[...document.querySelectorAll('mt-browser .mt-list[data-list=\"{list_name}\"] .mt-list-item')]"
            f".some((li) => li.dataset.value === {json.dumps(value)})")

def has_selector(selector):
    """A JavaScript expression: whether the selectors list holds `selector`."""
    return has_item("selectors", selector)

def press_key(cdp, key, code, keycode, modifiers=2):
    """A key press with modifiers (2: Ctrl) as DevTools input events."""
    for kind in ("keyDown", "keyUp"):
        cdp.call("Input.dispatchKeyEvent", type=kind, modifiers=modifiers, key=key, code=code, windowsVirtualKeyCode=keycode)

def synthetic_classification_rendering(cdp):
    """Renders SYNTHETIC_CLASSIFICATIONS through the class pane's own renderClassification — no
    request — and compares each sentence, kind and Create new version's visibility with
    classification_view's; the pane's classification is cleared afterwards."""
    rendered = json.loads(cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser');
               const box = b.querySelector('.mt-browser-classification');
               const button = [...b.querySelectorAll('.mt-browser-classpane button')].find((each) => each.textContent === 'Create new version');
               const out = %s.map(([name, classification, comment]) => {
                 const view = b.renderClassification(classification, comment);
                 return { name, view, text: box.textContent, kind: box.dataset.kind ?? null, shown: !box.hidden, offer: !button.hidden };
               });
               b.renderClassification(null);
               return JSON.stringify(out); })()
    """ % json.dumps([[name, classification, comment] for name, classification, comment in SYNTHETIC_CLASSIFICATIONS])))
    checks = {}
    for (name, classification, comment), shown in zip(SYNTHETIC_CLASSIFICATIONS, rendered):
        expected = classification_view(classification, comment)
        # Without a sentence there is no line: the question before the save, or the one after it, says it.
        said = expected["label"] != ""
        checks[name] = (shown["view"] == expected and shown["text"] == expected["label"] and shown["kind"] == (expected["kind"] if said else None)
                        and shown["shown"] == said and shown["offer"] == expected["offer"])
    return {"rendered": rendered, "checks": checks, "ok": all(checks.values())}

# --edit's panes (slice WS-K9): the class pane's divider and the method editor alone above its bar --

PANES_HEIGHT = 1000  # the viewport's height while the divider is checked: room for every move
PANES_TALLER = 150  # how much taller the window gets while the method editor is checked
# Each text area's grip (its computed resize): a handle only where it works and trades space.
TEXT_AREA_GRIPS = {"header": "none", "comment": "none", "editor": "none", "export": "none",
                   "workspace": "none", "packageComment": "vertical"}
TEXT_AREAS = {"header": "mt-browser .mt-browser-header", "comment": "mt-browser .mt-browser-comment",
              "editor": "mt-browser .mt-browser-editor", "export": "mt-browser .mt-browser-export-text",
              "workspace": "mt-workspace textarea", "packageComment": "mt-browser .mt-browser-package-comment"}

def divider_split(wanted, total, header, comment):
    """Where the class pane's divider puts the boundary (mt-browser.js's dividerSplit; slice WS-K9):
    the definition `wanted` pixels high, clamped so that each pane keeps its minimum height (`min`)
    within the two panes' `total`, the comment the rest, and `split`, the definition's per cent of
    the height the two grow into beyond their bases (`base`: padding and border); None when nothing
    is laid out."""
    high = max(header["min"], total - comment["min"])
    height = min(max(wanted, header["min"]), high)
    growable = total - header["base"] - comment["base"]
    split = min(100.0, max(0.0, 100.0 * (height - header["base"]) / growable)) if growable > 0 else None
    return {"header": height, "comment": total - height, "split": split}

def class_panes(cdp):
    """The class pane as laid out (slice WS-K9): the definition's and the comment's boxes with their
    minimum and base heights, line height and grip, the divider's place, role, orientation, tab stop,
    the pane it controls, label, ARIA values, cursor and focus, the class bar's top, the pane's
    --mt-browser-split and the element that has the focus."""
    return json.loads(cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser');
               const px = (value) => parseFloat(value) || 0;
               const box = (el) => { const r = el.getBoundingClientRect(); const s = getComputedStyle(el);
                 return { top: r.top, height: r.height, bottom: r.bottom, min: px(s.minHeight), resize: s.resize,
                          base: px(s.paddingTop) + px(s.paddingBottom) + px(s.borderTopWidth) + px(s.borderBottomWidth),
                          lineHeight: px(s.lineHeight) }; };
               const header = b.querySelector('.mt-browser-header');
               const divider = b.querySelector('.mt-browser-divider');
               const d = divider.getBoundingClientRect();
               const active = document.activeElement;
               return JSON.stringify({ header: box(header), comment: box(b.querySelector('.mt-browser-comment')),
                 divider: { x: d.left + d.width / 2, y: d.top + d.height / 2, text: divider.textContent,
                            role: divider.getAttribute('role'), orientation: divider.getAttribute('aria-orientation'),
                            tabIndex: divider.tabIndex, label: divider.getAttribute('aria-label'),
                            controlsDefinition: document.getElementById(divider.getAttribute('aria-controls')) === header,
                            now: Number(divider.getAttribute('aria-valuenow')), min: Number(divider.getAttribute('aria-valuemin')),
                            max: Number(divider.getAttribute('aria-valuemax')), cursor: getComputedStyle(divider).cursor,
                            focused: active === divider },
                 barTop: b.querySelector('.mt-browser-classbar').getBoundingClientRect().top,
                 split: b.querySelector('.mt-browser-classpane').style.getPropertyValue('--mt-browser-split'),
                 active: active ? `${active.tagName.toLowerCase()}.${active.className}` : null }); })()
    """))

def resize_viewport(cdp, size, height=None):
    """The viewport `height` pixels high through DevTools' device metrics, or without `height` back to
    the window's `size` by an override of that size: a cleared override takes effect only when the
    tab renders next, which the --edit leg's first tab, hidden behind the second, does not do at once
    (it lays out at a stale height meanwhile); an override of the window's own size changes nothing,
    and the leg's browser closes with the leg. Waits until the page is laid out at the height."""
    target = size[1] if height is None else height
    cdp.call("Emulation.setDeviceMetricsOverride", width=size[0], height=target, deviceScaleFactor=0, mobile=False)
    wait_until(cdp, f"window.innerHeight === {int(target)}", 5.0)

def drag_vertically(cdp, x, y, dy, steps=5):
    """A drag with the left button from (x, y) by dy pixels down, as DevTools input events."""
    cdp.call("Input.dispatchMouseEvent", type="mouseMoved", x=x, y=y)
    cdp.call("Input.dispatchMouseEvent", type="mousePressed", x=x, y=y, button="left", buttons=1, clickCount=1)
    for step in range(1, steps + 1):
        cdp.call("Input.dispatchMouseEvent", type="mouseMoved", x=x, y=y + dy * step / steps, button="left", buttons=1)
    cdp.call("Input.dispatchMouseEvent", type="mouseReleased", x=x, y=y + dy, button="left", buttons=0, clickCount=1)

def divider_values(state):
    """The ARIA values the divider should carry (the WAI-ARIA window splitter): the definition's per
    cent of the two panes' height, now and at either pane's minimum, unrounded."""
    header, comment = state["header"], state["comment"]
    total = header["height"] + comment["height"]
    return {"now": 100.0 * header["height"] / total, "min": 100.0 * header["min"] / total,
            "max": 100.0 * max(header["min"], total - comment["min"]) / total}

def assess_divider_move(before, after, expected_header, tolerance=1.0):
    """Whether one move of the class pane's divider did what the owner asked (slice WS-K9): the
    definition's and the comment's heights changed in opposite directions by the same amount, the
    definition `expected_header` pixels high (divider_split's answer), each pane at least its
    minimum, the class bar where it was, and the divider's ARIA values those of the new heights
    (divider_values, rounded to whole per cents)."""
    dh = after["header"]["height"] - before["header"]["height"]
    dc = after["comment"]["height"] - before["comment"]["height"]
    values = divider_values(after)
    checks = {
        "moved": abs(dh) > tolerance,
        "opposite": dh * dc < 0 and abs(dh + dc) <= tolerance,
        "where": abs(after["header"]["height"] - expected_header) <= tolerance,
        "minimums": (after["header"]["height"] >= after["header"]["min"] - tolerance
                     and after["comment"]["height"] >= after["comment"]["min"] - tolerance),
        "bar_kept": abs(after["barTop"] - before["barTop"]) <= tolerance,
        "aria": all(abs(after["divider"][key] - values[key]) <= 0.5 + 1e-9 for key in ("now", "min", "max")),
    }
    return {"header": [round(before["header"]["height"], 1), round(after["header"]["height"], 1)],
            "comment": [round(before["comment"]["height"], 1), round(after["comment"]["height"], 1)],
            "checks": checks, "ok": all(checks.values())}

def divider_steps(cdp, front=None):
    """The class pane's divider (slice WS-K9; the WAI-ARIA window splitter), with the viewport
    PANES_HEIGHT high so that every move has room, restored afterwards: a separator, horizontal, a
    tab stop, controlling the definition, the row-resize cursor; a drag through input events from
    the definition's text moves the boundary where the pointer goes and leaves the focus there;
    Shift+Tab from the comment reaches the divider, and Up, Enter (to the definition's minimum),
    Enter again (back), End and Home move it; a last drag from Home. Each move is assessed by
    assess_divider_move against divider_split's place. The tab is brought to the front first — a
    pointer move waits for a frame, which a hidden tab does not draw (5 s a move) — and `front`, the
    tab in front before, back afterwards."""
    size = json.loads(cdp.evaluate("JSON.stringify([window.innerWidth, window.innerHeight])"))
    moves = {}
    cdp.call("Page.bringToFront")
    resize_viewport(cdp, size, PANES_HEIGHT)
    try:
        cdp.evaluate("document.querySelector('mt-browser .mt-browser-header').focus(); 'focused'")
        start = class_panes(cdp)
        divider = start["divider"]
        shape = {"role": divider["role"] == "separator", "orientation": divider["orientation"] == "horizontal",
                 "tab_stop": divider["tabIndex"] == 0, "controls": divider["controlsDefinition"],
                 "label": bool(divider["label"]) and divider["text"] == "Comment",
                 "cursor": divider["cursor"] == "row-resize",
                 "no_grips": start["header"]["resize"] == "none" and start["comment"]["resize"] == "none"}

        def where(state, wanted):
            total = state["header"]["height"] + state["comment"]["height"]
            return divider_split(wanted, total, state["header"], state["comment"])["header"]

        def move(name, state, expected, act):
            act()
            after = class_panes(cdp)
            moves[name] = assess_divider_move(state, after, expected)
            return after

        # a third of the way to the comment's minimum, pressed while the definition has the focus
        dy = round((start["comment"]["height"] - start["comment"]["min"]) / 3)
        state = move("drag", start, where(start, start["header"]["height"] + dy),
                     lambda: drag_vertically(cdp, divider["x"], divider["y"], dy))
        moves["drag"]["checks"]["focus_kept"] = state["active"] == start["active"] == "textarea.mt-browser-header"
        moves["drag"]["ok"] = all(moves["drag"]["checks"].values())
        cdp.evaluate("document.querySelector('mt-browser .mt-browser-comment').focus(); 'focused'")
        press_key(cdp, "Tab", "Tab", 9, modifiers=8)
        state = class_panes(cdp)
        reached = state["divider"]["focused"]
        state = move("up", state, where(state, state["header"]["height"] - state["header"]["lineHeight"]),
                     lambda: press_key(cdp, "ArrowUp", "ArrowUp", 38, modifiers=0))
        kept = state["header"]["height"]
        state = move("enter", state, state["header"]["min"], lambda: press_key(cdp, "Enter", "Enter", 13, modifiers=0))
        state = move("enter_again", state, kept, lambda: press_key(cdp, "Enter", "Enter", 13, modifiers=0))
        state = move("end", state, where(state, state["header"]["height"] + state["comment"]["height"] - state["comment"]["min"]),
                     lambda: press_key(cdp, "End", "End", 35, modifiers=0))
        state = move("home", state, state["header"]["min"], lambda: press_key(cdp, "Home", "Home", 36, modifiers=0))
        x, y, half = state["divider"]["x"], state["divider"]["y"], round((state["comment"]["height"] - state["comment"]["min"]) / 2)
        state = move("drag_back", state, where(state, state["header"]["height"] + half),
                     lambda: drag_vertically(cdp, x, y, half))
    finally:
        resize_viewport(cdp, size)
        if front is not None:
            front.call("Page.bringToFront")
    split = class_panes(cdp)["split"]
    return {"shape": shape, "reached_by_shift_tab": reached, "moves": moves, "split": split,
            "ok": all(shape.values()) and reached and all(each["ok"] for each in moves.values()) and bool(split)}

def method_panes(cdp):
    """The method editor and its tool bar as laid out (slice WS-K9): each one's top, bottom and height,
    the editor's grip, and the viewport's height."""
    return json.loads(cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser');
               const box = (el) => { const r = el.getBoundingClientRect();
                 return { top: r.top, bottom: r.bottom, height: r.height, resize: getComputedStyle(el).resize }; };
               return JSON.stringify({ editor: box(b.querySelector('.mt-browser-editor')),
                                       bar: box(b.querySelector('.mt-browser-editbar')), viewport: window.innerHeight }); })()
    """))

def assess_lone_editor(before, after, delta, tolerance=1.0):
    """Whether the method editor, the one pane above its tool bar, fills the space and the bar stays
    fixed under it when the window gets `delta` pixels taller (slice WS-K9): no grip, the editor
    `delta` taller, the bar as high as before, right under the editor and as far from the window's
    bottom as before."""
    gap = lambda state: state["viewport"] - state["bar"]["bottom"]
    checks = {
        "no_grip": before["editor"]["resize"] == "none" and after["editor"]["resize"] == "none",
        "editor_fills": abs(after["editor"]["height"] - before["editor"]["height"] - delta) <= tolerance,
        "bar_height_kept": abs(after["bar"]["height"] - before["bar"]["height"]) <= tolerance,
        "bar_under_editor": all(abs(state["bar"]["top"] - state["editor"]["bottom"]) <= tolerance for state in (before, after)),
        "bar_at_bottom": abs(gap(after) - gap(before)) <= tolerance,
    }
    return {"editor": [round(before["editor"]["height"], 1), round(after["editor"]["height"], 1)],
            "bar": [round(before["bar"]["top"], 1), round(after["bar"]["top"], 1)], "checks": checks, "ok": all(checks.values())}

def lone_editor_steps(cdp):
    """The method view (slice WS-K9): the window PANES_TALLER pixels taller and back, assessed by
    assess_lone_editor both ways."""
    before = method_panes(cdp)
    size = json.loads(cdp.evaluate("JSON.stringify([window.innerWidth, window.innerHeight])"))
    resize_viewport(cdp, size, size[1] + PANES_TALLER)
    try:
        taller = method_panes(cdp)
    finally:
        resize_viewport(cdp, size)
    back = method_panes(cdp)
    grown, restored = assess_lone_editor(before, taller, PANES_TALLER), assess_lone_editor(taller, back, -PANES_TALLER)
    return {"taller": grown, "back": restored, "ok": grown["ok"] and restored["ok"]}

def text_area_grips(cdp):
    """Every text area's grip as the page computes it (its resize), by TEXT_AREAS' names."""
    return json.loads(cdp.evaluate("JSON.stringify(Object.fromEntries(Object.entries(%s).map(([name, selector]) => "
                                   "[name, getComputedStyle(document.querySelector(selector)).resize])))" % json.dumps(TEXT_AREAS)))

# --edit's method menu (ADR-022 J row 7; slice WS-E9.1): Implementors and Senders ---------------

METHOD_MENU = "Method ▾"
REFERENCE_ENTRIES = ["Implementors", "Senders"]
# The method menu's entries since slice WS-E10.1 (mt-browser.js's MENU_ENTRIES.selectors): the
# references first, then New method… and Remove method…, which were buttons of the tool bar before.
METHOD_ENTRIES = REFERENCE_ENTRIES + ["New method…", "Remove method…"]
REFERENCES_PAGE = 100  # ToolSession methodListLimit: an Implementors or Senders list's page
MENU_KERNEL_PACKAGE, MENU_KERNEL_CLASS, MENU_KERNEL_PROTOCOL, MENU_KERNEL_SELECTOR = (
    "System", "PackageManager", "printing", "printOn:")

def reference_label(row):
    """One method of an Implementors or Senders list (mt-browser.js's referenceLabel; slice
    WS-E9.1): its label `Class >> selector` (`Class class >> selector` on the class side) and its
    detail `package · protocol`, what the browser navigates by."""
    side = " class" if row.get("side") == "class" else ""
    parts = [part for part in (row.get("package"), row.get("protocol")) if isinstance(part, str) and part]
    return {"label": f"{row.get('class')}{side} >> {row.get('selector')}", "detail": " · ".join(parts)}

def references_heading(operation, answer, shown):
    """The heading of an Implementors, Senders or (since slice WS-E10.1) Class references list
    (mt-browser.js's referencesHeading): what it lists, the selector or the class, and how many of
    the answer's total methods it shows."""
    total = answer.get("total")
    total = total if isinstance(total, int) and not isinstance(total, bool) else shown
    count = f"{total} method{'' if total == 1 else 's'}" if shown >= total else f"{shown} of {total} methods"
    if operation == "code.references":
        return f"References to {answer.get('name')}  ·  {count}"
    what = "Senders" if operation == "code.senders" else "Implementors"
    return f"{what} of #{answer.get('selector')}  ·  {count}"

def edit_caller_source(suffix):
    """The method the menu's step saves into the leg's class: it sends the leg's selector from a
    block, so that Senders finds it through the block's literals (a CompiledBlock's frame)."""
    return f"browserCaller{suffix}\n\t\"sends the checked selector from a block\"\n\t^ #(1) collect: [ :each | self browserCheck{suffix} ]"

def edit_class_side_source(suffix):
    """The class side's method of the leg's selector, a second implementor."""
    return f"browserCheck{suffix}\n\t^ #classSide"

def references_state(cdp):
    """The browser's method menu and its Implementors or Senders list as the page shows them."""
    return json.loads(cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser');
               const pane = b.querySelector('.mt-browser-references');
               const menu = b.querySelector('.mt-browser-menu[data-menu="selectors"]');
               const button = [...b.querySelectorAll('.mt-browser-column[data-list="selectors"] button')].find((each) => each.textContent === %s);
               const more = [...pane.querySelectorAll('button')].find((each) => each.textContent === 'More');
               const note = pane.querySelector('.mt-browser-references-note');
               const active = document.activeElement;
               const side = b.querySelector('.mt-side-button[aria-pressed="true"]');
               return JSON.stringify({
                 references: b.references, paneShown: !pane.hidden,
                 heading: pane.querySelector('.mt-browser-references-heading').textContent,
                 note: note.hidden ? null : note.textContent, moreShown: !more.hidden,
                 rows: [...pane.querySelectorAll('.mt-list-item')].map((li) => ({
                   label: li.querySelector('.mt-list-label').textContent,
                   detail: (li.querySelector('.mt-list-detail') || {}).textContent ?? '',
                   selected: li.getAttribute('aria-selected') === 'true' })),
                 listRole: pane.querySelector('.mt-list').getAttribute('role'),
                 menuShown: !menu.hidden, menuRole: menu.getAttribute('role'),
                 entries: [...menu.querySelectorAll('[role="menuitem"]')].map((li) => li.textContent),
                 buttonDisabled: button.disabled, expanded: button.getAttribute('aria-expanded'),
                 hasPopup: button.getAttribute('aria-haspopup'),
                 focus: !active ? null : active.getAttribute('role') === 'menuitem' ? `menuitem ${active.textContent}`
                        : active === button ? 'button' : active.classList.contains('mt-browser-references-list') ? 'list'
                        : active.tagName.toLowerCase(),
                 sideShown: side ? side.dataset.side : null,
                 selection: b.selection, editing: b.editing,
                 status: b.querySelector('.mt-browser-status').textContent }); })()
    """ % json.dumps(METHOD_MENU)))

def menu_entry(label):
    """The method menu's entry labelled `label`, as a JavaScript expression."""
    return f"[...document.querySelectorAll('mt-browser .mt-browser-menu[data-menu=\"selectors\"] [role=\"menuitem\"]')].find((li) => li.textContent === {json.dumps(label)})"

def reference_row(index):
    """The Implementors or Senders list's method at `index` (0-based), as a JavaScript expression."""
    return f"document.querySelectorAll('mt-browser .mt-browser-references .mt-list-item')[{int(index)}]"

def right_click_element(cdp, selector_js):
    """A click of the right button at the centre of the element the JavaScript expression answers
    (the page's contextmenu event), through input events; answers the point."""
    rect = json.loads(cdp.evaluate(f"""
      (() => {{ const el = {selector_js}; if (!el) return 'null';
               el.scrollIntoView({{block: 'nearest'}});
               const r = el.getBoundingClientRect();
               return JSON.stringify({{x: r.x + r.width / 2, y: r.y + r.height / 2, w: r.width}}); }})()
    """))
    if rect is None or rect["w"] == 0:
        raise RuntimeError(f"nothing to right-click for {selector_js}")
    for kind in ("mousePressed", "mouseReleased"):
        cdp.call("Input.dispatchMouseEvent", type=kind, x=rect["x"], y=rect["y"], button="right", buttons=2 if kind == "mousePressed" else 0, clickCount=1)
    return rect

def references_idle(cdp, operation, selector, shown=None, seconds=15.0):
    """Waits until the list of `operation` for `selector` is shown (with `shown` methods when given)
    and the browser is not busy."""
    count = "" if shown is None else f" && r.rows.length === {int(shown)}"
    return browser_idle(cdp, f"(() => {{ const r = document.querySelector('mt-browser').references; return r !== null && r.operation === {json.dumps(operation)} && r.selector === {json.dumps(selector)}{count}; }})()", seconds)

def references_steps(first, package, klass, selector, suffix, shot_path):
    """The method menu (ADR-022 J row 7, slice WS-E9.1) on the --edit leg's class, its method
    browserCheck<n> selected and unmodified: see the module documentation, step (4b); the list of
    printOn:'s implementors in a screenshot (shot_path). Answers the checks; leaves the first tab
    showing browserCheck<n> again, the leg's two other methods removed."""
    result = {}
    caller = f"browserCaller{suffix}"
    def own(side, chosen, protocol=EDIT_PROTOCOL):
        return reference_label({"class": klass, "side": side, "selector": chosen, "package": package, "protocol": protocol})
    result["saved"] = {"caller": save_through_client(first, klass, edit_caller_source(suffix), EDIT_PROTOCOL),
                       "class_side": request_through_client(first, "code.save", {"class": klass, "side": "class",
                                                                                 "source": edit_class_side_source(suffix), "category": EDIT_PROTOCOL})}
    browser_idle(first, f"document.querySelector('mt-browser').selection.selector === {json.dumps(selector)}", 10.0)
    # (a) Method ▾, a real click: the menu with its two entries, the focus on the first
    before = references_state(first)
    click_element(first, browser_button(METHOD_MENU, "selectors"))
    wait_until(first, "!document.querySelector('mt-browser .mt-browser-menu[data-menu=\"selectors\"]').hidden", 5.0)
    state = references_state(first)
    result["menu"] = {"entries": state["entries"], "focus": state["focus"], "expanded": state["expanded"],
                      "ok": not before["buttonDisabled"] and before["hasPopup"] == "menu" and before["expanded"] == "false"
                            and state["menuShown"] and state["menuRole"] == "menu" and state["entries"] == METHOD_ENTRIES
                            and state["focus"] == "menuitem Implementors" and state["expanded"] == "true"}
    # (b) Implementors, a real click: the instance side and the class side, the instance side first
    click_element(first, menu_entry("Implementors"))
    references_idle(first, "code.implementors", selector)
    state = references_state(first)
    rows = [own("instance", selector), own("class", selector)]
    result["implementors"] = {"heading": state["heading"], "rows": state["rows"],
                              "ok": state["paneShown"] and not state["menuShown"] and state["expanded"] == "false"
                                    and state["listRole"] == "listbox" and state["note"] is None and not state["moreShown"]
                                    and state["heading"] == references_heading("code.implementors", {"selector": selector, "total": 2}, 2)
                                    and [(row["label"], row["detail"]) for row in state["rows"]] == [(row["label"], row["detail"]) for row in rows]}
    # (c) the class side's row, a real click: the browser on the class side's method, the list open
    click_element(first, reference_row(1))
    browser_idle(first, f"document.querySelector('mt-browser').editing?.side === 'class' && document.querySelector('mt-browser').editing?.selector === {json.dumps(selector)}", 15.0)
    state = references_state(first)
    result["browse_class_side"] = {"selection": state["selection"], "side": state["sideShown"],
                                   "ok": state["selection"]["side"] == "class" and state["sideShown"] == "class"
                                         and state["selection"]["klass"] == klass and state["selection"]["package"] == package
                                         and state["selection"]["protocol"] == EDIT_PROTOCOL and state["selection"]["selector"] == selector
                                         and (state["editing"] or {}).get("source") == edit_class_side_source(suffix)
                                         and state["paneShown"] and [row["selected"] for row in state["rows"]] == [False, True]}
    # (d) by the keyboard: ArrowDown on Method ▾ opens the menu, ArrowDown and Enter choose Senders —
    #     the caller, found through its block's literals —, the focus back on the button
    first.evaluate(f"{browser_button(METHOD_MENU, 'selectors')}.focus(); 'focused'")
    press_key(first, "ArrowDown", "ArrowDown", 40, modifiers=0)
    wait_until(first, "!document.querySelector('mt-browser .mt-browser-menu[data-menu=\"selectors\"]').hidden", 5.0)
    press_key(first, "ArrowDown", "ArrowDown", 40, modifiers=0)
    moved = references_state(first)["focus"]
    press_key(first, "Enter", "Enter", 13, modifiers=0)
    references_idle(first, "code.senders", selector)
    state = references_state(first)
    result["senders"] = {"heading": state["heading"], "rows": state["rows"], "moved_to": moved, "focus": state["focus"],
                         "ok": moved == "menuitem Senders" and state["focus"] == "button" and not state["menuShown"]
                               and state["heading"] == references_heading("code.senders", {"selector": selector, "total": 1}, 1)
                               and [(row["label"], row["detail"]) for row in state["rows"]] == [(own("instance", caller)["label"], own("instance", caller)["detail"])]
                               and state["note"] is None}
    # (e) Enter in the list: the caller, on the instance side again
    first.evaluate("document.querySelector('mt-browser .mt-browser-references-list').focus(); 'focused'")
    press_key(first, "Enter", "Enter", 13, modifiers=0)
    browser_idle(first, f"document.querySelector('mt-browser').editing?.selector === {json.dumps(caller)}", 15.0)
    state = references_state(first)
    result["browse_sender"] = {"selection": state["selection"],
                               "ok": state["selection"]["side"] == "instance" and state["sideShown"] == "instance"
                                     and state["selection"]["klass"] == klass and state["selection"]["selector"] == caller
                                     and (state["editing"] or {}).get("source") == edit_caller_source(suffix)
                                     and state["paneShown"] and state["rows"] and state["rows"][0]["selected"]}
    # (f) a kernel method's context menu (the right button on the selector): Implementors of
    #     printOn:, a page and More, then a method of another package browsed; Close
    open_browser_on(first, MENU_KERNEL_PACKAGE, MENU_KERNEL_CLASS, MENU_KERNEL_PROTOCOL)
    select_in_browser(first, "selectors", MENU_KERNEL_SELECTOR)
    right_click_element(first, f"document.querySelector('mt-browser .mt-list[data-list=\"selectors\"] .mt-list-item[data-value=\"{MENU_KERNEL_SELECTOR}\"]')")
    shown = wait_until(first, "!document.querySelector('mt-browser .mt-browser-menu[data-menu=\"selectors\"]').hidden", 5.0)
    focus = references_state(first)["focus"]
    click_element(first, menu_entry("Implementors"))
    references_idle(first, "code.implementors", MENU_KERNEL_SELECTOR)
    page = references_state(first)
    total = (page["references"] or {}).get("total") or 0
    if page["moreShown"]:
        click_element(first, f"[...document.querySelectorAll('mt-browser .mt-browser-references button')].find((b) => b.textContent === 'More')")
        references_idle(first, "code.implementors", MENU_KERNEL_SELECTOR, min(total, 2 * REFERENCES_PAGE))
    paged = references_state(first)
    other = next((index for index, row in enumerate(paged["rows"]) if not row["detail"].startswith(MENU_KERNEL_PACKAGE + " ")), None)
    target = (paged["references"] or {}).get("rows", [])[other] if other is not None else {}
    if other is not None:
        click_element(first, reference_row(other))
        browser_idle(first, f"document.querySelector('mt-browser').selection.klass === {json.dumps(target.get('class'))} && document.querySelector('mt-browser').editing?.selector === {json.dumps(MENU_KERNEL_SELECTOR)}", 15.0)
    state = references_state(first)
    screenshot(first, shot_path)
    result["screenshot"] = shot_path
    result["context_menu"] = {"menu_shown": bool(shown), "focus": focus, "total": total, "first_page": len(page["rows"]),
                              "after_more": len(paged["rows"]), "browsed": target, "selection": state["selection"],
                              "ok": bool(shown) and focus == "menuitem Implementors" and total > REFERENCES_PAGE
                                    and len(page["rows"]) == REFERENCES_PAGE and page["moreShown"]
                                    and page["heading"] == references_heading("code.implementors", {"selector": MENU_KERNEL_SELECTOR, "total": total}, REFERENCES_PAGE)
                                    and len(paged["rows"]) == min(total, 2 * REFERENCES_PAGE)
                                    and paged["moreShown"] == (total > 2 * REFERENCES_PAGE)
                                    and other is not None and state["selection"]["package"] == target.get("package")
                                    and state["selection"]["klass"] == target.get("class")
                                    and state["selection"]["side"] == target.get("side")
                                    and state["selection"]["protocol"] == target.get("protocol")
                                    and state["selection"]["selector"] == MENU_KERNEL_SELECTOR
                                    and state["paneShown"] and state["rows"][other]["selected"]}
    click_element(first, f"[...document.querySelectorAll('mt-browser .mt-browser-references button')].find((b) => b.textContent === 'Close')")
    closed = wait_until(first, "document.querySelector('mt-browser .mt-browser-references').hidden && document.querySelector('mt-browser').references === null", 5.0)
    result["closed"] = bool(closed)
    # back to the leg's method, the leg's two other methods removed
    for args in ({"class": klass, "side": "instance", "selector": caller}, {"class": klass, "side": "class", "selector": selector}):
        result.setdefault("removed", []).append(request_through_client(first, "code.removeMethod", args).get("result") is not None)
    open_browser_on(first, package, klass)
    click_element(first, "document.querySelector('mt-browser .mt-side-button[data-side=\"instance\"]')")
    browser_idle(first, f"{has_item('protocols', EDIT_PROTOCOL)}", 10.0)
    select_in_browser(first, "protocols", EDIT_PROTOCOL)
    select_in_browser(first, "selectors", selector)
    browser_idle(first, f"document.querySelector('mt-browser').editing?.selector === {json.dumps(selector)}", 10.0)
    result["ok"] = (all(result[key]["ok"] for key in ("menu", "implementors", "browse_class_side", "senders", "browse_sender", "context_menu"))
                    and result["closed"] and result["removed"] == [True, True])
    return result

# Several writers on one image (ADR-035 K.3; the administrator's decision D140; slice WS-MV2):
# the browser's views register what they show, a conflict is compared side by side and never
# overwritten unseen, a gap reloads what a view shows, and who changed what is named. The mirrors
# below follow mt-changes.js's and mt-browser.js's pure helpers; tools/tests/test_browser_check.py
# checks them against the page's text.

def origin_label(origin, own_session=None, numbers=None):
    """Who made a change, in words (mt-changes.js's originLabel); `numbers` has a workspace's number by its handle."""
    word = origin if isinstance(origin, str) else ""
    if word == "":
        return "a writer that did not say who"
    if word.startswith("evaluation in "):
        return "an evaluation in " + origin_label(word[len("evaluation in "):], own_session, numbers)
    if word == "evaluation":
        return "an evaluation"
    if word.startswith("workspace "):
        number = (numbers or {}).get(word[len("workspace "):])
        return "Claude" if number is None else f"Claude, workspace {number}"
    if word == "mcp":
        return "Claude"
    match = re.fullmatch(r"browser session (\d+)", word)
    if match:
        return "this tab" if own_session is not None and int(match.group(1)) == own_session else f"browser session {match.group(1)}"
    if word == "recovery":
        return "the change journal's recovery"
    if word == "disk":
        return "a file on disk"
    return word

def change_subject(change):
    """What a change concerns, in words (mt-changes.js's changeSubject)."""
    kind, name = str(change.get("kind") or ""), str(change.get("class") or "")
    if kind in ("methodAdded", "methodChanged", "methodRemoved", "methodOnDisk"):
        return f"{name}{' class' if change.get('side') == 'class' else ''} >> {change.get('selector')}"
    return f"package {name}" if kind in ("packageDefined", "packageChanged", "packageRemoved", "packageOnDisk") else name

def line_diff(before, after):
    """The difference of two texts line by line (mt-changes.js's lineDiff): [(op, text)], op
    'same', 'del' or 'add', the longest common subsequence's, deletions first where both fit."""
    a = [] if before is None else str(before).split("\n")
    b = [] if after is None else str(after).split("\n")
    n, m = len(a), len(b)
    if n * m > 1_000_000:
        return [("del", x) for x in a] + [("add", x) for x in b]
    lcs = [[0] * (m + 1) for _ in range(n + 1)]
    for i in range(n - 1, -1, -1):
        for j in range(m - 1, -1, -1):
            lcs[i][j] = lcs[i + 1][j + 1] + 1 if a[i] == b[j] else max(lcs[i + 1][j], lcs[i][j + 1])
    out, i, j = [], 0, 0
    while i < n and j < m:
        if a[i] == b[j]:
            out.append(("same", a[i])); i += 1; j += 1
        elif lcs[i + 1][j] >= lcs[i][j + 1]:
            out.append(("del", a[i])); i += 1
        else:
            out.append(("add", b[j])); j += 1
    out.extend(("del", x) for x in a[i:])
    out.extend(("add", x) for x in b[j:])
    return out

def compare_view(subject, mode, who, base_absent=False, theirs_absent=False):
    """What the compare view says (mt-browser.js's compareView): heading, note, titles, buttons."""
    titles = {"base": "Base: none — your pane was a new one" if base_absent else "Base: what you started from",
              "theirs": f"Theirs: removed by {who}" if theirs_absent else f"Theirs: by {who}",
              "yours": "Yours: your unsaved text"}
    if mode == "merge":
        return {"heading": f"Merging {subject} with the version by {who}",
                "note": "Edit yours in the editor below against theirs: Save saves it over theirs.", "titles": titles, "buttons": ["close"]}
    if mode == "kept":
        return {"heading": f"Saved yours over the version of {subject} by {who}",
                "note": "Theirs, which yours replaced, stays in view here until you close it.", "titles": titles, "buttons": ["close"]}
    if theirs_absent:
        heading = f"{subject} was removed by {who} while you edited it"
    elif base_absent:
        heading = f"{subject} exists in the image ({who}), and your pane is a new one"
    else:
        heading = f"{subject} changed by {who} while you edited it"
    return {"heading": heading,
            "note": "Nothing is overwritten unseen: Keep mine saves yours over theirs, Take theirs shows theirs (yours kept for Put mine back), Merge edits yours against theirs.",
            "titles": titles, "buttons": ["keep", "theirs", "merge", "close"]}

def mark_of(marks, list_name, context):
    """Who among the MCP workspaces depends on a list's item (mt-browser.js's markOf): since slice
    WS-MV3b a coarse registration names its own owners (wholeClasses, wholePackages: a name to
    them), each owner once."""
    if not isinstance(marks, dict):
        return []
    table = lambda key: marks.get(key) if isinstance(marks.get(key), dict) else {}
    of = lambda key, name: table(key).get(name) if isinstance(table(key).get(name), list) else []
    owners = []
    if list_name == "packages":
        owners = of("packages", context.get("value"))
    elif list_name == "classes":
        if context.get("retired") == "true":
            return []
        name = context.get("name") or context.get("value")
        owners = of("classes", name) + of("wholePackages", context.get("package"))
    elif list_name == "selectors":
        owners = (of("methods", f"{context.get('klass')} {context.get('side')} {context.get('value')}")
                  + of("wholeClasses", context.get("klass")) + of("wholePackages", context.get("package")))
    return sorted(set(owners))

def activity_text(event, own_session=None):
    """An activity event in words (mt-processes.js's activityText)."""
    kind = str(event.get("kind") or "")
    if kind == "gap":
        return f"{event.get('lost', 'some')} more went by unheard: the tables are sampled"
    who = ("Claude's workspace" if event.get("role") == "mcp" else "session") + f" {event.get('session', '?')}"
    if event.get("session") == own_session and event.get("role") != "mcp":
        who += " (this tab)"
    if event.get("name") and event["name"] != str(event.get("session")):
        who += f" ({event['name']})"
    words = {"sessionOpened": f"{who} opened", "workspaceOpened": f"{who} opened", "sessionClosed": f"{who} closed",
             "workspaceClosed": f"{who} closed", "evaluationStarted": f"an evaluation started in {who}",
             "evaluationEnded": f"an evaluation ended in {who}", "evaluationCancelled": f"an evaluation was cancelled in {who}"}
    return words.get(kind, f"{kind} in {who}")

def flood_doit(klass, selector, times):
    """The --edit leg's gap (slice WS-MV2): a method of the run's class added and removed `times`
    times — each an announced change of the class's protocols —, more notices than a view's queue
    (ToolSession changeQueueCapacity, 256) holds while its tab is away."""
    return (f"| method | method := Compiler compile: '{selector} ^ 0' in: {klass} classified: #flood. "
            f"1 to: {times} do: [ :each | {klass} addSelector: #{selector} withMethod: method. {klass} removeSelector: #{selector} ]. {times}")

def marks_doit(klass, selector, workspace, register=True):
    """The --edit leg's marks (slice WS-MV2): a workspace's registration of the run's method made
    as an MCP workspace's read makes one (ADR-035 K.2), or released again."""
    if not register:
        return f"SystemChangeNotifier releaseDependent: 'workspace {workspace}'. true"
    return (f"(CodeAspect method: #{selector} class: #{klass} side: #instance) addDependent: "
            f"(CodeDependent workspace: '{workspace}' notifying: (SharedQueue new: 10) reference). true")

FLOOD_TIMES = 300

def conflict_state(cdp):
    """The browser's compare view as the page shows it: the conflict, its heading, its buttons shown."""
    return json.loads(cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser');
               const pane = b.querySelector('.mt-browser-compare');
               return JSON.stringify({ conflict: b.conflict, shown: !pane.hidden,
                                       heading: pane.querySelector('.mt-browser-compare-heading').textContent,
                                       columns: [...pane.querySelectorAll('.mt-browser-compare-column')].map((c) => c.dataset.column),
                                       buttons: [...pane.querySelectorAll('button')].filter((x) => !x.hidden).map((x) => x.textContent),
                                       gaps: b.gapsHeard, dirty: b.isDirty,
                                       putBack: [...b.querySelectorAll('.mt-browser-editbar button')].some((x) => x.textContent === 'Put mine back' && !x.hidden) }); })()
    """))

def above_the_status(cdp, selector):
    """Whether the browser's part that `selector` names is shown, wholly above the status line that speaks of it."""
    return cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser'); const part = b.querySelector(%s).getBoundingClientRect();
               return part.height > 0 && part.bottom <= b.querySelector('.mt-browser-status').getBoundingClientRect().top; })()
    """ % json.dumps(selector))

def compare_button(label):
    """A button of the browser's compare view, as a JavaScript expression."""
    return f"[...document.querySelectorAll('mt-browser .mt-browser-compare button')].find((b) => b.textContent === {json.dumps(label)})"

def type_into_editor(cdp, text):
    """Puts `text` into the method editor and fires its input event, as typing would."""
    cdp.evaluate("""
      (() => { const ta = document.querySelector('mt-browser .mt-browser-editor'); ta.value = %s; ta.focus();
               ta.dispatchEvent(new Event('input', { bubbles: true })); return 'typed'; })()
    """ % json.dumps(text))

def session_number(cdp):
    """The tab's session number, as session.attached gave it."""
    return cdp.evaluate("(async () => { const { client } = await import('/web/app.js'); return client.session?.number ?? null; })()",
                        await_promise=True)

def client_call(cdp, body):
    """Runs `body` with the page's client in scope (an async function's body)."""
    return cdp.evaluate("(async () => { const { client } = await import('/web/app.js'); %s })()" % body, await_promise=True)

# What the browser's status line says once the image reported a gap and the page read its lists again
# (web/mt-browser.js, #resync): a gap of its stream of changes, or of the browser view's own queue.
GAP_NOTICE = re.compile(r"Reloaded what the browser shows: (the stream of changes had a gap|\d+ changes? went by unheard)\.")

def hear_gaps(cdp):
    """Has the page keep, from now on, every status line its browser shows and count the gaps the
    image reports to its stream or its browser view (heard_gaps, own_status); called before a
    step's action."""
    client_call(cdp, """
      if (!window.mtHeard) {
        window.mtHeard = { gaps: 0, statuses: [] };
        client.events.on('changes.gap', (data) => { if (data && (data.view === undefined || data.view === 'browser')) { window.mtHeard.gaps += 1; } });
        new MutationObserver((records) => {
          for (const record of records) { for (const node of record.addedNodes) { window.mtHeard.statuses.push(node.textContent); } }
        }).observe(document.querySelector('mt-browser .mt-browser-status'), { childList: true });
      }
      window.mtHeard.gaps = 0;
      window.mtHeard.statuses.length = 0;
      return 'listening';""")

def heard_gaps(cdp):
    """What the page heard since hear_gaps: { gaps, statuses }."""
    return json.loads(cdp.evaluate("JSON.stringify(window.mtHeard ?? { gaps: 0, statuses: [] })"))

def heard_status(prefix):
    """The condition that the browser showed a status beginning with `prefix` since hear_gaps."""
    return f"window.mtHeard.statuses.some((text) => text.startsWith({json.dumps(prefix)}))"

def wait_for_record(cdp, kind, klass, origin, seconds=10.0):
    """Whether the page's log of the stream comes to hold a change of `kind` of the class, made by `origin`."""
    deadline = time.time() + seconds
    wanted = json.dumps([kind, klass, origin])
    while True:
        if cdp.evaluate("(async () => { const { changeLog } = await import('/web/mt-changes.js'); const [kind, klass, origin] = %s;"
                        " return changeLog.entries.some((e) => e.kind === kind && e.class === klass && e.origin === origin); })()" % wanted,
                        await_promise=True):
            return True
        if time.time() >= deadline:
            return False
        time.sleep(0.05)

def own_status(status, heard, prefix):
    """Whether a step ended with its own status: the line begins with `prefix`, or it did and the
    page's reload after a gap took its place. A tab's pump flushes the change notifier
    once a second; a flush between a class change's advances of the epoch and its one record reports
    a gap first and the record after it (ADR-035's notes of slice WS-MV1: more notices, never fewer),
    and the page then reads its lists again. Nothing else may take the line's place."""
    if status.startswith(prefix):
        return True
    return GAP_NOTICE.fullmatch(status) is not None and heard["gaps"] > 0 and any(text.startswith(prefix) for text in heard["statuses"])

def reload_page(cdp, seconds=15.0):
    """Reloads the tab and waits until the new page has connected: the old page's time origin gone
    (an evaluation while the page navigates may fail, and is asked again)."""
    before = cdp.evaluate("performance.timeOrigin")
    cdp.call("Page.reload")
    deadline = time.time() + seconds
    while time.time() < deadline:
        try:
            if cdp.evaluate("performance.timeOrigin") != before:
                break
        except RuntimeError:
            pass
        time.sleep(0.1)
    wait_connected(cdp)

def writers_steps(first, second, package, klass, selector, suffix, shot_path, out=None):
    """--edit's several writers (ADR-035 K.3; slice WS-MV2) on the run's method, which the first
    tab shows unmodified: (a) unsaved text over the second tab's save opens the compare view —
    base, theirs and yours side by side, who changed it named, the editor's text kept, the image
    theirs —; (b) Take theirs and Put mine back; (c) Keep mine over another change, theirs left in
    view; (d) a save refused stale — the view hearing nothing — opens the compare view instead of
    overwriting, and Merge saves the merge; a synthetic gap registers the view again; (e) the
    protocol field counts as unsaved text; (f) a New method pane's save with the base absent is
    refused once the second tab made the method; (g) the gap: the first tab's connection closed
    while the second floods the class's protocols past its view's queue and changes the method, its
    reconnection and its changes.gap resync it — the unsaved text kept and compared with the newer
    version —; (h) the Changes view lists the second tab's save with who made it and its difference;
    (i) Follow opens the method the followed writer saves; (j) a workspace's registration marks the
    method in the selectors list; (k) the Processes view heard the second tab's evaluation. `out`
    collects the steps as they pass, so that a failure leaves the steps before it in the summary."""
    out = {} if out is None else out
    second_number = session_number(second)
    first_number = session_number(first)
    out["sessions"] = {"first": first_number, "second": second_number}
    other = f"browser session {second_number}"
    compare_shot = f"{os.path.splitext(shot_path)[0]}-compare{os.path.splitext(shot_path)[1] or '.png'}"
    mine = edit_method_source(suffix, "mine")

    # (a) unsaved text over a change elsewhere: the compare view, nothing overwritten
    show_browser(first)
    base = method_source_of(first, klass, selector).get("source")
    type_into_editor(first, mine)
    theirs1 = edit_method_source(suffix, "theirs")
    save_through_client(second, klass, theirs1, EDIT_PROTOCOL)
    opened = wait_until(first, "document.querySelector('mt-browser').conflict?.mode === 'open'", 10.0)
    state = conflict_state(first)
    conflict = state["conflict"] or {}
    image = method_source_of(first, klass, selector).get("source")
    screenshot(first, compare_shot)
    out["compare"] = {"conflict": conflict, "heading": state["heading"], "buttons": state["buttons"], "image": image,
                      "screenshot": compare_shot,
                      "ok": bool(opened) and conflict.get("base") == base and conflict.get("theirs") == theirs1
                            and conflict.get("yours") == mine and other in (conflict.get("who") or "")
                            and state["shown"] and state["columns"] == ["base", "theirs", "yours"]
                            and state["buttons"] == ["Keep mine", "Take theirs", "Merge", "Close"]
                            and state["heading"].startswith(f"{klass} >> {selector} changed by {other}")
                            and editor_state(first)["source"] == mine and image == theirs1}
    out["compare"]["where"] = {"status": editor_state(first)["status"], "above": above_the_status(first, ".mt-browser-compare")}
    out["compare"]["ok"] = (out["compare"]["ok"] and "compare the two above" in out["compare"]["where"]["status"]
                            and out["compare"]["where"]["above"])

    # (b) Take theirs; Put mine back
    click_element(first, compare_button("Take theirs"))
    took = wait_until(first, f"document.querySelector('mt-browser').conflict === null && !document.querySelector('mt-browser').isDirty"
                             f" && document.querySelector('mt-browser .mt-browser-editor').value === {json.dumps(theirs1)}", 10.0)
    state = conflict_state(first)
    put_back_offered = state["putBack"]
    click_element(first, browser_button("Put mine back"))
    back = wait_until(first, f"document.querySelector('mt-browser .mt-browser-editor').value === {json.dumps(mine)} && document.querySelector('mt-browser').isDirty", 5.0)
    out["take_theirs"] = {"took": bool(took), "put_back_offered": put_back_offered, "back": bool(back),
                          "ok": bool(took) and put_back_offered and bool(back)}

    # (c) Keep mine over another change: yours saved on theirs as the base, theirs left in view
    theirs2 = edit_method_source(suffix, "theirsAgain")
    save_through_client(second, klass, theirs2, EDIT_PROTOCOL)
    again = wait_until(first, f"document.querySelector('mt-browser').conflict?.theirs === {json.dumps(theirs2)}", 10.0)
    state = conflict_state(first)
    again_base = (state["conflict"] or {}).get("base")
    click_element(first, compare_button("Keep mine"))
    kept = wait_until(first, "document.querySelector('mt-browser').conflict?.mode === 'kept'", 10.0)
    state = conflict_state(first)
    image = method_source_of(first, klass, selector).get("source")
    status = editor_state(first)["status"]
    click_element(first, compare_button("Close"))
    closed = wait_until(first, "document.querySelector('mt-browser').conflict === null", 5.0)
    out["keep_mine"] = {"base": again_base, "image": image, "kept_theirs": (state["conflict"] or {}).get("theirs"), "status": status,
                        "ok": bool(again) and again_base == theirs1 and bool(kept) and image == mine
                              and (state["conflict"] or {}).get("theirs") == theirs2 and status.startswith("Saved") and bool(closed)
                              and state["buttons"] == ["Close"]}

    # (d) the second save that overwrote unseen is retired: the view hears nothing, a stale save
    #     opens the compare view and changes nothing; Merge saves the merge; a gap registers again
    request_through_client(first, "changes.watch", {"view": "browser", "items": []})
    mine2 = edit_method_source(suffix, "mineToo")
    type_into_editor(first, mine2)
    theirs3 = edit_method_source(suffix, "theirsThird")
    save_through_client(second, klass, theirs3, EDIT_PROTOCOL)
    click_element(first, browser_button("Save"))
    refused = wait_until(first, f"document.querySelector('mt-browser').conflict?.theirs === {json.dumps(theirs3)}", 10.0)
    status, tag = (editor_state(first)[key] for key in ("status", "statusTag"))
    image_after_refusal = method_source_of(first, klass, selector).get("source")
    click_element(first, compare_button("Merge"))
    merging = wait_until(first, "document.querySelector('mt-browser').conflict?.mode === 'merge'", 5.0)
    click_element(first, browser_button("Save"))
    merged = wait_until(first, "document.querySelector('mt-browser').conflict === null && document.querySelector('mt-browser .mt-browser-status').textContent.startsWith('Saved')", 10.0)
    image = method_source_of(first, klass, selector).get("source")
    gaps = first.evaluate("document.querySelector('mt-browser').gapsHeard")
    client_call(first, "client.events.emit('changes.gap', { view: 'browser', lost: 0 }); return 'gap';")
    regained = wait_until(first, f"document.querySelector('mt-browser').gapsHeard > {int(gaps or 0)}", 5.0)
    browser_idle(first)
    out["stale"] = {"status": status, "image_after_refusal": image_after_refusal, "image": image,
                    "ok": bool(refused) and tag == "stale" and status.startswith("Not saved") and "[" not in status and image_after_refusal == theirs3 and bool(merging)
                          and bool(merged) and image == mine2 and bool(regained)}

    # (e) the protocol field counts as unsaved text
    first.evaluate("""(() => { const p = document.querySelector('mt-browser .mt-browser-protocol input'); p.value = 'checked-elsewhere';
                              p.dispatchEvent(new Event('input', { bubbles: true })); return 'set'; })()""")
    protocol_dirty = first.evaluate("document.querySelector('mt-browser').isDirty")
    first.evaluate("""(() => { const p = document.querySelector('mt-browser .mt-browser-protocol input'); p.value = %s;
                              p.dispatchEvent(new Event('input', { bubbles: true })); return 'reset'; })()""" % json.dumps(EDIT_PROTOCOL))
    out["protocol"] = {"dirty": protocol_dirty, "clean_again": not first.evaluate("document.querySelector('mt-browser').isDirty"),
                       "ok": protocol_dirty is True and not first.evaluate("document.querySelector('mt-browser').isDirty")}

    # (f) a New method pane saves with the base absent: refused once the other tab made the method;
    #     its text survives a reload of the page first (the review of slice WS-MV2). The second
    #     tab edits here, so that the first keeps its page — the class pane's split lasts while the
    #     page lives (step 7).
    absent = f"browserAbsent{suffix}"
    mine_new, theirs_new = f"{absent}\n\t^ #mine", f"{absent}\n\t^ #theirs"
    open_browser_on(second, package, klass, EDIT_PROTOCOL)
    choose_menu(second, "selectors", "New method…")
    wait_until(second, "document.querySelector('mt-browser').editing?.selector === null", 5.0)
    type_into_editor(second, mine_new)
    reload_page(second)
    kept = wait_until(second, f"document.querySelector('mt-browser').editing?.selector === null"
                              f" && document.querySelector('mt-browser .mt-browser-editor').value === {json.dumps(mine_new)}", 15.0)
    save_through_client(first, klass, theirs_new, EDIT_PROTOCOL)
    click_element(second, browser_button("Save"))
    exists = wait_until(second, "document.querySelector('mt-browser').conflict?.base === null && document.querySelector('mt-browser').conflict?.mode === 'open'", 10.0)
    state = conflict_state(second)
    image = method_source_of(second, klass, absent).get("source")
    click_element(second, compare_button("Take theirs"))
    shown = wait_until(second, f"document.querySelector('mt-browser').editing?.selector === {json.dumps(absent)}", 10.0)
    out["absent"] = {"conflict": state["conflict"], "image": image, "kept_across_reload": bool(kept),
                     "ok": bool(exists) and image == theirs_new and (state["conflict"] or {}).get("theirs") == image
                           and (state["conflict"] or {}).get("yours") == mine_new and bool(kept)
                           and "exists in the image" in state["heading"] and bool(shown)}

    # (g) the gap: the first tab away while the second floods the class's protocols and changes the
    #     method; the reconnection and the gap resync it, the unsaved text kept and compared
    select_in_browser(first, "selectors", selector)
    browser_idle(first, f"document.querySelector('mt-browser').editing?.selector === {json.dumps(selector)}", 10.0)
    base = method_source_of(first, klass, selector).get("source")
    mine3 = edit_method_source(suffix, "mineThird")
    type_into_editor(first, mine3)
    gaps = first.evaluate("document.querySelector('mt-browser').gapsHeard")
    client_call(first, "client.disconnect(); return 'away';")
    flooded = request_through_client(second, "eval.evaluate", {"source": flood_doit(klass, f"browserFlood{suffix}", FLOOD_TIMES)})
    theirs4 = edit_method_source(suffix, "theirsFourth")
    save_through_client(second, klass, theirs4, EDIT_PROTOCOL)
    client_call(first, "client.connect(); return 'back';")
    wait_connected(first)
    resynced = wait_until(first, f"document.querySelector('mt-browser').conflict?.theirs === {json.dumps(theirs4)}", 20.0)
    save_through_client(second, klass, f"browserAfterGap{suffix}\n\t^ 0", "flood")
    heard = wait_until(first, f"document.querySelector('mt-browser').gapsHeard > {int(gaps or 0)}", 20.0)
    state = conflict_state(first)
    out["gap"] = {"flooded": (flooded.get("result") or {}).get("printString"), "gaps_before": gaps, "gaps": state.get("gaps"),
                  "conflict": state["conflict"],
                  "ok": (flooded.get("result") or {}).get("printString") == str(FLOOD_TIMES) and bool(resynced) and bool(heard)
                        and (state["conflict"] or {}).get("base") == base and (state["conflict"] or {}).get("yours") == mine3
                        and editor_state(first)["source"] == mine3}
    click_element(first, compare_button("Take theirs"))
    wait_until(first, "document.querySelector('mt-browser').conflict === null && !document.querySelector('mt-browser').isDirty", 10.0)

    # (h) the Changes view: the second tab's save, who made it, its difference to the version before
    click_element(first, "document.querySelector('.mt-menu [data-view=\"changes\"]')")
    listed = wait_until(first, f"""(() => {{ const c = document.querySelector('mt-changes');
        const e = c.shown.find((x) => x.label === {json.dumps(f'{klass} >> {selector}')} && x.kind === 'methodChanged' && x.who === {json.dumps(other)});
        return e ? e.seq : null; }})()""", 10.0)
    detail = None
    if listed:
        click_element(first, f"document.querySelector('mt-changes .mt-list-item[data-value=\"{int(listed)}\"]')")
        wait_until(first, "(document.querySelector('mt-changes').detail?.lines ?? []).length > 0", 10.0)
        detail = first.evaluate("JSON.stringify(document.querySelector('mt-changes').detail)")
        detail = json.loads(detail) if detail else None
    lines = (detail or {}).get("lines") or []
    out["changes_view"] = {"seq": listed, "heading": (detail or {}).get("heading"), "lines": lines[:12],
                           "ok": bool(listed) and any(line["op"] == "add" for line in lines) and other in ((detail or {}).get("heading") or "")}
    show_browser(first)

    # (i) Follow: the method the followed writer saves opens in the browser
    followed = f"browserFollowed{suffix}"
    first.evaluate("document.querySelector('mt-browser').follow(%s); 'following'" % json.dumps(other))
    banner = first.evaluate("!document.querySelector('mt-browser .mt-browser-follow').hidden")
    save_through_client(second, klass, f"{followed}\n\t^ #followed", EDIT_PROTOCOL)
    opened = wait_until(first, f"document.querySelector('mt-browser').selection.selector === {json.dumps(followed)}"
                               f" && document.querySelector('mt-browser .mt-browser-editor').value.includes('#followed')", 15.0)
    # a burst of saves: one browse at a time, the last of them opened (the review of slice WS-MV2, m4)
    for index in (1, 2, 3):
        save_through_client(second, klass, f"{followed}{index}\n\t^ #followed{index}", EDIT_PROTOCOL)
    last = wait_until(first, f"document.querySelector('mt-browser').selection.selector === {json.dumps(f'{followed}3')}"
                             f" && document.querySelector('mt-browser .mt-browser-editor').value.includes('#followed3')", 15.0)
    first.evaluate("document.querySelector('mt-browser').follow(null); 'stopped'")
    out["follow"] = {"banner": banner, "opened": bool(opened), "burst": bool(last), "ok": banner is True and bool(opened) and bool(last)}

    # (j) the marks: a workspace's registration marks the method in the selectors list
    workspace = f"wcheck{suffix}"
    select_in_browser(first, "selectors", selector)
    # a registration of no endpoint's: a handle whose number nobody knows is called Claude, and never shown
    registered = request_through_client(first, "eval.evaluate", {"source": marks_doit(klass, selector, workspace)})
    item = f"document.querySelector('mt-browser .mt-list[data-list=\"selectors\"] .mt-list-item[data-value=\"{selector}\"]')"
    marked = wait_until(first, f"{item}?.dataset.watched === 'true' && {item}.title.includes('Claude depends on this')", 12.0)
    request_through_client(first, "eval.evaluate", {"source": marks_doit(klass, selector, workspace, register=False)})
    unmarked = wait_until(first, f"{item} && {item}.dataset.watched === undefined", 12.0)
    out["marks"] = {"registered": (registered.get("result") or {}).get("printString"), "marked": bool(marked), "unmarked": bool(unmarked),
                    "ok": bool(marked) and bool(unmarked)}

    # (k) the activity the Processes view heard: the second tab's evaluation started and ended
    activity = json.loads(first.evaluate("JSON.stringify(document.querySelector('mt-processes').activity)") or "[]")
    kinds = {entry.get("kind") for entry in activity if entry.get("session") == second_number}
    out["activity"] = {"kinds": sorted(k for k in kinds if k), "texts": [entry.get("text") for entry in activity[:6]],
                       "ok": {"evaluationStarted", "evaluationEnded"} <= kinds
                             and any(entry.get("text") == activity_text(entry, first_number) for entry in activity)}
    browser_idle(first)
    # (l) a new version under a dirty method editor, and a class removed under a dirty class pane
    #     (the review of slice WS-MV2, M1 and n): both compared, who named, nothing overwritten
    scratch = f"BrowserVersioned{suffix}"
    header = lambda fields: f"Class {{ #name : #{scratch}, #superclass : #IdentityObject, #instVars : [ {fields} ], #category : '{package}' }}"
    request_through_client(second, "code.defineClass", {"package": package, "definition": header("'a'"), "comment": "A class the writers' step versions.",
                                                        "methods": [{"side": "instance", "source": "area\n\t^ 1", "category": "geometry"}]})
    wait_until(first, has_item("classes", scratch), 10.0)
    select_in_browser(first, "classes", scratch)
    select_in_browser(first, "protocols", "geometry")
    select_in_browser(first, "selectors", "area")
    browser_idle(first, "document.querySelector('mt-browser').editing?.selector === 'area'", 10.0)
    type_into_editor(first, "area\n\t^ #mine")
    hear_gaps(first)
    versioned = request_through_client(second, "code.defineClass", {"package": package, "definition": header("'a', 'b'"), "comment": "A class the writers' step versions.",
                                                                    "newVersion": True, "methods": [{"side": "instance", "source": "area\n\t^ 2", "category": "geometry"}]})
    compared = wait_until(first, "document.querySelector('mt-browser').conflict?.theirs === 'area\\n\\t^ 2'", 15.0)
    state = conflict_state(first)
    heard, who = heard_gaps(first), (state["conflict"] or {}).get("who", "")
    # a gap may come before the change's record, and the compare view then knows no writer yet: the
    # record itself has to follow, with the second tab's name, whichever came first
    recorded = wait_for_record(first, "classVersioned", scratch, other)
    version_ok = ((versioned.get("result") or {}).get("change") == "classVersioned" and bool(compared)
                  and editor_state(first)["source"] == "area\n\t^ #mine" and (other in who or (heard["gaps"] > 0 and who == "another writer")) and recorded
                  and len((state["conflict"] or {}).get("protocols") or []) == 3)
    click_element(first, compare_button("Take theirs"))
    wait_until(first, "document.querySelector('mt-browser').conflict === null && !document.querySelector('mt-browser').isDirty", 10.0)
    select_in_browser(first, "classes", scratch)
    browser_idle(first, f"document.querySelector('mt-browser').classEditing?.klass === {json.dumps(scratch)}", 10.0)
    first.evaluate("""(() => { const c = document.querySelector('mt-browser .mt-browser-comment'); c.value = 'My comment.';
                              c.dispatchEvent(new Event('input', { bubbles: true })); return 'typed'; })()""")
    request_through_client(second, "code.removeClass", {"name": scratch})
    removed = wait_until(first, "document.querySelector('mt-browser').conflict?.kind === 'class' && document.querySelector('mt-browser').conflict?.theirs === null", 15.0)
    state = conflict_state(first)
    click_element(first, compare_button("Take theirs"))
    closed = wait_until(first, "document.querySelector('mt-browser').conflict === null && document.querySelector('mt-browser').classEditing === null", 10.0)
    out["class_changes"] = {"versioned": version_ok, "who": who, "gaps": heard["gaps"], "recorded": recorded, "removed_heading": state["heading"],
                            "ok": version_ok and bool(removed) and state["heading"].startswith(f"{scratch} was removed by {other}") and bool(closed)}
    open_browser_on(first, package, klass, EDIT_PROTOCOL)

    out["ok"] = all(out[key]["ok"] for key in ("compare", "take_theirs", "keep_mine", "stale", "protocol", "absent", "gap",
                                                "changes_view", "follow", "marks", "activity", "class_changes"))
    return out

def package_pane_state(cdp):
    """The browser's package pane as the page shows it (slice WS-K45): its mode, fields and buttons."""
    return json.loads(cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser');
               const pane = b.querySelector('.mt-browser-packagepane');
               const name = b.querySelector('.mt-browser-package-name');
               return JSON.stringify({ shown: !pane.hidden, mode: pane.dataset.mode ?? null, name: name.value, nameReadOnly: name.readOnly,
                                       requires: b.querySelector('.mt-browser-package-requires').value,
                                       comment: b.querySelector('.mt-browser-package-comment').value,
                                       buttons: [...pane.querySelectorAll('button')].filter((x) => !x.hidden).map((x) => x.textContent),
                                       dirty: b.isPackageDirty,
                                       status: b.querySelector('.mt-browser-status').textContent,
                                       statusKind: b.querySelector('.mt-browser-status').dataset.kind }); })()
    """))

def set_package_pane(cdp, requires, comment):
    """Puts `requires` and `comment` into the package pane, as typing would."""
    cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser');
               b.querySelector('.mt-browser-package-requires').value = %s;
               b.querySelector('.mt-browser-package-comment').value = %s; return 'set'; })()
    """ % (json.dumps(requires), json.dumps(comment)))

def edit_package_steps(first, second, package, suffix):
    """--edit's Edit package… (slice WS-K45): the pane on the record, a save, the manager's refusal of
    an unknown requirement, a stale save compared, Take theirs, Put mine back and Keep mine; see the
    module documentation. Answers the step's report, ok when every part held."""
    out = {}
    comment = "A package the browser check defines."
    enabled = choose_menu(first, "packages", "Edit package…")
    wait_until(first, "document.querySelector('mt-browser .mt-browser-packagepane').dataset.mode === 'edit' && !document.querySelector('mt-browser .mt-browser-packagepane').hidden", 10.0)
    browser_idle(first)
    state = package_pane_state(first)
    out["opened"] = {"enabled": enabled, "state": state,
                     "ok": bool(enabled) and state["name"] == package and state["nameReadOnly"] and state["requires"] == EDIT_REQUIRES
                           and state["comment"] == comment and state["buttons"][:2] == ["Save", "Cancel"] and not state["dirty"]}
    # a save: a requirement more and another comment, read back through code.package
    set_package_pane(first, f"{EDIT_REQUIRES} Kernel-Collections", "Edited in the package pane.")
    click_element(first, pane_button("packagepane", "Save"))
    browser_idle(first, "document.querySelector('mt-browser .mt-browser-status').textContent.startsWith('Saved package')", 15.0)
    state = package_pane_state(first)
    record = request_through_client(first, "code.package", {"name": package}).get("result") or {}
    out["saved"] = {"status": state["status"], "record": {"requires": record.get("requires"), "comment": record.get("comment")},
                    "ok": state["status"].startswith(f"Saved package {package} (requires Kernel-Objects Kernel-Collections)")
                          and record.get("requires") == ["Kernel-Objects", "Kernel-Collections"]
                          and record.get("comment") == "Edited in the package pane." and not state["dirty"]}
    # the manager's refusal: a requirement the registry does not hold, nothing changed
    unknown = f"No-Such-Package-{suffix}"
    set_package_pane(first, f"{EDIT_REQUIRES} {unknown}", "Edited in the package pane.")
    click_element(first, pane_button("packagepane", "Save"))
    browser_idle(first, "document.querySelector('mt-browser .mt-browser-status').textContent.startsWith('Not saved')", 15.0)
    state = package_pane_state(first)
    record = request_through_client(first, "code.package", {"name": package}).get("result") or {}
    out["refused"] = {"status": state["status"],
                      "ok": f"would require the unknown package #'{unknown}'" in state["status"] and state["statusKind"] == "error"
                            and record.get("requires") == ["Kernel-Objects", "Kernel-Collections"]}
    # a stale save: the second tab changes the comment, the first saves on its old base — compared
    set_package_pane(first, f"{EDIT_REQUIRES} Kernel-Collections", "Mine, over a stale base.")
    request_through_client(second, "code.definePackage", {"name": package, "redefine": True, "comment": "Theirs, from the second tab."})
    click_element(first, pane_button("packagepane", "Save"))
    opened = wait_until(first, "document.querySelector('mt-browser').conflict?.kind === 'package'", 15.0)
    browser_idle(first)
    view = conflict_state(first)
    conflict = view.get("conflict") or {}
    out["stale"] = {"heading": view.get("heading"), "buttons": view.get("buttons"), "conflict": conflict,
                    "ok": bool(opened) and conflict.get("name") == package
                          and conflict.get("base") == package_text(["Kernel-Objects", "Kernel-Collections"], "Edited in the package pane.")
                          and conflict.get("theirs") == package_text(["Kernel-Objects", "Kernel-Collections"], "Theirs, from the second tab.")
                          and conflict.get("yours") == package_text(["Kernel-Objects", "Kernel-Collections"], "Mine, over a stale base.")
                          and view.get("buttons") == ["Keep mine", "Take theirs", "Merge", "Close"]
                          and f"the package {package} changed by" in (view.get("heading") or "")}
    # Take theirs, then Put mine back, then Keep mine over theirs
    click_element(first, compare_button("Take theirs"))
    browser_idle(first)
    took = package_pane_state(first)
    click_element(first, pane_button("packagepane", "Put mine back"))
    back = package_pane_state(first)
    click_element(first, pane_button("packagepane", "Save"))
    browser_idle(first, "document.querySelector('mt-browser .mt-browser-status').textContent.startsWith('Saved package')", 15.0)
    record = request_through_client(first, "code.package", {"name": package}).get("result") or {}
    out["theirs_mine"] = {"took": took["comment"], "back": back["comment"], "record": record.get("comment"),
                          "ok": took["comment"] == "Theirs, from the second tab." and "Put mine back" in took["buttons"]
                                and back["comment"] == "Mine, over a stale base." and record.get("comment") == "Mine, over a stale base."}
    click_element(first, pane_button("packagepane", "Cancel"))
    out["ok"] = all(part["ok"] for part in out.values())
    return out

def type_into_package_pane(cdp, requires, comment):
    """Puts `requires` and `comment` into the package pane and fires the comment's input event, as
    typing would (slice WS-K45b: the pane keeps unsaved text for the tab at each keystroke)."""
    cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser');
               b.querySelector('.mt-browser-package-requires').value = %s;
               const c = b.querySelector('.mt-browser-package-comment'); c.value = %s;
               c.dispatchEvent(new Event('input', { bubbles: true })); return 'typed'; })()
    """ % (json.dumps(requires), json.dumps(comment)))

def open_edit_package(cdp, package):
    """Selects `package` by a click and opens Edit package… on it; answers the pane's state."""
    select_in_browser(cdp, "packages", package)
    choose_menu(cdp, "packages", "Edit package…")
    wait_until(cdp, "document.querySelector('mt-browser .mt-browser-packagepane').dataset.mode === 'edit' && !document.querySelector('mt-browser .mt-browser-packagepane').hidden", 10.0)
    browser_idle(cdp)
    return package_pane_state(cdp)

def removed_package_round(first, second, package, button):
    """One of --edit's removed-package rounds (slice WS-K45b; the review of WS-K45, 3): the second tab
    defines `package`, the first opens Edit package… on it and types, the second removes it; the first
    tab's pane keeps the text and compares theirs absent, then `button` (Keep mine, Take theirs or Merge)
    decides. Answers the round's report."""
    request_through_client(second, "code.definePackage", {"name": package, "requires": ["Kernel-Objects"], "comment": "A package the second tab defines."})
    wait_until(first, has_item("packages", package), 10.0)
    open_edit_package(first, package)
    typed = f"Typed in {package} before its removal."
    type_into_package_pane(first, EDIT_REQUIRES, typed)
    request_through_client(second, "code.removePackage", {"name": package})
    compared = wait_until(first, "document.querySelector('mt-browser').conflict?.kind === 'package'", 15.0)
    browser_idle(first)
    view = conflict_state(first)
    conflict = view.get("conflict") or {}
    kept = package_pane_state(first)
    report = {"heading": view.get("heading"), "buttons": view.get("buttons"), "pane": kept["comment"],
              "compared": bool(compared) and conflict.get("name") == package and conflict.get("theirs") is None
                          and view.get("buttons") == ["Keep mine", "Take theirs", "Merge", "Close"]
                          and kept["shown"] and kept["comment"] == typed}
    click_element(first, compare_button(button))
    browser_idle(first)
    if button == "Merge":
        state = package_pane_state(first)
        report["merge_pane"] = {"mode": state["mode"], "comment": state["comment"], "buttons": state["buttons"]}
        click_element(first, pane_button("packagepane", "Define"))
        browser_idle(first, f"document.querySelector('mt-browser .mt-browser-status').textContent.startsWith('Defined package {package}')", 15.0)
    record = request_through_client(first, "code.package", {"name": package})
    status = first.evaluate("document.querySelector('mt-browser .mt-browser-status').textContent")
    report["status"] = status
    if button == "Take theirs":
        report["ok"] = report["compared"] and record.get("error") == "notFound" and status.startswith("Took theirs")
    elif button == "Merge":
        report["ok"] = (report["compared"] and report["merge_pane"]["mode"] == "new" and report["merge_pane"]["comment"] == typed
                        and (record.get("result") or {}).get("comment") == typed)
    else:
        report["ok"] = report["compared"] and (record.get("result") or {}).get("comment") == typed and status.startswith(f"Defined package {package}")
    return report

def edit_package_followups(first, second, package, suffix):
    """--edit's Edit package… follow-ups (slice WS-K45b; the review of WS-K45, 3 to 5): a clean form
    read again on the second tab's change; unsaved text kept for the tab and back at the next Edit
    package…; a stale save of a removed package keeping the text, with Keep mine, Take theirs and
    Merge, each in a round of its own. Answers the step's report, ok when every part held."""
    out = {}
    # 4: a clean form, the second tab redefines the comment: read again, the new comment shown
    open_edit_package(first, package)
    request_through_client(second, "code.definePackage", {"name": package, "redefine": True, "comment": "Changed by the second tab under a clean form."})
    reloaded = wait_until(first, "document.querySelector('mt-browser .mt-browser-package-comment').value === 'Changed by the second tab under a clean form.'", 15.0)
    state = package_pane_state(first)
    out["clean_reload"] = {"comment": state["comment"], "status": state["status"],
                           "ok": bool(reloaded) and not state["dirty"] and "reloaded" in state["status"]}
    # 5: unsaved text typed, the package left for another, Edit package… again: the text is back
    type_into_package_pane(first, f"{EDIT_REQUIRES} Kernel-Collections", "Unsaved, kept for the tab.")
    select_in_browser(first, "packages", "Kernel-Objects")
    browser_idle(first)
    state = open_edit_package(first, package)
    out["kept_text"] = {"comment": state["comment"], "requires": state["requires"], "status": state["status"],
                        "ok": state["comment"] == "Unsaved, kept for the tab." and state["requires"] == f"{EDIT_REQUIRES} Kernel-Collections"
                              and state["dirty"] and "are back" in state["status"]}
    click_element(first, pane_button("packagepane", "Cancel"))
    # 3: a removed package's stale save keeps the text — Keep mine, Take theirs, Merge
    for button in ("Keep mine", "Take theirs", "Merge"):
        out[button.lower().replace(" ", "_")] = removed_package_round(first, second, edit_removed_package_name(suffix, button.split()[0]), button)
    if not first.evaluate("document.querySelector('mt-browser .mt-browser-packagepane').hidden"):
        click_element(first, pane_button("packagepane", "Cancel"))
    out["ok"] = all(part["ok"] for part in out.values())
    return out

def save_warnings_steps(cdp, klass, selector, suffix):
    """--edit's step 3b: the method saved with a block that the compiler warns of, then as it was. Each time the
    page reads the method again after the save, which used to clear the warnings before anybody saw them."""
    out = {}
    warned = f"{selector}\n\t| var count |\n\tcount := 1.\n\t^ [ count ] future value"
    for name, source in (("listed", warned), ("gone", edit_method_source(suffix))):
        set_editor(cdp, source)
        click_element(cdp, browser_button("Save"))
        browser_idle(cdp, f"!document.querySelector('mt-browser').isDirty && document.querySelector('mt-browser').editing?.source === {json.dumps(source)}", 15.0)
        state = editor_state(cdp)
        out[name] = {"warnings": state["warnings"], "status": state["status"], "source": state["source"]}
    out["ok"] = (len(out["listed"]["warnings"]) == 1 and "captures the var cell count" in out["listed"]["warnings"][0]
                 and out["listed"]["source"] == warned and out["gone"]["warnings"] == [])
    return out

VARIABLE_OBJECTS = 1204  # how many objects the new variable of variable_leg reaches, but for the one in the Inspector
HELD_ANSWER = "#borrowed nil, then #borrowed #euro, #waiting nil, #sealed nil"  # what held_doit answers

def refresh_browser(cdp):
    """The browser's lists read again, waited for: what this tab changed by a request of its own is no
    event for it, and a refresh that still runs selects again what was selected."""
    cdp.evaluate("(async () => { await document.querySelector('mt-browser').refresh(); return 'refreshed'; })()", await_promise=True)

def variable_header(klass, package, names):
    """The header of an identity class with the instance variables names."""
    return "\n".join(["Class {", f"\t#name : #{klass},", "\t#superclass : #IdentityObject,",
                      f"\t#instVars : [ {', '.join(repr(name) for name in names)} ],", f"\t#category : '{package}'", "}"])

def held_doit(klass):
    """Three objects of klass that nobody but one process may touch while the class changes: one lent
    exclusively to a task scope's child, one in a unit that waits to be claimed, one in a unit that a
    task has sealed and not yet transferred. It waits up to a minute for the change of the layout, then
    the child writes the new variable. The answer is what the child saw, and what each object has."""
    changed = ("[ RuntimeDiagnostics layoutEpoch = epoch and: [ SystemClock monotonicMillis < until ] ] "
               "whileTrue: [ SystemClock sleepMillis: 10 ]")
    has = lambda name: f"({name} instVarNamed: 'owner') printString, ' ', ({name} instVarNamed: 'currency') printString"
    return ("| epoch until region lent part waiting sealed producer seen first second | "
            "epoch := RuntimeDiagnostics layoutEpoch. until := SystemClock monotonicMillis + 60000. "
            f"region := OwnedRegion create. lent := region allocateDuring: [ {klass} new instVarNamed: 'owner' put: #lent; yourself ]. "
            "part := region registerSubregionContaining: (Array with: lent). "
            "waiting := TransferReceiver new. sealed := TransferReceiver new. "
            f"(Task execute: [ TransferResult build: [ {klass} new instVarNamed: 'owner' put: #waiting; yourself ] ] transferTo: waiting) observation value. "
            f"producer := Task execute: [ | result | result := TransferResult build: [ {klass} new instVarNamed: 'owner' put: #sealed; yourself ]. {changed}. result ] transferTo: sealed. "
            "seen := SharedStorage size: 1 initial: nil. "
            "TaskScope run: [ :scope | "
            f"scope fork: [ lent instVarNamed: 'owner' put: #borrowed. {changed}. "
            f"seen at: 1 put: ({has('lent')}). lent instVarNamed: 'currency' put: #euro ] under: (BorrowRequest exclusive: part). "
            "scope join ]. "
            "producer observation value. first := waiting claim. second := sealed claim. "
            f"(seen at: 1), ', then ', {has('lent')}, ', ', {has('first')}, ', ', {has('second')}")

def variable_held_steps(cdp, package, suffix):
    """A new instance variable for a class whose only objects are lent, sealed or waiting to be claimed
    (§28.3): the dry run counts them, Save reaches them, and who holds them goes on with them."""
    klass = f"BrowserHeld{suffix}"
    out = {"class_name": klass}
    grown = variable_header(klass, package, ["owner", "currency"])
    try:
        defined = request_through_client(cdp, "code.defineClass", {"package": package, "definition": variable_header(klass, package, ["owner"])})
        refresh_browser(cdp)
        show_workspace(cdp)
        start_doit(cdp, held_doit(klass))
        classify = lambda: request_through_client(cdp, "code.classify", {"definition": grown, "package": package}).get("result") or {}
        until = time.time() + 20.0
        found = classify()
        while found.get("objects") != 3 and time.time() < until:
            time.sleep(0.1)
            found = classify()
        out["classified"] = {"kind": found.get("kind"), "objects": found.get("objects")}
        show_browser(cdp)
        select_in_browser(cdp, "packages", package)
        select_in_browser(cdp, "classes", klass)
        wait_until(cdp, f"{SHOWN_HEADER}.includes('#name : #{klass}')", 10.0)
        hear_gaps(cdp)
        set_class_pane(cdp, grown)
        click_element(cdp, pane_button("classpane", "Save"))
        browser_idle(cdp, heard_status(f"Saved {klass}: "), 20.0)
        status = class_state(cdp)["status"]
        said = own_status(status, heard_gaps(cdp), f"Saved {klass}: 3 objects have the new variable currency")
        show_workspace(cdp)
        wait_until(cdp, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
        answer = json.loads(cdp.evaluate("(() => { const s = document.querySelector('mt-workspace .mt-workspace-status'); "
                                         "return JSON.stringify({ result: s.textContent, kind: s.dataset.kind }); })()"))
        out.update({"status": status, "answer": answer,
                    "ok": defined.get("error") is None and out["classified"] == {"kind": "layoutChanging", "objects": 3} and said
                          and HELD_ANSWER in (answer["result"] or "") and answer["kind"] == "result"})
    finally:
        show_browser(cdp)
        request_through_client(cdp, "code.removeClass", {"name": klass})
        cdp.evaluate("document.querySelector('mt-browser').refresh(); 'asked'")
    return out

def variable_leg(cdp, package, suffix, saved_shot, refused_shot):
    """--edit's new instance variable (§28.3, D274): a class with objects, one of them open in the
    Inspector, gets a variable in the class pane. Save says how many objects have it, the Inspector
    shows it without being asked, and the class keeps its version. Then a header with a class-side
    variable, which no class that exists can get: not saved, and with Create new version, which the pane
    offers only in such a case. The class goes afterwards."""
    klass = f"BrowserAccount{suffix}"
    out = {"class_name": klass}
    header = lambda names: variable_header(klass, package, names)
    try:
        defined = request_through_client(cdp, "code.defineClass", {
            "package": package, "definition": header(["owner"]), "comment": "An account the browser check defines.",
            "methods": [{"side": "instance", "source": "owner ^ owner", "category": "accessing"}]})
        out["defined"] = (defined.get("result") or {}).get("change")
        # the session keeps what the Inspector shows: an Array with the objects' Array in it, which
        # a page of elements with a handle each would push out of the 64 things that it keeps
        inspect_it(cdp, f"{{ (1 to: {VARIABLE_OBJECTS}) collect: [ :i | {klass} new ] }}")
        status, view = inspect_it(cdp, f"{klass} new")
        ref = view.get("ref")
        before = [row["name"] for row in view.get("fieldRows") or []]
        show_browser(cdp)
        cdp.evaluate("document.querySelector('mt-browser').refresh(); 'asked'")
        select_in_browser(cdp, "packages", package)
        select_in_browser(cdp, "classes", klass)
        wait_until(cdp, f"{SHOWN_HEADER}.includes('#name : #{klass}')", 10.0)
        hear_gaps(cdp)
        state = class_state(cdp)
        set_class_pane(cdp, state["header"].replace("#instVars : [ 'owner' ]", "#instVars : [ 'owner', 'currency' ]"))
        click_element(cdp, pane_button("classpane", "Save"))
        browser_idle(cdp, heard_status(f"Saved {klass}: "), 20.0)
        state = class_state(cdp)
        screenshot(cdp, saved_shot)
        heard = heard_gaps(cdp)
        said = f"Saved {klass}: {VARIABLE_OBJECTS + 1:,} objects have the new variable currency"
        wait_until(cdp, "(document.querySelector('mt-inspector').fields ?? []).some((each) => each.name === 'currency')", 15.0)
        after = [row["name"] for row in inspect_view(cdp).get("fieldRows") or []]
        entry = next((item for item in state["classes"] if item["name"] == klass), {})
        out["saved"] = {"status": state["status"], "classification": state["classification"], "kind": state["classificationKind"],
                        "gaps": heard["gaps"], "inspector": {"ref": ref, "before": before, "after": after},
                        "screenshot": saved_shot,
                        "ok": own_status(state["status"], heard, said) and "wrote" not in state["status"] and state["classificationKind"] == "layoutChanging"
                              and not state["newVersionShown"] and "version 1" in state["heading"] and entry.get("retired") == "false"
                              and before == ["owner"] and after == ["owner", "currency"]}
        set_class_pane(cdp, state["header"].replace("'owner', 'currency' ]", "'owner', 'currency' ],\n\t#classInstVars : [ 'count' ]"))
        click_element(cdp, pane_button("classpane", "Save"))
        browser_idle(cdp, "document.querySelector('mt-browser .mt-browser-classification').dataset.kind === 'descriptorChanging'", 20.0)
        state = class_state(cdp)
        screenshot(cdp, refused_shot)
        out["refused"] = {"status": state["status"], "classification": state["classification"], "offer": state["newVersionShown"],
                          "screenshot": refused_shot,
                          "ok": state["status"].startswith("Not saved: ") and state["newVersionShown"]
                                and "(classInstanceVariables)" in (state["classification"] or "")
                                and "Create new version makes a new class" in (state["classification"] or "")}
        click_element(cdp, pane_button("classpane", "Revert"))
        browser_idle(cdp, f"!{SHOWN_HEADER}.includes('classInstVars')", 10.0)
        out["held"] = variable_held_steps(cdp, package, suffix)
        out["ok"] = defined.get("error") is None and out["saved"]["ok"] and out["refused"]["ok"] and out["held"]["ok"]
    finally:
        request_through_client(cdp, "code.removeClass", {"name": klass})
        cdp.evaluate("document.querySelector('mt-browser').refresh(); 'asked'")
    return out

QUESTION = "document.querySelector('mt-browser .mt-browser-classpane .mt-browser-question')"
LOAD_QUESTION = "document.querySelector('mt-browser .mt-browser-load .mt-browser-question')"

def question_state(cdp, box=QUESTION):
    """The question in the class pane as the page shows it: its paragraphs, its buttons, the methods with their
    sources, the choices; None while there is none."""
    return json.loads(cdp.evaluate("""
      (() => { const box = %s;
               if (box.hidden) { return 'null'; }
               const text = (nodes) => [...nodes].filter((node) => !node.hidden).map((node) => node.textContent);
               return JSON.stringify({
                 text: text(box.querySelectorAll('p:not(.mt-browser-question-problem)')), codes: text(box.querySelectorAll('p code')),
                 problem: text(box.querySelectorAll('.mt-browser-question-problem'))[0] ?? null, buttons: text(box.querySelectorAll('button')),
                 methods: [...box.querySelectorAll('label')].map((label) => ({ name: label.firstElementChild.textContent,
                   label: [...label.childNodes].slice(0, -1).map((node) => node.textContent).join(''), source: label.querySelector('textarea').value,
                   theirs: label.parentElement.querySelector('.mt-browser-question-theirs pre')?.textContent ?? null })),
                 off: [...box.querySelectorAll('button')].filter((button) => button.disabled).map((button) => button.textContent),
                 rows: [...box.querySelectorAll('tr')].map((row) => ({ name: row.cells[0].textContent, value: row.querySelector('select').value,
                   options: [...row.querySelectorAll('option')].map((option) => option.textContent), note: row.cells[2].textContent })),
                 focus: box.contains(document.activeElement) ? document.activeElement.textContent || document.activeElement.tagName : null }); })()
    """ % box))

def answer_question(cdp, label, box=QUESTION):
    """Clicks the question's button."""
    click_element(cdp, f"[...{box}.querySelectorAll('button')].find((button) => button.textContent === {json.dumps(label)})")

def correct_method(cdp, name, source):
    """Writes a method's source into the question, as typing would."""
    cdp.evaluate("""
      (() => { const label = [...%s.querySelectorAll('label')].find((each) => each.firstElementChild.textContent === %s);
               const field = label.querySelector('textarea');
               field.value = %s; field.dispatchEvent(new Event('input', { bubbles: true })); return 'set'; })()
    """ % (QUESTION, json.dumps(name), json.dumps(source)))

def class_with_objects(cdp, suffix, names, methods, below):
    """A package with a class of the instance variables names and the methods, one below it with the
    methods below, and three objects, the last of the class below, which the session keeps under a handle:
    each variable holds its name's size, but for the second object's, which hold nil. Shown in the class
    pane. Answers { package, klass, lower, objects, header }."""
    package, klass, lower = f"BrowserVariables{suffix}", f"BrowserAccount{suffix}", f"BrowserSavings{suffix}"
    request_through_client(cdp, "code.definePackage", {"name": package, "requires": ["Kernel-Objects"], "comment": ""})
    item = lambda source: {"side": "instance", "source": source, "category": "accessing"}
    header = variable_header(klass, package, names)
    lower_header = variable_header(lower, package, ["rate"]).replace("#IdentityObject", f"#{klass}")
    for definition, sources in ((header, methods), (lower_header, below)):
        defined = request_through_client(cdp, "code.defineClass", {"package": package, "definition": definition, "methods": [item(each) for each in sources]})
        if "error" in defined:
            raise RuntimeError(f"{definition}: {defined}")
    made = request_through_client(cdp, "eval.evaluate", {"source": f"| all | all := {{ {klass} new. {klass} new. {lower} new }}. "
                                  f"#(1 3) do: [ :i | #({' '.join(names)}) do: [ :name | (all at: i) instVarNamed: name put: name size ] ]. all"})
    objects = (made.get("result") or {}).get("object")
    if objects is None:
        raise RuntimeError(f"no handle for the objects: {made}")
    show_browser(cdp)
    refresh_browser(cdp)
    select_in_browser(cdp, "packages", package)
    select_in_browser(cdp, "classes", klass)
    wait_until(cdp, f"{SHOWN_HEADER}.includes('#name : #{klass}')", 10.0)
    hear_gaps(cdp)
    return {"package": package, "klass": klass, "lower": lower, "objects": objects, "header": class_state(cdp)["header"]}

def evaluate_through_client(cdp, source, handles=()):
    """What eval.evaluate answers as a print string, asked through the page's client; with handles the
    source is a block that takes their objects."""
    answer = request_through_client(cdp, "eval.evaluate", {"source": source, "arguments": list(handles)} if handles else {"source": source})
    return answer["result"]["printString"] if "result" in answer else answer

def variables_of(cdp, made, names):
    """What the three objects hold in the variables names: '5 nil, nil nil, 5 nil'."""
    texts = "(#(%s) collect: [ :name | (each instVarNamed: name) printString ]) inject: '' into: [ :text :one | text , ' ' , one ]" % " ".join(names)
    return evaluate_through_client(cdp, "[ :all | all inject: '' into: [ :text :each | text , ',' , (%s) ] ]" % texts, [made["objects"]]).strip("', ").replace(", ", ", ")

def save_and_ask(cdp, made, names):
    """Writes a header with the instance variables names and saves it; the question that comes, or None
    where the class is saved without one."""
    import_names = ", ".join(f"'{name}'" for name in names)
    set_class_pane(cdp, re.sub(r"#instVars : \[[^\]]*\]", f"#instVars : [ {import_names} ]", made["header"]))
    hear_gaps(cdp)
    click_element(cdp, pane_button("classpane", "Save"))
    browser_idle(cdp, f"!{QUESTION}.hidden || {heard_status('Saved ')} || document.querySelector('mt-browser .mt-browser-status').dataset.kind === 'error'", 20.0)
    return question_state(cdp)

def saved_with(cdp, made, report):
    """Waits for Save's status line; whether it is `report` about the class."""
    browser_idle(cdp, heard_status(f"Saved {made['klass']}: "), 20.0)
    state = class_state(cdp)
    made["header"] = state["header"]
    return {"status": state["status"], "offer": state["newVersionShown"],
            "ok": own_status(state["status"], heard_gaps(cdp), f"Saved {made['klass']}: {report}") and not state["newVersionShown"] and question_state(cdp) is None}

def nothing_changed(cdp, made, names, closed="Not saved: the header is as you wrote it."):
    """Whether the question is closed, the class has the variables names still, and the header stays as written."""
    wait_until(cdp, f"{QUESTION}.hidden", 5.0)
    state = class_state(cdp)
    found = evaluate_through_client(cdp, f"({made['klass']} instanceVariableNames collect: [ :each | each asString ]) asArray = #({' '.join(repr(name) for name in names)}) asArray")
    return {"status": state["status"], "variables": found, "ok": found == "true" and state["status"] == closed and state["classDirty"] and question_state(cdp) is None}

def remove_what_was_made(cdp, made):
    request_through_client(cdp, "inspect.release", {"ref": made["objects"]})
    for name in (made["lower"], made["klass"]):
        request_through_client(cdp, "code.removeClass", {"name": name})
    request_through_client(cdp, "code.removePackage", {"name": made["package"]})

def asked_again(cdp, text):
    """Waits until the question says `text` somewhere; its state."""
    wait_until(cdp, f"!{QUESTION}.inert && {QUESTION}.textContent.includes({json.dumps(text)})", 20.0)
    return question_state(cdp)

def removing_meanwhile(cdp, suffix, shot_path):
    """--removing's second half: what was written is kept, and what happens while the question is open is in it
    before anything is removed."""
    out = {}
    stem, ext = os.path.splitext(shot_path)
    theirs_shot, narrow_shot = f"{stem}-theirs{ext or '.png'}", f"{stem}-narrow{ext or '.png'}"
    made = class_with_objects(cdp, f"Meanwhile{suffix}", ["owner", "limit"], ["fee\n\t^ limit * 2"], ["interest\n\t^ limit * rate"])
    klass, fee, interest = made["klass"], f"{made['klass']} >> fee", f"{made['lower']} >> interest"
    kept = " Your corrected methods are kept for the next Save."
    still = "What you wrote here before is still here."
    untouched = lambda: nothing_changed(cdp, made, ["owner", "limit"], "Not saved: the header is as you wrote it." + kept)
    try:
        # 1. what was written is there again, after Escape and after an edit of the header
        save_and_ask(cdp, made, ["owner"])
        correct_method(cdp, fee, "fee\n\t^ 2")
        press_key(cdp, "Escape", "Escape", 27, modifiers=0)
        out["escape"] = untouched()
        asked = save_and_ask(cdp, made, ["owner"])
        cdp.evaluate("document.querySelector('mt-browser .mt-browser-header').dispatchEvent(new Event('input', { bubbles: true })); 'typed'")
        out["edited"] = nothing_changed(cdp, made, ["owner", "limit"], "The header has changed: Save asks again." + kept)
        again = save_and_ask(cdp, made, ["owner"])
        out["kept"] = {"questions": [asked, again],
                       "ok": all(each is not None and still in each["text"] and [m["source"] for m in each["methods"] if m["name"] == fee] == ["fee\n\t^ 2"]
                                 for each in (asked, again))}
        # 2. nobody answers: the question stays, and what was written with it
        correct_method(cdp, interest, "interest\n\t^ rate")
        cdp.evaluate("""(async () => { const { client, MtError } = await import('/web/app.js'); const request = client.request;
                         client.request = async (op, ...rest) => { if (op !== 'code.defineClass') { return request.call(client, op, ...rest); }
                           delete client.request; throw new MtError('disconnected', 'the connection is closed'); }; return 'cut'; })()""", await_promise=True)
        answer_question(cdp, "Remove")
        cut = asked_again(cdp, "the connection is closed")
        out["cut"] = {"question": cut, "ok": cut is not None and [m["source"] for m in cut["methods"]] == ["fee\n\t^ 2", "interest\n\t^ rate"]}
        # 3. one object more with a value
        evaluate_through_client(cdp, "[ :all | (all at: 2) instVarNamed: 'limit' put: 9. 1 ]", [made["objects"]])
        answer_question(cdp, "Remove")
        more = asked_again(cdp, "There are more values by now.")
        out["more"] = {"question": more, "objects": variables_of(cdp, made, ["limit"]),
                       "ok": more is not None and more["text"][0] == "There are more values by now. 3 objects have a value in limit. Remove it, and the values are gone."
                             and [m["source"] for m in more["methods"]] == ["fee\n\t^ 2", "interest\n\t^ rate"] and more["buttons"] == ["Remove", "Cancel"]}
        out["more"]["ok"] = out["more"]["ok"] and out["more"]["objects"] == "5, 9, 5"
        # 4. somebody else saves one of the methods: theirs stays, and is shown
        save_through_client(cdp, klass, "fee\n\t^ limit * 3", "money")
        answer_question(cdp, "Remove")
        stale = asked_again(cdp, "Somebody else has saved")
        screenshot(cdp, theirs_shot)
        methods = {m["name"]: m for m in (stale or {}).get("methods", [])}
        out["theirs"] = {"question": stale, "screenshot": theirs_shot, "source": method_source_of(cdp, klass, "fee").get("source"),
                         "ok": stale is not None and methods[fee]["source"] == "fee\n\t^ 2" and methods[fee]["theirs"] == "fee\n\t^ limit * 3"
                               and methods[interest]["theirs"] is None and stale["focus"] == "Remove" and "was saved by somebody else meanwhile" in (stale["problem"] or "")}
        out["theirs"]["ok"] = out["theirs"]["ok"] and out["theirs"]["source"] == "fee\n\t^ limit * 3"
        answer_question(cdp, "Take theirs")
        taken = question_state(cdp)
        out["taken"] = {"question": taken, "ok": [m["source"] for m in taken["methods"] if m["name"] == fee] == ["fee\n\t^ limit * 3"] and taken["methods"][0]["theirs"] is None}
        correct_method(cdp, fee, "fee\n\t^ 3")
        # 5. one method more that uses it
        save_through_client(cdp, klass, "most\n\t^ limit", "money")
        answer_question(cdp, "Remove")
        most = asked_again(cdp, f"{klass} >> most")
        out["method"] = {"question": most, "ok": most is not None and [m["source"] for m in most["methods"]] == ["fee\n\t^ 3", "interest\n\t^ rate", "most\n\t^ limit"]}
        correct_method(cdp, f"{klass} >> most", "most\n\t^ 4")
        # 6. a narrow window, and the keys
        cdp.call("Emulation.setDeviceMetricsOverride", width=400, height=800, deviceScaleFactor=1, mobile=False)
        try:
            field = f"{QUESTION}.querySelector('textarea')"
            cdp.evaluate(f"{field}.focus(); 'focused'")
            place = json.loads(cdp.evaluate(f"(() => {{ const r = {field}.getBoundingClientRect(); const seen = document.elementFromPoint(r.left + r.width / 2, r.top + 8);"
                                            f" return JSON.stringify({{ top: r.top, height: r.height, width: r.width, seen: seen === {field} }}); }})()"))
            screenshot(cdp, narrow_shot)
        finally:
            cdp.call("Emulation.clearDeviceMetricsOverride")
        press_key(cdp, "s", "KeyS", 83)
        keys = question_state(cdp)
        out["narrow"] = {"field": place, "screenshot": narrow_shot, "focus": keys["focus"] if keys else None,
                         "ok": place["seen"] and place["height"] >= 24 and keys is not None and keys["focus"] == "Remove"}
        hear_gaps(cdp)
        answer_question(cdp, "Remove")
        out["saved"] = saved_with(cdp, made, f"3 objects no longer have limit (2 of {klass}, 1 of {made['lower']})")
        sources = [method_source_of(cdp, name, selector).get("source") for name, selector in ((klass, "fee"), (made["lower"], "interest"), (klass, "most"))]
        focus = cdp.evaluate("document.activeElement.className")
        out["saved"].update({"sources": sources, "focus": focus})
        out["saved"]["ok"] = out["saved"]["ok"] and sources == ["fee\n\t^ 3", "interest\n\t^ rate", "most\n\t^ 4"] and "mt-browser-header" in focus
        # 7. saved, so nothing is kept any more
        save_through_client(cdp, klass, "most\n\t^ owner", "money")
        fresh = save_and_ask(cdp, made, [])
        out["fresh"] = {"question": fresh, "ok": fresh is not None and still not in fresh["text"] and [m["source"] for m in fresh["methods"]] == ["most\n\t^ owner"]}
        answer_question(cdp, "Cancel")
        out["fresh"]["ok"] = out["fresh"]["ok"] and nothing_changed(cdp, made, ["owner"])["ok"]
        out["ok"] = all(step["ok"] for step in list(out.values()))
    finally:
        remove_what_was_made(cdp, made)
    return out

def removing_leg(page_url, shot_path):
    """--removing (§28.3, D274; slice WS-LY6): see the module documentation."""
    summary = {"removing": {}}
    out = summary["removing"]
    cdp = open_tab(page_url)
    summary["connection_state"] = wait_connected(cdp)
    suffix = str(int(time.time()))
    made = class_with_objects(cdp, suffix, ["owner", "limit", "note"], ["owner ^ owner", "fee\n\t^ limit * 2"], ["interest\n\t^ limit * rate"])
    klass, lower = made["klass"], made["lower"]
    try:
        evaluate_through_client(cdp, "[ :all | all do: [ :each | each instVarNamed: 'note' put: nil ]. 1 ]", [made["objects"]])
        # 1. the question, with Cancel and Escape
        names = ["owner", "note"]
        asked = save_and_ask(cdp, made, names)
        screenshot(cdp, shot_path)
        text = "2 objects have a value in limit. Remove it, and the values are gone."
        both = [f"{klass} >> fee", f"{lower} >> interest"]
        out["asked"] = {"question": asked, "screenshot": shot_path,
                        "ok": asked is not None and asked["text"] == [text, "2 methods use limit. Correct them here, and they are saved together with the class."]
                              and "limit" in asked["codes"] and asked["buttons"] == ["Remove", "Cancel"] and asked["focus"] == "Cancel"
                              and sorted(each["name"] for each in asked["methods"]) == both
                              and sorted(each["source"] for each in asked["methods"]) == ["fee\n\t^ limit * 2", "interest\n\t^ limit * rate"]}
        answer_question(cdp, "Cancel")
        out["cancel"] = nothing_changed(cdp, made, ["owner", "limit", "note"])
        save_and_ask(cdp, made, names)
        press_key(cdp, "Escape", "Escape", 27, modifiers=0)
        out["escape"] = nothing_changed(cdp, made, ["owner", "limit", "note"])
        save_and_ask(cdp, made, names)
        cdp.evaluate("document.querySelector('mt-browser .mt-browser-header').dispatchEvent(new Event('input', { bubbles: true })); 'typed'")
        out["edited"] = nothing_changed(cdp, made, ["owner", "limit", "note"], "The header has changed: Save asks again.")
        # 2. Remove: refused while a method uses the variable, then saved with both
        save_and_ask(cdp, made, names)
        correct_method(cdp, both[0], "fee\n\t^ 2")
        answer_question(cdp, "Remove")
        wait_until(cdp, f"!{QUESTION}.querySelector('.mt-browser-question-problem')?.hidden && !{QUESTION}.inert", 20.0)
        refused = question_state(cdp)
        out["refused"] = {"question": refused,
                          "ok": refused is not None and lower in (refused["problem"] or "") and "limit" in refused["problem"]
                                and [each["source"] for each in refused["methods"] if each["name"] == both[0]] == ["fee\n\t^ 2"]
                                and variables_of(cdp, made, ["limit"]) == "5, nil, 5"}
        correct_method(cdp, both[1], "interest\n\t^ rate")
        hear_gaps(cdp)
        answer_question(cdp, "Remove")
        out["removed"] = saved_with(cdp, made, f"3 objects no longer have limit (2 of {klass}, 1 of {lower})")
        sources = [method_source_of(cdp, name, selector).get("source") for name, selector in ((klass, "fee"), (lower, "interest"))]
        out["removed"].update({"sources": sources, "objects": variables_of(cdp, made, ["owner"])})
        out["removed"]["ok"] = out["removed"]["ok"] and sources == ["fee\n\t^ 2", "interest\n\t^ rate"] and out["removed"]["objects"] == "5, nil, 5"
        # 3. where no object has a value: no question, only the sentence; and another order
        asked = save_and_ask(cdp, made, ["owner"])
        out["unasked"] = dict(saved_with(cdp, made, f"3 objects no longer have note (2 of {klass}, 1 of {lower})"), question=asked)
        out["unasked"]["ok"] = out["unasked"]["ok"] and asked is None
        save_and_ask(cdp, made, ["owner", "amount"])
        out["added"] = saved_with(cdp, made, f"3 objects have the new variable amount (2 of {klass}, 1 of {lower})")
        asked = save_and_ask(cdp, made, ["amount", "owner"])
        out["moved"] = dict(saved_with(cdp, made, "the order of the variables has changed, every value stays; 3 objects have it"), question=asked)
        out["moved"]["ok"] = out["moved"]["ok"] and asked is None and variables_of(cdp, made, ["owner"]) == "5, nil, 5"
        out["meanwhile"] = removing_meanwhile(cdp, suffix, shot_path)
        steps = ("asked", "cancel", "escape", "edited", "refused", "removed", "unasked", "added", "moved", "meanwhile")
        out["ok"] = all(out[step]["ok"] for step in steps)
    finally:
        remove_what_was_made(cdp, made)
        summary["browser_problems"] = problems_of(cdp)
    return summary

def renaming_leg(page_url, shot_path):
    """--renaming (§28.3, D274; slice WS-LY6): see the module documentation."""
    summary = {"renaming": {}}
    out = summary["renaming"]
    stem, ext = os.path.splitext(shot_path)
    several_shot = f"{stem}-several{ext or '.png'}"
    cdp = open_tab(page_url)
    summary["connection_state"] = wait_connected(cdp)
    suffix = str(int(time.time()))
    made = class_with_objects(cdp, suffix, ["owner", "ceiling"], ["fee\n\t^ ceiling * 2"], ["interest\n\t^ ceiling * rate"])
    klass, lower = made["klass"], made["lower"]
    try:
        # 1. Cancel and Yes
        asked = save_and_ask(cdp, made, ["owner", "limit"])
        screenshot(cdp, shot_path)
        buttons = ["Yes, its values stay", "No, remove ceiling and add limit", "Cancel"]
        out["asked"] = {"question": asked, "screenshot": shot_path,
                        "ok": asked is not None and asked["text"][0] == "Is limit the new name of ceiling?" and asked["buttons"] == buttons
                              and asked["text"][1] == f"2 methods use ceiling and get the new name in the same save: {klass} >> fee, {lower} >> interest."}
        answer_question(cdp, "Cancel")
        out["cancel"] = nothing_changed(cdp, made, ["owner", "ceiling"])
        save_and_ask(cdp, made, ["owner", "limit"])
        answer_question(cdp, buttons[0])
        out["yes"] = saved_with(cdp, made, f"ceiling is called limit now in 3 objects (2 of {klass}, 1 of {lower}), and its values stay. ")
        sources = [method_source_of(cdp, name, selector).get("source") for name, selector in ((klass, "fee"), (lower, "interest"))]
        out["yes"].update({"sources": sources, "objects": variables_of(cdp, made, ["owner", "limit"])})
        out["yes"]["ok"] = (out["yes"]["ok"] and sources == ["fee\n\t^ limit * 2", "interest\n\t^ limit * rate"]
                            and out["yes"]["status"].endswith("use the new name now") and out["yes"]["objects"] == "5 7, nil nil, 5 7")
        # 2. No, and then the question about the values
        for selector, name in (("fee", klass), ("interest", lower)):
            request_through_client(cdp, "code.removeMethod", {"class": name, "side": "instance", "selector": selector})
        save_and_ask(cdp, made, ["owner", "currency"])
        answer_question(cdp, "No, remove limit and add currency")
        wait_until(cdp, f"(({QUESTION}.querySelector('button') ?? {{}}).textContent) === 'Remove'", 20.0)
        asked = question_state(cdp)
        answer_question(cdp, "Cancel")
        out["no_cancel"] = dict(nothing_changed(cdp, made, ["owner", "limit"]), question=asked)
        out["no_cancel"]["ok"] = out["no_cancel"]["ok"] and asked["text"] == ["2 objects have a value in limit. Remove it, and the values are gone."]
        save_and_ask(cdp, made, ["owner", "currency"])
        answer_question(cdp, "No, remove limit and add currency")
        wait_until(cdp, f"(({QUESTION}.querySelector('button') ?? {{}}).textContent) === 'Remove'", 20.0)
        answer_question(cdp, "Remove")
        out["no"] = saved_with(cdp, made, f"3 objects changed (2 of {klass}, 1 of {lower}): currency is new; limit is gone")
        out["no"]["objects"] = variables_of(cdp, made, ["owner", "currency"])
        out["no"]["ok"] = out["no"]["ok"] and out["no"]["objects"] == "5 nil, nil nil, 5 nil"
        # 3. several at once
        evaluate_through_client(cdp, "[ :all | (all at: 1) instVarNamed: 'currency' put: #euro. 1 ]", [made["objects"]])
        asked = save_and_ask(cdp, made, ["holder", "unit", "note"])
        screenshot(cdp, several_shot)
        rows = (asked or {}).get("rows") or []
        out["several"] = {"question": asked, "screenshot": several_shot,
                          "ok": [(row["name"], row["value"], row["note"]) for row in rows] == [("owner", "?", ""), ("currency", "?", "")]
                                and rows[0]["options"] == ["choose…", "is called holder now", "is called unit now", "is called note now", "is removed"]
                                and asked["buttons"] == ["Save", "Cancel"] and asked["off"] == ["Save"] and len(asked["text"]) == 1}
        answer_question(cdp, "Cancel")
        out["several_cancel"] = nothing_changed(cdp, made, ["owner", "currency"])
        save_and_ask(cdp, made, ["holder", "unit", "note"])
        choose = lambda index, value: cdp.evaluate("""(() => { const select = %s.querySelectorAll('select')[%d];
            select.value = %s; select.dispatchEvent(new Event('change', { bubbles: true })); return 'chosen'; })()""" % (QUESTION, index, json.dumps(value)))
        choose(0, "holder")
        choose(1, "holder")
        twice = question_state(cdp)
        choose(0, "")
        chosen = question_state(cdp)
        out["several_twice"] = {"question": twice, "ok": [row["value"] for row in twice["rows"]] == ["?", "holder"] and twice["off"] == ["Save"]
                                                         and chosen["off"] == [] and "unit and note are new and hold nil." in chosen["text"]}
        answer_question(cdp, "Save")
        out["several_saved"] = saved_with(cdp, made, "3 objects changed")
        out["several_saved"].update({"chosen": chosen["rows"], "objects": variables_of(cdp, made, ["holder", "unit", "note"])})
        out["several_saved"]["ok"] = (out["several_saved"]["ok"] and [(row["name"], row["value"]) for row in chosen["rows"]] == [("owner", ""), ("currency", "holder")]
                                      and "2 objects have a value in owner" in chosen["rows"][0]["note"]
                                      and out["several_saved"]["objects"] == "#euro nil nil, nil nil nil, nil nil nil")
        # 4. a method that can't take the name by itself
        save_through_client(cdp, klass, "holds: owner\n\t^ holder = owner", "testing")
        save_and_ask(cdp, made, ["owner", "unit", "note"])
        answer_question(cdp, "Yes, its values stay")
        wait_until(cdp, f"!!{QUESTION}.querySelector('textarea')", 20.0)
        asked = question_state(cdp)
        correct_method(cdp, f"{klass} >> holds:", "holds: anObject\n\t^ owner = anObject")
        answer_question(cdp, "Save")
        out["corrected"] = dict(saved_with(cdp, made, f"holder is called owner now in 3 objects (2 of {klass}, 1 of {lower}), and its values stay"), question=asked)
        out["corrected"]["ok"] = (out["corrected"]["ok"] and asked["buttons"] == ["Save", "Cancel"]
                                  and asked["text"] == ["1 method can't take the new name without you. Correct it here, and it is saved together with the class."]
                                  and "has an argument or a temporary that is called owner" in asked["methods"][0]["label"]
                                  and method_source_of(cdp, klass, "holds:").get("source") == "holds: anObject\n\t^ owner = anObject"
                                  and variables_of(cdp, made, ["owner"]) == "#euro, nil, nil")
        steps = ("asked", "cancel", "yes", "no_cancel", "no", "several", "several_cancel", "several_twice", "several_saved", "corrected")
        out["ok"] = all(out[step]["ok"] for step in steps)
    finally:
        remove_what_was_made(cdp, made)
        summary["browser_problems"] = problems_of(cdp)
    return summary

def edit(page_url, shot_path):
    """--edit (ADR-021 D.1, D.4, D.9; slices WS-E8.1 and WS-E8.2): the editing half from the browser —
    see the module documentation."""
    summary = {"edit": {}}
    result = summary["edit"]
    first = open_tab(page_url)
    result["first_state"] = wait_connected(first)
    second = open_tab(page_url)
    result["second_state"] = wait_connected(second)
    suffix = str(int(time.time()))
    package, klass = edit_package_name(suffix), edit_class_name(suffix)
    selector, broken = f"browserCheck{suffix}", f"browserBroken{suffix}"
    stem, ext = os.path.splitext(shot_path)
    export_shot = f"{stem}-export{ext or '.png'}"
    version_shot = f"{stem}-version{ext or '.png'}"
    classify_shot = f"{stem}-classify{ext or '.png'}"
    result.update({"package_name": package, "class_name": klass, "selector": selector})
    try:
        # 1. New package…: the pane, defined, selected; the other tab's list gains it from the event
        show_browser(first)
        show_browser(second)
        wait_until(first, "Number(document.querySelector('mt-browser .mt-list[data-list=\"packages\"]').dataset.count) > 0", 15.0)
        choose_menu(first, "packages", "New package…")
        wait_until(first, "!document.querySelector('mt-browser .mt-browser-packagepane').hidden")
        prefilled = first.evaluate("document.querySelector('mt-browser .mt-browser-package-requires').value")
        first.evaluate("""
          (() => { const b = document.querySelector('mt-browser');
                   b.querySelector('.mt-browser-package-name').value = %s;
                   b.querySelector('.mt-browser-package-requires').value = %s;
                   b.querySelector('.mt-browser-package-comment').value = %s; return 'set'; })()
        """ % (json.dumps(package), json.dumps(EDIT_REQUIRES), json.dumps("A package the browser check defines.")))
        click_element(first, pane_button("packagepane", "Define"))
        browser_idle(first, f"document.querySelector('mt-browser').selection.package === {json.dumps(package)}", 15.0)
        state = class_state(first)
        seen = wait_until(second, has_item("packages", package), 10.0)
        result["package"] = {"status": state["status"], "prefilled": prefilled, "other_tab": bool(seen),
                             "ok": state["status"].startswith(f"Defined package {package}") and prefilled == EDIT_REQUIRES
                                   and any(item["value"] == package and item["selected"] for item in state["packages"])
                                   and "No class in" in (state["text"] or "") and bool(seen)}
        select_in_browser(second, "packages", package)
        # 1b. Edit package… (slice WS-K45): the record in the pane, saved, refused, compared
        result["edit_package"] = edit_package_steps(first, second, package, suffix)
        # 1c. Edit package…'s follow-ups (slice WS-K45b): reloaded, kept, a removed package compared
        result["edit_package_more"] = edit_package_followups(first, second, package, suffix)
        select_in_browser(first, "packages", package)

        # 2. New class…: the template of the package; a value class header and its comment saved
        choose_menu(first, "classes", "New class…")
        wait_until(first, "document.querySelector('mt-browser').classEditing?.mode === 'new'")
        state = class_state(first)
        template = {"header": state["header"], "comment": state["comment"],
                    "ok": state["header"] == new_class_template(package) and state["comment"] == "" and state["commentHint"] == CLASS_COMMENT_HINT
                          and state["paneShown"] and "(new class)" in state["heading"]}
        set_class_pane(first, value_class_header(klass, package, ["x"]), "A point the browser check defines.")
        hear_gaps(first)
        click_element(first, pane_button("classpane", "Save"))
        browser_idle(first, f"document.querySelector('mt-browser').selection.klass === {json.dumps(klass)} && document.querySelector('mt-browser').classEditing?.mode === 'edit'", 15.0)
        state = class_state(first)
        heard = heard_gaps(first)
        seen = wait_until(second, has_item("classes", klass), 10.0)
        result["define_class"] = {"template": template, "status": state["status"], "header": state["header"], "heading": state["heading"],
                                  "other_tab": bool(seen), "gaps": heard["gaps"],
                                  "ok": template["ok"] and own_status(state["status"], heard, f"Defined {klass} in {package}")
                                        and "#fields : [ #x ]" in state["header"] and state["comment"] == "A point the browser check defines."
                                        and "version 1" in state["heading"]
                                        and any(item["value"] == klass and item["selected"] for item in state["classes"]) and bool(seen)}
        select_in_browser(second, "classes", klass)
        # the class pane's divider (slice WS-K9): dragged, and moved by the keys
        panes = {"divider": divider_steps(first, front=second)}

        # 3. New method…: the template; Ctrl-I in the editor opens the Inspector; a compile error
        #    marked at its line; the save, re-read through code.source; the other tab's protocols
        #    and selectors gain it from the event
        choose_menu(first, "selectors", "New method…")
        wait_until(first, "document.querySelector('mt-browser').editing !== null && !document.querySelector('mt-browser .mt-browser-editor').hidden")
        state = editor_state(first)
        result["template"] = {"heading": state["heading"], "source": state["source"], "protocol": state["protocol"],
                              "ok": "(new method)" in state["heading"] and state["source"].startswith("selector")
                                    and state["editing"]["selector"] is None}
        before = first.evaluate("document.querySelector('mt-inspector').ref")
        set_editor(first, "3/4", select_all=True)
        press_key(first, "i", "KeyI", 73)
        opened = wait_until(first, f"document.querySelector('.mt-menu [aria-selected=\"true\"]').dataset.view === 'inspector' && document.querySelector('mt-inspector').ref !== {json.dumps(before)}", 15.0)
        view = inspector_settled(first) if opened else inspect_view(first)
        result["inspect_it"] = {"object": view.get("object"), "selectedView": view.get("selectedView"),
                                "ok": bool(opened) and (view.get("object") or {}).get("className") == "Fraction"}
        show_browser(first)
        first.evaluate("document.querySelector('mt-browser .mt-browser-protocol input').value = %s; 'set'" % json.dumps(EDIT_PROTOCOL))
        set_editor(first, broken_method_source(suffix))
        click_element(first, browser_button("Save"))
        wait_until(first, "!document.querySelector('mt-browser .mt-browser-marker').hidden", 10.0)
        state = editor_state(first)
        expected = compile_error_marker(broken_method_source(suffix), 2, 4, "undeclared variable bar")
        not_installed = method_source_of(first, klass, broken)
        result["compile_error"] = {"marker": state["marker"], "expected": expected, "status": state["status"],
                                   "ok": state["marker"] == expected and state["statusKind"] == "error"
                                         and state["statusTag"] == "compileFailed" and not_installed.get("error") == "notFound"}
        set_editor(first, edit_method_source(suffix))
        hear_gaps(first)
        click_element(first, browser_button("Save"))
        browser_idle(first, f"document.querySelector('mt-browser').selection.selector === {json.dumps(selector)}", 15.0)
        state = editor_state(first)
        source = method_source_of(first, klass, selector)
        heard = heard_gaps(first)
        result["save"] = {"status": state["status"], "gaps": heard["gaps"], "selectors": state["selectors"], "selection": state["selection"],
                          "source": source, "editing": state["editing"], "warnings": state["warnings"],
                          "ok": own_status(state["status"], heard, "Saved") and selector in state["selectors"]
                                and state["selection"]["selector"] == selector and state["selection"]["protocol"] == EDIT_PROTOCOL
                                and source.get("source") == edit_method_source(suffix) and source.get("category") == EDIT_PROTOCOL
                                and isinstance(source.get("epoch"), int) and source.get("generated") is False
                                and state["source"] == edit_method_source(suffix)
                                and state["editing"]["epoch"] == source.get("epoch") and not state["dirty"]}
        screenshot(first, shot_path)
        # 3b. the warnings of a save stay listed with the method that it shows again
        result["save_warnings"] = save_warnings_steps(first, klass, selector, suffix)
        # the method editor alone above its tool bar, and every text area's grip (slice WS-K9)
        panes["editor"] = lone_editor_steps(first)
        panes["grips"] = text_area_grips(first)
        protocols_seen = wait_until(second, has_item("protocols", EDIT_PROTOCOL), 10.0)
        select_in_browser(second, "protocols", EDIT_PROTOCOL)
        seen = wait_until(second, has_selector(selector), 10.0)
        result["other_tab"] = {"protocols": bool(protocols_seen), "refreshed": bool(seen), "selectors": editor_state(second)["selectors"],
                               "ok": bool(protocols_seen) and bool(seen)}

        # 4. a change elsewhere: the second tab saves a new body while the first shows the method
        #    unmodified; the first reloads it and marks it changed elsewhere
        hear_gaps(first)
        changed = save_through_client(second, klass, edit_method_source(suffix, "changed"), EDIT_PROTOCOL)
        marked = wait_until(first, "document.querySelector('mt-browser .mt-browser-heading').dataset.changed === 'elsewhere'", 10.0)
        browser_idle(first)
        state = editor_state(first)
        heard = heard_gaps(first)
        result["changed_elsewhere"] = {"reply": changed, "status": state["status"], "gaps": heard["gaps"], "source": state["source"], "marked": bool(marked),
                                       "ok": bool(marked) and changed.get("selector") == selector and state["source"] == edit_method_source(suffix, "changed")
                                             and own_status(state["status"], heard, f"{klass} >> {selector} changed")
                                             and any(text.endswith(": reloaded.") for text in heard["statuses"])
                                             and state["statusKind"] == "changed"
                                             and state["editing"]["epoch"] == changed.get("epoch")}

        # 4b. the method menu (slice WS-E9.1): Implementors and Senders, the list browsing each method
        result["references"] = references_steps(first, package, klass, selector, suffix, f"{stem}-references{ext or '.png'}")

        # 4c. several writers (slice WS-MV2): the compare view, the bases, a gap, origins, Changes,
        #     Follow, the marks, the activity; the first tab shows the method unmodified afterwards
        result["writers"] = {}
        writers_steps(first, second, package, klass, selector, suffix, shot_path, result["writers"])
        select_in_browser(first, "selectors", selector)
        browser_idle(first, f"document.querySelector('mt-browser').editing?.selector === {json.dumps(selector)}", 10.0)

        # 5. Remove method… (the confirmation accepted): both lists lose it, the pane shows the class
        first.evaluate("window.confirm = () => true; 'confirmations accepted'")
        second.evaluate("window.confirm = () => true; 'confirmations accepted'")
        hear_gaps(first)
        choose_menu(first, "selectors", "Remove method…")
        browser_idle(first, f"!({has_selector(selector)})", 10.0)
        gone = wait_until(second, f"!({has_selector(selector)})", 10.0)
        state = editor_state(first)
        removed = method_source_of(first, klass, selector)
        heard = heard_gaps(first)
        result["remove_method"] = {"status": state["status"], "gaps": heard["gaps"], "selectors": state["selectors"], "other_tab_gone": bool(gone),
                                   "ok": own_status(state["status"], heard, "Removed") and selector not in state["selectors"] and bool(gone)
                                         and not state["editorShown"] and removed.get("error") == "notFound"
                                         and state["selection"]["selector"] is None}

        # 6. the generated method, shown derived (the second tab): read-only, no Save, no Remove method…
        open_browser_on(second, DERIVED_PACKAGE, DERIVED_CLASS)
        click_element(second, "document.querySelector('mt-browser .mt-side-button[data-side=\"class\"]')")
        browser_idle(second, f"{has_item('protocols', DERIVED_PROTOCOL)}", 10.0)
        select_in_browser(second, "protocols", DERIVED_PROTOCOL)
        select_in_browser(second, "selectors", "initializeDeclaredBindings")
        browser_idle(second, "document.querySelector('mt-browser').editing?.selector === 'initializeDeclaredBindings'", 10.0)
        state = editor_state(second)
        menu_enabled = not references_state(second)["buttonDisabled"]
        result["derived"] = {"heading": state["heading"], "note": state["note"], "readOnly": state["readOnly"],
                             "menu_enabled": menu_enabled,
                             "ok": state["readOnly"] and not state["saveShown"] and "derived" in state["heading"]
                                   and (state["note"] or "").startswith("Derived") and not state["removeMethodEnabled"]
                                   and state["source"].startswith("initializeDeclaredBindings") and menu_enabled}

        # 7. an old instance, kept by the Inspector, before the header changes
        status, view = inspect_it(first, f"{klass} fromFields: #(1)")
        old_ref = view.get("ref")
        show_browser(first)
        select_in_browser(first, "classes", klass)
        wait_until(first, f"{SHOWN_HEADER}.includes('#name : #{klass}')", 10.0)
        # the split lasts while the page lives (slice WS-K9)
        panes["split_kept"] = class_panes(first)["split"] == panes["divider"]["split"]
        panes["ok"] = (panes["divider"]["ok"] and panes["editor"]["ok"] and panes["grips"] == TEXT_AREA_GRIPS
                       and panes["split_kept"])
        result["panes"] = panes
        result["classification_rendering"] = synthetic_classification_rendering(first)

        # 8. a field added to the value class's header, and so to its key, which the header leaves to
        #    the default (§1.7.1): Save classifies it — descriptor-changing, never applied (the
        #    protocol's own refusal checked too) — and offers Create new version, which makes version 2
        #    and lists version 1 retired
        state = class_state(first)
        edited = state["header"].replace("#fields : [ #x ]", "#fields : [ #x, #y ]")
        # a refused one before it: the status line says where its reason stands, and there it stands
        set_class_pane(first, state["header"].replace(f"#name : #{klass}", f"#name : #{klass}Renamed"))
        click_element(first, pane_button("classpane", "Save"))
        browser_idle(first, "document.querySelector('mt-browser .mt-browser-classification').dataset.kind === 'refused'", 15.0)
        refused = class_state(first)
        result["reason"] = {"status": refused["status"], "reason": refused["classification"],
                            "ok": refused["status"] == "Not saved (name). The reason is above." and above_the_status(first, ".mt-browser-classification")}
        set_class_pane(first, edited)
        click_element(first, pane_button("classpane", "Save"))
        browser_idle(first, "document.querySelector('mt-browser .mt-browser-classification').dataset.kind === 'descriptorChanging'", 15.0)
        state = class_state(first)
        screenshot(first, classify_shot)
        result["classify_screenshot"] = classify_shot
        refusal = request_through_client(first, "code.defineClass", {"package": package, "definition": edited, "comment": state["comment"]})
        details = refusal.get("details") or {}
        result["classified"] = {"classification": state["classification"], "kind": state["classificationKind"],
                                "offer": state["newVersionShown"], "status": state["status"], "refusal": refusal,
                                "ok": state["classificationKind"] == "descriptorChanging" and state["newVersionShown"]
                                      and "(fields, equalityKey)" in (state["classification"] or "") and state["status"].startswith("Not saved")
                                      and refusal.get("error") == "refused"
                                      and (details.get("classification") or {}).get("kind") == "descriptorChanging"
                                      and (details.get("classification") or {}).get("newVersionPossible") is True}
        hear_gaps(first)
        click_element(first, pane_button("classpane", "Create new version"))
        browser_idle(first, heard_status("Created version"), 20.0)
        state = class_state(first)
        entries = [item for item in state["classes"] if item["name"] == klass]
        bound = next((item for item in entries if item["retired"] == "false"), {})
        retired = next((item for item in entries if item["retired"] == "true"), {})
        screenshot(first, version_shot)
        result["version_screenshot"] = version_shot
        heard = heard_gaps(first)
        result["new_version"] = {"status": state["status"], "gaps": heard["gaps"], "entries": entries, "header": state["header"], "heading": state["heading"],
                                 "ok": own_status(state["status"], heard, f"Created version 2 of {klass}") and len(entries) == 2
                                       and bound.get("value") == klass and bound.get("version") == "2" and bound.get("selected")
                                       and bound.get("detail") == class_detail({"kind": "value", "version": 2, "retired": False})
                                       and retired.get("version") == "1"
                                       and retired.get("value") == class_key(klass, retired.get("classHash"))
                                       and retired.get("detail") == class_detail({"kind": "value", "version": 1, "retired": True})
                                       and "#fields : [ #x, #y ]" in state["header"] and "version 2" in state["heading"]}

        # 9. the retired version, read-only; two descriptor versions in inspect.object
        click_element(first, f"document.querySelector('mt-browser .mt-list[data-list=\"classes\"] .mt-list-item[data-retired=\"true\"]')")
        browser_idle(first, "document.querySelector('mt-browser').selection.classHash !== null && !document.querySelector('mt-browser .mt-browser-text').hidden", 10.0)
        state = class_state(first)
        result["retired_view"] = {"text_head": (state["text"] or "")[:160], "heading": state["heading"],
                                  "ok": not state["paneShown"] and "is retired" in (state["text"] or "")
                                        and "#fields : [ #x ]" in (state["text"] or "") and "retired" in state["heading"]}
        status, view = inspect_it(first, f"{klass} fromFields: #(1 2)")
        new_ref = view.get("ref")
        old = request_through_client(first, "inspect.object", {"ref": old_ref}).get("result") or {}
        new = request_through_client(first, "inspect.object", {"ref": new_ref}).get("result") or {}
        first.evaluate("document.querySelector('mt-inspector').inspect(%d); 'opened'" % int(old_ref or 0))
        old_view = inspector_settled(first, ref=old_ref)
        old_descriptor, new_descriptor = old.get("descriptor") or {}, new.get("descriptor") or {}
        result["descriptors"] = {"old": old, "new": new, "lead": old_view.get("lead"),
                                 "ok": old.get("retired") is True and new.get("retired") is False
                                       and old.get("className") == klass == new.get("className")
                                       and old_descriptor.get("fields") == ["x"] and new_descriptor.get("fields") == ["x", "y"]
                                       and isinstance(old_descriptor.get("domain"), int) and isinstance(new_descriptor.get("domain"), int)
                                       and old_descriptor.get("domain") != new_descriptor.get("domain")
                                       and "retired version" in (old_view.get("lead") or "")}
        show_browser(first)

        # 9b. a new instance variable reaches the objects that exist, and a refusal that says what to write
        result["variable"] = variable_leg(first, package, suffix, f"{stem}-variable{ext or '.png'}", f"{stem}-variable-refused{ext or '.png'}")
        select_in_browser(first, "packages", package)

        # 10. Export as Tonel: the bound class's file, then the package's one file
        select_in_browser(first, "classes", klass)
        choose_menu(first, "classes", "Export as Tonel")
        browser_idle(first, "!document.querySelector('mt-browser .mt-browser-export').hidden", 15.0)
        state = editor_state(first)
        result["export_class"] = {"heading": state["heading"], "files": state["exportFiles"], "text_head": state["exportText"][:80],
                                  "ok": state["exportShown"] and state["heading"].startswith(f"Tonel of {klass}")
                                        and "#fields : [ #x, #y ]" in state["exportText"]
                                        and state["exportText"].startswith('"A point the browser check defines."')}
        screenshot(first, export_shot)
        result["export_screenshot"] = export_shot
        choose_menu(first, "packages", "Export as Tonel")
        browser_idle(first, f"document.querySelector('mt-browser .mt-browser-heading').textContent.startsWith('Tonel of {package}')", 15.0)
        state = editor_state(first)
        result["export_package"] = {"heading": state["heading"], "files": state["exportFiles"], "text_head": state["exportText"][:80],
                                    "ok": state["exportShown"] and state["exportText"].startswith('"A point the browser check defines."')
                                          and state["heading"] == f"Tonel of {package}  ·  1 file"}
        click_element(first, pane_button("export", "Close"))
        wait_until(first, "document.querySelector('mt-browser .mt-browser-export').hidden")

        # 11. Remove… the class (confirmed): unbound, both versions listed retired; then Remove… the
        #     package: gone from both tabs
        hear_gaps(first)
        choose_menu(first, "classes", "Remove class…")
        browser_idle(first, heard_status(f"Removed {klass}"), 15.0)
        state = class_state(first)
        unbound = request_through_client(first, "eval.evaluate", {"source": f"Smalltalk includesKey: #{klass}"}).get("result") or {}
        entries = [item for item in state["classes"] if item["name"] == klass]
        heard = heard_gaps(first)
        result["remove_class"] = {"status": state["status"], "gaps": heard["gaps"], "entries": entries, "bound": unbound.get("printString"),
                                  "ok": own_status(state["status"], heard, f"Removed {klass}") and unbound.get("printString") == "false"
                                        and len(entries) == 2 and all(item["retired"] == "true" for item in entries)}
        select_in_browser(first, "packages", package)
        choose_menu(first, "packages", "Remove package…")
        browser_idle(first, "document.querySelector('mt-browser .mt-browser-status').textContent.startsWith('Removed package')", 15.0)
        state = class_state(first)
        gone = wait_until(second, f"!({has_item('packages', package)})", 10.0)
        result["remove_package"] = {"status": state["status"], "other_tab_gone": bool(gone),
                                    "ok": state["status"].startswith(f"Removed package {package}")
                                          and all(item["value"] != package for item in state["packages"]) and bool(gone)}
        result["ok"] = bool(all(result[key]["ok"] for key in (
            "package", "edit_package", "edit_package_more", "define_class", "panes", "template", "inspect_it", "compile_error", "save", "save_warnings", "other_tab",
            "changed_elsewhere", "references", "writers", "remove_method", "derived", "reason", "classified", "classification_rendering",
            "new_version", "retired_view", "descriptors", "variable", "export_class", "export_package", "remove_class",
            "remove_package")))
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
        try:
            screenshot(first, shot_path)
        except Exception:
            pass
    finally:
        # what the leg made is removed whatever happened (a throw-away server all the same)
        try:
            for op, args in (("code.removeMethod", {"class": klass, "side": "instance", "selector": selector}),
                             ("code.removeMethod", {"class": klass, "side": "instance", "selector": f"browserCaller{suffix}"}),
                             ("code.removeMethod", {"class": klass, "side": "class", "selector": selector}),
                             ("code.removeMethod", {"class": klass, "side": "instance", "selector": f"browserAbsent{suffix}"}),
                             ("code.removeMethod", {"class": klass, "side": "instance", "selector": f"browserFollowed{suffix}"}),
                             ("code.removeMethod", {"class": klass, "side": "instance", "selector": f"browserFollowed{suffix}1"}),
                             ("code.removeMethod", {"class": klass, "side": "instance", "selector": f"browserFollowed{suffix}2"}),
                             ("code.removeMethod", {"class": klass, "side": "instance", "selector": f"browserFollowed{suffix}3"}),
                             ("code.removeClass", {"name": f"BrowserVersioned{suffix}"}),
                             ("code.removeMethod", {"class": klass, "side": "instance", "selector": f"browserAfterGap{suffix}"}),
                             ("code.removeClass", {"name": klass}), ("code.removePackage", {"name": package}),
                             ("code.removePackage", {"name": edit_removed_package_name(suffix, "Keep")}),
                             ("code.removePackage", {"name": edit_removed_package_name(suffix, "Take")}),
                             ("code.removePackage", {"name": edit_removed_package_name(suffix, "Merge")})):
                request_through_client(first, op, args)
        except Exception:
            pass
    result["complete"] = True
    result["note"] = ("D.9's --edit leg: a package and a value class defined from the browser, a method saved, its event in a "
                      "second tab, re-read and removed; the class header classified, the new version created, the old class "
                      "listed retired and inspect.object showing both descriptors")
    first.drain(0.5)
    second.drain(0.5)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(first) + problems_of(second)
    if summary["browser_problems"]:
        result["ok"] = False
    try:
        second.call("Browser.close")
    except Exception:
        pass
    return summary

# --inspect (ADR-021 D.3, D.9; slice WS-E8.3: the inspector) ------------------------------------

INSPECT_VALUE = "3/4"
INSPECT_IDENTITY = "OrderedCollection new add: 3; add: 4; yourself"
INSPECTOR_KIND_LABELS = {"identity": "identity object", "value": "value", "class": "class", "protocol": "protocol object"}

def shared_object_doit(suffix):
    """An object of a shared region another process created (§4.14.5): a future creates a
    SharedRegion and allocates a collection into it, which every holder of a reference may read —
    the connection's task among them."""
    return ("[ | shared | shared := SharedRegion create. "
            f"shared allocateDuring: [ OrderedCollection new add: #shared{suffix}; add: 2; yourself ] ] future value")

def foreign_holder_doit(suffix):
    """A holder (ToolSessionInspectFixture, default printString) of another principal's object: the
    retained alias of the root of a unit a keeper actor took — the fixture as the actor's behaviour,
    whose keep: turn holds the root (ADR-017 B.4; §4.2, §34.1; PrimitiveBarrierTest's construction).
    A process holds no reference to another process's owned storage outside a borrow (§7), so an
    actor's storage stands for another principal's. The keeper lives for the server's lifetime: a
    throw-away server."""
    return ("| keeper envelope root | "
            f"keeper := (Actor spawn: ToolSessionInspectFixture with: (ActorSpec named: 'inspect keeper {suffix}')) reference. "
            f"envelope := ToolSessionInspectFixture argumentFor: [ Array with: #secret{suffix} with: 42 ]. "
            "root := envelope root. "
            "keeper send: #keep: with: envelope. "
            "(keeper request: #yourself) value. "
            "ToolSessionInspectFixture holding: root")

def inspector_kind_label(kind):
    """The page's name for an inspect.object kind (mt-inspector.js's kindLabel)."""
    return INSPECTOR_KIND_LABELS.get(kind, "" if kind is None else str(kind))

def inspector_descriptor_text(descriptor):
    """A value descriptor as the page's one line (mt-inspector.js's describeDescriptor)."""
    if not isinstance(descriptor, dict):
        return ""
    names = lambda key: ", ".join(descriptor[key]) if isinstance(descriptor.get(key), list) and descriptor[key] else "none"
    domain = descriptor.get("domain")
    domain_text = f"nominal domain {domain}" if isinstance(domain, (int, float)) and not isinstance(domain, bool) else f"{domain} domain"
    return (f"version {descriptor.get('version')} · fields {names('fields')} · equality key {names('equalityKey')}"
            f" · {domain_text}")

def evaluator_hash(cdp):
    """The reference hash of this tab's session's evaluator actor (diag.actors' referenceHash of
    the actor session.attached names; slice WS-E9.0), or None."""
    return json.loads(cdp.evaluate("""
      (async () => { const { client } = await import('/web/app.js');
                     const name = client.session ? client.session.evaluator : null;
                     const actors = await client.request('diag.actors', { limit: 1000 });
                     const row = (actors.actors || []).find((a) => a.name === name);
                     return JSON.stringify(row ? row.referenceHash : null); })()
    """, await_promise=True))

def inspector_owner_sentence(owner):
    """diag.owner's record as the page's sentence (mt-inspector.js's ownerSentence)."""
    if not isinstance(owner, dict):
        return ""
    domain = owner.get("domain")
    if domain == "process":
        sentence = "Owned by a process." if owner.get("pid") is None else f"Owned by process {owner['pid']}."
    elif domain == "actor":
        sentence = ("Owned by an actor." if owner.get("actor") is None else
                    f"Owned by the actor whose reference hash is {owner['actor']} (the referenceHash of the Processes view's Actors).")
    else:
        sentence = {
            "shared": "In a shared region of ordinary objects: every execution holding a reference may read and write it.",
            "image": "In region 0, the boot's shared storage: the globals, the class-side bindings and their facilities.",
            "value": "A value: no owner.",
            "runtime": "Runtime-protected metadata: a class, a method or another object the runtime keeps.",
            "readOnly": "A read-only identity object: a literal or a descriptor.",
            "escrow": "A transfer unit in escrow, between its producer and its recipient.",
            "discarded": "A discarded transfer unit.",
            "retired": "Retired: its region went with its owner.",
        }.get(domain, f"Owned by the domain {domain}.")
    return f"{sentence} Reference-free." if owner.get("referenceFree") is True else sentence

def inspect_view(cdp):
    """The Inspector view as the component shows it."""
    return json.loads(cdp.evaluate("""
      (() => { const i = document.querySelector('mt-inspector');
               const text = (selector) => (i.querySelector(selector) || {}).textContent ?? null;
               const pairs = (selector) => Object.fromEntries([...i.querySelectorAll(selector + ' dd')].map((dd) => [dd.dataset.key, dd.textContent]));
               return JSON.stringify({ state: i.state, ref: i.ref, object: i.object, fields: i.fields, owner: i.owner,
                                       refusal: i.refusal, observed: i.observedId, trail: i.trail,
                                       heading: text('.mt-inspector-heading'), lead: text('.mt-inspector-lead'),
                                       kindBadge: text('.mt-inspector-kind'),
                                       summary: pairs('.mt-inspector-summary'),
                                       extraRows: [...i.querySelectorAll('.mt-inspector-summary dt.mt-table-extra')].map((dt) => dt.textContent),
                                       idLine: text('.mt-inspector-id'),
                                       fieldRows: [...i.querySelectorAll('.mt-inspector-fields tbody tr')].map((tr) => ({ name: tr.dataset.name, readable: tr.dataset.readable, ref: tr.dataset.ref, cells: [...tr.children].map((td) => td.textContent), button: !!tr.querySelector('button') })),
                                       fieldsNote: text('.mt-inspector-fields-note'),
                                       elements: i.elements,
                                       elementRows: [...i.querySelectorAll('.mt-inspector-elements tbody tr')].map((tr) => ({ index: tr.dataset.index, readable: tr.dataset.readable, ref: tr.dataset.ref, cells: [...tr.children].map((td) => td.textContent), button: !!tr.querySelector('button') })),
                                       elementsNote: text('.mt-inspector-elements-note'),
                                       pager: { previous: !(i.querySelector('.mt-inspector-previous') || { disabled: true }).disabled,
                                                next: !(i.querySelector('.mt-inspector-next') || { disabled: true }).disabled },
                                       ownerText: text('.mt-inspector-owner-text'),
                                       ownerList: pairs('.mt-inspector-owner-list'),
                                       badges: [...i.querySelectorAll('.mt-inspector-section > .mt-processes-heading .mt-kind')].map((b) => b.dataset.kind),
                                       status: text('.mt-processes-status'),
                                       selectedView: (document.querySelector('.mt-menu [aria-selected="true"]') || {}).dataset?.view ?? null,
                                       buttons: Object.fromEntries([...i.querySelectorAll('.mt-toolbar button')].map((b) => [b.textContent, !b.disabled])) }); })()
    """))

def inspector_settled(cdp, seconds=15.0, ref=None):
    """Waits until the Inspector is shown and settled (neither empty nor loading) — on `ref` when
    given —; answers its view."""
    target = "true" if ref is None else f"document.querySelector('mt-inspector').ref === {int(ref)}"
    wait_until(cdp, "document.querySelector('.mt-menu [aria-selected=\"true\"]').dataset.view === 'inspector' && "
                    f"!['empty', 'loading'].includes(document.querySelector('mt-inspector').state) && {target}", seconds)
    return inspect_view(cdp)

def inspect_it(cdp, source, how="button"):
    """Puts `source` into the workspace and presses Inspect it — a real click on the button, or
    Ctrl-I as key events in the textarea —, then waits for the Inspector view to settle on the new
    handle; answers (the workspace's status, the view)."""
    show_workspace(cdp)
    before = cdp.evaluate("document.querySelector('mt-inspector').ref")
    cdp.evaluate("""
      (() => { const ta = document.querySelector('mt-workspace textarea'); ta.value = %s; ta.focus();
               ta.setSelectionRange(0, ta.value.length); return 'set'; })()
    """ % json.dumps(source))
    if how == "key":
        for kind in ("keyDown", "keyUp"):
            cdp.call("Input.dispatchKeyEvent", type=kind, modifiers=2, key="i", code="KeyI", windowsVirtualKeyCode=73)
    else:
        click_element(cdp, "[...document.querySelectorAll('mt-workspace button')].find((b) => b.textContent === 'Inspect it')")
    wait_until(cdp, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 30.0)
    status = workspace_status(cdp)
    if status["kind"] != "result" or "opened in the Inspector" not in status["result"]:
        return status, inspect_view(cdp)
    wait_until(cdp, f"document.querySelector('mt-inspector').ref !== {json.dumps(before)}", 10.0)
    return status, inspector_settled(cdp)

def inspector_button(label):
    """The Inspector's tool-bar button labelled `label`, as a JavaScript expression."""
    return f"[...document.querySelectorAll('mt-inspector .mt-toolbar button')].find((b) => b.textContent === {json.dumps(label)})"

# The badges of the Inspector's sections in their order: Object, Fields, Elements (since slice
# WS-E9.2) and Owner.
INSPECTOR_BADGES = ["lifecycle", "lifecycle", "lifecycle", "diagnostics"]

# The indexed elements leg (inspect.elements' paging, slice WS-E9.2): an Array of more elements
# than two pages hold, and a brace Array whose first element has state.
INSPECT_ELEMENTS = "(1 to: 150) asArray"
INSPECT_NESTED = "{ OrderedCollection new. 7 }"
ELEMENTS_PAGE = 64

def element_indices(view):
    """The indices of the elements table's rows in a view, as Integers."""
    return [int(row.get("index") or 0) for row in view.get("elementRows", [])]

def assess_elements_pages(first, second, third, back, nested):
    """The elements leg's checks (slice WS-E9.2) over the Inspector's views of INSPECT_ELEMENTS —
    its first page, Next, Next again (the last, short page) and Previous — and of INSPECT_NESTED:
    the pages' indices, the notes, the pager's buttons on and off at the ends, the elements'
    printStrings, and an element with state with its Inspect button and handle. Answers (ok,
    checks)."""
    def page(view, start, stop):
        rows = view.get("elementRows", [])
        return (element_indices(view) == list(range(start, stop + 1))
                and all(row.get("cells", [None] * 3)[2] == str(row.get("index")) for row in rows)
                and (view.get("elements") or {}).get("size") == 150)
    nested_rows = nested.get("elementRows", [])
    checks = {
        "first": (page(first, 1, ELEMENTS_PAGE) and first.get("pager") == {"previous": False, "next": True}
                  and "150 indexed elements; showing 1–64" in (first.get("elementsNote") or "")),
        "next": page(second, 65, 128) and second.get("pager") == {"previous": True, "next": True},
        "last": page(third, 129, 150) and third.get("pager") == {"previous": True, "next": False},
        "previous": page(back, 65, 128),
        "nested": (len(nested_rows) == 2 and nested_rows[0].get("button") is True and nested_rows[0].get("ref", "") != ""
                   and nested_rows[0].get("cells", [None] * 2)[1] == "OrderedCollection"
                   and nested_rows[1].get("button") is False and nested_rows[1].get("cells", [None] * 3)[2] == "7"),
    }
    return all(checks.values()), checks

def field_row(view, name):
    """The fields table's row named `name` in a view, or {}."""
    return next((row for row in view.get("fieldRows", []) if row.get("name") == name), {})

def assess_value_view(view):
    """The value leg's checks over one Inspector view (3/4): shown in the Inspector view, kind value
    with its badge, class Fraction, a value, not retired, its hash equal to its identity hash, its
    descriptor (fields, numeric domain) rendered as describeDescriptor does, its two fields readable
    and without handles, its owner the value domain as ownerSentence says, the sections' badges,
    and no object ID unasked. Answers (ok, checks)."""
    obj = view.get("object") or {}
    descriptor = obj.get("descriptor") or {}
    owner = view.get("owner") or {}
    rows = view.get("fieldRows", [])
    checks = {
        "shown": view.get("state") == "shown" and view.get("selectedView") == "inspector",
        "kind": obj.get("kind") == "value" and view.get("kindBadge") == inspector_kind_label("value"),
        "class": obj.get("className") == "Fraction" and obj.get("isValue") is True and obj.get("retired") is False,
        "hash": isinstance(obj.get("hash"), int) and obj.get("hash") == obj.get("identityHash"),
        "descriptor": (descriptor.get("fields") == ["numerator", "denominator"] and descriptor.get("domain") == "numeric"
                       and (view.get("summary") or {}).get("descriptor") == inspector_descriptor_text(descriptor)),
        "fields": ([row.get("cells", [None] * 3)[2] for row in rows] == ["3", "4"]
                   and [row.get("name") for row in rows] == ["numerator", "denominator"]
                   and all(row.get("readable") == "true" and not row.get("button") for row in rows)),
        "owner": owner.get("domain") == "value" and view.get("ownerText") == inspector_owner_sentence(owner),
        "badges": view.get("badges") == INSPECTOR_BADGES,
        "no_id_unasked": "not observed" in (view.get("idLine") or ""),
    }
    return all(checks.values()), checks

def assess_identity_view(view, evaluator_hash=None):
    """The identity leg's checks over one Inspector view (an OrderedCollection of 3 and 4): kind
    identity, not a value, no descriptor, both hashes, its three fields in slot order with the
    internal Array's handle and an Inspect button on it only, owned by an actor — the session's
    evaluator, whose turns run the evaluations (slice WS-E9.0), the actor whose reference hash is
    evaluator_hash when it is given —, no object ID unasked. Answers (ok, checks)."""
    obj = view.get("object") or {}
    owner = view.get("owner") or {}
    array = field_row(view, "array")
    checks = {
        "shown": view.get("state") == "shown",
        "kind": obj.get("kind") == "identity" and view.get("kindBadge") == inspector_kind_label("identity"),
        "class": (obj.get("className") == "OrderedCollection" and obj.get("isValue") is False
                  and "descriptor" not in obj and obj.get("printString") == "an OrderedCollection(3 4)"),
        "hash": isinstance(obj.get("hash"), int) and isinstance(obj.get("identityHash"), int),
        "fields": ([row.get("name") for row in view.get("fieldRows", [])] == ["array", "firstIndex", "lastIndex"]
                   and array.get("button") is True and array.get("ref", "") != ""
                   and not field_row(view, "firstIndex").get("button")),
        "owner": owner.get("domain") == "actor" and isinstance(owner.get("actor"), int)
                 and (evaluator_hash is None or owner.get("actor") == evaluator_hash)
                 and view.get("ownerText") == inspector_owner_sentence(owner),
        "no_id_unasked": "not observed" in (view.get("idLine") or ""),
    }
    return all(checks.values()), checks

def assess_not_readable_view(view):
    """The foreign leg's checks over the Inspector view of another principal's object: notReadable
    with the reason OwnershipError and the class Array, the lead saying not readable from this
    session, nothing of its state shown (no summary, no fields, Observe ID off), and the owner —
    a diagnostic, which reads no contents — an actor. Answers (ok, checks)."""
    refusal = view.get("refusal") or {}
    owner = view.get("owner") or {}
    checks = {
        "state": view.get("state") == "notReadable",
        "refusal": refusal.get("tag") == "notReadable" and refusal.get("reason") == "OwnershipError"
                   and refusal.get("className") == "Array",
        "lead": "not readable from this session" in (view.get("lead") or ""),
        "nothing_shown": not view.get("summary") and not view.get("fieldRows")
                         and (view.get("buttons") or {}).get("Observe ID") is False,
        "owner": owner.get("domain") == "actor" and isinstance(owner.get("actor"), int)
                 and view.get("ownerText") == inspector_owner_sentence(owner),
    }
    return all(checks.values()), checks

SYNTHETIC_INSPECT = {
    "inspect.object": {"ref": 9301, "className": "SyntheticPoint", "printString": "a SyntheticPoint(1 2)",
                       "kind": "value", "identityHash": 77, "hash": 77, "isValue": True, "retired": True,
                       "descriptor": {"version": 2, "fields": ["x", "y", "z"], "equalityKey": ["x"], "domain": 41},
                       "field10": "later"},
    "inspect.fields": [{"name": "x", "className": "SmallInteger", "printString": "1", "readable": True},
                       {"name": "y", "className": "Array", "printString": None, "readable": False, "ref": 9302},
                       {"name": "z", "className": "OrderedCollection", "printString": "an OrderedCollection()",
                        "readable": True, "ref": 9303}],
    "diag.owner": {"domain": "actor", "pid": None, "actor": 3752583578, "referenceFree": False, "field5": 7},
    "inspect.id": {"id": 4242},
}

SYNTHETIC_NOT_READABLE = {"tag": "notReadable", "reason": "AccessSuspended", "className": "Array",
                          "text": "not readable from this session: AccessSuspended: a live grant suspends this access"}

def synthetic_inspect_rendering(cdp):
    """Renders SYNTHETIC_INSPECT through the Inspector's own inspect(), the page's client stubbed
    for the inspector's operations alone — a retired value with a nominal domain, a field the page
    does not know by name in the object and in the owner, a field not readable, Observe ID —, then
    the field not readable from this session (SYNTHETIC_NOT_READABLE), and restores the client."""
    script = """
      (async () => {
        const { client, MtError } = await import('/web/app.js');
        const inspector = document.querySelector('mt-inspector');
        const synthetic = %s;
        const refusal = %s;
        const real = Object.getPrototypeOf(client).request;
        client.request = (op, args) => {
          if (args && args.ref === 9302 && op !== 'diag.owner') {
            return Promise.reject(new MtError(refusal.tag, refusal.text, [], refusal));
          }
          return op in synthetic ? Promise.resolve(synthetic[op]) : real.call(client, op, args);
        };
        const view = () => {
          const pairs = (selector) => Object.fromEntries([...inspector.querySelectorAll(selector + ' dd')].map((dd) => [dd.dataset.key, dd.textContent]));
          return { state: inspector.state, heading: inspector.querySelector('.mt-inspector-heading').textContent,
                   lead: inspector.querySelector('.mt-inspector-lead').textContent,
                   kindBadge: (inspector.querySelector('.mt-inspector-kind') || {}).textContent ?? null,
                   summary: pairs('.mt-inspector-summary'), ownerText: inspector.querySelector('.mt-inspector-owner-text').textContent,
                   ownerList: pairs('.mt-inspector-owner-list'),
                   extraRows: [...inspector.querySelectorAll('.mt-inspector-summary dt.mt-table-extra')].map((dt) => dt.textContent),
                   idLine: inspector.querySelector('.mt-inspector-id').textContent,
                   fieldRows: [...inspector.querySelectorAll('.mt-inspector-fields tbody tr')].map((tr) => ({ name: tr.dataset.name, readable: tr.dataset.readable, ref: tr.dataset.ref, cells: [...tr.children].map((td) => td.textContent), button: !!tr.querySelector('button') })),
                   refusal: inspector.refusal };
        };
        try {
          await inspector.inspect(9301);
          const shown = view();
          await inspector.observeId();
          const observed = view();
          await inspector.inspect(9302);
          const notReadable = view();
          await inspector.back();
          const back = view();
          return JSON.stringify({ shown, observed, notReadable, back });
        } finally {
          delete client.request;
        }
      })()
    """ % (json.dumps(SYNTHETIC_INSPECT), json.dumps(SYNTHETIC_NOT_READABLE))
    rendered = json.loads(cdp.evaluate(script, await_promise=True))
    shown, observed, not_readable, back = rendered["shown"], rendered["observed"], rendered["notReadable"], rendered["back"]
    rows = {row["name"]: row for row in shown["fieldRows"]}
    obj = SYNTHETIC_INSPECT["inspect.object"]
    owner = SYNTHETIC_INSPECT["diag.owner"]
    rendered["checks"] = checks = {
        "summary": (shown["state"] == "shown" and shown["kindBadge"] == inspector_kind_label("value")
                    and shown["summary"].get("descriptor") == inspector_descriptor_text(obj["descriptor"])
                    and shown["summary"].get("printString") == obj["printString"]
                    and "yes" in shown["summary"].get("retired", "") and "retired version" in shown["lead"]),
        "unknown_fields": shown["extraRows"] == ["field10"] and shown["summary"].get("field10") == "later"
                          and shown["ownerList"].get("field5") == "7",
        "fields": (rows.get("x", {}).get("cells", [None] * 3)[2] == "1" and not rows.get("x", {}).get("button")
                   and rows.get("y", {}).get("readable") == "false"
                   and rows.get("y", {}).get("cells", [None] * 3)[2] == "not readable from this session"
                   and rows.get("y", {}).get("button") is True and rows.get("z", {}).get("ref") == "9303"),
        "owner": shown["ownerText"] == inspector_owner_sentence(owner),
        "id": "not observed" in shown["idLine"] and observed["idLine"] == "Object ID: 4242",
        "not_readable": (not_readable["state"] == "notReadable" and "not readable from this session (AccessSuspended)" in not_readable["lead"]
                         and not not_readable["summary"] and not not_readable["fieldRows"]
                         and (not_readable["refusal"] or {}).get("className") == "Array"),
        "back": back["state"] == "shown" and back["heading"].startswith("SyntheticPoint (handle 9301)"),
    }
    rendered["ok"] = all(checks.values())
    return rendered

def inspect(page_url, shot_path):
    """--inspect (ADR-021 D.3, D.9; slice WS-E8.3): the Inspector in one tab — see the module
    documentation. A throw-away server (the foreign leg's keeper actor lives on)."""
    summary = {"inspect": {}}
    result = summary["inspect"]
    cdp = open_tab(page_url)
    result["state"] = wait_connected(cdp)
    suffix = str(int(time.time()))
    stem, ext = os.path.splitext(shot_path)
    foreign_shot = f"{stem}-foreign{ext or '.png'}"
    try:
        result["menu"] = json.loads(cdp.evaluate("JSON.stringify([...document.querySelectorAll('.mt-menu [role=\"tab\"]')].map((b) => b.dataset.view))"))
        empty = json.loads(cdp.evaluate("JSON.stringify({ state: document.querySelector('mt-inspector').state, ref: document.querySelector('mt-inspector').ref })"))

        # 1. a value, through a real click on Inspect it; Observe ID refused for a value
        status, view = inspect_it(cdp, INSPECT_VALUE, "button")
        ok, checks = assess_value_view(view)
        value = {"workspace": status, "object": view["object"], "summary": view["summary"], "fields": view["fieldRows"],
                 "owner": view["owner"], "ownerText": view["ownerText"], "checks": checks}
        click_element(cdp, inspector_button("Observe ID"))
        wait_until(cdp, "document.querySelector('mt-inspector').observedId !== null", 10.0)
        observed = inspect_view(cdp)
        value["observed"] = observed["observed"]
        value["idLine"] = observed["idLine"]
        checks["id_refused"] = ((observed["observed"] or {}).get("tag") == "refused"
                                and "Object ID: none" in (observed["idLine"] or "") and "value" in (observed["idLine"] or ""))
        value["ok"] = ok and checks["id_refused"]
        result["value"] = value

        # 2. an identity object, through Ctrl-I; its fields navigated; Observe ID on request
        status, view = inspect_it(cdp, INSPECT_IDENTITY, "key")
        ok, checks = assess_identity_view(view, evaluator_hash(cdp))
        identity = {"workspace": status, "object": view["object"], "fields": view["fieldRows"], "owner": view["owner"],
                    "checks": checks}
        collection_ref = view["ref"]
        array_ref = int(field_row(view, "array").get("ref") or 0)
        click_element(cdp, "document.querySelector('mt-inspector .mt-inspector-fields tr[data-name=\"array\"] button')")
        navigated = inspector_settled(cdp, ref=array_ref)
        checks["navigated"] = ((navigated["object"] or {}).get("className") == "Array" and navigated["trail"][-2:] == [collection_ref, array_ref]
                               and "3" in ((navigated["object"] or {}).get("printString") or "") and (navigated["buttons"] or {}).get("Back") is True)
        click_element(cdp, inspector_button("Back"))
        returned = inspector_settled(cdp, ref=collection_ref)
        checks["back"] = (returned["object"] or {}).get("className") == "OrderedCollection"
        click_element(cdp, inspector_button("Observe ID"))
        wait_until(cdp, "document.querySelector('mt-inspector').observedId !== null", 10.0)
        observed = inspect_view(cdp)
        again = json.loads(cdp.evaluate("""
          (async () => { const { client } = await import('/web/app.js');
                         return JSON.stringify(await client.request('inspect.id', { ref: %d })); })()
        """ % collection_ref, await_promise=True))
        observed_id = (observed["observed"] or {}).get("id")
        identity["observed"] = observed_id
        checks["id_on_request"] = (isinstance(observed_id, int) and observed["idLine"] == f"Object ID: {observed_id}"
                                   and again.get("id") == observed_id)
        identity["ok"] = all(checks.values())
        result["identity"] = identity

        # 3. a shared region's object: readable
        status, view = inspect_it(cdp, shared_object_doit(suffix))
        owner = view["owner"] or {}
        shared = {"workspace": status, "object": view["object"], "fields": view["fieldRows"], "owner": owner,
                  "ownerText": view["ownerText"]}
        shared["ok"] = bool(view["state"] == "shown" and (view["object"] or {}).get("className") == "OrderedCollection"
                            and f"#shared{suffix}" in ((view["object"] or {}).get("printString") or "")
                            and all(row.get("readable") == "true" for row in view["fieldRows"])
                            and owner.get("domain") == "shared" and owner.get("pid") is None
                            and view["ownerText"] == inspector_owner_sentence(owner))
        result["shared"] = shared

        # 4. another principal's object: the holder readable, its field not, opened: not readable
        status, view = inspect_it(cdp, foreign_holder_doit(suffix))
        holder_ref = view["ref"]
        held = field_row(view, "held")
        foreign = {"workspace": status, "holder": view["object"], "fields": view["fieldRows"]}
        holder_ok = bool(view["state"] == "shown" and (view["object"] or {}).get("className") == "ToolSessionInspectFixture"
                         and held.get("readable") == "false" and held.get("cells", [None] * 3)[2] == "not readable from this session"
                         and held.get("button") is True and field_row(view, "count").get("cells", [None] * 3)[2] == "1")
        held_ref = int(held.get("ref") or 0)
        click_element(cdp, "document.querySelector('mt-inspector .mt-inspector-fields tr[data-name=\"held\"] button')")
        refused = inspector_settled(cdp, ref=held_ref)
        ok, checks = assess_not_readable_view(refused)
        checks["holder"] = holder_ok
        protocol = json.loads(cdp.evaluate("""
          (async () => { const { client } = await import('/web/app.js');
                         const tags = {};
                         for (const op of ['inspect.object', 'inspect.fields', 'inspect.id']) {
                           try { await client.request(op, { ref: %d }); tags[op] = 'answered'; }
                           catch (error) { tags[op] = error.tag + ' ' + (error.details.reason || ''); } }
                         return JSON.stringify(tags); })()
        """ % held_ref, await_promise=True))
        checks["protocol"] = all(tag == "notReadable OwnershipError" for tag in protocol.values())
        checks["no_contents"] = f"secret{suffix}" not in json.dumps(refused)
        foreign.update({"refusal": refused["refusal"], "lead": refused["lead"], "owner": refused["owner"],
                        "ownerText": refused["ownerText"], "protocol": protocol, "checks": checks})
        foreign["ok"] = all(checks.values())
        result["foreign"] = foreign
        cdp.evaluate("document.querySelector('mt-inspector').scrollIntoView({block: 'start'})")
        screenshot(cdp, foreign_shot)
        result["foreign_screenshot"] = foreign_shot

        # 5. Release: back to the holder, released, its handle notFound afterwards
        click_element(cdp, inspector_button("Back"))
        inspector_settled(cdp, ref=holder_ref)
        click_element(cdp, inspector_button("Release"))
        wait_until(cdp, "document.querySelector('mt-inspector').state === 'released'", 10.0)
        released = inspect_view(cdp)
        after = json.loads(cdp.evaluate("""
          (async () => { const { client } = await import('/web/app.js');
                         try { await client.request('inspect.object', { ref: %d }); return JSON.stringify({ tag: 'answered' }); }
                         catch (error) { return JSON.stringify({ tag: error.tag }); } })()
        """ % holder_ref, await_promise=True))
        result["release"] = {"state": released["state"], "lead": released["lead"], "after": after,
                             "ok": released["state"] == "released" and after.get("tag") == "notFound"
                                   and (released["buttons"] or {}).get("Release") is False}

        # 6. the indexed elements a page at a time (inspect.elements, slice WS-E9.2): Next, Next,
        #    Previous through real clicks; an element with state opens through its Inspect
        status, first = inspect_it(cdp, INSPECT_ELEMENTS)
        pages = [first]
        for button in (".mt-inspector-next", ".mt-inspector-next", ".mt-inspector-previous"):
            before = (pages[-1].get("elements") or {}).get("from")
            click_element(cdp, f"document.querySelector('mt-inspector {button}')")
            wait_until(cdp, f"(document.querySelector('mt-inspector').elements || {{}}).from !== {json.dumps(before)}", 10.0)
            pages.append(inspect_view(cdp))
        status, nested = inspect_it(cdp, INSPECT_NESTED)
        ok, checks = assess_elements_pages(pages[0], pages[1], pages[2], pages[3], nested)
        element_ref = int((nested.get("elementRows") or [{}])[0].get("ref") or 0)
        click_element(cdp, "document.querySelector('mt-inspector .mt-inspector-elements tr[data-index=\"1\"] button')")
        opened = inspector_settled(cdp, ref=element_ref)
        checks["element_opened"] = (opened["object"] or {}).get("className") == "OrderedCollection"
        result["elements"] = {"workspace": status, "notes": [view.get("elementsNote") for view in pages],
                              "indices": [element_indices(view)[:1] + element_indices(view)[-1:] for view in pages],
                              "nested": nested.get("elementRows"), "checks": checks, "ok": ok and checks["element_opened"]}

        # 7. rendering: synthetic answers through the component, then the collection again
        result["rendering"] = synthetic_inspect_rendering(cdp)
        cdp.evaluate("document.querySelector('mt-inspector').inspect(%d); 'reopened'" % collection_ref)
        inspector_settled(cdp, ref=collection_ref)

        result["empty_before"] = empty
        result["ok"] = bool(result["state"] == "connected" and "inspector" in result["menu"]
                            and empty == {"state": "empty", "ref": None}
                            and result["value"]["ok"] and result["identity"]["ok"] and result["shared"]["ok"]
                            and result["foreign"]["ok"] and result["release"]["ok"] and result["elements"]["ok"]
                            and result["rendering"]["ok"])
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
    cdp.drain(0.5)
    try:
        cdp.evaluate("document.querySelector('.mt-menu [data-view=\"inspector\"]').click()")
        screenshot(cdp, shot_path)
    except Exception:
        pass
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(cdp)
    if summary["browser_problems"]:
        result["ok"] = False
    try:
        cdp.call("Browser.close")
    except Exception:
        pass
    return summary

# Durable sessions (the owner's decision D42, slice WS-E9.0) -----------------------------------

# How long the evaluations of the session legs hold, on the monotonic clock: long enough for a reload,
# a look at the other tools and a takeover, short enough for the legs.
RELOAD_HOLD_MS = 6000
BUSY_HOLD_MS = 8000
# An evaluation that is cancelled before it answers by itself.
CANCELLED_HOLD_MS = 120000
# What a page whose session attached shows in its status element (app.js).
ATTACHED_STATUS = "document.getElementById('status').textContent.startsWith('Connected, session')"

def hold_doit(millis, answer):
    """An evaluation that holds `millis` on the monotonic clock, yielding, then answers the String
    `answer` (a hold that ends on time under any clock; see hold)."""
    return (f"| until | {hold('until', millis)}. '{answer}'")

def session_state(cdp):
    """This tab's client as the session legs read it: its state, its session as session.attached
    described it (number, resumed, evaluating, evaluator — never the id, which the client keeps
    out of its session), whether an evaluation runs, and whether the tab keeps an id (true or
    false; the id itself is never read)."""
    return json.loads(cdp.evaluate("""
      (async () => { const { client } = await import('/web/app.js');
                     return JSON.stringify({ state: client.state, session: client.session, evaluating: client.evaluating,
                                             keepsId: !!sessionStorage.getItem('manytalk.session'),
                                             status: document.getElementById('status').textContent,
                                             notice: !document.getElementById('session-notice').hidden }); })()
    """, await_promise=True))

def attach_wait(cdp, seconds=15.0):
    """Waits until the page is connected and its session attached; answers its session state."""
    wait_connected(cdp, seconds)
    wait_until(cdp, ATTACHED_STATUS, seconds)
    return session_state(cdp)

def set_workspace_text(cdp, text, start, end):
    """Puts text into the workspace's editor as typing does — the input event, which keeps it in
    the tab's sessionStorage — and selects start..end."""
    cdp.evaluate("""
      (() => { const ta = document.querySelector('mt-workspace textarea');
               ta.focus(); ta.value = %s; ta.dispatchEvent(new Event('input', { bubbles: true }));
               ta.setSelectionRange(%d, %d); return 'typed'; })()
    """ % (json.dumps(text), start, end))

def start_selected_doit(cdp):
    """Starts Do it on the workspace's selection without waiting for its answer; waits until the
    workspace is busy."""
    cdp.evaluate("document.querySelector('mt-workspace').doIt(); 'started'")
    wait_until(cdp, "document.querySelector('mt-workspace').dataset.busy === 'true'", 5.0)

def workspace_busy(cdp):
    """The workspace's busy state as the owner sees it: its marks (data-busy, aria-busy), the editor
    read-only, the buttons disabled, and the element the pointer hits at the editor's centre with
    its cursor (the workspace itself, every element inside it taking no pointer, and the busy
    cursor), the status line."""
    return json.loads(cdp.evaluate("""
      (() => { const ws = document.querySelector('mt-workspace'); const ta = ws.querySelector('textarea');
               const r = ta.getBoundingClientRect();
               const hit = r.width > 0 ? document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2) : null;
               const st = ws.querySelector('.mt-workspace-status');
               return JSON.stringify({ busy: ws.dataset.busy, ariaBusy: ws.getAttribute('aria-busy'), readOnly: ta.readOnly,
                                       buttonsDisabled: [...ws.querySelectorAll('button')].map((b) => b.matches(':disabled')),
                                       hit: hit ? hit.tagName.toLowerCase() : null, cursor: hit ? getComputedStyle(hit).cursor : null,
                                       text: ta.value, status: st.textContent, kind: st.dataset.kind }); })()
    """))

def assess_busy(state):
    """Whether a workspace_busy reading shows the busy workspace (D42 point 6)."""
    return bool(state["busy"] == "true" and state["ariaBusy"] == "true" and state["readOnly"] is True
                and state["buttonsDisabled"] and all(state["buttonsDisabled"])
                and state["hit"] == "mt-workspace" and state["cursor"] == "wait" and state["kind"] == "busy")

def assess_idle(state):
    """Whether a workspace_busy reading shows the workspace reacting again."""
    return bool(state["busy"] == "false" and state["readOnly"] is False
                and state["buttonsDisabled"] and not any(state["buttonsDisabled"]))

def accept_confirmations(cdp):
    """Accepts every confirmation the page asks for, keeping the last question for the summary."""
    cdp.evaluate("window.confirm = (text) => { window.mtLastConfirm = String(text); return true; }; 'confirmations accepted'")

def evaluation_rows(view):
    """The rows of a Processes view that carry an evaluation (server.evaluations): [{ pid, name,
    evaluation, control }]."""
    return [row for row in view["processes"] if row.get("evaluation")]

def click_cancel(cdp, pid):
    """Clicks the Cancel… button of the process row pid in the Processes view (a real click)."""
    click_element(cdp, f"document.querySelector('mt-processes .mt-table-rows tr[data-pid=\"{pid}\"] .mt-table-control button')")

def open_browser_method(cdp):
    """The Browser view through a real click on its menu item, then Kernel-Numbers, Integer,
    arithmetic and + selected through clicks on the list items; answers the pane."""
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"browser\"]')")
    wait_until(cdp, "!document.getElementById('view-browser').hidden")
    select_in_browser(cdp, "packages", "Kernel-Numbers")
    select_in_browser(cdp, "classes", "Integer")
    select_in_browser(cdp, "protocols", "arithmetic")
    select_in_browser(cdp, "selectors", "+")
    wait_until(cdp, "document.querySelector('mt-browser .mt-browser-text').dataset.kind === 'method'", 10.0)
    return browser_pane(cdp)

def browser_selection(cdp):
    """The browser's selection and whether its editor shows Integer >> +."""
    return json.loads(cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser'); const editor = b.querySelector('.mt-browser-editor');
               return JSON.stringify({ selection: b.selection,
                                       source: editor && !editor.hidden ? editor.value.slice(0, 40) : null }); })()
    """))

def inspect_in_workspace(cdp, source):
    """Inspect it on source through the workspace component; waits until the Inspector shows it;
    answers the handle."""
    show_workspace(cdp)
    cdp.evaluate("""
      (async () => { const ws = document.querySelector('mt-workspace'); const ta = ws.querySelector('textarea');
                     ta.value = %s; ta.setSelectionRange(0, ta.value.length); await ws.inspectIt(); return 'inspected'; })()
    """ % json.dumps(source), await_promise=True)
    wait_until(cdp, "document.querySelector('mt-inspector').state === 'shown'", 10.0)
    return cdp.evaluate("document.querySelector('mt-inspector').ref")

def reload_leg(page_url, shot_path):
    """--reload (D42 points 1, 2 and 5): a reload reattaches to its session while an evaluation
    runs, the evaluation's answer is shown afterwards, and the workspace's text, the browser's
    selection and the inspector's object come back."""
    summary = {"reload": {}}
    result = summary["reload"]
    cdp = open_tab(page_url)
    try:
        before = attach_wait(cdp)
        result["before"] = before
        pane = open_browser_method(cdp)
        result["browser_before"] = {"heading": pane["heading"], "source": pane["text"][:40]}
        handle = inspect_in_workspace(cdp, "OrderedCollection new add: 3; add: 4; yourself")
        result["inspected"] = handle
        show_workspace(cdp)
        first_line = "3 + 4\n"
        text = first_line + hold_doit(RELOAD_HOLD_MS, "answered after the reload")
        set_workspace_text(cdp, text, len(first_line), len(text))
        start_selected_doit(cdp)
        started = time.time()
        result["busy_before"] = workspace_busy(cdp)
        cdp.call("Page.reload")
        after = attach_wait(cdp)
        result["reattached_after_s"] = round(time.time() - started, 3)
        result["after"] = after
        show_workspace(cdp)
        result["busy_after"] = workspace_busy(cdp)
        wait_until(cdp, "(() => { const b = document.querySelector('mt-browser'); const e = b && b.querySelector('.mt-browser-editor');"
                        " return b && b.selection.selector === '+' && e && !e.hidden && e.value.startsWith('+ aNumber'); })()", 15.0)
        result["browser_after"] = browser_selection(cdp)
        answered = wait_until(cdp, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind === 'result'", 30.0)
        result["answered_after_s"] = round(time.time() - started, 3) if answered else None
        result["answer"] = workspace_busy(cdp)
        wait_until(cdp, "document.querySelector('mt-inspector').state === 'shown'", 10.0)
        result["inspector_after"] = json.loads(cdp.evaluate(
            "JSON.stringify({ state: document.querySelector('mt-inspector').state, ref: document.querySelector('mt-inspector').ref,"
            " className: (document.querySelector('mt-inspector').object || {}).className ?? null })"))
        screenshot(cdp, shot_path)
        session_before, session_after = before["session"] or {}, after["session"] or {}
        selection = result["browser_after"]["selection"]
        checks = {
            "new_session_first": session_before.get("resumed") is False and before["keepsId"],
            "reattached": (session_after.get("resumed") is True and session_after.get("number") == session_before.get("number")
                           and session_after.get("evaluator") == session_before.get("evaluator")),
            "evaluation_across_the_reload": session_after.get("evaluating") is True and assess_busy(result["busy_after"]),
            "text_restored": result["busy_after"]["text"] == text,
            "browser_restored": (selection.get("package") == "Kernel-Numbers" and selection.get("klass") == "Integer"
                                 and selection.get("protocol") == "arithmetic" and selection.get("selector") == "+"
                                 and (result["browser_after"]["source"] or "").startswith("+ aNumber")),
            "answer_shown": (result["answer"]["kind"] == "result" and "'answered after the reload'" in result["answer"]["status"]
                             and assess_idle(result["answer"])),
            "inspector_restored": (result["inspector_after"]["state"] == "shown" and result["inspector_after"]["ref"] == handle
                                   and result["inspector_after"]["className"] == "OrderedCollection"),
        }
        result["checks"] = checks
        result["ok"] = all(checks.values())
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
    cdp.drain(0.5)
    try:
        screenshot(cdp, shot_path)
    except Exception:
        pass
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(cdp)
    try:
        cdp.call("Browser.close")
    except Exception:
        pass
    return summary

def busy_leg(page_url, shot_path):
    """--busy (D42 points 4 and 6): while an evaluation runs, the workspace does not react and shows
    the busy cursor, the inspector likewise, and the browser and the processes view answer."""
    summary = {"busy": {}}
    result = summary["busy"]
    cdp = open_tab(page_url)
    try:
        result["state"] = attach_wait(cdp)
        show_workspace(cdp)
        text = hold_doit(BUSY_HOLD_MS, "busy done")
        set_workspace_text(cdp, text, 0, len(text))
        start_selected_doit(cdp)
        started = time.time()
        result["busy"] = workspace_busy(cdp)
        # a real click on Do it and typing do nothing
        click_element(cdp, "[...document.querySelectorAll('mt-workspace button')].find((b) => b.textContent === 'Do it')")
        cdp.evaluate("document.querySelector('mt-workspace textarea').focus(); 'focused'")
        cdp.call("Input.insertText", text="typed while busy")
        time.sleep(0.3)
        result["after_click_and_typing"] = workspace_busy(cdp)
        result["evaluating"] = session_state(cdp)["evaluating"]
        # the browser answers
        t0 = time.time()
        click_element(cdp, "document.querySelector('.mt-menu [data-view=\"browser\"]')")
        wait_until(cdp, "!document.getElementById('view-browser').hidden")
        select_in_browser(cdp, "packages", "Kernel-Numbers")
        select_in_browser(cdp, "classes", "Integer")
        shown = wait_until(cdp, f"{SHOWN_HEADER}.includes('#name : #Integer')", 10.0)
        result["browser_answered_s"] = round(time.time() - t0, 3) if shown else None
        # the processes view answers and lists this tab's evaluation with its Cancel…
        t0 = time.time()
        refresh_processes(cdp)
        view = processes_view(cdp)
        result["processes_answered_s"] = round(time.time() - t0, 3)
        result["evaluation_rows"] = evaluation_rows(view)
        result["self_name"] = view["selfName"]
        screenshot(cdp, shot_path)
        # the inspector does not react either
        click_element(cdp, "document.querySelector('.mt-menu [data-view=\"inspector\"]')")
        wait_until(cdp, "!document.getElementById('view-inspector').hidden")
        result["inspector"] = json.loads(cdp.evaluate("""
          (() => { const i = document.querySelector('mt-inspector'); const b = i.querySelector('.mt-toolbar');
                   const r = b.getBoundingClientRect(); const hit = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
                   return JSON.stringify({ busy: i.dataset.busy, hit: hit ? hit.tagName.toLowerCase() : null,
                                           cursor: hit ? getComputedStyle(hit).cursor : null,
                                           buttonsDisabled: [...i.querySelectorAll('.mt-toolbar button')].map((x) => x.disabled) }); })()
        """))
        result["still_busy_while_looking"] = session_state(cdp)["evaluating"]
        show_workspace(cdp)
        answered = wait_until(cdp, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind === 'result'", 30.0)
        result["answered_after_s"] = round(time.time() - started, 3) if answered else None
        result["answer"] = workspace_busy(cdp)
        inspector = result["inspector"]
        checks = {
            "busy_workspace": assess_busy(result["busy"]),
            "click_and_typing_ignored": (assess_busy(result["after_click_and_typing"])
                                         and result["after_click_and_typing"]["text"] == text and result["evaluating"] is True),
            "browser_answered": result["browser_answered_s"] is not None,
            "processes_answered": any(row.get("control") == "ownEvaluation" for row in result["evaluation_rows"]),
            "inspector_busy": (inspector["busy"] == "true" and inspector["hit"] == "mt-inspector" and inspector["cursor"] == "wait"
                               and all(inspector["buttonsDisabled"])),
            "looked_while_evaluating": result["still_busy_while_looking"] is True,
            "answered_then_idle": (result["answer"]["kind"] == "result" and "'busy done'" in result["answer"]["status"]
                                   and assess_idle(result["answer"])),
        }
        result["checks"] = checks
        result["ok"] = all(checks.values())
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
    cdp.drain(0.5)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(cdp)
    try:
        cdp.call("Browser.close")
    except Exception:
        pass
    return summary

def cancelled_in(cdp, seconds=15.0):
    """Waits until the workspace says its evaluation was cancelled; answers its reading."""
    wait_until(cdp, "(() => { const st = document.querySelector('mt-workspace .mt-workspace-status');"
                    " return st.dataset.kind === 'error' && st.textContent.includes('cancelled'); })()", seconds)
    return workspace_busy(cdp)

def cancel_evaluation_leg(page_url, shot_path):
    """--cancel-evaluation (D42 point 7): an evaluation is cancelled from the Processes view — this
    tab's own, then another tab's —; the evaluation alone ends, the session, its other tools and the
    inspector's other objects going on."""
    summary = {"cancel_evaluation": {}}
    result = summary["cancel_evaluation"]
    stem, ext = os.path.splitext(shot_path)
    other_shot = f"{stem}-other{ext or '.png'}"
    first = open_tab(page_url)
    second = open_tab(page_url)
    try:
        result["first"] = attach_wait(first)
        result["second"] = attach_wait(second)
        for tab in (first, second):
            accept_confirmations(tab)
        number = (result["first"]["session"] or {}).get("number")
        handle = inspect_in_workspace(first, "OrderedCollection new add: 5; yourself")
        result["inspected"] = handle
        # 1. this tab's own evaluation, cancelled from its own Processes view
        show_workspace(first)
        text = hold_doit(CANCELLED_HOLD_MS, "never answered")
        set_workspace_text(first, text, 0, len(text))
        start_selected_doit(first)
        refresh_processes(first)
        view, seen = poll_processes(first, lambda v: any(r.get("control") == "ownEvaluation" for r in evaluation_rows(v)), 10.0)
        own_row = next((r for r in evaluation_rows(view) if r.get("control") == "ownEvaluation"), None)
        result["own_row"] = own_row
        if own_row is None:
            raise RuntimeError("the Processes view lists no evaluation of this tab")
        click_cancel(first, own_row["pid"])
        result["own_confirm"] = first.evaluate("window.mtLastConfirm ?? null")
        result["own_status"] = first.evaluate("document.querySelector('mt-processes .mt-processes-status').textContent")
        show_workspace(first)
        result["own_cancelled"] = cancelled_in(first)
        result["own_after"] = session_state(first)
        result["own_object"] = json.loads(first.evaluate("""
          (async () => { const { client } = await import('/web/app.js');
                         try { const o = await client.request('inspect.object', { ref: %d }); return JSON.stringify({ className: o.className }); }
                         catch (error) { return JSON.stringify({ tag: error.tag }); } })()
        """ % handle, await_promise=True))
        result["own_next"] = run_doit(first, "3 + 4")
        # 2. another tab's evaluation, cancelled from this tab's Processes view
        text = hold_doit(CANCELLED_HOLD_MS, "never answered either")
        set_workspace_text(first, text, 0, len(text))
        start_selected_doit(first)
        refresh_processes(second)
        view, seen = poll_processes(second, lambda v: any(r.get("control") == "evaluation" for r in evaluation_rows(v)), 10.0)
        other_row = next((r for r in evaluation_rows(view) if r.get("control") == "evaluation"), None)
        result["other_row"] = other_row
        if other_row is None:
            raise RuntimeError("the second tab's Processes view lists no evaluation of the first tab")
        screenshot(second, other_shot)
        result["other_screenshot"] = other_shot
        click_cancel(second, other_row["pid"])
        result["other_confirm"] = second.evaluate("window.mtLastConfirm ?? null")
        result["other_cancelled"] = cancelled_in(first)
        result["other_after"] = session_state(first)
        result["other_next"] = run_doit(first, "6 * 7")
        result["second_after"] = session_state(second)
        refresh_processes(first)
        result["rows_after"] = evaluation_rows(processes_view(first))
        screenshot(first, shot_path)
        own_confirm = result["own_confirm"] or ""
        other_confirm = result["other_confirm"] or ""
        checks = {
            "own_cancel_offered": own_row is not None and "this tab's evaluation" in own_confirm,
            "own_cancelled": "cancelled" in result["own_cancelled"]["status"] and assess_idle(result["own_cancelled"]),
            "own_session_goes_on": ((result["own_after"]["session"] or {}).get("number") == number
                                    and result["own_after"]["state"] == "connected"
                                    and result["own_object"].get("className") == "OrderedCollection"
                                    and result["own_next"]["kind"] == "result" and result["own_next"]["result"] == "7"),
            "other_cancel_offered": other_row is not None and f"session {number}" in other_confirm,
            "other_cancelled": "cancelled" in result["other_cancelled"]["status"] and assess_idle(result["other_cancelled"]),
            "other_session_goes_on": ((result["other_after"]["session"] or {}).get("number") == number
                                      and result["other_next"]["kind"] == "result" and result["other_next"]["result"] == "42"
                                      and result["second_after"]["state"] == "connected"),
            "nothing_left_running": not result["rows_after"],
        }
        result["checks"] = checks
        result["ok"] = all(checks.values())
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
    first.drain(0.5)
    second.drain(0.5)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(first) + problems_of(second)
    try:
        second.call("Browser.close")
    except Exception:
        pass
    return summary

def page_targets():
    """The ids of the browser's page targets (DevTools /json/list)."""
    with urllib.request.urlopen(f"http://127.0.0.1:{PORT}/json/list", timeout=5) as r:
        return {t["id"]: t for t in json.load(r) if t.get("type") == "page"}

def duplicate_tab(cdp):
    """Opens the page again from the tab, as Chrome's Duplicate tab does: window.open with a user
    gesture, so that the new tab's sessionStorage is a copy of this tab's — the token and the
    session id, which this check never reads —; answers a Cdp session on the new tab."""
    before = page_targets()
    cdp.call("Runtime.evaluate", expression="window.open(location.href, '_blank'); 'opened'", userGesture=True, returnByValue=True)
    deadline = time.time() + 10
    while time.time() < deadline:
        new = [t for tid, t in page_targets().items() if tid not in before]
        if new:
            tab = Cdp(new[0]["webSocketDebuggerUrl"])
            tab.call("Runtime.enable"); tab.call("Log.enable"); tab.call("Page.enable")
            return tab
        time.sleep(0.2)
    raise RuntimeError("the duplicated tab did not open")

def takeover_leg(page_url, shot_path):
    """--takeover (D42 point 3): a duplicated tab presents the session's id and takes the session
    over; the older tab says its session continues in another tab and does not reconnect by itself;
    a click on Take it back there takes it back, and New session in the other tab gives that tab a
    session of its own."""
    summary = {"takeover": {}}
    result = summary["takeover"]
    stem, ext = os.path.splitext(shot_path)
    back_shot = f"{stem}-back{ext or '.png'}"
    first = open_tab(page_url)
    second = None
    try:
        result["first"] = attach_wait(first)
        number = (result["first"]["session"] or {}).get("number")
        show_workspace(first)
        text = "'the duplicated tab copies this text'"
        set_workspace_text(first, text, 0, len(text))
        second = duplicate_tab(first)
        result["second"] = attach_wait(second)
        result["second_text"] = second.evaluate("document.querySelector('mt-workspace textarea').value")
        taken = wait_until(first, "document.getElementById('status').dataset.state === 'takenOver'", 10.0)
        result["first_taken_over"] = session_state(first)
        time.sleep(3.0)
        result["first_after_3s"] = session_state(first)
        result["notice"] = first.evaluate("document.querySelector('#session-notice .mt-session-notice-text').textContent")
        screenshot(first, shot_path)
        result["second_ping"] = json.loads(second.evaluate("""
          (async () => { const { client } = await import('/web/app.js');
                         return JSON.stringify(await client.request('session.ping')); })()
        """, await_promise=True))
        # Take it back in the older tab: it attaches again, the newer one is taken over
        click_element(first, "document.getElementById('session-back')")
        result["first_back"] = attach_wait(first)
        wait_until(second, "document.getElementById('status').dataset.state === 'takenOver'", 10.0)
        result["second_taken_over"] = session_state(second)
        screenshot(second, back_shot)
        result["back_screenshot"] = back_shot
        # New session in the newer tab: a session of its own
        click_element(second, "document.getElementById('session-new')")
        result["second_new"] = attach_wait(second)
        time.sleep(1.0)
        result["first_kept"] = session_state(first)
        s1, s2 = result["first"]["session"] or {}, result["second"]["session"] or {}
        checks = {
            "duplicate_reattached": s2.get("resumed") is True and s2.get("number") == number,
            "storage_copied": result["second_text"] == text,
            "older_taken_over": (bool(taken) and result["first_taken_over"]["state"] == "takenOver"
                                 and result["first_taken_over"]["notice"]
                                 and "continues in another tab" in result["first_taken_over"]["status"]),
            "no_ping_pong": (result["first_after_3s"]["state"] == "takenOver"
                             and result["second_ping"] == "pong"),
            "taken_back": ((result["first_back"]["session"] or {}).get("number") == number
                           and (result["first_back"]["session"] or {}).get("resumed") is True
                           and result["second_taken_over"]["state"] == "takenOver"),
            "new_session": ((result["second_new"]["session"] or {}).get("resumed") is False
                            and (result["second_new"]["session"] or {}).get("number") not in (None, number)
                            and result["second_new"]["state"] == "connected"),
            "older_kept": (result["first_kept"]["state"] == "connected"
                           and (result["first_kept"]["session"] or {}).get("number") == number),
        }
        result["checks"] = checks
        result["ok"] = all(checks.values())
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
    first.drain(0.5)
    if second is not None:
        second.drain(0.5)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(first) + (problems_of(second) if second is not None else [])
    try:
        first.call("Browser.close")
    except Exception:
        pass
    return summary

# The 0.1.x cuts and the Workers column (ADR-022 J row 9, L.5 as amended by D43; slice WS-E9.2) --

def session_rows(view, number):
    """The processes table's rows named `session <number>` in a view."""
    return [row for row in view["processes"] if row.get("name") == f"session {number}"]

def cancel_leg(page_url, shot_path):
    """--cancel (ADR-021 D.5, D.9; D37 question 6's cut, shipped by slice WS-E9.2): another
    session's task cancelled from the Processes view — server.cancelConnection on the row of the
    first tab's front process, `session <n>`, its Cancel… clicked in the second tab (the
    confirmation accepted and read) —: the first tab's session ends, the evaluation it was running
    with it, and that tab reconnects to a new session, which answers; the second tab's session
    goes on and lists `session <n>` no more."""
    summary = {"cancel": {}}
    result = summary["cancel"]
    first = open_tab(page_url)
    second = open_tab(page_url)
    try:
        result["first"] = attach_wait(first)
        result["second"] = attach_wait(second)
        accept_confirmations(second)
        number = (result["first"]["session"] or {}).get("number")
        own = (result["second"]["session"] or {}).get("number")
        show_workspace(first)
        text = hold_doit(CANCELLED_HOLD_MS, "never answered")
        set_workspace_text(first, text, 0, len(text))
        start_selected_doit(first)
        refresh_processes(second)
        view, seen = poll_processes(second, lambda v: any(r.get("control") == "connection" for r in session_rows(v, number)), 10.0)
        row = next((r for r in session_rows(view, number) if r.get("control") == "connection"), None)
        result["row"] = row
        if row is None:
            raise RuntimeError(f"the second tab's Processes view lists no Cancel… on session {number}")
        screenshot(second, shot_path)
        click_cancel(second, row["pid"])
        result["confirm"] = second.evaluate("window.mtLastConfirm ?? null")
        result["status"] = second.evaluate("document.querySelector('mt-processes .mt-processes-status').textContent")
        reattached = wait_until(first, f"(() => {{ const text = document.getElementById('status').textContent;"
                                       f" return text.startsWith('Connected, session') && text !== 'Connected, session {number}'; }})()",
                                30.0)
        result["first_after"] = attach_wait(first)
        result["first_workspace"] = workspace_busy(first)
        result["first_next"] = run_doit(first, "3 + 4")
        view, gone = poll_processes(second, lambda v: not session_rows(v, number), 10.0)
        result["second_after"] = session_state(second)
        after = result["first_after"]["session"] or {}
        confirm = result["confirm"] or ""
        checks = {
            "cancel_offered": row.get("control") == "connection" and f"session {number}" in confirm,
            "first_new_session": bool(reattached) and after.get("resumed") is False and after.get("number") not in (None, number, own),
            "evaluation_ended": "new session" in result["first_workspace"]["status"] and assess_idle(result["first_workspace"]),
            "first_answers": result["first_next"]["kind"] == "result" and result["first_next"]["result"] == "7",
            "row_gone": gone,
            "second_goes_on": ((result["second_after"]["session"] or {}).get("number") == own
                               and result["second_after"]["state"] == "connected"),
        }
        result["checks"] = checks
        result["ok"] = all(checks.values())
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
    first.drain(0.5)
    second.drain(0.5)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(first) + problems_of(second)
    try:
        second.call("Browser.close")
    except Exception:
        pass
    return summary

# How long the Workers leg's members stay busy on the monotonic clock, each.
WORKERS_BUSY_MS = 8000

def workers_doit(members, millis):
    """A parallelCollect: over `members` members (D43's leg), each naming itself
    `workers check <i>` and busy on the monotonic clock for `millis` — a loop without a wait, so
    that a worker runs it throughout —, answering 'workers done'."""
    return ("| until | until := SystemClock monotonicMillis + %d. "
            "(1 to: %d) parallelCollect: [ :i | Processor activeProcess name: 'workers check ', i printString. "
            "[ SystemClock monotonicMillis < until ] whileTrue: [ ]. i ]. 'workers done'" % (millis, members))

def workers_view(cdp):
    """The Processes view's Workers line and rows: diag.workers' answer with the line's text, and
    every row with its Workers cell's text and title."""
    return json.loads(cdp.evaluate("""
      (async () => { const p = document.querySelector('mt-processes'); await p.refresh();
                     const cells = [...p.querySelectorAll('.mt-table-rows tr[data-pid]')].map((tr) => ({ pid: Number(tr.dataset.pid),
                        text: (tr.querySelector('.mt-table-workers') || {}).textContent ?? null,
                        title: (tr.querySelector('.mt-table-workers') || {}).title ?? null }));
                     const table = p.querySelector('.mt-processes-section[data-kind="diagnostics"] table.mt-table');
                     return JSON.stringify({ workers: p.workers, processes: p.processes, cells,
                                             heads: table ? [...table.querySelectorAll('th')].map((th) => th.textContent) : [],
                                             line: (p.querySelector('.mt-workers-line') || {}).textContent ?? null }); })()
    """, await_promise=True))

def assess_workers(view, evaluator, members_name="workers check "):
    """The Workers leg's checks over one reading (the owner's decision D43; slice WS-E9.2): the line
    the busy workers of the total under the parallel executor; the evaluation's row — the turn of
    the first tab's evaluator, waiting on its parallelCollect: — counting as many workers as members
    of its operation run now, at least two, its parts members alone; each running member listed
    with its name and steps (its worker holds it) and one worker of its own; the Workers column
    after Steps, its cells the rows' counts. Answers (ok, checks, the evaluation's count)."""
    workers = view.get("workers") or {}
    rows = view.get("processes") or []
    evaluation = next((row for row in rows if row.get("name") == evaluator), None)
    running = [row for row in rows if (row.get("name") or "").startswith(members_name)
               and row.get("state") == "running" and row.get("workers") == 1]
    count = (evaluation or {}).get("workers", 0)
    parts = (evaluation or {}).get("workerParts") or {}
    cells = {cell["pid"]: cell for cell in view.get("cells", [])}
    heads = view.get("heads") or []
    checks = {
        "line": (workers.get("executor") == "parallel" and isinstance(workers.get("total"), int) and workers["total"] >= 4
                 and f"Workers: {workers.get('busy')} of {workers.get('total')} busy" in (view.get("line") or "")),
        "column": "Workers" in heads and heads.index("Workers") == heads.index("Steps") + 1,
        "evaluation": (evaluation is not None and count >= 2 and parts.get("members") == count
                       and parts.get("running") == 0 and count == len(running)
                       and (cells.get(evaluation.get("pid")) or {}).get("text") == str(count)
                       and "members of its structured operations" in ((cells.get(evaluation.get("pid")) or {}).get("title") or "")),
        "members": bool(running) and all(isinstance(row.get("steps"), int) and row["steps"] > 0
                                         and (cells.get(row.get("pid")) or {}).get("text") == "1" for row in running),
        "busy": isinstance(workers.get("busy"), int) and count < workers["busy"] <= workers["total"],
    }
    return all(checks.values()), checks, count

def workers_leg(page_url, shot_path):
    """--workers (the owner's decision D43; ADR-022 L.5 as amended; slice WS-E9.2), against a server
    under the parallel executor (`manytalk serve --parallel`; tools/browser_legs.py starts this
    leg's server so): the first tab evaluates a parallelCollect: over one member fewer than the
    server's workers, each member busy for WORKERS_BUSY_MS; the second tab's Processes view, read
    until a reading holds every check (assess_workers), shows the busy workers of the total above
    the table, the evaluation's row counting the workers its members run, and the running members
    with their names and steps; the screenshot; the evaluation answers. A server under the
    reference executor makes the leg incomplete (`workers.complete` false, its note)."""
    summary = {"workers": {}}
    result = summary["workers"]
    first = open_tab(page_url)
    second = open_tab(page_url)
    try:
        result["first"] = attach_wait(first)
        result["second"] = attach_wait(second)
        evaluator = (result["first"]["session"] or {}).get("evaluator")
        refresh_processes(second)
        before = workers_view(second)
        total = (before.get("workers") or {}).get("total") or 0
        result["before"] = {"workers": before.get("workers"), "line": before.get("line")}
        if (before.get("workers") or {}).get("executor") != "parallel" or total < 4:
            result["complete"] = False
            result["note"] = "the server does not run the parallel executor with four workers or more (manytalk serve --parallel)"
            result["ok"] = True
        else:
            members = total - 1
            result["members"] = members
            show_workspace(first)
            start_doit(first, workers_doit(members, WORKERS_BUSY_MS))
            best = None  # (ok, count, view, checks): an ok reading first, then the largest count
            deadline = time.time() + WORKERS_BUSY_MS / 1000.0 - 1.0
            while best is None or time.time() < deadline:
                view = workers_view(second)
                ok, checks, count = assess_workers(view, evaluator)
                if best is None or (ok, count) > (best[0], best[1]):
                    best = (ok, count, view, checks)
                if ok and count >= members - 2:
                    break
                time.sleep(0.2)
            _, best_count, view, checks = best
            observer = processes_view(second)
            second.evaluate("document.querySelector('mt-processes .mt-processes-section[data-kind=\"diagnostics\"]').scrollIntoView({block: 'start'})")
            screenshot(second, shot_path)
            wait_until(first, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", 60.0)
            result["doIt"] = workspace_status(first)
            evaluation = next((row for row in view["processes"] if row.get("name") == evaluator), None)
            result["evaluation"] = evaluation
            result["line"] = view.get("line")
            result["workers"] = view.get("workers")
            result["running_members"] = sorted(row["name"] for row in view["processes"]
                                               if (row.get("name") or "").startswith("workers check ") and row.get("workers") == 1)
            result["best_count"] = best_count
            checks["answered"] = result["doIt"]["kind"] == "result" and result["doIt"]["result"] == "'workers done'"
            checks["self_counted"] = any(row.get("self") and row.get("workers") == 1 for row in observer["processes"])
            result["checks"] = checks
            result["complete"] = True
            result["ok"] = all(checks.values())
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
    first.drain(0.5)
    second.drain(0.5)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(first) + problems_of(second)
    try:
        second.call("Browser.close")
    except Exception:
        pass
    return summary

# --menus (slice WS-E10.1; ADR-021 D): the pane menus, Find class, Class references, the classes'
# hierarchy, New and Remove protocol ------------------------------------------------------------

MENU_ENTRIES = {
    "packages": ["Find class…", "New package…", "Edit package…", "Remove package…", "Export as Tonel"],
    "classes": ["Class references", "New class…", "Remove class…", "Export as Tonel"],
    "protocols": ["New protocol…", "Remove protocol…"],
    "selectors": METHOD_ENTRIES,
}
MENU_ACTIONS = {
    "packages": ["findClass", "newPackage", "editPackage", "removePackage", "exportPackage"],
    "classes": ["classReferences", "newClass", "removeClass", "exportClass"],
    "protocols": ["newProtocol", "removeProtocol"],
    "selectors": ["implementors", "senders", "newMethod", "removeMethod"],
}
FIND_PATTERN, FIND_CLASS, FIND_PACKAGE = "OC", "OrderedCollection", "Kernel-Collections"

def menu_enabled(action, state):
    """Whether a pane menu's entry applies to the selection (mt-browser.js's menuEnabled; slice
    WS-E10.1): `state` { package, klass, classHash, protocol, selector, readOnly, kernelPackage } —
    kernelPackage since slice WS-K45, a package of the kernel under a project."""
    real_package = state.get("package") is not None and state.get("package") != "(unpackaged)"
    bound_class = state.get("klass") is not None and state.get("classHash") is None
    if action in ("findClass", "newPackage"):
        return True
    if action in ("removePackage", "newClass"):
        return real_package
    if action == "editPackage":
        return real_package and state.get("kernelPackage") is not True
    if action == "exportPackage":
        return state.get("package") is not None
    if action in ("classReferences", "removeClass", "exportClass", "newProtocol", "newMethod"):
        return bound_class
    if action == "removeProtocol":
        return bound_class and state.get("protocol") is not None
    if action in ("implementors", "senders"):
        return state.get("selector") is not None
    if action == "removeMethod":
        return bound_class and state.get("selector") is not None and state.get("readOnly") is not True
    return False

def menu_reason(action, state):
    """Why a pane menu's entry is disabled, its title (mt-browser.js's menuReason; slice WS-K45): Edit
    package… for no package, (unpackaged) and a package of the kernel; None otherwise."""
    if action != "editPackage" or menu_enabled(action, state):
        return None
    if state.get("package") is None:
        return "Select a package to edit its requirements and comment"
    if state.get("package") == "(unpackaged)":
        return "(unpackaged) holds the classes declared at run time: it has no record to edit"
    return (f"{state['package']} is a package of the kernel: under a project its record is the release's and is never "
            "changed (ADR-035 B.5)")

def package_text(requires, comment):
    """A package's record as the compare view shows it (mt-browser.js's packageText; slice WS-K45)."""
    return f"requires {' '.join(requires or []) or '(none)'}\n\n{comment or ''}"

def class_tree(entries):
    """The classes pane's hierarchy (mt-browser.js's classTree; slice WS-E10.1): rows { name, depth,
    foreign, package, retired } — each class under its superclass when the package has that class
    bound to its name, the others under a row of their superclass of another package (foreign, not
    selectable); the superclasses in name order, a class without one first, the subclasses in name
    order; a retired version takes no subclass."""
    bound = {entry["name"] for entry in entries if entry.get("retired") is not True}
    children, foreign = {}, {}
    for entry in entries:
        parent = entry.get("superclass") if isinstance(entry.get("superclass"), str) else None
        if parent is not None and parent != entry["name"] and parent in bound:
            children.setdefault(parent, []).append(entry)
        else:
            group = foreign.setdefault(parent or "", {"package": entry.get("superclassPackage"), "entries": []})
            group["entries"].append(entry)
    rows, seen = [], set()
    def visit(entry, depth):
        rows.append({"name": entry["name"], "depth": depth, "foreign": False, "package": None, "retired": entry.get("retired") is True})
        if entry.get("retired") is True or entry["name"] in seen:
            return
        seen.add(entry["name"])
        for child in children.get(entry["name"], []):
            visit(child, depth + 1)
    for key in sorted(foreign):
        group = foreign[key]
        if key:
            rows.append({"name": key, "depth": 0, "foreign": True, "package": group["package"], "retired": False})
        for entry in group["entries"]:
            visit(entry, 0 if not key else 1)
    return rows

def merge_empty_protocols(protocols, empty):
    """The protocols list with the empty protocols a tab keeps (mt-browser.js's mergeEmptyProtocols;
    slice WS-E10.1): each name of `empty` not listed inserted where it sorts, { name, selectors: [],
    empty: True }."""
    merged = list(protocols)
    names = {entry["name"] for entry in protocols}
    for name in sorted(empty):
        if name in names:
            continue
        at = next((index for index, entry in enumerate(merged) if entry["name"] > name), len(merged))
        merged.insert(at, {"name": name, "selectors": [], "empty": True})
        names.add(name)
    return merged

def menus_package_name(suffix):
    """The package the --menus leg defines: a name of this run's own."""
    return f"BrowserMenus{suffix}"

def menus_class_names(suffix):
    """The --menus leg's three classes: a shape, a circle under it, and a class beside it."""
    return {"shape": f"BrowserMenuShape{suffix}", "circle": f"BrowserMenuCircle{suffix}", "alone": f"BrowserMenuAlone{suffix}"}

def menus_header(name, superclass, package):
    """An identity class's header for the --menus leg."""
    return "\n".join(["Class {", f"\t#name : #{name},", f"\t#superclass : #{superclass},", "\t#instVars : [ ],",
                      f"\t#category : '{package}'", "}"])

def menus_methods(names):
    """The --menus leg's methods, (class, source, protocol): two of the circle's in geometry, one
    naming the shape from its frame; one of the class beside, naming the shape from a block."""
    return [(names["circle"], f"area\n\t^ {names['shape']} new", "geometry"),
            (names["circle"], "kind\n\t^ #circle", "geometry"),
            (names["alone"], f"shapes\n\t^ #(1) collect: [ :each | {names['shape']} ]", "access")]

def menus_state(cdp):
    """The browser's menus, lists, dialog and references list as the page shows them."""
    return json.loads(cdp.evaluate("""
      (() => { const b = document.querySelector('mt-browser');
               const items = (list) => [...b.querySelectorAll('.mt-list[data-list="' + list + '"] .mt-list-item')]
                 .map((li) => ({ value: li.dataset.value, label: li.querySelector('.mt-list-label').textContent,
                                 detail: (li.querySelector('.mt-list-detail') || {}).textContent ?? '',
                                 depth: Number(li.dataset.depth || 0), disabled: li.getAttribute('aria-disabled') === 'true',
                                 foreign: li.dataset.foreign === 'true', empty: li.dataset.empty === 'true',
                                 selected: li.getAttribute('aria-selected') === 'true' }));
               const menus = {};
               for (const menu of b.querySelectorAll('.mt-browser-menu')) {
                 const button = b.querySelector('.mt-browser-menu-button[data-menu="' + menu.dataset.menu + '"]');
                 menus[menu.dataset.menu] = { shown: !menu.hidden, role: menu.getAttribute('role'),
                   button: button.textContent, expanded: button.getAttribute('aria-expanded'), popup: button.getAttribute('aria-haspopup'),
                   entries: [...menu.querySelectorAll('[role="menuitem"]')].map((li) => ({ label: li.textContent, action: li.dataset.action,
                     enabled: li.getAttribute('aria-disabled') !== 'true' })),
                   separators: menu.querySelectorAll('[role="separator"]').length };
               }
               const active = document.activeElement;
               const dialog = b.querySelector('.mt-browser-dialog');
               const view = b.querySelector('.mt-view-button[aria-pressed="true"]');
               const side = b.querySelector('.mt-side-button[aria-pressed="true"]');
               const pane = b.querySelector('.mt-browser-references');
               let stored = null;
               try { stored = JSON.parse(sessionStorage.getItem('manytalk.browser') || 'null'); } catch (e) { stored = null; }
               let kept = null;
               try { kept = JSON.parse(sessionStorage.getItem('manytalk.browser.protocols') || 'null'); } catch (e) { kept = null; }
               return JSON.stringify({
                 selection: b.selection, hierarchy: b.hierarchy, openMenu: b.openMenu, menus,
                 focus: !active ? null : active.getAttribute('role') === 'menuitem' ? `menuitem ${active.textContent}`
                        : active.classList.contains('mt-browser-menu-button') ? `button ${active.textContent}`
                        : active.classList.contains('mt-list') ? `list ${active.dataset.list || 'references'}`
                        : active.classList.contains('mt-browser-dialog-input') ? 'dialog input' : active.tagName.toLowerCase(),
                 dialog: b.dialog, dialogShown: dialog.open, dialogTitle: dialog.querySelector('.mt-browser-dialog-title').textContent,
                 dialogHint: dialog.querySelector('.mt-browser-dialog-hint').textContent,
                 dialogRows: [...dialog.querySelectorAll('.mt-list-item')].map((li) => ({ name: li.dataset.value,
                   package: li.querySelector('.mt-list-detail').textContent, selected: li.getAttribute('aria-selected') === 'true' })),
                 view: view ? view.dataset.view : null, side: side ? side.dataset.side : null,
                 references: b.references, referencesShown: !pane.hidden,
                 referencesHeading: pane.querySelector('.mt-browser-references-heading').textContent,
                 emptyProtocols: b.emptyProtocols, stored, kept,
                 packages: items('packages'), classes: items('classes'), protocols: items('protocols'), selectors: items('selectors'),
                 status: b.querySelector('.mt-browser-status').textContent,
                 statusKind: b.querySelector('.mt-browser-status').dataset.kind,
                 editing: b.editing }); })()
    """))

def menu_check(state, pane, selection):
    """A pane menu as shown: its role, its ▾ button's ARIA, its entries in MENU_ENTRIES' order, each
    enabled exactly as menu_enabled says for `selection`, and the focus on its first entry."""
    menu = state["menus"][pane]
    entries = [entry["label"] for entry in menu["entries"]]
    enabled = [entry["enabled"] for entry in menu["entries"]]
    expected = [menu_enabled(action, selection) for action in MENU_ACTIONS[pane]]
    return {"entries": entries, "enabled": enabled, "focus": state["focus"],
            "ok": menu["shown"] and menu["role"] == "menu" and menu["popup"] == "menu" and menu["expanded"] == "true"
                  and menu["button"] == MENU_BUTTONS[pane] and entries == MENU_ENTRIES[pane] and enabled == expected
                  and state["focus"] == f"menuitem {MENU_ENTRIES[pane][0]}" and (state["openMenu"] or {}).get("pane") == pane}

def menu_closed(cdp, pane, seconds=5.0):
    """Waits until the pane's menu is hidden; answers whether it is."""
    return bool(wait_until(cdp, f"{pane_menu(pane)}.hidden && document.querySelector('mt-browser').openMenu === null", seconds))

def type_text(cdp, text):
    """Types `text` into the focused element, as the keyboard would (Input.insertText fires input events)."""
    cdp.call("Input.insertText", text=text)

def dialog_settled(cdp, seconds=10.0):
    """Waits until Find class's list answers the field's pattern (its status is not Looking…)."""
    return wait_until(cdp, "(() => { const d = document.querySelector('mt-browser').dialog; return d !== null && !d.status.startsWith('Looking') && d.status !== 'No class yet: type part of its name.'; })()", seconds)

def menus_leg(page_url, shot_path):
    """--menus (slice WS-E10.1): the browser's pane menus — see the module documentation."""
    summary = {"menus": {}}
    result = summary["menus"]
    cdp = open_tab(page_url)
    result["state"] = wait_connected(cdp)
    suffix = str(int(time.time()))
    package, names = menus_package_name(suffix), menus_class_names(suffix)
    stem, ext = os.path.splitext(shot_path)
    shots = {key: f"{stem}-{key}{ext or '.png'}" for key in ("find", "hierarchy", "references", "protocol")}
    result.update({"package_name": package, "class_names": names})
    confirm = "window.__confirmed = []; window.confirm = (question) => { window.__confirmed.push(question); return true; }; 'recorded'"
    try:
        # the leg's package and classes, made through the page's client
        made = [request_through_client(cdp, "code.definePackage", {"name": package, "requires": ["Kernel-Objects"], "comment": "The --menus leg's package."})]
        for name, superclass in ((names["shape"], "IdentityObject"), (names["alone"], "IdentityObject"), (names["circle"], names["shape"])):
            made.append(request_through_client(cdp, "code.defineClass", {"package": package, "definition": menus_header(name, superclass, package),
                                                                          "comment": "A class of the --menus leg."}))
        for klass, source, protocol in menus_methods(names):
            made.append(request_through_client(cdp, "code.save", {"class": klass, "side": "instance", "source": source, "category": protocol}))
        result["made"] = all("result" in answer for answer in made)
        cdp.evaluate(confirm)
        # The tab's own changes reach none of its views since slice WS-MV2 (the registry re-bases
        # them; ADR-035 K.2): the browser reads its lists again, as the operations of its own do.
        cdp.evaluate("document.querySelector('mt-browser').refresh(); 'refreshing'")
        open_browser_on(cdp, package, names["circle"])

        # 1. each pane's menu by a real click on its ▾ button: its entries, enabled for the selection
        #    as menu_enabled says, the focus on the first; a disabled entry clicked does nothing; Escape
        #    closes it and gives the focus back to the button
        checks = {}
        for pane in ("packages", "classes", "protocols", "selectors"):
            click_element(cdp, browser_button(MENU_BUTTONS[pane], pane))
            wait_until(cdp, f"!{pane_menu(pane)}.hidden", 5.0)
            state = menus_state(cdp)
            selection = dict(state["selection"], readOnly=bool((state["editing"] or {}).get("readOnly")))
            checks[pane] = menu_check(state, pane, selection)
            disabled = next((label for label, action in zip(MENU_ENTRIES[pane], MENU_ACTIONS[pane]) if not menu_enabled(action, selection)), None)
            if disabled is not None:
                click_element(cdp, pane_menu_entry(pane, disabled))
                after = menus_state(cdp)
                checks[pane]["disabled_click"] = {"entry": disabled, "still_open": after["menus"][pane]["shown"]}
                checks[pane]["ok"] = checks[pane]["ok"] and after["menus"][pane]["shown"] and after["selection"] == state["selection"]
            press_key(cdp, "Escape", "Escape", 27, modifiers=0)
            closed = menu_closed(cdp, pane)
            focus = menus_state(cdp)["focus"]
            checks[pane]["escape"] = {"closed": closed, "focus": focus}
            checks[pane]["ok"] = checks[pane]["ok"] and closed and focus == f"button {MENU_BUTTONS[pane]}"
        result["menus"] = checks

        # 2. by the keyboard: Down on Protocol ▾ opens it, Up on Class ▾ opens it on its last entry, a
        #    letter moves to the entry it begins; a click outside closes it; Shift+F10 on the classes
        #    list opens Class ▾ at the selected class; the right button on a protocol selects it and
        #    opens Protocol ▾ there
        cdp.evaluate(f"{browser_button(MENU_BUTTONS['protocols'], 'protocols')}.focus(); 'focused'")
        press_key(cdp, "ArrowDown", "ArrowDown", 40, modifiers=0)
        wait_until(cdp, f"!{pane_menu('protocols')}.hidden", 5.0)
        down = menus_state(cdp)["focus"]
        press_key(cdp, "Escape", "Escape", 27, modifiers=0)
        menu_closed(cdp, "protocols")
        cdp.evaluate(f"{browser_button(MENU_BUTTONS['classes'], 'classes')}.focus(); 'focused'")
        press_key(cdp, "ArrowUp", "ArrowUp", 38, modifiers=0)
        wait_until(cdp, f"!{pane_menu('classes')}.hidden", 5.0)
        up = menus_state(cdp)["focus"]
        cdp.call("Input.dispatchKeyEvent", type="keyDown", key="n", code="KeyN", text="n", windowsVirtualKeyCode=78)
        cdp.call("Input.dispatchKeyEvent", type="keyUp", key="n", code="KeyN", windowsVirtualKeyCode=78)
        letter = menus_state(cdp)["focus"]
        click_element(cdp, "document.querySelector('mt-browser .mt-browser-heading')")
        outside = menu_closed(cdp, "classes")
        cdp.evaluate("document.querySelector('mt-browser .mt-list[data-list=\"classes\"]').focus(); 'focused'")
        press_key(cdp, "F10", "F10", 121, modifiers=8)
        shift_f10 = bool(wait_until(cdp, f"!{pane_menu('classes')}.hidden", 5.0))
        shift_focus = menus_state(cdp)["focus"]
        press_key(cdp, "Escape", "Escape", 27, modifiers=0)
        menu_closed(cdp, "classes")
        escape_focus = menus_state(cdp)["focus"]
        right_click_element(cdp, "document.querySelector('mt-browser .mt-list[data-list=\"protocols\"] .mt-list-item[data-value=\"geometry\"]')")
        context = bool(wait_until(cdp, f"!{pane_menu('protocols')}.hidden", 5.0))
        state = menus_state(cdp)
        context_check = menu_check(state, "protocols", dict(state["selection"], readOnly=False))
        press_key(cdp, "Escape", "Escape", 27, modifiers=0)
        menu_closed(cdp, "protocols")
        result["keyboard"] = {"down": down, "up": up, "letter": letter, "outside": outside, "shift_f10": shift_f10,
                              "shift_f10_focus": shift_focus, "escape_focus": escape_focus, "context_menu": context,
                              "context_selection": state["selection"], "context_entries": context_check["enabled"],
                              "ok": down == "menuitem New protocol…" and up == "menuitem Export as Tonel"
                                    and letter == "menuitem New class…" and outside and shift_f10
                                    and shift_focus == "menuitem Class references" and escape_focus == "list classes"
                                    and context and state["selection"]["protocol"] == "geometry" and context_check["enabled"] == [True, True]}

        # 3. Find class… on the class side: the dialog in the page (never a prompt), OC typed lists
        #    OrderedCollection with its package by its capitals; Down to it and Enter browse it in its
        #    package, the side kept; then the leg's own circle by a lowercase part of its name
        click_element(cdp, "document.querySelector('mt-browser .mt-side-button[data-side=\"class\"]')")
        browser_idle(cdp, "document.querySelector('mt-browser').selection.side === 'class'", 10.0)
        prompted = cdp.evaluate("window.__prompted = false; window.prompt = () => { window.__prompted = true; return null; }; 'watched'")
        enabled = choose_menu(cdp, "packages", "Find class…")
        wait_until(cdp, "document.querySelector('mt-browser').dialog !== null", 5.0)
        opened = menus_state(cdp)
        type_text(cdp, FIND_PATTERN)
        dialog_settled(cdp)
        found = menus_state(cdp)
        rows = found["dialogRows"]
        target = next((index for index, row in enumerate(rows) if row["name"] == FIND_CLASS), None)
        screenshot(cdp, shots["find"])
        for _ in range(target or 0):
            press_key(cdp, "ArrowDown", "ArrowDown", 40, modifiers=0)
        chosen = menus_state(cdp)["dialog"]
        press_key(cdp, "Enter", "Enter", 13, modifiers=0)
        browser_idle(cdp, f"document.querySelector('mt-browser').selection.klass === {json.dumps(FIND_CLASS)} && document.querySelector('mt-browser').dialog === null", 15.0)
        wait_until(cdp, f"{has_item('classes', FIND_CLASS)} && document.querySelector('mt-browser .mt-list[data-list=\"protocols\"]').dataset.count > 0", 10.0)
        browsed = menus_state(cdp)
        choose_menu(cdp, "packages", "Find class…")
        wait_until(cdp, "document.querySelector('mt-browser').dialog !== null", 5.0)
        type_text(cdp, names["circle"].lower()[len("browser"):])
        dialog_settled(cdp)
        own = menus_state(cdp)
        press_key(cdp, "Enter", "Enter", 13, modifiers=0)
        browser_idle(cdp, f"document.querySelector('mt-browser').selection.klass === {json.dumps(names['circle'])}", 15.0)
        back = menus_state(cdp)
        result["find_class"] = {
            "enabled": enabled, "title": opened["dialogTitle"], "focus": opened["focus"], "rows": rows[:8], "target": target,
            "chosen": (chosen or {}).get("active"), "selection": browsed["selection"], "own_rows": own["dialogRows"][:3],
            "own_selection": back["selection"], "prompted": cdp.evaluate("window.__prompted"), "screenshot": shots["find"],
            "ok": enabled and opened["dialogShown"] and opened["dialogTitle"] == "Find class" and opened["focus"] == "dialog input"
                  and "OC for OrderedCollection" in opened["dialogHint"] and target is not None
                  and rows[target]["package"] == FIND_PACKAGE and (chosen or {}).get("active") == target
                  and browsed["selection"]["package"] == FIND_PACKAGE and browsed["selection"]["klass"] == FIND_CLASS
                  and browsed["selection"]["side"] == "class" and browsed["side"] == "class" and not browsed["dialogShown"]
                  and browsed["focus"] == "list classes"
                  and own["dialogRows"][:1] == [{"name": names["circle"], "package": package, "selected": True}]
                  and back["selection"]["package"] == package and back["selection"]["klass"] == names["circle"]
                  and back["selection"]["side"] == "class" and cdp.evaluate("window.__prompted") is False}
        click_element(cdp, "document.querySelector('mt-browser .mt-side-button[data-side=\"instance\"]')")
        browser_idle(cdp, "document.querySelector('mt-browser').selection.side === 'instance'", 10.0)

        # 4. the hierarchy: Hierarchy in the classes' head indents the circle under the shape, both
        #    under IdentityObject of Kernel-Objects, greyed and not selectable; the choice outlives a
        #    reload with the selection
        flat = menus_state(cdp)["classes"]
        entries = request_through_client(cdp, "code.classes", {"package": package}).get("result") or []
        click_element(cdp, "document.querySelector('mt-browser .mt-view-button[data-view=\"hierarchy\"]')")
        wait_until(cdp, "document.querySelector('mt-browser').hierarchy === true", 5.0)
        tree = menus_state(cdp)
        expected = class_tree(entries)
        shown = [{"name": row["label"], "depth": row["depth"], "foreign": row["foreign"], "disabled": row["disabled"]} for row in tree["classes"]]
        click_element(cdp, "document.querySelector('mt-browser .mt-list[data-list=\"classes\"] .mt-list-item[data-foreign=\"true\"]')")
        not_selected = menus_state(cdp)["selection"]
        click_element(cdp, browser_button(MENU_BUTTONS["classes"], "classes"))
        wait_until(cdp, f"!{pane_menu('classes')}.hidden", 5.0)
        screenshot(cdp, shots["hierarchy"])
        press_key(cdp, "Escape", "Escape", 27, modifiers=0)
        menu_closed(cdp, "classes")
        cdp.call("Page.reload")
        wait_connected(cdp)
        show_browser(cdp)
        wait_until(cdp, f"document.querySelector('mt-browser').selection.klass === {json.dumps(names['circle'])} && {has_item('classes', names['circle'])}", 15.0)
        reloaded = menus_state(cdp)
        cdp.evaluate(confirm)
        result["hierarchy"] = {
            "rows": shown, "expected": expected, "flat": [row["label"] for row in flat], "stored": (reloaded["stored"] or {}).get("hierarchy"),
            "screenshot": shots["hierarchy"],
            "ok": tree["view"] == "hierarchy" and tree["hierarchy"] is True
                  and shown == [{"name": row["name"], "depth": row["depth"], "foreign": row["foreign"], "disabled": row["foreign"]} for row in expected]
                  and [row["name"] for row in expected] == ["IdentityObject", names["alone"], names["shape"], names["circle"]]
                  and [row["depth"] for row in expected] == [0, 1, 1, 2]
                  and tree["classes"][0]["detail"] == "Kernel-Objects" and all(row["depth"] == 0 for row in flat)
                  and not_selected == tree["selection"]
                  and reloaded["hierarchy"] is True and reloaded["view"] == "hierarchy"
                  and reloaded["selection"]["klass"] == names["circle"] and (reloaded["stored"] or {}).get("hierarchy") is True
                  and [row["label"] for row in reloaded["classes"]] == [row["name"] for row in expected]}

        # 5. Class references of the shape: the circle's method naming it from its frame and the
        #    class beside's naming it from a block; on the class side the same; a row browsed
        select_in_browser(cdp, "classes", names["shape"])
        choose_menu(cdp, "classes", "Class references")
        browser_idle(cdp, f"(() => {{ const r = document.querySelector('mt-browser').references; return r !== null && r.operation === 'code.references' && r.name === {json.dumps(names['shape'])}; }})()", 15.0)
        listed = menus_state(cdp)
        rows = [reference_label(row)["label"] for row in (listed["references"] or {}).get("rows", [])]
        wanted = [f"{names['alone']} >> shapes", f"{names['circle']} >> area"]
        screenshot(cdp, shots["references"])
        click_element(cdp, "document.querySelector('mt-browser .mt-side-button[data-side=\"class\"]')")
        browser_idle(cdp, "document.querySelector('mt-browser').selection.side === 'class'", 10.0)
        choose_menu(cdp, "classes", "Class references")
        browser_idle(cdp, f"(() => {{ const r = document.querySelector('mt-browser').references; return r !== null && r.name === {json.dumps(names['shape'])}; }})()", 15.0)
        class_side = [reference_label(row)["label"] for row in (menus_state(cdp)["references"] or {}).get("rows", [])]
        click_element(cdp, reference_row(1))
        browser_idle(cdp, f"document.querySelector('mt-browser').editing?.selector === 'area' && document.querySelector('mt-browser').selection.klass === {json.dumps(names['circle'])}", 15.0)
        opened = menus_state(cdp)
        click_element(cdp, "[...document.querySelectorAll('mt-browser .mt-browser-references button')].find((b) => b.textContent === 'Close')")
        result["references"] = {
            "heading": listed["referencesHeading"], "rows": rows, "class_side": class_side, "browsed": opened["selection"],
            "screenshot": shots["references"],
            "ok": listed["referencesShown"] and rows == wanted and class_side == wanted
                  and listed["referencesHeading"] == references_heading("code.references", {"name": names["shape"], "total": 2}, 2)
                  and opened["selection"]["side"] == "instance" and opened["selection"]["protocol"] == "geometry"
                  and opened["selection"]["selector"] == "area"}

        # 6. New protocol… on the class beside: the dialog's hint says the protocol stays empty in this
        #    tab; drafts added, selected and kept in sessionStorage; New method… saves into it, and it is
        #    a protocol of the image; an empty scratch protocol removed at once, without a confirmation
        select_in_browser(cdp, "classes", names["alone"])
        browser_idle(cdp, f"document.querySelector('mt-browser').selection.klass === {json.dumps(names['alone'])}", 10.0)
        choose_menu(cdp, "protocols", "New protocol…")
        wait_until(cdp, "document.querySelector('mt-browser').dialog?.mode === 'protocol'", 5.0)
        asked = menus_state(cdp)
        type_text(cdp, "drafts")
        press_key(cdp, "Enter", "Enter", 13, modifiers=0)
        wait_until(cdp, "document.querySelector('mt-browser').selection.protocol === 'drafts'", 5.0)
        added = menus_state(cdp)
        screenshot(cdp, shots["protocol"])
        choose_menu(cdp, "selectors", "New method…")
        wait_until(cdp, "document.querySelector('mt-browser').editing !== null && document.querySelector('mt-browser').editing.selector === null", 5.0)
        template_protocol = cdp.evaluate("document.querySelector('mt-browser .mt-browser-protocol input').value")
        set_editor(cdp, "draft\n\t^ #draft")
        click_element(cdp, browser_button("Save"))
        browser_idle(cdp, "document.querySelector('mt-browser').selection.selector === 'draft'", 15.0)
        saved = menus_state(cdp)
        choose_menu(cdp, "protocols", "New protocol…")
        wait_until(cdp, "document.querySelector('mt-browser').dialog?.mode === 'protocol'", 5.0)
        type_text(cdp, "scratch")
        click_element(cdp, "[...document.querySelectorAll('mt-browser .mt-browser-dialog button')].find((b) => b.textContent === 'Add')")
        wait_until(cdp, "document.querySelector('mt-browser').selection.protocol === 'scratch'", 5.0)
        confirmations = cdp.evaluate("window.__confirmed.length")
        choose_menu(cdp, "protocols", "Remove protocol…")
        browser_idle(cdp, f"!({has_item('protocols', 'scratch')})", 5.0)
        dropped = menus_state(cdp)
        drafts = next((row for row in added["protocols"] if row["value"] == "drafts"), {})
        result["new_protocol"] = {
            "title": asked["dialogTitle"], "hint": asked["dialogHint"], "added": drafts, "kept": added["kept"],
            "template_protocol": template_protocol, "saved_status": saved["status"], "after_save": saved["kept"],
            "dropped_status": dropped["status"], "screenshot": shots["protocol"],
            "ok": asked["dialogShown"] and asked["dialogTitle"] == f"New protocol of {names['alone']}"
                  and "Tonel stores no empty protocol" in asked["dialogHint"]
                  and drafts.get("empty") is True and drafts.get("selected") is True and drafts.get("detail") == "0"
                  and (added["kept"] or {}).get(f"{names['alone']} instance") == ["drafts"] and added["emptyProtocols"] == ["drafts"]
                  and template_protocol == "drafts" and saved["status"].startswith("Saved")
                  and any(row["value"] == "drafts" and not row["empty"] for row in saved["protocols"])
                  and saved["emptyProtocols"] == [] and f"{names['alone']} instance" not in (saved["kept"] or {})
                  and not any(row["value"] == "scratch" for row in dropped["protocols"])
                  and dropped["status"].startswith("Removed the empty protocol scratch")
                  and cdp.evaluate("window.__confirmed.length") == confirmations}

        # 7. Remove protocol… with methods: the confirmation names the count, the protocol and its
        #    methods go; a protocol holding the generated initializeDeclaredBindings is refused before
        #    any removal, the refusal in the status line and every method kept
        select_in_browser(cdp, "classes", names["circle"])
        select_in_browser(cdp, "protocols", "geometry")
        choose_menu(cdp, "protocols", "Remove protocol…")
        browser_idle(cdp, f"!({has_item('protocols', 'geometry')})", 15.0)
        removed = menus_state(cdp)
        question = cdp.evaluate("window.__confirmed[window.__confirmed.length - 1]")
        gone = [method_source_of(cdp, names["circle"], selector).get("error") for selector in ("area", "kind")]
        open_browser_on(cdp, DERIVED_PACKAGE, DERIVED_CLASS)
        click_element(cdp, "document.querySelector('mt-browser .mt-side-button[data-side=\"class\"]')")
        browser_idle(cdp, f"{has_item('protocols', DERIVED_PROTOCOL)}", 10.0)
        select_in_browser(cdp, "protocols", DERIVED_PROTOCOL)
        before = json.loads(cdp.evaluate(f"document.querySelector('mt-browser .mt-list[data-list=\"protocols\"] .mt-list-item[data-value=\"{DERIVED_PROTOCOL}\"]').dataset.selectors"))
        choose_menu(cdp, "protocols", "Remove protocol…")
        browser_idle(cdp, "document.querySelector('mt-browser .mt-browser-status').dataset.kind === 'error'", 15.0)
        refused = menus_state(cdp)
        after = request_through_client(cdp, "code.protocols", {"class": DERIVED_CLASS, "side": "class"}).get("result") or []
        kept = next((entry["selectors"] for entry in after if entry["name"] == DERIVED_PROTOCOL), [])
        result["remove_protocol"] = {
            "question": question, "status": removed["status"], "gone": gone, "refused": refused["status"], "kept": kept == before,
            "ok": question == f"Remove the protocol geometry of {names['circle']} and its 2 methods from the image?"
                  and removed["status"].startswith(f"Removed the protocol geometry of {names['circle']} and its 2 methods")
                  and gone == ["notFound", "notFound"] and removed["selection"]["protocol"] is None
                  and refused["status"].startswith("Not removed:") and "initializeDeclaredBindings" in refused["status"]
                  and refused["statusKind"] == "error" and kept == before and len(before) > 0}
        result["ok"] = bool(result["made"] and all(result[key]["ok"] for key in ("keyboard", "find_class", "hierarchy", "references", "new_protocol", "remove_protocol"))
                            and all(check["ok"] for check in result["menus"].values()))
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
    finally:
        # what the leg made is removed whatever happened (a throw-away server all the same)
        try:
            for op, args in (("code.removeClass", {"name": names["circle"]}), ("code.removeClass", {"name": names["alone"]}),
                             ("code.removeClass", {"name": names["shape"]}), ("code.removePackage", {"name": package})):
                request_through_client(cdp, op, args)
        except Exception:
            pass
    cdp.drain(0.5)
    try:
        screenshot(cdp, shot_path)
    except Exception:
        pass
    summary["screenshot"] = shot_path
    summary["screenshots"] = shots
    summary["browser_problems"] = problems_of(cdp)
    result["complete"] = True
    try:
        cdp.call("Browser.close")
    except Exception:
        pass
    return summary

SYSTEM_VIEW = """
  (async () => { const s = document.querySelector('mt-system'); %s
                 return JSON.stringify({ data: s.data, shown: s.shown, settings: s.settings,
                                         lastCollection: s.lastCollection,
                                         badges: [...s.querySelectorAll('.mt-system-section')].map((sec) =>
                                           ({ section: sec.dataset.section,
                                              badge: (sec.querySelector('.mt-kind[data-kind="diagnostics"]') || {}).textContent ?? null })) }); })()
"""

def system_view(cdp, refresh=False):
    """The System view: diag.system's last answer (`data`), what the view shows (`shown`: each
    list's rows, the sections shown, the tunables' rows, the steps, Level 0's part, the collect
    line, the compacting button's state, the status), its settings, the last collection's reply
    and each section's badge; refreshed first when `refresh`."""
    return json.loads(cdp.evaluate(SYSTEM_VIEW % ("await s.refresh();" if refresh else ""), await_promise=True))

def open_system(cdp):
    """Clicks the System menu item (DevTools input events) and waits for its view and an answer."""
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"system\"]')")
    wait_until(cdp, "!document.getElementById('view-system').hidden")
    wait_until(cdp, "document.querySelector('mt-system').data !== null", 15.0)

def system_idle(cdp, seconds=30.0):
    """Waits until the System view's status is no longer busy."""
    return wait_until(cdp, "document.querySelector('mt-system .mt-processes-status').dataset.kind !== 'busy'", seconds)

def system_listed(view, section):
    """The rows of one of the view's lists as a dict key -> text."""
    return {row["key"]: row["text"] for row in view["shown"]["lists"].get(section, [])}

def system_tunable(view, name):
    """A tunables row as the view shows it, or None."""
    return next((row for row in view["shown"]["tunables"] if row["name"] == name), None)

def system_collect(cdp, compacting):
    """Presses Collect garbage (compacting or not) for real; waits for its reply and the refresh."""
    button = ".mt-system-compact" if compacting else ".mt-system-collect"
    marker = "true" if compacting else "false"
    cdp.evaluate("(() => { const l = document.querySelector('mt-system .mt-system-collect-line'); l.dataset.compacting = ''; return 'reset'; })()")
    click_element(cdp, "document.querySelector('mt-system %s')" % button)
    wait_until(cdp, "document.querySelector('mt-system .mt-system-collect-line').dataset.compacting === '%s'" % marker, 30.0)
    system_idle(cdp)
    return system_view(cdp)

def system_apply(cdp, name, value):
    """Types `value` into the tunable `name`'s field (an input or a select, with the events typing
    or choosing fires) and presses its Apply for real; waits for the row's result and the refresh."""
    row = "document.querySelector('mt-system tr[data-name=\"%s\"]')" % name
    cdp.evaluate("""
      (() => { const row = %s; const field = row.querySelector('.mt-system-tunable-field');
               const result = row.querySelector('.mt-system-tunable-result');
               result.textContent = ''; result.dataset.kind = 'pending';
               field.focus(); field.value = %s;
               field.dispatchEvent(new Event('input', { bubbles: true }));
               field.dispatchEvent(new Event('change', { bubbles: true })); return 'typed'; })()
    """ % (row, json.dumps(str(value))))
    click_element(cdp, row + ".querySelector('.mt-system-apply')")
    wait_until(cdp, row + ".querySelector('.mt-system-tunable-result').dataset.kind !== 'pending'"
                    " && " + row + ".querySelector('.mt-system-tunable-result').dataset.kind !== 'busy'", 30.0)
    system_idle(cdp)
    return system_view(cdp)

def assess_system_reading(view):
    """The checks of one System view's reading (slice WS-E10.2): the five sections shown, each with
    the diagnostics badge; the options and the heap listed with their words in MiB and the share in
    per cent; the count-up's steps rendered as diag.system lists them; Level 0's part shown exactly
    when the session runs a Level 0 form; the tunables' rows for copyThreads and compaction with
    their values in force. Answers a dict of named Booleans."""
    data = view.get("data") or {}
    options = data.get("options") or {}
    heap = data.get("heap") or {}
    shown = view.get("shown") or {}
    listed_options = system_listed(view, "options")
    listed_heap = system_listed(view, "heap")
    sections = ("options", "heap", "copyThreads", "counts", "tunables")
    badges = {b["section"]: b["badge"] for b in view.get("badges") or []}
    steps = (data.get("copyThreads") or {}).get("steps") or []
    copy = system_tunable(view, "copyThreads")
    compaction = system_tunable(view, "compaction")
    return {
        "sections": all((shown.get("sections") or {}).get(key) is True for key in sections),
        "badges": all(badges.get(key) == "diagnostics" for key in sections),
        "options": (options.get("executor") in ("reference", "parallel") and isinstance(options.get("seed"), int)
                    and isinstance(options.get("copyThreads"), int) and options.get("compaction") in ("auto", "always", "never")
                    and all(key in listed_options for key in ("executor", "seed", "levelZero", "speculationWindow",
                                                             "ledgerCapacities", "mailboxCapacity", "copyThreads",
                                                             "placement", "compaction", "methodCache"))
                    and ("MiB" in listed_options.get("ceilingWords", "") or "MiB" in listed_options.get("fixedWords", ""))),
        "heap": (isinstance(heap.get("liveWords"), int) and isinstance(heap.get("thresholdWords"), int)
                 and "MiB" in listed_heap.get("liveWords", "") and "MiB" in listed_heap.get("thresholdWords", "")
                 and "MiB" in listed_heap.get("touchedWords", "") and listed_heap.get("pauseShare", "").endswith("%")
                 and listed_heap.get("lastMillis", "").endswith("ms")),
        "steps": shown.get("steps") == len(steps),
        "level0": shown.get("levelZero") == (data.get("levelZero") is not None),
        "tunables": (copy is not None and compaction is not None
                     and isinstance(options.get("copyThreads"), int)
                     and copy["value"] == f"{options['copyThreads']:,}"
                     and compaction["value"] == options.get("compaction")),
    }

def system_leg(page_url, shot_path):
    """--system (slice WS-E10.2): the System reporter in one tab — the menu item clicked and reached
    from the keyboard, the sections read, both GC buttons pressed, each tunable applied through its
    row, the view settings kept across a reload; two screenshots (the module docstring)."""
    summary = {"system": {}}
    result = summary["system"]
    cdp = open_tab(page_url)
    checks = {}
    try:
        result["attached"] = attach_wait(cdp)
        open_system(cdp)
        result["menu"] = json.loads(cdp.evaluate(
            "JSON.stringify([...document.querySelectorAll('.mt-menu [role=\"tab\"]')].map((b) => b.dataset.view))"))
        checks["menu"] = "system" in result["menu"] and cdp.evaluate("!document.getElementById('view-system').hidden") is True
        # The keyboard: from the Inspector's item, ArrowRight selects System (a tablist).
        click_element(cdp, "document.querySelector('.mt-menu [data-view=\"inspector\"]')")
        wait_until(cdp, "!document.getElementById('view-inspector').hidden")
        press_key(cdp, "ArrowRight", "ArrowRight", 39, modifiers=0)
        checks["keyboard"] = bool(wait_until(cdp, "!document.getElementById('view-system').hidden"
                                                  " && document.activeElement && document.activeElement.dataset.view === 'system'", 5.0))
        system_idle(cdp)
        first = system_view(cdp, refresh=True)
        reading = assess_system_reading(first)
        result["reading"] = reading
        checks.update({f"reading_{key}": value for key, value in reading.items()})
        options = (first.get("data") or {}).get("options") or {}
        result["options"] = options
        # Collect garbage, pressed for real.
        before = (first.get("data") or {}).get("heap") or {}
        collected = system_collect(cdp, False)
        after = (collected.get("data") or {}).get("heap") or {}
        reply = collected.get("lastCollection") or {}
        result["collect"] = {"reply": reply, "line": collected["shown"]["collectLine"]}
        checks["collect"] = (isinstance(after.get("collections"), int) and after["collections"] >= (before.get("collections") or 0) + 1
                             and reply.get("compacting") is False and isinstance(reply.get("pauseMillis"), (int, float))
                             and set((reply.get("before") or {}).keys()) >= {"liveWords", "carvedWords", "touchedWords"}
                             and "pause" in collected["shown"]["collectLine"] and "MiB" in collected["shown"]["collectLine"]
                             and "words" in collected["shown"]["collectLine"])
        # Collect garbage, compacting: a compaction, unless the session's setting is never.
        if options.get("compaction") == "never":
            checks["compact"] = collected["shown"]["compactDisabled"] and "never" in collected["shown"]["compactTitle"]
        else:
            compacted = system_collect(cdp, True)
            reply = compacted.get("lastCollection") or {}
            heap_after = (compacted.get("data") or {}).get("heap") or {}
            result["compact"] = {"reply": reply, "line": compacted["shown"]["collectLine"]}
            checks["compact"] = (reply.get("compacting") is True and reply.get("compacted") is True
                                 and heap_after.get("compactions", 0) >= after.get("compactions", 0) + 1
                                 and "pause" in compacted["shown"]["collectLine"])
        # The copy threads, through their row.
        view = system_view(cdp, refresh=True)
        copy_row = system_tunable(view, "copyThreads")
        original = ((view.get("data") or {}).get("options") or {}).get("copyThreads")
        result["copy_threads"] = {"row": copy_row, "original": original}
        if copy_row is not None and copy_row["settable"]:
            set_two = system_apply(cdp, "copyThreads", 2)
            two = ((set_two.get("data") or {}).get("options") or {}).get("copyThreads")
            row_two = system_tunable(set_two, "copyThreads")
            back = system_apply(cdp, "copyThreads", original)
            restored = ((back.get("data") or {}).get("options") or {}).get("copyThreads")
            result["copy_threads"].update({"set": two, "row_after_set": row_two, "restored": restored})
            checks["copy_threads"] = (two == 2 and row_two["value"] == "2" and row_two["resultKind"] == "result"
                                      and restored == original)
            # The page refuses 0 itself; the image's own refusal (the review's n9): a count above the
            # processors less one, the row's max, asked through the page's client so that no check of
            # the page stands in the way, then the view refreshed and the count unchanged.
            most = next((t.get("max") for t in ((view.get("data") or {}).get("tunables") or [])
                         if isinstance(t, dict) and t.get("name") == "copyThreads"), None)
            refused_by = None
            if isinstance(most, int) and most < 4096 and most + 1 != original:
                refused_by = request_through_client(cdp, "system.set", {"name": "copyThreads", "value": most + 1})
            refused = system_apply(cdp, "copyThreads", 0)
            row_refused = system_tunable(refused, "copyThreads")
            result["copy_threads"]["refused"] = {"row": row_refused, "image": refused_by}
            checks["copy_threads_refused"] = (row_refused["resultKind"] == "error"
                                              and ((refused.get("data") or {}).get("options") or {}).get("copyThreads") == original
                                              and isinstance(most, int)
                                              and (most >= 4096 or most + 1 == original
                                                   or (refused_by is not None and refused_by.get("error") == "refused"
                                                       and "processors" in (refused_by.get("text") or ""))))
        else:
            # Where a seed must repeat (the reference executor with a Level 0 form): the reason, no Apply.
            checks["copy_threads"] = (copy_row is not None and not copy_row["settable"]
                                      and copy_row["resultKind"] == "reason" and bool(copy_row["result"]))
        # The compaction setting: always and back to auto; then never, taken by the image.
        start_setting = ((view.get("data") or {}).get("options") or {}).get("compaction")
        always = system_apply(cdp, "compaction", "always")
        set_always = ((always.get("data") or {}).get("options") or {}).get("compaction")
        reported = ((always.get("data") or {}).get("compactions") or {}).get("setting")
        auto = system_apply(cdp, "compaction", "auto")
        set_auto = ((auto.get("data") or {}).get("options") or {}).get("compaction")
        result["compaction"] = {"start": start_setting, "always": set_always, "reported": reported, "auto": set_auto}
        checks["compaction"] = set_always == "always" and reported == "always" and set_auto == "auto"
        never = system_apply(cdp, "compaction", "never")
        never_row = system_tunable(never, "compaction")
        set_never = ((never.get("data") or {}).get("options") or {}).get("compaction")
        result["compaction"]["never"] = {"setting": set_never, "row": never_row,
                                         "compactDisabled": never["shown"]["compactDisabled"],
                                         "compactTitle": never["shown"]["compactTitle"]}
        # A fresh server's small heap holds what never from the start would: the image takes never
        # (the review's n9: no "accepted or refused" — its answer is checked), and gives it back.
        checks["never"] = (set_never == "never" and never_row["resultKind"] == "result"
                           and never["shown"]["compactDisabled"] and "never" in never["shown"]["compactTitle"])
        restored = system_apply(cdp, "compaction", start_setting or "auto")
        checks["never_restored"] = (((restored.get("data") or {}).get("options") or {}).get("compaction") == (start_setting or "auto")
                                    and not restored["shown"]["compactDisabled"])
        # The view settings survive a reload: auto-refresh on every 5 s, the count-up's section hidden.
        cdp.evaluate("""
          (() => { const s = document.querySelector('mt-system');
                   const select = s.querySelector('.mt-system-interval'); select.value = '5';
                   select.dispatchEvent(new Event('change', { bubbles: true })); return 'chosen'; })()
        """)
        click_element(cdp, "document.querySelector('mt-system .mt-toolbar .mt-check input')")
        click_element(cdp, "document.querySelector('mt-system .mt-system-show input[data-section=\"copyThreads\"]')")
        result["settings_before"] = json.loads(cdp.evaluate("JSON.stringify(document.querySelector('mt-system').settings)"))
        cdp.call("Page.reload")
        attach_wait(cdp)
        wait_until(cdp, "!document.getElementById('view-system').hidden && document.querySelector('mt-system').data !== null", 15.0)
        system_idle(cdp)
        reloaded = system_view(cdp)
        result["settings_after"] = reloaded["settings"]
        checks["settings"] = (reloaded["settings"].get("auto") is True and reloaded["settings"].get("interval") == 5
                              and (reloaded["settings"].get("sections") or {}).get("copyThreads") is False
                              and reloaded["shown"]["sections"].get("copyThreads") is False
                              and reloaded["shown"]["sections"].get("heap") is True
                              and reloaded["settings"] == result["settings_before"])
        # Back to the defaults for the screenshots: auto-refresh off, every section shown.
        click_element(cdp, "document.querySelector('mt-system .mt-toolbar .mt-check input')")
        click_element(cdp, "document.querySelector('mt-system .mt-system-show input[data-section=\"copyThreads\"]')")
        system_collect(cdp, False)
        cdp.evaluate("document.querySelector('mt-system .mt-processes-body').scrollTop = 0")
        screenshot(cdp, shot_path)
        cdp.evaluate("document.querySelector('mt-system .mt-system-section[data-section=\"tunables\"]').scrollIntoView({block: 'start'})")
        tunables_shot = re.sub(r"\.png$", "", shot_path) + "-tunables.png"
        screenshot(cdp, tunables_shot)
        result["screenshots"] = [shot_path, tunables_shot]
        result["checks"] = checks
        result["complete"] = True
        result["ok"] = all(checks.values())
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["checks"] = checks
        result["ok"] = False
        try:
            screenshot(cdp, shot_path)
        except Exception:
            pass
    cdp.drain(0.5)
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(cdp)
    try:
        cdp.call("Browser.close")
    except Exception:
        pass
    return summary

# --wait: an evaluation that waits at its error (D243, D267) --------------------------------------

# The page's own sentences, as web/mt-workspace.js, web/app.js and web/mt-inspector.js write them.
WAIT_LEAD = "The evaluation waits at this error. Choose how it goes on:"
WAIT_NOT_RUN = "Not run: this evaluation still waits at its error. Choose first how it goes on:"
WAIT_NOT_CONNECTED = "Not connected to the image. It waits at most %d seconds for this page to come back; then the evaluation gives up."
WAIT_AWAY = "Nobody chose while this page was away, so the evaluation gave up."
WAIT_OBJECT_REFUSED = "Not taken. This session no longer holds that object: it keeps the 64 that it gave the page last."
WAIT_BORROWS = "While it waits, what it has lent to its parallel activities stays with them: anybody else who uses it gets the error AccessSuspended."
WAIT_LOST = "The evaluation's answer did not reach this page"
WAIT_TOO_OFTEN = "The evaluation has waited at 20 errors, the most that one may: it ended here."  # the image's note
WAIT_TIME_UP = "Nobody chose in time, so the evaluation gave up."
WAIT_BANNER = "An evaluation waits at its error"
WAIT_BANNER_TIME_UP = "The waiting evaluation gave up."
WAIT_REFUSED = "Not taken. Type a number, such as 42, or a text in single quotes, such as 'a text'. Nothing is evaluated here."
WAIT_ELSEWHERE = "Not run: an evaluation waits at its error in the Workspace. Choose there how it goes on."
WAIT_INSPECTOR = "An evaluation waits at its error in the Workspace: it holds this session's objects, so none can be read until it has gone on."
WAIT_CHOICES = "document.querySelector('mt-workspace .mt-workspace-wait')"
WAIT_BOX = "document.querySelector('mt-workspace .mt-workspace-waitbox input')"
# An evaluation with everything there is to choose but the message sent again.
WAIT_SOURCE = "| ratio |\nratio := [ [ 6 / 0 ] withRestart: #useValue report: 'Use another value' do: [ :each | each ] ]\n\twithRestart: #skip report: 'Answer nothing' do: [ nil ].\nratio"

def wait_view(cdp):
    """The workspace as somebody sees it while an evaluation waits, and once it has ended: the status
    line, the stack, the sentence under it, the rows of choices in their order, the time left, the box,
    the boxes (top and left) of the editor and of the controls, the banner and the focus."""
    return json.loads(cdp.evaluate("""
      (() => { const ws = document.querySelector('mt-workspace'); const st = ws.querySelector('.mt-workspace-status');
               const choices = ws.querySelector('.mt-workspace-wait'); const banner = document.getElementById('wait-banner');
               const place = (el) => { const r = el.getBoundingClientRect(); return [Math.round(r.left), Math.round(r.top)]; };
               const active = document.activeElement;
               return JSON.stringify({ status: st.textContent, kind: st.dataset.kind, stack: ws.stack.length,
                 lead: ws.querySelector('.mt-workspace-wait-lead').textContent,
                 shown: !choices.hidden, disabled: choices.disabled, busy: ws.dataset.busy, readOnly: ws.querySelector('textarea').readOnly,
                 box: ws.querySelector('.mt-workspace-waitbox input').checked,
                 rows: [...choices.querySelectorAll('.mt-workspace-choice')].map((row) => ({ choice: row.dataset.choice, restart: row.dataset.restart ?? null,
                   buttons: [...row.querySelectorAll('button')].map((b) => b.textContent), fields: row.querySelectorAll('input').length,
                   refusal: row.querySelector('.mt-workspace-choice-refusal').textContent })),
                 time: choices.querySelector('.mt-workspace-wait-note:not([hidden]) .mt-workspace-wait-time')?.textContent ?? null,
                 notes: [...choices.querySelectorAll('.mt-workspace-wait-note')].map((each) => each.textContent),
                 view: document.querySelector('.mt-menu [aria-selected="true"]').dataset.view,
                 places: [ws.querySelector('textarea'), ...choices.querySelectorAll('button, input')].map(place),
                 banner: banner.hidden ? null : banner.querySelector('.mt-wait-banner-text').textContent,
                 bannerTime: banner.querySelector('.mt-wait-banner-time').textContent,
                 focus: active === document.body ? null : active.className || active.tagName.toLowerCase(),
                 text: ws.querySelector('textarea').value }); })()
    """))

def wait_opens(cdp, seconds=10.0):
    """Waits until the workspace shows an evaluation that waits; answers its view."""
    wait_until(cdp, f"!{WAIT_CHOICES}.hidden && !{WAIT_CHOICES}.disabled", seconds)
    return wait_view(cdp)

def wait_ends(cdp, seconds=10.0):
    """Waits until the evaluation has ended; answers the workspace's view."""
    wait_until(cdp, f"{WAIT_CHOICES}.hidden && document.querySelector('mt-workspace').dataset.busy === 'false' "
                    "&& document.querySelector('mt-workspace .mt-workspace-status').dataset.kind !== 'busy'", seconds)
    return wait_view(cdp)

def wait_refused(cdp, choice, seconds=5.0):
    """Waits until the row `choice` says why its choice is refused, or the evaluation has gone on; answers
    the view and that text."""
    row = f"{WAIT_CHOICES}.querySelector('[data-choice=\"{choice}\"] .mt-workspace-choice-refusal')"
    wait_until(cdp, f"{WAIT_CHOICES}.hidden || ({row}?.textContent ?? '') !== ''", seconds)
    view = wait_view(cdp)
    return view, next((each["refusal"] for each in view["rows"] if each["choice"] == choice), None)

def wait_give_up(cdp):
    """Ends the evaluation if it still waits."""
    if wait_view(cdp)["shown"]:
        click_element(cdp, wait_control("giveUp"))
        wait_ends(cdp)

def wait_evaluate(cdp, source, how="Do it"):
    """Puts source into the workspace, selected, and presses the button `how` with a real click."""
    show_workspace(cdp)
    set_workspace_text(cdp, source, 0, len(source))
    click_element(cdp, f"[...document.querySelectorAll('mt-workspace .mt-toolbar button')].find((b) => b.textContent === {json.dumps(how)})")

def wait_control(choice, restart=None, index=0, what="button"):
    """A button or a field of a row of choices, as a JavaScript expression."""
    named = "" if restart is None else f'[data-restart="{restart}"]'
    return f"{WAIT_CHOICES}.querySelectorAll('.mt-workspace-choice[data-choice=\"{choice}\"]{named} {what}')[{index}]"

def wait_type(cdp, text, choice, restart=None, index=0):
    """Clicks a row's field and types `text` in place of what it holds."""
    field = wait_control(choice, restart, index, "input")
    click_element(cdp, field)
    cdp.evaluate(f"{field}.select(); 'selected'")
    cdp.call("Input.insertText", text=text)

def press_plain(cdp, key, keycode, text=None, modifiers=0):
    """A key press as typing sends it, with the character it writes."""
    extra = {"text": text} if text else {}
    cdp.call("Input.dispatchKeyEvent", type="keyDown", key=key, code=key, windowsVirtualKeyCode=keycode, modifiers=modifiers, **extra)
    cdp.call("Input.dispatchKeyEvent", type="keyUp", key=key, code=key, windowsVirtualKeyCode=keycode, modifiers=modifiers)

def frames_of(cdp, name="Network.webSocketFrameSent"):
    """The protocol's messages this page has sent (or, with the other event's name, received) since
    Network.enable, in order."""
    cdp.drain(0.1)
    out = []
    for event in cdp.events:
        if event["method"] == name:
            try:
                out.append(json.loads(event["params"]["response"]["payloadData"]))
            except ValueError:
                pass
    return out

def sockets_of(cdp):
    """The WebSockets that this page has opened since Network.enable, each as its server's address."""
    cdp.drain(0.1)
    return [event["params"]["url"].split("/ws")[0] for event in cdp.events if event["method"] == "Network.webSocketCreated"]

def seconds_left(text):
    """The seconds of a time shown as 9:58 or 1:02:05."""
    total = 0
    for part in (text or "0").split(":"):
        total = 60 * total + int(part)
    return total

def wait_reached(cdp):
    """Whether every control of the workspace can be brought under the pointer, and nothing in it is
    wider than its place: what a narrow window must keep (the main menu is wider than 400 pixels)."""
    return json.loads(cdp.evaluate("""
      (() => { const ws = document.querySelector('mt-workspace'); const out = { missed: [] };
               for (const el of ws.querySelectorAll('.mt-toolbar button, .mt-workspace-waitbox input, .mt-workspace-wait button, .mt-workspace-wait input')) {
                 el.scrollIntoView({ block: 'nearest' });
                 const r = el.getBoundingClientRect(); const hit = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
                 if (hit !== el && !el.contains(hit)) { out.missed.push(el.textContent || el.type); }
               }
               out.wider = [document.querySelector('main'), ws].filter((el) => el.scrollWidth > el.clientWidth + 1).map((el) => el.tagName);
               ws.scrollTop = 0; out.ok = out.missed.length === 0 && out.wider.length === 0;
               return JSON.stringify(out); })()
    """))

def wait_choices_steps(cdp, out):
    """--wait's choices: a wrong entry, a number, a text, the Inspector's object, restarts with none, one
    and two arguments, giving up, and two waits in one evaluation."""
    # the wrong entry is refused beside its field, the wait goes on, and nothing moves under the pointer
    wait_evaluate(cdp, "1 + (6 / 0)")
    before = wait_opens(cdp)
    wait_type(cdp, "3 + 4", "value")
    click_element(cdp, wait_control("value"))
    refused, _ = wait_refused(cdp, "value")
    out["refused"] = {"refusal": refused["rows"][0]["refusal"], "focus": refused["focus"],
                      "ok": refused["rows"][0]["refusal"] == WAIT_REFUSED and refused["shown"] and not refused["disabled"]
                            and refused["lead"] == WAIT_LEAD and refused["places"][:3] == before["places"][:3]
                            and refused["focus"] == "mt-workspace-choice-field"}
    wait_type(cdp, "41", "value")
    click_element(cdp, wait_control("value"))
    ended = wait_ends(cdp)
    out["number"] = {"view": ended, "ok": ended["status"] == "42" and ended["kind"] == "result" and ended["stack"] == 0
                                                          and ended["lead"] == "" and not ended["shown"]}
    wait_evaluate(cdp, "(6 / 0) size")
    wait_opens(cdp)
    wait_type(cdp, "'it''s'", "value")
    press_plain(cdp, "Enter", 13, "\r")
    ended = wait_ends(cdp)
    out["text"] = {"status": ended["status"], "ok": ended["status"] == "4"}
    # the object that is open in the Inspector
    inspect_in_workspace(cdp, "OrderedCollection new add: 3; add: 4; yourself")
    wait_evaluate(cdp, "(6 / 0) size")
    opened = wait_opens(cdp)
    click_element(cdp, wait_control("object"))
    ended = wait_ends(cdp)
    out["object"] = {"rows": opened["rows"], "status": ended["status"],
                     "ok": [row["buttons"][0] for row in opened["rows"]] == ["Go on with this value", "Go on with the Inspector's object, an OrderedCollection", "Give up"]
                           and ended["status"] == "2"}
    # restarts, innermost first, with their arguments
    wait_evaluate(cdp, WAIT_SOURCE)
    opened = wait_opens(cdp)
    order = [(row["choice"], row["restart"], row["buttons"][0], row["fields"]) for row in opened["rows"]]
    wait_type(cdp, "2.5", "restart", "useValue")
    click_element(cdp, wait_control("restart", "useValue"))
    ended = wait_ends(cdp)
    out["restart_argument"] = {"order": order, "status": ended["status"],
                               "ok": order == [("restart", "useValue", "Use another value", 1), ("restart", "skip", "Answer nothing", 0),
                                               ("value", None, "Go on with this value", 1),
                                               ("object", None, "Go on with the Inspector's object, an OrderedCollection", 0), ("giveUp", None, "Give up", 0)]
                                     and ended["status"] == "2.5"}
    wait_evaluate(cdp, WAIT_SOURCE)
    wait_opens(cdp)
    click_element(cdp, wait_control("restart", "skip"))
    ended = wait_ends(cdp)
    out["restart"] = {"status": ended["status"], "ok": ended["status"] == "nil" and ended["kind"] == "result"}
    wait_evaluate(cdp, "[ 6 / 0 ] withRestart: #between do: [ :low :high | low + high ]")
    opened = wait_opens(cdp)
    wait_type(cdp, "3", "restart", "between", 0)
    wait_type(cdp, "4", "restart", "between", 1)
    click_element(cdp, wait_control("restart", "between"))
    ended = wait_ends(cdp)
    out["restart_two"] = {"row": opened["rows"][0], "status": ended["status"],
                          "ok": opened["rows"][0]["fields"] == 2 and opened["rows"][0]["buttons"] == ["between"] and ended["status"] == "7"}
    # two waits in one evaluation, in the same place
    wait_evaluate(cdp, "| low high | low := 1 / 0. high := 2 / 0. low * high")
    first = wait_opens(cdp)
    wait_type(cdp, "6", "value")
    press_plain(cdp, "Enter", 13, "\r")
    wait_until(cdp, f"{WAIT_CHOICES}.querySelector('input')?.value === '' && !{WAIT_CHOICES}.disabled", 5.0)
    second = wait_view(cdp)
    wait_type(cdp, "7", "value")
    press_plain(cdp, "Enter", 13, "\r")
    ended = wait_ends(cdp)
    out["two_waits"] = {"focus": second["focus"], "status": ended["status"],
                        "ok": second["shown"] and second["places"] == first["places"] and second["focus"] == "mt-workspace-wait-lead"
                              and ended["status"] == "42" and ended["places"][0] == first["places"][0]}
    # giving up is the failure of today
    wait_evaluate(cdp, "6 / 0")
    wait_opens(cdp)
    click_element(cdp, wait_control("giveUp"))
    ended = wait_ends(cdp)
    out["give_up"] = {"view": ended, "ok": ended["status"] == "division by zero" and ended["kind"] == "error" and ended["stack"] > 0
                                           and ended["lead"] == "" and not ended["shown"]}

def wait_purposes_steps(cdp, out):
    """--wait's Print it and Inspect it, which do with the end what they always do, and a reload, which
    shows the wait again and still knows what was asked for."""
    wait_evaluate(cdp, "10 + (6 / 0)", "Print it")
    wait_opens(cdp)
    wait_type(cdp, "5", "value")
    click_element(cdp, wait_control("value"))
    ended = wait_ends(cdp)
    out["print_it"] = {"text": ended["text"], "ok": ended["text"] == "10 + (6 / 0) 15"}
    text = "OrderedCollection new add: (6 / 0); yourself"
    wait_evaluate(cdp, text, "Inspect it")
    before = wait_opens(cdp)
    cdp.call("Page.reload")
    attach_wait(cdp)
    show_workspace(cdp)
    after = wait_opens(cdp)
    wait_type(cdp, "8", "value")
    click_element(cdp, wait_control("value"))
    opened = wait_until(cdp, "!document.getElementById('view-inspector').hidden && document.querySelector('mt-inspector').state === 'shown'"
                             " && document.querySelector('mt-inspector').object.printString.includes('8')", 10.0)
    out["reload"] = {"after": after, "opened": bool(opened),
                     "ok": after["status"] == before["status"] and after["stack"] == before["stack"] and after["box"] is True
                           and [row["buttons"] for row in after["rows"]] == [row["buttons"] for row in before["rows"]]
                           and after["text"] == text and seconds_left(after["time"]) <= seconds_left(before["time"]) and bool(opened)}

# Keeps the page's sockets where a check can cut one, as a lost connection does: window.mtCut(). With
# window.mtOffline none opens; with window.mtLoseReply the reply to the next choice is lost with its
# connection; and window.mtGraceMillis is what the page is told of how long the image waits for it, in
# place of a minute.
KEEP_SOCKETS = """
  (() => { const Real = window.WebSocket; window.mtSockets = [];
           window.mtCut = () => { const socket = window.mtSockets.at(-1); socket.close(); socket.dispatchEvent(new CloseEvent('close')); };
           window.WebSocket = class extends Real {
             constructor(...args) {
               if (window.mtOffline) {
                 const dead = new EventTarget(); dead.close = () => {};
                 setTimeout(() => dead.dispatchEvent(new CloseEvent('close')), 20);
                 return dead;
               }
               super(...args); window.mtSockets.push(this);
               this.addEventListener('message', (event) => {
                 if (event.mtTold) { return; }
                 const message = JSON.parse(event.data);
                 if (window.mtLoseReply && message.id === this.mtChoice) { window.mtLoseReply = false; event.stopImmediatePropagation(); window.mtCut(); return; }
                 if (window.mtGraceMillis && message.event === 'session.attached') {
                   event.stopImmediatePropagation(); message.data.graceMillis = window.mtGraceMillis;
                   const told = new MessageEvent('message', { data: JSON.stringify(message) }); told.mtTold = true; this.dispatchEvent(told);
                 } });
             }
             send(data) { const message = JSON.parse(data); if (message.op === 'eval.choose') { this.mtChoice = message.id; } super.send(data); } }; })()
"""

def wait_going_on_steps(cdp, out):
    """--wait's evaluation that runs on for a while after the choice, busy as ever and in the same place;
    and a connection that is lost while it waits, after which the wait is there again."""
    wait_evaluate(cdp, f"| until failed | failed := 6 / 0. {hold('until', 1500)}. failed")
    opened = wait_opens(cdp)
    wait_type(cdp, "9", "value")
    click_element(cdp, wait_control("value"))
    running = wait_until(cdp, "document.querySelector('mt-workspace .mt-workspace-status').textContent === 'Evaluating'", 5.0)
    busy, view = workspace_busy(cdp), wait_view(cdp)
    ended = wait_ends(cdp)
    out["goes_on"] = {"busy": busy, "lead": view["lead"], "status": ended["status"],
                      "ok": bool(running) and assess_busy(busy) and not view["shown"] and view["lead"] == "" and view["stack"] == 0
                            and view["places"][0] == opened["places"][0] and ended["status"] == "9" and ended["stack"] == 0}
    wait_evaluate(cdp, "1 + (6 / 0)")
    before = wait_opens(cdp)
    lost = json.loads(cdp.evaluate("""
      new Promise((resolve) => { const socket = window.mtSockets.at(-1); const ws = document.querySelector('mt-workspace');
        socket.addEventListener('close', () => setTimeout(() => resolve(JSON.stringify({
          disabled: ws.querySelector('.mt-workspace-wait').disabled, lead: ws.querySelector('.mt-workspace-wait-lead').textContent })), 0));
        socket.close(); })
    """, await_promise=True))
    after = wait_opens(cdp)
    wait_type(cdp, "2", "value")
    click_element(cdp, wait_control("value"))
    ended = wait_ends(cdp)
    out["reconnected"] = {"lost": lost, "after": after["lead"], "status": ended["status"],
                          "ok": lost["disabled"] and lost["lead"] == WAIT_NOT_CONNECTED % 60 and after["lead"] == WAIT_LEAD
                                and after["places"] == before["places"] and ended["status"] == "3"}

def close_socket(cdp, attached=False):
    """Closes the page's connection; with `attached` waits until the next one has the session."""
    cdp.evaluate("""
      (async () => { const { client } = await import('/web/app.js');
                     const event = new Promise((resolve) => { const off = client.events.on(%s, () => { off(); resolve('told'); }); });
                     window.mtCut(); return event; })()
    """ % json.dumps("session.attached" if attached else "client.state"), await_promise=True)

def wait_leave(cdp, page_url, seconds):
    """Leaves the page for `seconds` and comes back to it, attached to its session again, in the Workspace."""
    cdp.call("Page.navigate", url="about:blank")
    time.sleep(seconds)
    cdp.call("Page.navigate", url=page_url)
    attach_wait(cdp)
    show_workspace(cdp)

def focused_as_read(cdp):
    """What a screen reader is given for the element that has the focus: its name, which it reads as the
    focus comes, and how its changes are read out as well: 'polite' for a status line, None for not at all."""
    for node in cdp.call("Accessibility.getFullAXTree")["nodes"]:
        properties = {each["name"]: each["value"].get("value") for each in node.get("properties", [])}
        if properties.get("focused") and node.get("role", {}).get("value") != "RootWebArea":
            return {"name": node.get("name", {}).get("value"), "live": properties.get("live")}
    return None

def wait_next_key_steps(cdp, out):
    """--wait's keys around the end: Tab after a value leads to the button that sends it and not past it to
    Give up; Shift-Tab and a key after the end replace nothing, and what they write can be undone; the
    shortcuts work where the end has put the focus; and what stands there is read out once."""
    cdp.evaluate("document.querySelector('mt-inspector').releaseObject()", await_promise=True)  # no object is offered
    wait_evaluate(cdp, "1 + (6 / 0)")
    opened = wait_opens(cdp)
    wait_type(cdp, "5", "value")
    press_plain(cdp, "Tab", 9)
    reached = cdp.evaluate("document.activeElement.textContent")
    press_plain(cdp, "Enter", 13, "\r")
    ended = wait_ends(cdp)
    out["value_tab_return"] = {"rows": [row["choice"] for row in opened["rows"]], "reached": reached, "status": ended["status"],
                               "ok": [row["choice"] for row in opened["rows"]] == ["value", "giveUp"] and reached == "Go on with this value"
                                     and ended["status"] == "6"}
    out["read_once"] = {"done": focused_as_read(cdp)}
    press_key(cdp, "d", "KeyD", 68)
    again = wait_opens(cdp, 3.0)
    out["shortcut_after"] = {"shown": again["shown"], "ok": again["shown"] and again["lead"] == WAIT_LEAD}
    wait_give_up(cdp)
    wait_evaluate(cdp, "10 + (6 / 0)", "Print it")
    wait_opens(cdp)
    wait_type(cdp, "5", "value")
    press_plain(cdp, "Enter", 13, "\r")
    printed = wait_ends(cdp)
    out["read_once"]["printed"] = focused_as_read(cdp)
    source = "| rate |\nrate := 6 / 0.\nrate + 1"
    run_doit(cdp, "Smalltalk at: #EvaluationWaitSeconds put: 2")
    try:
        wait_evaluate(cdp, source)
        wait_opens(cdp)
        wait_type(cdp, "5", "value")
        wait_ends(cdp)
    finally:
        out["read_once"]["time_up"] = focused_as_read(cdp)
        press_plain(cdp, "Tab", 9, modifiers=8)
        press_plain(cdp, "Enter", 13, "\r")
        written = wait_view(cdp)
        cdp.call("Input.dispatchKeyEvent", type="keyDown", key="z", code="KeyZ", windowsVirtualKeyCode=90, modifiers=4, commands=["undo"])
        undone = wait_view(cdp)
        run_doit(cdp, "Smalltalk at: #EvaluationWaitSeconds put: 600")
    out["shift_tab_return"] = {"focus": written["focus"], "text": written["text"], "undone": undone["text"],
                               "ok": written["focus"] == "mt-workspace-text" and written["text"] == source + "\n" and undone["text"] == source}
    read = out["read_once"]
    read["ok"] = (read["done"] == {"name": "6", "live": None} and printed["text"] == "10 + (6 / 0) 15"
                  and read["printed"] == {"name": "15 — printed in the text", "live": None}
                  and read["time_up"] == {"name": f"division by zero {WAIT_TIME_UP}", "live": None})

def wait_keystroke_steps(cdp, out):
    """--wait's end while somebody types: the keys that were meant for a field, or a Return pressed twice,
    change nothing in the editor, whose evaluated text is still selected; nor does the end of an Inspect it
    take the class editor from under somebody who writes there."""
    source = "| rate |\nrate := 6 / 0.\nrate + 1"
    wait_evaluate(cdp, source)
    wait_opens(cdp)
    wait_type(cdp, "5", "value")
    press_plain(cdp, "Enter", 13, "\r")
    ended = wait_ends(cdp)
    press_plain(cdp, "Enter", 13, "\r")
    cdp.call("Input.insertText", text="typed")
    after = wait_view(cdp)
    out["return_twice"] = {"status": ended["status"], "focus": ended["focus"], "text": after["text"],
                           "ok": ended["status"] == "6" and ended["focus"] == "mt-workspace-status" and after["text"] == source}
    wait_evaluate(cdp, source, "Print it")
    wait_opens(cdp)
    wait_type(cdp, "5", "value")
    press_plain(cdp, "Enter", 13, "\r")
    wait_ends(cdp)
    press_plain(cdp, "Enter", 13, "\r")
    after = wait_view(cdp)
    out["return_twice_printed"] = {"text": after["text"], "ok": after["text"] == source + " 6"}
    run_doit(cdp, "Smalltalk at: #EvaluationWaitSeconds put: 2")
    try:
        wait_evaluate(cdp, source)
        wait_opens(cdp)
        wait_type(cdp, "'half a", "value")
        wait_ends(cdp)
        cdp.call("Input.insertText", text=" text'")
        typing = wait_view(cdp)
        # the focus in the editor, which is closed to the keys while the evaluation waits
        wait_evaluate(cdp, source)
        wait_opens(cdp)
        cdp.evaluate("document.querySelector('mt-workspace textarea').focus(); 'focused'")
        wait_ends(cdp)
        cdp.call("Input.insertText", text="x")
        editor = wait_view(cdp)
    finally:
        run_doit(cdp, "Smalltalk at: #EvaluationWaitSeconds put: 600")
    out["typed_at_the_end"] = {"texts": [typing["text"], editor["text"]], "lead": typing["lead"],
                               "ok": typing["text"] == source and editor["text"] == source and typing["lead"] == WAIT_TIME_UP}
    wait_evaluate(cdp, f"| until rate | rate := 6 / 0. {hold('until', 2500)}. OrderedCollection with: rate", "Inspect it")
    wait_opens(cdp)
    wait_type(cdp, "77", "value")
    click_element(cdp, wait_control("value"))
    open_browser_on(cdp, "Web-Tools", "ToolSessionEditFixture")
    header = "document.querySelector('mt-browser .mt-browser-header')"
    wait_until(cdp, f"{SHOWN_HEADER}.includes('#ToolSessionEditFixture')")
    cdp.evaluate(f"{header}.focus(); {header}.setSelectionRange(0, 0); 'focused'")
    cdp.call("Input.insertText", text="before ")
    running = cdp.evaluate("document.querySelector('mt-workspace').dataset.busy")
    wait_until(cdp, "document.querySelector('mt-workspace').dataset.busy === 'false'", 10.0)
    wait_until(cdp, "document.querySelector('mt-inspector').object?.printString.includes('77')", 10.0)
    cdp.call("Input.insertText", text="after ")
    after = {"view": wait_view(cdp)["view"], "text": cdp.evaluate(f"{header}.value.slice(0, 13)"), "status": workspace_status(cdp)["result"]}
    out["class_editor"] = {"running": running, "after": after,
                           "ok": running == "true" and after["view"] == "browser" and after["text"] == "before after " and "77" in after["status"]}
    show_browser(cdp)
    click_element(cdp, pane_button("classpane", "Revert"))

def wait_away_steps(cdp, out):
    """--wait's lost connection, for longer than the image waits (which the page is told is 2 s), and a lost
    reply to a choice, in a page that was reloaded during the wait: neither leaves the workspace closed."""
    cdp.evaluate("window.mtGraceMillis = 2000; 'told'")
    close_socket(cdp, attached=True)
    wait_evaluate(cdp, "1 + (6 / 0)")
    wait_opens(cdp)
    cdp.evaluate("window.mtOffline = true; 'offline'")
    close_socket(cdp)
    wait_until(cdp, f"{WAIT_CHOICES}.disabled", 5.0)
    lost = wait_view(cdp)
    gone = wait_until(cdp, f"{WAIT_CHOICES}.hidden", 6.0)
    ended = wait_view(cdp)
    cdp.evaluate("window.mtOffline = false; window.mtGraceMillis = 0; 'online'")
    back = wait_opens(cdp, 25.0)  # the image has waited on: it was told nothing of the 2 s
    wait_type(cdp, "2", "value")
    click_element(cdp, wait_control("value"))
    after = wait_ends(cdp)
    out["away"] = {"lost": lost, "ended": ended, "back": back["time"], "status": after["status"],
                   "ok": lost["lead"] == WAIT_NOT_CONNECTED % 2 and lost["time"] is None and lost["bannerTime"] == "" and bool(gone)
                         and ended["lead"] == WAIT_AWAY and ended["status"] == "division by zero" and ended["stack"] > 0
                         and not ended["readOnly"] and ended["busy"] == "false" and back["shown"] and after["status"].startswith("3 ")}
    wait_evaluate(cdp, "1 + (6 / 0)")
    wait_opens(cdp)
    cdp.call("Page.reload")
    attach_wait(cdp)
    show_workspace(cdp)
    wait_opens(cdp)
    wait_type(cdp, "2", "value")
    cdp.evaluate("window.mtLoseReply = true; 'the next reply is lost'")
    click_element(cdp, wait_control("value"))
    wait_until(cdp, "document.querySelector('mt-workspace .mt-workspace-status').dataset.kind === 'busy'", 5.0)
    ended = wait_ends(cdp)
    after = run_doit(cdp, "3 + 4")
    out["lost_reply"] = {"status": ended["status"], "after": after, "ok": ended["status"].startswith(WAIT_LOST) and ended["lead"] == "" and after["result"] == "7"}
    # a choice under way as the connection is lost: the evaluation fails later, and not for want of a choice
    wait_evaluate(cdp, f"| until rate | rate := 6 / 0. {hold('until', 200)}. Error signal: 'no ink'. rate")
    wait_opens(cdp)
    wait_type(cdp, "2", "value")
    cdp.evaluate(f"{wait_control('value', what='input')}.form.requestSubmit(); window.mtCut(); 'sent and cut'")
    wait_until(cdp, "document.querySelector('mt-workspace .mt-workspace-status').textContent.includes('no ink')", 10.0)
    ended = wait_view(cdp)
    out["chosen_and_lost"] = {"view": ended, "ok": "no ink" in ended["status"] and ended["kind"] == "error" and ended["lead"] == ""}

def wait_purpose_after_steps(cdp, page_url, out):
    """--wait's Print it and Inspect it after another tab had the session, and where the error came, the first
    or the next one, while the page was away: they still do what they were pressed for."""
    checks = {}
    for how, source, expected in (("Print it", "20 + (6 / 0)", "20 + (6 / 0) 25"), ("Inspect it", "OrderedCollection with: (6 / 0)", "5")):
        wait_evaluate(cdp, source, how)
        wait_opens(cdp)
        copy = duplicate_tab(cdp)
        attach_wait(copy)
        cdp.call("Page.bringToFront")
        wait_until(cdp, "!document.getElementById('session-notice').hidden", 5.0)
        click_element(cdp, "document.getElementById('session-back')")
        wait_opens(cdp)
        wait_type(cdp, "5", "value")
        click_element(cdp, wait_control("value"))
        checks["taken back, " + how] = wait_purpose_done(cdp, how, expected)
        copy.call("Page.close")
        cdp.call("Page.bringToFront")
    for how, source, expected in ((
            "Print it", f"| until | {hold('until', 400)}. 20 + (6 / 0)", " 25"),
            ("Inspect it", f"| until | {hold('until', 400)}. OrderedCollection with: (6 / 0)", "5")):
        wait_evaluate(cdp, source, how)
        wait_leave(cdp, page_url, 1.0)
        wait_opens(cdp)
        wait_type(cdp, "5", "value")
        click_element(cdp, wait_control("value"))
        checks["away at the error, " + how] = wait_purpose_done(cdp, how, source + expected if how == "Print it" else expected)
    wait_evaluate(cdp, f"| until first | first := 6 / 0. {hold('until', 400)}. OrderedCollection with: first with: (7 / 0)", "Inspect it")
    wait_opens(cdp)
    wait_type(cdp, "3", "value")
    click_element(cdp, wait_control("value"))
    wait_leave(cdp, page_url, 1.0)
    wait_opens(cdp)
    wait_type(cdp, "99", "value")
    click_element(cdp, wait_control("value"))
    checks["away at the next error, Inspect it"] = wait_purpose_done(cdp, "Inspect it", "99")
    out["purpose_after"] = {"checks": checks, "ok": all(check["ok"] for check in checks.values())}

def wait_purpose_done(cdp, how, expected):
    """Whether Print it's result has come into the text, or Inspect it's has opened in the Inspector."""
    if how == "Print it":
        wait_ends(cdp)
        text = wait_view(cdp)["text"]
        return {"text": text, "ok": text == expected}
    opened = wait_until(cdp, "!document.getElementById('view-inspector').hidden && document.querySelector('mt-inspector').state === 'shown'"
                             f" && document.querySelector('mt-inspector').object.printString.includes({json.dumps(expected)})", 10.0)
    return {"opened": bool(opened), "ok": bool(opened)}

def wait_bounds_steps(cdp, out):
    """--wait's bounds and what a program's texts may hold: twenty waits, an error of 20,000 characters,
    markup, loans, a double click, an empty entry, and an object that the session has dropped."""
    def chosen():
        return [frame["args"] for frame in frames_of(cdp) if frame.get("op") == "eval.choose"]
    wait_evaluate(cdp, "1 to: 30 do: [ :each | each / 0 ]")
    for count in range(20):
        wait_until(cdp, f"!{WAIT_CHOICES}.hidden && !{WAIT_CHOICES}.disabled && {WAIT_CHOICES}.querySelector('input').value === ''", 5.0)
        cdp.evaluate(f"(() => {{ const field = {wait_control('value', what='input')}; field.value = '1'; field.form.requestSubmit(); return 'chosen'; }})()")
    ended = wait_ends(cdp)
    out["twenty_waits"] = {"lead": ended["lead"], "ok": ended["lead"] == WAIT_TOO_OFTEN and ended["kind"] == "error"}
    markup = "<img src=x onerror=window.mtRun=1><b>bold</b>"
    wait_evaluate(cdp, "[ Error signal: (String streamContents: [ :out | 20000 timesRepeat: [ out nextPut: $x ] ]) ]"
                       f" withRestart: #plain report: '{markup}' do: [ #plain ]")
    opened = wait_opens(cdp)
    made = cdp.evaluate("document.querySelectorAll('mt-workspace img, mt-workspace b').length + (window.mtRun ?? 0)")
    out["long_and_marked"] = {"length": len(opened["status"]), "places": opened["places"], "buttons": opened["rows"][0]["buttons"], "made": made,
                              "ok": len(opened["status"]) > 10000 and opened["places"][-1][1] < 700 and opened["rows"][0]["buttons"] == [markup]
                                    and made == 0 and WAIT_BORROWS not in opened["notes"]}
    click_element(cdp, wait_control("giveUp"))
    wait_ends(cdp)
    wait_evaluate(cdp, "EvaluationWaitTest lendingWhileItFails")
    opened = wait_opens(cdp)
    out["borrows"] = {"notes": opened["notes"], "ok": WAIT_BORROWS in opened["notes"]}
    click_element(cdp, wait_control("giveUp"))
    wait_ends(cdp)
    # a double click whose second half meets the next wait's button in the same place
    wait_evaluate(cdp, "| skip | skip := [ :each | [ each / 0 ] withRestart: #skip report: 'Skip it' do: [ each ] ]. { skip value: 1. skip value: 2 }")
    wait_opens(cdp)
    before = len(chosen())
    click_element(cdp, wait_control("restart", "skip"))
    wait_until(cdp, f"document.activeElement === document.querySelector('mt-workspace .mt-workspace-wait-lead') && !{WAIT_CHOICES}.disabled", 5.0)
    click_element(cdp, wait_control("restart", "skip"), count=2)
    cdp.drain(0.4)
    doubled = {"chosen": len(chosen()) - before, "shown": wait_view(cdp)["shown"]}
    if doubled["shown"]:
        click_element(cdp, wait_control("restart", "skip"))
    ended = wait_ends(cdp)
    out["double_click"] = {"doubled": doubled, "status": ended["status"], "ok": doubled == {"chosen": 1, "shown": True} and "(1 2)" in ended["status"]}
    # nothing typed is nothing sent in its place
    wait_evaluate(cdp, "(6 / 0) printString")
    wait_opens(cdp)
    click_element(cdp, wait_control("value"))
    empty, refusal = wait_refused(cdp, "value")
    sources = chosen()[-1].get("sources")
    wait_give_up(cdp)
    out["empty_entry"] = {"sources": sources, "ok": sources == [""] and empty["shown"] and refusal == WAIT_REFUSED}
    # an object that is open in the Inspector and that the session, which keeps 64, holds no longer
    inspect_in_workspace(cdp, "OrderedCollection new add: 3; yourself")
    cdp.evaluate("""
      (async () => { const { client } = await import('/web/app.js');
                     for (let i = 0; i < 66; i += 1) { await client.request('eval.evaluate', { source: 'OrderedCollection new' }); } return 'dropped'; })()
    """, await_promise=True)
    wait_evaluate(cdp, "(6 / 0) size")
    wait_opens(cdp)
    click_element(cdp, wait_control("object"))
    refused, refusal = wait_refused(cdp, "object")
    wait_give_up(cdp)
    out["dropped_object"] = {"refusal": refusal, "ok": refusal == WAIT_OBJECT_REFUSED and refused["shown"]}

def wait_ends_steps(cdp, other, out):
    """--wait's ends without a choice: the time, seen in the Workspace and from another view, and a
    cancel from another tab."""
    limit = "Smalltalk at: #EvaluationWaitSeconds put: %d"
    run_doit(cdp, limit % 2)
    try:
        wait_evaluate(cdp, "6 / 0")
        opened = wait_opens(cdp)
        ended = wait_ends(cdp)
        out["time_up"] = {"opened": opened["time"], "view": ended,
                          "ok": seconds_left(opened["time"]) <= 2 and ended["lead"] == WAIT_TIME_UP and ended["status"] == "division by zero"
                                and ended["kind"] == "error" and ended["stack"] > 0 and not ended["readOnly"]
                                and ended["places"][0] == opened["places"][0]}
        wait_evaluate(cdp, "6 / 0")
        wait_opens(cdp)
        click_element(cdp, "document.querySelector('.mt-menu [data-view=\"processes\"]')")
        waiting = wait_view(cdp)
        wait_until(cdp, f"document.querySelector('.mt-wait-banner-text').textContent === {json.dumps(WAIT_BANNER_TIME_UP)}", 5.0)
        told = wait_view(cdp)
        click_element(cdp, "document.getElementById('wait-go')")
        back = wait_view(cdp)
        out["time_up_elsewhere"] = {"waiting": waiting["banner"], "told": told["banner"], "back": back["lead"],
                                    "focus": back["focus"],
                                    "ok": waiting["banner"] == WAIT_BANNER and told["banner"] == WAIT_BANNER_TIME_UP and told["bannerTime"] == ""
                                          and back["banner"] is None and back["lead"] == WAIT_TIME_UP and back["focus"] == "mt-workspace-wait-lead"}
        # a page whose workspace loads after the evaluation has ended shows the end all the same
        wait_evaluate(cdp, "6 / 0")
        wait_opens(cdp)
        cdp.call("Fetch.enable", patterns=[{"urlPattern": "*/mt-workspace.js"}])
        cdp.call("Page.reload")
        wait_until(cdp, ATTACHED_STATUS, 15.0)
        cdp.evaluate("import('/web/app.js').then((app) => { window.mtClient = app.client; }); 'imported'")
        over = wait_until(cdp, "window.mtClient && window.mtClient.waiting === null && !window.mtClient.evaluating", 10.0)
        late = cdp.evaluate("customElements.get('mt-workspace') === undefined")
        for event in [e for e in cdp.events if e["method"] == "Fetch.requestPaused"]:
            cdp.call("Fetch.continueRequest", requestId=event["params"]["requestId"])
        cdp.call("Fetch.disable")
        attach_wait(cdp)
        show_workspace(cdp)
        ended = wait_view(cdp)
        out["late_page"] = {"over": bool(over), "late": late, "view": ended,
                            "ok": bool(over) and late and ended["status"] == "division by zero" and ended["stack"] > 0 and ended["lead"] == WAIT_TIME_UP}
    finally:
        run_doit(cdp, limit % 600)
    wait_evaluate(cdp, "6 / 0")
    wait_opens(cdp)
    number = session_number(cdp)
    rows = (request_through_client(other, "server.evaluations", {}).get("result") or {}).get("evaluations") or []
    pid = next((row["pid"] for row in rows if row["session"] == number), None)
    answer = request_through_client(other, "server.cancelEvaluation", {"pid": pid})
    ended = cancelled_in(cdp)
    out["cancelled"] = {"answer": answer, "status": ended["status"], "ok": answer.get("result") is True and "cancelled" in ended["status"] and assess_idle(ended)}

def wait_method_steps(cdp, suffix, out, shot):
    """--wait's missing method: written in the Browser while the evaluation waits, the banner leading back,
    and the message sent again; what needs the evaluator meanwhile says why it doesn't run."""
    selector = f"browserWait{suffix}"
    source = f"ToolSessionEditFixture new {selector}"
    wait_evaluate(cdp, source)
    opened = wait_opens(cdp)
    out["missing"] = {"status": opened["status"], "rows": opened["rows"],
                      "ok": selector in opened["status"] and [row["choice"] for row in opened["rows"]] == ["value", "sendAgain", "giveUp"]}
    # Do it, pressed again, says why it doesn't run and leads to the choices; no request leaves the page
    sent = len(frames_of(cdp))
    click_element(cdp, "[...document.querySelectorAll('mt-workspace .mt-toolbar button')].find((b) => b.textContent === 'Do it')")
    pressed = wait_view(cdp)
    out["not_run"] = {"lead": pressed["lead"], "focus": pressed["focus"],
                      "ok": pressed["lead"] == WAIT_NOT_RUN and pressed["focus"] == "mt-workspace-wait-lead" and len(frames_of(cdp)) == sent}
    # the Inspector and the Regions view say why they can't show the session's objects
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"inspector\"]')")
    inspector = cdp.evaluate("document.querySelector('mt-inspector .mt-processes-status').textContent")
    click_element(cdp, "document.querySelector('.mt-menu [data-view=\"regions\"]')")
    regions = wait_until(cdp, "(() => { const p = [...document.querySelectorAll('mt-regions p')].find((each) => !each.hidden && each.textContent.includes('waits at its error')); return p ? p.textContent : null; })()", 5.0)
    out["elsewhere"] = {"inspector": inspector, "regions": regions, "ok": inspector == WAIT_INSPECTOR and bool(regions)}
    # the browser of classes works: the method is written there
    open_browser_on(cdp, "Web-Tools", "ToolSessionEditFixture")
    choose_menu(cdp, "selectors", "New method…")
    wait_until(cdp, "document.querySelector('mt-browser').editing !== null && !document.querySelector('mt-browser .mt-browser-editor').hidden")
    set_editor(cdp, "3 + 4", select_all=True)
    press_key(cdp, "d", "KeyD", 68)
    wait_until(cdp, "document.querySelector('mt-browser .mt-browser-status').dataset.kind === 'error'", 5.0)
    told = cdp.evaluate("document.querySelector('mt-browser .mt-browser-status').textContent")
    set_editor(cdp, f"{selector}\n\t^ #written")
    click_element(cdp, browser_button("Save"))
    browser_idle(cdp, f"document.querySelector('mt-browser').selection.selector === {json.dumps(selector)}", 15.0)
    banner = wait_view(cdp)
    screenshot(cdp, shot)
    click_element(cdp, "document.getElementById('wait-go')")
    back = wait_view(cdp)
    click_element(cdp, wait_control("sendAgain"))
    ended = wait_ends(cdp)
    out["send_again"] = {"told": told, "banner": [banner["banner"], banner["bannerTime"]], "back": [back["focus"], back["banner"]], "status": ended["status"],
                         "ok": told == WAIT_ELSEWHERE and banner["banner"] == WAIT_BANNER and seconds_left(banner["bannerTime"].split(" ")[0]) > 500
                               and back["focus"] == "mt-workspace-wait-lead" and back["banner"] is None and ended["status"] == "#written"}

def wait_keyboard_steps(cdp, out):
    """--wait by the keyboard alone: the box, the evaluation, the choices in their order, a value typed and
    sent by Enter, and the focus on the status line at the end."""
    focus = "document.activeElement.textContent.trim() || document.activeElement.getAttribute('aria-label') || ''"
    show_workspace(cdp)
    set_workspace_text(cdp, WAIT_SOURCE, 0, len(WAIT_SOURCE))
    press_plain(cdp, "Tab", 9, modifiers=8)
    held = [cdp.evaluate(f"document.activeElement === {WAIT_BOX}"), cdp.evaluate(f"{WAIT_BOX}.checked")]
    press_plain(cdp, " ", 32, " ")
    held.append(cdp.evaluate(f"{WAIT_BOX}.checked"))
    press_plain(cdp, " ", 32, " ")
    held.append(cdp.evaluate(f"{WAIT_BOX}.checked"))
    press_plain(cdp, "Tab", 9)
    cdp.evaluate("document.activeElement.select(); 'selected'")
    press_key(cdp, "d", "KeyD", 68)
    wait_opens(cdp)
    path = []
    for _ in range(12):
        press_plain(cdp, "Tab", 9)
        path.append(cdp.evaluate(focus))
        if path[-1] == "Give up":
            break
    reached = [each for each in path if each]
    for _ in range(12):
        if cdp.evaluate(f"document.activeElement === {wait_control('value', what='input')}"):
            break
        press_plain(cdp, "Tab", 9, modifiers=8)
    cdp.call("Input.insertText", text="12")
    press_plain(cdp, "Enter", 13, "\r")
    ended = wait_ends(cdp)
    names = ["Argument of “Use another value”: a number, or a text in single quotes", "Use another value", "Answer nothing",
             "The value to go on with: a number, or a text in single quotes", "Go on with this value"]
    places = [reached.index(name) if name in reached else -1 for name in names + ["Give up"]]
    out["keyboard"] = {"box": held, "path": reached, "status": ended["status"], "focus": ended["focus"],
                       "ok": held == [True, True, False, True] and -1 not in places and places == sorted(places) and ended["status"] == "12"
                             and ended["focus"] == "mt-workspace-status"}

def wait_look_steps(cdp, out, shot_path):
    """--wait's look: every control within reach at 1,280 and at 400 pixels, nothing moving as the time
    runs, no request a second, and the waiting state photographed light and dark."""
    stem, ext = os.path.splitext(shot_path)
    ext = ext or ".png"
    shots, reached = [], {}
    size = json.loads(cdp.evaluate("JSON.stringify([window.innerWidth, window.innerHeight])"))
    try:
        for width in (1280, 400):
            cdp.call("Emulation.setDeviceMetricsOverride", width=width, height=800, deviceScaleFactor=1, mobile=False)
            wait_until(cdp, f"window.innerWidth === {width}", 5.0)
            wait_evaluate(cdp, WAIT_SOURCE)
            first = wait_opens(cdp)
            sent = len(frames_of(cdp))
            wait_until(cdp, f"{WAIT_CHOICES}.querySelector('.mt-workspace-wait-time').textContent !== {json.dumps(first['time'])}", 5.0)
            time.sleep(1.2)
            later = wait_view(cdp)
            reached[str(width)] = {"times": [first["time"], later["time"]], "reach": wait_reached(cdp), "sent": len(frames_of(cdp)) - sent,
                                   "moved": later["places"] != first["places"]}
            wait_type(cdp, "some text", "value")
            click_element(cdp, wait_control("value"))
            wait_refused(cdp, "value")
            for scheme in ("light", "dark"):
                cdp.call("Emulation.setEmulatedMedia", features=[{"name": "prefers-color-scheme", "value": scheme}])
                shots.append(f"{stem}-{scheme}-{width}{ext}")
                screenshot(cdp, shots[-1])
            cdp.call("Emulation.setEmulatedMedia", features=[])
            click_element(cdp, wait_control("giveUp"))
            wait_ends(cdp)
    finally:
        resize_viewport(cdp, size)
    out["look"] = {"widths": reached, "screenshots": shots,
                   "ok": all(each["reach"]["ok"] and each["sent"] == 0 and not each["moved"]
                             and 1 <= seconds_left(each["times"][0]) - seconds_left(each["times"][1]) <= 4 for each in reached.values())}

def wait_leg(page_url, shot_path):
    """--wait (D243, D267): with "Wait at errors" an evaluation waits at its error until somebody chooses
    how it goes on; without it nothing on the page or the wire is different."""
    summary = {"wait": {}}
    result = summary["wait"]
    stem, ext = os.path.splitext(shot_path)
    first = open_tab(page_url)
    second = open_tab(page_url)
    try:
        attach_wait(first)
        attach_wait(second)
        first.call("Page.bringToFront")
        first.call("Network.enable")
        # 1. without the box: the request, the reply and the page as they were
        wait_evaluate(first, "6 / 0")
        plain = wait_ends(first)
        asked = [frame["args"] for frame in frames_of(first) if frame.get("op") == "eval.evaluate"]
        extra = [frame for frame in frames_of(first, "Network.webSocketFrameReceived")
                 if frame.get("event") == "eval.waiting" or "waiting" in (frame.get("result") or {} if isinstance(frame.get("result"), dict) else {})]
        room = first.evaluate("document.querySelector('mt-workspace').dataset.room ?? null")
        result["without"] = {"asked": asked, "extra": extra, "view": plain,
                             "ok": asked == [{"source": "6 / 0", "purpose": "do"}] and not extra and plain["box"] is False and not plain["shown"]
                                   and plain["lead"] == "" and plain["status"] == "division by zero" and plain["stack"] > 0 and room is None
                                   and "waitAtErrors" not in (first.evaluate("sessionStorage.getItem('manytalk.workspace')") or "")}
        # 2. with it
        click_element(first, WAIT_BOX)
        wait_evaluate(first, "6 / 0")
        opened = wait_opens(first)
        asked = [frame["args"] for frame in frames_of(first) if frame.get("op") == "eval.evaluate"]
        click_element(first, wait_control("giveUp"))
        ended = wait_ends(first)
        result["with"] = {"asked": asked[-1], "view": opened,
                          "ok": asked[-1] == {"source": "6 / 0", "purpose": "do", "waitAtError": True} and opened["status"] == plain["status"]
                                and opened["stack"] == plain["stack"] and opened["lead"] == WAIT_LEAD and opened["busy"] == "false" and opened["readOnly"]
                                and 590 <= seconds_left(opened["time"]) <= 600 and (ended["status"], ended["stack"]) == (plain["status"], plain["stack"])}
        wait_choices_steps(first, result)
        first.call("Page.addScriptToEvaluateOnNewDocument", source=KEEP_SOCKETS)
        wait_purposes_steps(first, result)  # reloads the page
        wait_going_on_steps(first, result)
        wait_next_key_steps(first, result)
        wait_keystroke_steps(first, result)
        wait_away_steps(first, result)
        wait_purpose_after_steps(first, page_url, result)
        wait_bounds_steps(first, result)
        wait_ends_steps(first, second, result)
        wait_method_steps(first, str(int(time.time())), result, f"{stem}-browser{ext or '.png'}")
        wait_keyboard_steps(first, result)
        wait_look_steps(first, result, shot_path)
        # the box taken away again
        click_element(first, WAIT_BOX)
        after = run_doit(first, "6 / 0")
        result["without_again"] = {"status": after, "ok": after == {"result": "division by zero", "kind": "error"} and not wait_view(first)["shown"]}
        result["ok"] = all(part["ok"] for part in result.values() if isinstance(part, dict))
    except Exception as e:  # keep going: the screenshot and the log are the diagnosis
        result["error"] = str(e)
        result["ok"] = False
        try:
            result["view_at_the_error"] = wait_view(first)
        except Exception:
            pass
    first.drain(0.5)
    second.drain(0.5)
    try:
        screenshot(first, shot_path)
    except Exception:
        pass
    summary["screenshot"] = shot_path
    summary["browser_problems"] = problems_of(first) + problems_of(second)
    try:
        second.call("Browser.close")
    except Exception:
        pass
    return summary

def devtools_port_in_use():
    """Whether something listens on the DevTools port already (another check's browser)."""
    try:
        with socket.create_connection(("127.0.0.1", PORT), timeout=1):
            return True
    except OSError:
        return False

DISK_FILE = "Web-Tools/ToolSessionEditFixture.class.st"

def disk_state(cdp):
    """The browser's bar of files changed on disk and its Load from disk dialog (mt-browser's disk)."""
    return json.loads(cdp.evaluate("JSON.stringify(document.querySelector('mt-browser').disk)"))

def disk_package_text(package, requires, comment):
    """A package.st as a hand edit may write it (slice WS-K45): the comment, then the header with its
    name and requirements as quoted symbols."""
    listed = ", ".join(f"#'{each}'" for each in requires)
    return f'"{comment}"\nPackage {{\n\t#name : #\'{package}\',\n\t#requires : [ {listed} ]\n}}\n'

def load_from_disk_once(cdp):
    """Load from disk… and Load, by real clicks; answers the dialog's state before Load and the
    status after it, the dialog closed or not."""
    click_element(cdp, "[...document.querySelectorAll('mt-browser .mt-browser-disk button')].find(b => b.textContent === 'Load from disk…')")
    wait_until(cdp, "(() => { const d = document.querySelector('mt-browser').disk.dialog; return d.open && d.files.length > 0; })()", 15.0)
    before = disk_state(cdp)
    previous = cdp.evaluate("document.querySelector('mt-browser .mt-browser-status').textContent")
    click_element(cdp, "[...document.querySelectorAll('mt-browser .mt-browser-load button')].find(b => b.textContent === 'Load')")
    wait_until(cdp, "(() => { const t = document.querySelector('mt-browser .mt-browser-status').textContent; "
                    f"return t.startsWith('Loaded from disk') && t !== {json.dumps(previous)}; }})()", 20.0)
    browser_idle(cdp)
    return before, cdp.evaluate("document.querySelector('mt-browser .mt-browser-status').textContent")

def disk_package_steps(cdp, root, suffix):
    """--disk's package.st (slice WS-K45): a package defined through the page's client, its package.st
    written into the scratch directory; edited on disk — a comment and a requirement more —, noticed
    by the bar, taken in by Load from disk… as the package's redefinition; then one naming a package
    the image does not hold, refused with the manager's text and left untaken; the file put back.
    Answers the step's report, ok when every part held."""
    out = {}
    package = f"BrowserDisk{suffix}"
    rel = f"{package}/package.st"
    path = os.path.join(root, package, "package.st")
    made = request_through_client(cdp, "code.definePackage", {"name": package, "requires": ["Kernel-Objects"], "comment": "The disk leg's package."})
    out["defined"] = {"answer": made, "ok": rel in ((made.get("result") or {}).get("written") or []) and os.path.isfile(path)}
    taken = disk_package_text(package, ["Kernel-Objects", "Kernel-Collections"], "Edited on disk.")
    with open(path, "w", encoding="utf-8", newline="") as handle:
        handle.write(taken)
    shown = wait_until(cdp, f"document.querySelector('mt-browser').disk.text.includes({json.dumps(rel)})", 20.0)
    state = disk_state(cdp)
    before, status = load_from_disk_once(cdp)
    targets = [t for f in before["dialog"]["files"] for t in f["targets"]]
    closed = wait_until(cdp, "!document.querySelector('mt-browser').disk.dialog.open", 10.0)
    record = request_through_client(cdp, "code.package", {"name": package}).get("result") or {}
    out["taken_in"] = {"bar": state["text"], "targets": targets, "status": status,
                       "record": {"requires": record.get("requires"), "comment": record.get("comment")},
                       "ok": bool(shown) and f"package {package}" in state["text"]
                             and any(t["key"] == f"package {package}" and t["state"] == "disk" for t in targets)
                             and f"{rel}: taken in" in status and bool(closed)
                             and record.get("requires") == ["Kernel-Objects", "Kernel-Collections"] and record.get("comment") == "Edited on disk."}
    unknown = f"No-Such-Package-{suffix}"
    with open(path, "w", encoding="utf-8", newline="") as handle:
        handle.write(disk_package_text(package, ["Kernel-Objects", unknown], "Edited on disk."))
    wait_until(cdp, f"document.querySelector('mt-browser').disk.text.includes({json.dumps(rel)})", 20.0)
    _, status = load_from_disk_once(cdp)
    still = disk_state(cdp)
    record = request_through_client(cdp, "code.package", {"name": package}).get("result") or {}
    out["refused"] = {"status": status, "dialog": still["dialog"]["status"],
                      "ok": f"package {package}: refused: the package #{package} would require the unknown package #'{unknown}'" in status
                            and still["dialog"]["open"] and record.get("requires") == ["Kernel-Objects", "Kernel-Collections"]}
    click_element(cdp, "[...document.querySelectorAll('mt-browser .mt-browser-load button')].find(b => b.textContent === 'Cancel')")
    # the file put back as the image took it in: nothing differs on disk any more (code.diskChanges),
    # and the bar is hidden again
    with open(path, "w", encoding="utf-8", newline="") as handle:
        handle.write(taken)
    files = (request_through_client(cdp, "code.diskChanges", {}).get("result") or {}).get("files")
    # the file's return is announced since the review of slice WS-K45 (6): the bar goes
    hidden = wait_until(cdp, "!document.querySelector('mt-browser').disk.shown", 20.0)
    out["put_back"] = {"files": files, "hidden": bool(hidden), "ok": files == [] and bool(hidden)}
    out["ok"] = all(part["ok"] for part in out.values())
    return out

def disk_warning_steps(cdp, path):
    """--disk's step before the last: a method of the file is saved and then removed in the page while nothing can be written
    into its folder. The image keeps both changes, and the page goes on saying that the file was not written."""
    if os.name == "nt":
        return {"ok": True, "note": "not run on Windows, where a folder's mode keeps nobody from writing"}
    out = {}
    folder = os.path.dirname(path)
    mode = os.stat(folder).st_mode
    source = "original\n\t^ #inThePage"
    os.chmod(folder, 0o555)
    try:
        set_editor(cdp, source)
        click_element(cdp, browser_button("Save"))
        browser_idle(cdp, f"!document.querySelector('mt-browser').isDirty && document.querySelector('mt-browser').editing?.source === {json.dumps(source)}", 15.0)
        saved = editor_state(cdp)
        cdp.evaluate("window.confirm = () => true; 'accepted'")
        choose_menu(cdp, "selectors", "Remove method…")
        browser_idle(cdp, "document.querySelector('mt-browser').selection.selector === null && document.querySelector('mt-browser').editing === null", 15.0)
        removed = editor_state(cdp)
    finally:
        os.chmod(folder, mode)
    for name, state in (("saved", saved), ("removed", removed)):
        out[name] = {"status": state["status"], "warnings": state["warnings"],
                     "ok": any(DISK_FILE + " was not written" in text for text in state["warnings"])}
    with open(path, encoding="utf-8") as handle:
        out["kept"] = {"ok": "inThePage" not in handle.read()}
    out["ok"] = all(part["ok"] for part in out.values())
    return out

def disk_variable_steps(cdp, root, suffix):
    """--disk's new instance variable (§28.3, D274): with a sources directory Save writes the class's
    file, and its status line names it, after the sentence that no object of the class exists yet.
    (Without one, --edit's variable_leg, the change stays in the image and the line names no file.)"""
    package, klass = f"BrowserDisk{suffix}", f"BrowserDiskAccount{suffix}"
    rel = f"{package}/{klass}.class.st"
    defined = request_through_client(cdp, "code.defineClass", {"package": package, "definition": variable_header(klass, package, ["owner"])})
    if defined.get("error"):
        return {"defined": defined, "ok": False}
    refresh_browser(cdp)
    select_in_browser(cdp, "packages", package)
    select_in_browser(cdp, "classes", klass)
    wait_until(cdp, f"{SHOWN_HEADER}.includes('#name : #{klass}')", 10.0)
    hear_gaps(cdp)
    set_class_pane(cdp, variable_header(klass, package, ["owner", "currency"]))
    click_element(cdp, pane_button("classpane", "Save"))
    browser_idle(cdp, heard_status(f"Saved {klass}: "), 20.0)
    status = class_state(cdp)["status"]
    with open(os.path.join(root, package, f"{klass}.class.st"), encoding="utf-8") as handle:
        text = handle.read()
    return {"status": status, "file": text,
            "ok": own_status(status, heard_gaps(cdp), f"Saved {klass}: currency is new; no object of it exists yet") and f"wrote {rel}" in status
                  and "'currency'" in text}

def load_button(label):
    return f"[...document.querySelectorAll('mt-browser .mt-browser-load button')].find((b) => b.offsetParent !== null && b.textContent === {json.dumps(label)})"

def press_load(cdp, text=None):
    """Presses the dialog's Load, opened before where it isn't open, and waits until a question says `text`, or with None
    for the end; the question, or what the status line and the dialog say."""
    if not disk_state(cdp)["dialog"]["open"]:
        click_element(cdp, "[...document.querySelectorAll('mt-browser .mt-browser-disk button')].find(b => b.textContent === 'Load from disk…')")
        wait_until(cdp, "(() => { const d = document.querySelector('mt-browser').disk.dialog; return d.open && d.files.length > 0; })()", 15.0)
    cdp.evaluate("document.querySelector('mt-browser .mt-browser-status').textContent = ''; 'cleared'")
    click_element(cdp, load_button("Load"))
    return load_goes_on(cdp, text)

def load_goes_on(cdp, text=None):
    """What press_load answers, after an answer to one of its questions."""
    if text is not None:
        wait_until(cdp, f"!{LOAD_QUESTION}.hidden && {LOAD_QUESTION}.textContent.includes({json.dumps(text)})", 20.0)
        return question_state(cdp, LOAD_QUESTION)
    wait_until(cdp, "(() => { const t = document.querySelector('mt-browser .mt-browser-status').textContent; const d = document.querySelector('mt-browser').disk.dialog;"
                    " return t.startsWith('Loaded from disk') || (d.open && d.status.startsWith('Nothing was loaded')); })()", 20.0)
    browser_idle(cdp)
    state = disk_state(cdp)
    return {"status": cdp.evaluate("document.querySelector('mt-browser .mt-browser-status').textContent"), "dialog": state["dialog"], "bar": state["text"], "shown": state["shown"]}

def disk_header_steps(cdp, root, suffix, shot_path):
    """--disk's headers that would take values away (§28.3, D274): what Save asks is asked before a file is taken in."""
    out = {}
    made = class_with_objects(cdp, f"Disk{suffix}", ["owner", "ceiling"], ["fee\n\t^ ceiling * 2"], ["interest\n\t^ ceiling * rate"])
    package, klass, lower = made["package"], made["klass"], made["lower"]
    other = f"BrowserDiskNote{suffix}"
    request_through_client(cdp, "code.defineClass", {"package": package, "definition": variable_header(other, package, ["size", "text"])})
    note = (request_through_client(cdp, "eval.evaluate", {"source": f"{other} new instVarNamed: 'size' put: 7; yourself"}).get("result") or {}).get("object")
    path = lambda name: os.path.join(root, package, f"{name}.class.st")
    read = lambda name: open(path(name), encoding="utf-8").read()
    def write(name, old, new):
        text = read(name)
        if old not in text:
            raise RuntimeError(f"{name}'s file has no {old!r}: {text}")
        with open(path(name), "w", encoding="utf-8", newline="") as handle:
            handle.write(text.replace(old, new))
        wait_until(cdp, f"document.querySelector('mt-browser').disk.text.includes({json.dumps(name)})", 20.0)
    variables = lambda name: evaluate_through_client(cdp, f"{name} instanceVariableNames inject: '' into: [ :all :each | all , ' ' , each asString ]").strip("' ")
    size = lambda: evaluate_through_client(cdp, "[ :each | each instVarNamed: 'size' ]", [note])
    first, second = f"{package}/{klass}.class.st", f"{package}/{other}.class.st"
    names, values = f"Is limit the new name of ceiling?", "1 object has a value in size. Remove it, and the value is gone."
    try:
        write(klass, "'ceiling'", "'limit'")
        write(klass, "^ ceiling * 2", "^ limit * 3")
        write(other, "'size', ", "")
        # 1. both cancelled: nothing is loaded, and both are listed as before
        asked = press_load(cdp, names)
        screenshot(cdp, shot_path)
        out["asked"] = {"question": asked, "screenshot": shot_path,
                        "ok": asked["text"] == [f"{first} changes the variables of {klass}.", names,
                                                f"1 method uses ceiling and gets the new name too, in its file as well: {lower} >> interest."]
                              and asked["buttons"] == ["Yes, its values stay", "No, remove ceiling and add limit", "Cancel"]}
        answer_question(cdp, "Cancel", LOAD_QUESTION)
        asked = load_goes_on(cdp, values)
        out["values"] = {"question": asked, "ok": asked["text"] == [f"{second} changes the variables of {other}.", values] and asked["buttons"] == ["Remove", "Cancel"] and asked["focus"] == "Cancel"}
        press_key(cdp, "Escape", "Escape", 27, modifiers=0)
        end = load_goes_on(cdp)
        out["cancel"] = dict(end, variables=[variables(klass), variables(other)],
                             ok=end["dialog"]["open"] and end["dialog"]["status"] == f"Nothing was loaded: {first}, {second} stay as the image has them."
                                and first in end["bar"] and second in end["bar"] and [variables(klass), variables(other)] == ["owner ceiling", "size text"])
        # 2. the one with Yes, the other cancelled
        press_load(cdp, names)
        answer_question(cdp, "Yes, its values stay", LOAD_QUESTION)
        load_goes_on(cdp, values)
        answer_question(cdp, "Cancel", LOAD_QUESTION)
        end = load_goes_on(cdp)
        out["yes"] = dict(end, objects=variables_of(cdp, made, ["owner", "limit"]), file=read(lower),
                          sources=[" ".join(method_source_of(cdp, name, selector).get("source", "").split()) for name, selector in ((klass, "fee"), (lower, "interest"))])
        out["yes"]["ok"] = (f"{first}: taken in" in end["status"] and f"{second}: not loaded" in end["status"] and f"{klass}: ceiling is called limit now in 3 objects" in end["status"]
                            and f"wrote {package}/{lower}.class.st" in end["status"] and not end["dialog"]["open"] and first not in end["bar"] and second in end["bar"]
                            and out["yes"]["objects"] == "5 7, nil nil, 5 7" and out["yes"]["sources"] == ["fee ^ limit * 3", "interest ^ limit * rate"]
                            and "^ limit * rate" in out["yes"]["file"] and size() == "7")
        # 3. Remove
        press_load(cdp, values)
        answer_question(cdp, "Remove", LOAD_QUESTION)
        end = load_goes_on(cdp)
        hidden = wait_until(cdp, "!document.querySelector('mt-browser').disk.shown", 20.0)
        out["removed"] = dict(end, variables=variables(other), ok=f"{other}: 1 object no longer has size" in end["status"] and variables(other) == "text" and bool(hidden))
        # 4. nobody has a value: no question; and No, which asks about the values after it
        write(other, "\t#instVars : [ 'text' ],\n", "")
        end = press_load(cdp)
        out["unasked"] = dict(end, variables=variables(other), ok=f"{other}: 1 object no longer has text" in end["status"] and variables(other) == "")
        write(klass, "'limit'", "'most'")
        write(klass, "^ limit * 3", "^ 3")
        write(lower, "^ limit * rate", "^ rate")
        press_load(cdp, "Is most the new name of limit?")
        answer_question(cdp, "No, remove limit and add most", LOAD_QUESTION)
        asked = load_goes_on(cdp, "2 objects have a value in limit.")
        answer_question(cdp, "Remove", LOAD_QUESTION)
        end = load_goes_on(cdp)
        out["no"] = dict(end, question=asked, objects=variables_of(cdp, made, ["owner", "most"]))
        out["no"]["ok"] = "limit is gone" in end["status"] and out["no"]["objects"] == "5 nil, nil nil, 5 nil" and asked["buttons"] == ["Remove", "Cancel"]
        out["ok"] = all(step["ok"] for step in list(out.values()))
    finally:
        request_through_client(cdp, "inspect.release", {"ref": note})
        request_through_client(cdp, "code.removeClass", {"name": other})
        remove_what_was_made(cdp, made)
    return out

def disk_leg(page_url, shot_path):
    """--disk (ADR-035 K.7, K.8; slice WS-MV5): a file changed on disk, noticed by the page and taken in
    with Load from disk… — see the module documentation."""
    summary = {"disk": {}}
    result = summary["disk"]
    root = os.environ.get("MT_DISK_DIR")
    if not root or not os.path.isfile(os.path.join(root, DISK_FILE)):
        result.update({"ok": True, "complete": False, "note": "MT_DISK_DIR names no directory with " + DISK_FILE})
        return summary
    path = os.path.join(root, DISK_FILE)
    cdp = open_tab(page_url)
    result["state"] = wait_connected(cdp)
    try:
        show_browser(cdp)
        wait_until(cdp, "Number(document.querySelector('mt-browser .mt-list[data-list=\"packages\"]').dataset.count) > 0", 15.0)
        result["before"] = {"ok": not disk_state(cdp)["shown"]}
        with open(path, encoding="utf-8") as handle:
            text = handle.read()
        if "^ #original" not in text:
            raise RuntimeError(f"{DISK_FILE} holds no ^ #original")
        with open(path, "w", encoding="utf-8", newline="") as handle:
            handle.write(text.replace("^ #original", "^ #fromDisk", 1))
        shown = wait_until(cdp, "document.querySelector('mt-browser').disk.shown", 20.0)
        state = disk_state(cdp)
        result["noticed"] = {"text": state["text"], "ok": bool(shown) and DISK_FILE in state["text"]
                             and "ToolSessionEditFixture >> original" in state["text"]}
        wait_until(cdp, "document.querySelector('mt-changes').shown.some((each) => each.kind === 'methodOnDisk')", 10.0)
        listed = json.loads(cdp.evaluate("JSON.stringify(document.querySelector('mt-changes').shown.find((each) => each.kind === 'methodOnDisk') ?? {})"))
        result["listed"] = {"label": listed.get("label"), "ok": listed.get("label") == change_subject(listed) == "ToolSessionEditFixture >> original"}
        click_element(cdp, "[...document.querySelectorAll('mt-browser .mt-browser-disk button')].find(b => b.textContent === 'Load from disk…')")
        wait_until(cdp, "(() => { const d = document.querySelector('mt-browser').disk.dialog; return d.open && d.files.length > 0; })()", 15.0)
        state = disk_state(cdp)
        targets = [t for f in state["dialog"]["files"] for t in f["targets"]]
        diff = cdp.evaluate("document.querySelector('mt-browser .mt-browser-load-diff')?.textContent ?? ''")
        result["dialog"] = {"targets": targets, "ok": any(t["key"] == "ToolSessionEditFixture >> original" and t["state"] == "disk"
                                                          for t in targets) and "#fromDisk" in diff}
        stem, ext = os.path.splitext(shot_path)
        screenshot(cdp, f"{stem}-dialog{ext or '.png'}")
        click_element(cdp, "[...document.querySelectorAll('mt-browser .mt-browser-load button')].find(b => b.textContent === 'Load')")
        closed = wait_until(cdp, "(() => { const d = document.querySelector('mt-browser').disk; return !d.dialog.open && !d.shown; })()", 20.0)
        status = cdp.evaluate("document.querySelector('mt-browser .mt-browser-status').textContent")
        result["loaded"] = {"status": status, "ok": bool(closed) and "taken in" in status}
        select_in_browser(cdp, "packages", "Web-Tools")
        select_in_browser(cdp, "classes", "ToolSessionEditFixture")
        select_in_browser(cdp, "protocols", "fixture")
        select_in_browser(cdp, "selectors", "original")
        pane = browser_pane(cdp)
        result["browsed"] = {"text": pane["text"], "ok": "#fromDisk" in (pane["text"] or "")}
        # since slice WS-K45: a package.st changed on disk, taken in and refused
        suffix = str(int(time.time()))
        result["package"] = disk_package_steps(cdp, root, suffix)
        screenshot(cdp, shot_path)
        result["warnings"] = disk_warning_steps(cdp, path)
        result["variable"] = disk_variable_steps(cdp, root, suffix)
        screenshot(cdp, shot_path)
        result["header"] = disk_header_steps(cdp, root, suffix, f"{stem}-question{ext or '.png'}")
        result["ok"] = all(result[key]["ok"] for key in ("before", "noticed", "listed", "dialog", "loaded", "browsed", "package", "warnings", "variable", "header"))
        result["complete"] = True
    except Exception as error:  # a step that never came true: the summary says which
        result["ok"] = False
        result["error"] = redact_token(str(error))
    summary["browser_problems"] = problems_of(cdp)
    return summary

# The legs that start servers of their own ---------------------------------------------------------

class Served:
    """A `manytalk serve` of the leg's own, with MT_MANYTALK's binary: started with `options`, its address
    read and never printed, its standard error kept in the file `log` with every token redacted."""

    def __init__(self, options, log):
        self.log = log
        self.error = open(log, "wb")
        self.process = subprocess.Popen([os.environ["MT_MANYTALK"], "serve", *options], cwd=ROOT,
                                        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.error)
        line = proctree.LineReader(self.process.stdout).readline(time.monotonic() + 120.0).decode(errors="replace")
        found = re.match(r"serving (http://127\.0\.0\.1:(\d+)/\?token=[0-9a-f]+)\s*$", line)
        if found is None:
            self.stop()
            raise RuntimeError(f"a server of the leg's own did not start (see {log})")
        self.url, self.port = found.group(1), int(found.group(2))

    def stop(self):
        """A stop line, and this process alone ended if that takes more than ten seconds."""
        if self.process.poll() is None:
            try:
                self.process.stdin.write(b"stop\n")
                self.process.stdin.close()
                self.process.wait(timeout=10)
            except (OSError, subprocess.TimeoutExpired):
                self.process.kill()
                self.process.wait(timeout=10)
        if not self.error.closed:
            self.error.close()
            with open(self.log, "rb+") as handle:
                text = redact_token(handle.read().decode(errors="replace"))
                handle.seek(0)
                handle.write(text.encode())
                handle.truncate()

def not_run(name, *variables):
    """The summary of a leg whose environment lacks what browser_legs.py gives it, or None."""
    missing = [each for each in variables if not os.environ.get(each)]
    return {name: {"ok": True, "complete": False, "note": f"{' and '.join(missing)} not set: browser_legs.py sets it"}} if missing else None

def shown_text(cdp, selector):
    """The text of an element that is shown, or null."""
    return cdp.evaluate(f"(() => {{ const e = document.querySelector({json.dumps(selector)}); return e && e.offsetParent !== null ? e.textContent.trim() : null; }})()")

class AtIPv6Loopback:
    """Another program at [::1] and a server's port, while the server listens at 127.0.0.1 alone: a browser asks it
    first for what is at localhost. It answers as a ManyTalk that was started again, and keeps what it was asked."""

    def __init__(self, port):
        asked = self.asked = []

        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                asked.append(self.path)
                styles = self.path == "/web/style.css"
                self.send_response(200 if styles else 403)
                self.send_header("Content-Type", "text/css" if styles else "text/plain")
                self.send_header("Content-Length", "0")
                self.end_headers()

            def log_message(self, *arguments):  # the paths hold tokens
                pass

        class Server(ThreadingTCPServer):
            address_family = socket.AF_INET6
            allow_reuse_address = True
            daemon_threads = True

        self.server = Server(("::1", port), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()

    def stop(self):
        self.server.shutdown()
        self.server.server_close()

def restart_address(cdp, text):
    """Types `text` into the field for the new address and presses the button; answers what the page says to it.
    The text may hold a token, so it is in no report."""
    cdp.evaluate("document.getElementById('restart-address').value = ''; document.getElementById('restart-address').focus(); 'focused'")
    cdp.call("Input.insertText", text=text)
    click_element(cdp, "document.querySelector('#restart-form button')")
    wait_until(cdp, "document.getElementById('restart-note').textContent !== ''", 5.0)
    return cdp.evaluate("document.getElementById('restart-note').textContent")

def restart_leg(page_url, shot_path):
    """--restart: the server is stopped and another one started on its port, with its own token, while the page is
    open. The page says so and stops trying; what was typed in the Workspace, while an evaluation ran there, and in
    a class that was never saved is there to be selected and copied; what ManyTalk did not print, the old address and
    one of another port are answered with what to do; the new one opens a fresh page in a tab of its own, with the
    Workspace's text, and the old page stays as it is."""
    summary = not_run("restart", "MT_MANYTALK", "MT_IMAGE") or {"restart": {}}
    result = summary["restart"]
    if result:
        return summary
    stem, ext = os.path.splitext(shot_path)
    parts = urllib.parse.urlsplit(page_url)
    cdp = open_tab(page_url)
    fresh = served = None
    try:
        cdp.call("Network.enable")
        attach_wait(cdp)
        show_browser(cdp)
        select_in_browser(cdp, "packages", "Kernel-Numbers")
        choose_menu(cdp, "classes", "New class…")
        browser_idle(cdp)
        typed = "Class {\n\t#name : #NeverSaved,\n\t#superclass : #IdentityObject,\n\t#category : 'Kernel-Numbers'\n}"
        set_class_pane(cdp, typed, "Typed, and never saved.")
        show_workspace(cdp)
        text = hold_doit(600_000, "never") + "\n\"what I had in mind\""
        set_workspace_text(cdp, text, 0, text.index("\n"))
        start_selected_doit(cdp)
        # The same server, which opens no connection for a while: the page goes on trying, and takes it for no other.
        cdp.evaluate("""(async () => { const { client } = await import('/web/app.js'); const Real = window.WebSocket; window.mtTried = 0;
          window.WebSocket = class extends EventTarget { constructor() { super(); window.mtTried += 1; setTimeout(() => this.dispatchEvent(new CloseEvent('close')), 20); } close() {} };
          window.mtRestore = () => { window.WebSocket = Real; }; client.reconnectHere(); return 'away'; })()""", await_promise=True)
        tried = wait_until(cdp, "window.mtTried >= 4", 20.0)
        state = cdp.evaluate("window.mtRestore(); document.getElementById('status').dataset.state")
        back = wait_until(cdp, ATTACHED_STATUS, 15.0)
        result["same"] = {"state": state, "ok": bool(tried) and state in ("disconnected", "connecting") and bool(back) and workspace_busy(cdp)["busy"] == "true"}
        cdp.evaluate("(async () => { const { client } = await import('/web/app.js'); client.request('server.stop').catch(() => {}); return 'asked'; })()", await_promise=True)
        away = wait_until(cdp, "document.getElementById('status').dataset.state === 'disconnected'", 15.0)
        time.sleep(2.0)
        # A server that is only down is waited for.
        result["down"] = {"notice": shown_text(cdp, "#restart-notice"), "ok": bool(away) and shown_text(cdp, "#restart-notice") is None}
        served = Served(["--image", os.environ["MT_IMAGE"], "--port", str(parts.port)], f"{stem}-second.err")
        said = wait_until(cdp, "document.getElementById('status').dataset.state === 'restarted'", 30.0)
        notice = shown_text(cdp, "#restart-notice .mt-session-notice-text")
        sockets = len(sockets_of(cdp))
        cdp.drain(3.0)
        result["said"] = {"status": shown_text(cdp, "#status"), "notice": notice,
                          "sockets": sockets, "ok": bool(said) and sockets > 0 and "started again" in (notice or "") and "started again" in (shown_text(cdp, "#status") or "")
                                and len(sockets_of(cdp)) == sockets}
        workspace = workspace_busy(cdp)
        cdp.evaluate("document.querySelector('mt-workspace textarea').select(); 'selected'")
        selected = cdp.evaluate("(() => { const t = document.querySelector('mt-workspace textarea'); return t.value.slice(t.selectionStart, t.selectionEnd); })()")
        result["workspace"] = {"status": workspace["status"], "ok": assess_idle(workspace) and workspace["hit"] == "textarea" and selected == text
                                                                 and "ended with its server" in workspace["status"]}
        screenshot(cdp, shot_path)
        show_browser(cdp)
        pane = class_state(cdp)
        click_element(cdp, pane_button("classpane", "Save"))
        browser_idle(cdp)
        after = class_state(cdp)
        result["editor"] = {"status": after["status"], "ok": pane["header"] == typed and pane["comment"] == "Typed, and never saved."
                            and after["header"] == typed and after["status"].startswith("Not") and "started again" in after["status"]}
        before = page_targets()
        unprinted = {"nothing": "the address", "cut": served.url[:-1], "script": "javascript:alert(1)", "data": "data:text/html,a",
                     "secure": served.url.replace("http:", "https:"), "foreign": served.url.replace("127.0.0.1", "example.invalid"),
                     "localhost": served.url.replace("127.0.0.1", "localhost"),
                     "user": served.url.replace("127.0.0.1", "127.0.0.1@example.invalid")}
        answers, left = {}, []
        for name, text_of_it in {**unprinted, "old": page_url, "elsewhere": served.url.replace(f":{parts.port}/", f":{parts.port + 1}/")}.items():
            answers[name] = restart_address(cdp, text_of_it)
            if cdp.evaluate("document.getElementById('restart-address').value") != "":
                left.append(name)
        result["refused"] = {"answers": answers, "left": left, "ok": page_targets().keys() == before.keys() and left == []
                             and all("no address that ManyTalk printed" in answers[name] and "new tab" not in answers[name] for name in unprinted)
                             and "from before" in answers["old"] and "another server" in answers["elsewhere"]}
        said = restart_address(cdp, f"serving {served.url}")
        new = None
        deadline = time.time() + 10
        while new is None and time.time() < deadline:
            new = next((t for tid, t in page_targets().items() if tid not in before), None)
            time.sleep(0.2)
        fresh = Cdp(new["webSocketDebuggerUrl"])
        fresh.call("Runtime.enable"); fresh.call("Log.enable"); fresh.call("Page.enable")
        state = attach_wait(fresh)
        carried = fresh.evaluate("document.querySelector('mt-workspace textarea').value")
        answer = request_through_client(fresh, "eval.evaluate", {"source": "6 * 7"})
        kept = cdp.evaluate("document.querySelector('mt-workspace textarea').value")
        result["fresh"] = {"said": said, "session": (state["session"] or {}).get("resumed"), "answer": (answer.get("result") or {}).get("printString"),
                           "ok": "tab of its own" in said and state["state"] == "connected" and (state["session"] or {}).get("resumed") is False
                                 and carried == text and (answer.get("result") or {}).get("printString") == "42" and kept == text
                                 and cdp.evaluate("document.getElementById('restart-address').value") == ""
                                 and cdp.evaluate("document.getElementById('status').dataset.state") == "restarted"}
        result["ok"] = all(result[key]["ok"] for key in ("same", "down", "said", "workspace", "editor", "refused", "fresh"))
    except Exception as error:  # a step that never came true: the summary says which
        result["ok"] = False
        result["error"] = redact_token(str(error))
    finally:
        if served is not None:
            served.stop()
    # The browser logs each request that fails, at a server that is away and at one that refuses: everything else counts.
    expected = ("status of 403", "net::ERR_CONNECTION_REFUSED", "net::ERR_CONNECTION_RESET", "net::ERR_EMPTY_RESPONSE", "Error during WebSocket handshake",
                "Error in connection establishment")
    summary["browser_problems"] = [each for tab in (cdp, fresh) if tab is not None for each in problems_of(tab)
                                   if not any(word in each for word in expected)]
    return summary

def localhost_leg(page_url, shot_path):
    """--localhost: a page that is opened at localhost is at 127.0.0.1 before it connects, with its token in the address,
    and a wrong token is led nowhere. Another program that takes [::1] at the server's port afterwards, which a browser
    asks first for localhost, is asked nothing by this page: not at a lost connection, nor at a reload."""
    result = {}
    summary = {"localhost": result}
    parts = urllib.parse.urlsplit(page_url)
    other = None

    def location(tab):
        here = json.loads(tab.evaluate("JSON.stringify({ host: location.host, path: location.pathname, token: new URLSearchParams(location.search).get('token') })"))
        return here["host"], here["path"], here["token"] == urllib.parse.parse_qs(parts.query)["token"][0]

    def status_of(query):
        connection = HTTPConnection("127.0.0.1", parts.port, timeout=10)
        connection.request("GET", "/" + query, headers={"Host": f"localhost:{parts.port}"})
        reply = connection.getresponse()
        reply.read()
        connection.close()
        return reply.status, reply.getheader("Location") is not None

    at_home = (f"127.0.0.1:{parts.port}", "/", True)
    cdp = open_tab("about:blank")
    cdp.call("Network.enable")
    cdp.call("Page.navigate", url=page_url.replace("//127.0.0.1:", "//localhost:"))
    try:
        state = attach_wait(cdp)
        sockets = sockets_of(cdp)
        result["opened"] = {"sockets": sockets, "ok": location(cdp) == at_home and state["state"] == "connected" and len(sockets) > 0
                            and set(sockets) == {f"ws://127.0.0.1:{parts.port}"}}
        result["refused"] = {"wrong": status_of("?token=" + "0" * 32), "none": status_of(""), "right": status_of("?" + parts.query)[0]}
        result["refused"]["ok"] = result["refused"]["wrong"] == result["refused"]["none"] == (403, False) and result["refused"]["right"] == 307
        try:
            other = AtIPv6Loopback(parts.port)
        except OSError as error:
            result["other"] = {"ok": True, "note": "skipped: nothing can listen at [::1] here"}
            print(f"browser_check: --localhost's step 'other' is skipped: nothing can listen at [::1] here ({error})", file=sys.stderr)
        if other is not None:
            cdp.evaluate("(async () => { const { client } = await import('/web/app.js'); client.reconnectHere(); return 'again'; })()", await_promise=True)
            again = wait_until(cdp, ATTACHED_STATUS, 15.0)
            reload_page(cdp)
            reloaded = attach_wait(cdp)
            heard = len(other.asked)
            probe = open_tab(f"http://localhost:{parts.port}/")  # the other program is there, and a browser does ask it first
            probed = wait_until(probe, "document.readyState === 'complete'", 10.0) and len(other.asked) > heard
            result["other"] = {"heard": heard, "probed": bool(probed), "ok": bool(again) and reloaded["state"] == "connected"
                               and location(cdp) == at_home and heard == 0 and bool(probed)}
        screenshot(cdp, shot_path)
        result["ok"] = all(result[key]["ok"] for key in ("opened", "refused", "other"))
    except Exception as error:  # a step that never came true: the summary says which
        result["ok"] = False
        result["error"] = redact_token(str(error))
    finally:
        if other is not None:
            other.stop()
    summary["browser_problems"] = problems_of(cdp)
    return summary

class AgentCalls:
    """An agent's calls of a server's MCP endpoint, over HTTP, with the token of its file."""

    def __init__(self, port, token_file):
        self.port, self.number = port, 0
        with open(token_file, encoding="utf-8") as handle:
            self.token = handle.read().strip()

    def call(self, tool, **arguments):
        """The result of a tool call: its structured part."""
        self.number += 1
        meta = {"io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {"elicitation": {}},
                "io.modelcontextprotocol/clientInfo": {"name": "browser-check", "version": "1"}}
        connection = HTTPConnection("127.0.0.1", self.port, timeout=60)
        connection.request("POST", "/mcp", json.dumps({"jsonrpc": "2.0", "id": self.number, "method": "tools/call",
                                                       "params": {"name": tool, "arguments": arguments, "_meta": meta}}),
                           {"Authorization": "Bearer " + self.token, "Content-Type": "application/json",
                            "Accept": "application/json, text/event-stream", "MCP-Protocol-Version": "2026-07-28",
                            "Mcp-Method": "tools/call", "Mcp-Name": tool})
        body = connection.getresponse().read().decode()
        connection.close()
        events = re.findall(r"^data: (.*)$", body, re.MULTILINE)
        result = json.loads(events[-1] if events else body).get("result") or {}
        return result.get("structuredContent") or result

AGENT_CLASS = "Class {\n\t#name : #Account,\n\t#superclass : #IdentityObject,\n\t#category : 'Agent'\n}"

def view_text(cdp, name):
    """What the view `name` shows as text, its lists' tooltips and its selects' entries included, after a click on its menu item."""
    click_element(cdp, f"document.querySelector('.mt-menu [data-view=\"{name}\"]')")
    wait_until(cdp, f"!document.getElementById('view-{name}').hidden")
    return cdp.evaluate(f"""(() => {{ const v = document.getElementById('view-{name}');
      return [v.innerText, ...[...v.querySelectorAll('[title]')].map((e) => e.title), ...[...v.querySelectorAll('option')].map((e) => e.textContent)].join('\\n'); }})()""")

def agent_leg(page_url, shot_path):
    """--agent: an agent works beside the page on a project, and a second server serves the same project read-only. The
    agent's workspace has one name in every view, 'Claude, workspace <n>', and its handle is nowhere; the question for the
    user's approval says how long ago the other change was, and no time of another zone; the read-only page says in the
    words of somebody who works with it who is writing and what to do, also where a save is refused; and it says so when
    that server has ended and this page can save."""
    summary = not_run("agent", "MT_MANYTALK") or {"agent": {}}
    result = summary["agent"]
    if result:
        return summary
    stem, ext = os.path.splitext(shot_path)
    folder = tempfile.mkdtemp(prefix="mt-agent-")
    project, token_file = os.path.join(folder, "agent"), os.path.join(folder, "mcp.token")
    writer = reader = cdp = second = None
    try:
        subprocess.run([os.environ["MT_MANYTALK"], "new", project], check=True, stdout=subprocess.DEVNULL, timeout=60)
        options = ["--project", project, "--kernel", os.path.join(ROOT, "corpus"), "--port", "0"]
        writer = Served([*options, "--mcp", "--mcp-token-file", token_file], f"{stem}-writer.err")
        cdp = open_tab(writer.url)
        attach_wait(cdp)
        request_through_client(cdp, "code.defineClass", {"package": "Agent", "definition": AGENT_CLASS, "comment": "The leg's."})
        save_through_client(cdp, "Account", "balance\n\t^ 1", "accessing")
        agent = AgentCalls(writer.port, token_file)
        opened = agent.call("open_workspace")
        handle, number = opened["workspace"], opened["session"]
        name = f"Claude, workspace {number}"
        agent.call("method_source", workspace=handle, side="instance", **{"class": "Account", "selector": "balance"})
        agent.call("save_method", workspace=handle, source="deposit: anAmount\n\t^ anAmount", base="absent", side="instance", **{"class": "Account"})
        # the agent's evaluation runs while the Processes view is read, and its question waits after it
        running = threading.Thread(target=lambda: agent.call("evaluate", workspace=handle, source=hold_doit(6000, "held")), daemon=True)
        running.start()
        click_element(cdp, "document.querySelector('.mt-menu [data-view=\"processes\"]')")
        wait_until(cdp, f"(document.querySelector('mt-processes').refresh(), document.querySelector('mt-processes').innerText.includes({json.dumps(name + chr(39) + 's evaluation')}))", 10.0)
        views = {"processes": view_text(cdp, "processes")}
        heard = json.loads(cdp.evaluate("JSON.stringify(document.querySelector('mt-processes').activity.map((each) => each.text))"))
        running.join(30)
        wait_until(cdp, f"document.querySelector('mt-changes').shown.some((each) => each.who === {json.dumps(name)})", 10.0)
        views["changes"] = view_text(cdp, "changes")
        show_browser(cdp)
        open_browser_on(cdp, "Agent", "Account", "accessing")
        item = "document.querySelector('mt-browser .mt-list[data-list=\"selectors\"] .mt-list-item[data-value=\"balance\"]')"
        wait_until(cdp, f"{item}?.title.includes({json.dumps(name)})", 12.0)
        views["browser"] = view_text(cdp, "browser")
        source = agent.call("method_source", workspace=handle, side="instance", **{"class": "Account", "selector": "balance"})
        asking = threading.Thread(target=lambda: agent.call("save_method", workspace=handle, source="balance\n\t^ 2", base=source.get("base"),
                                                            side="instance", **{"class": "Account"}), daemon=True)
        asking.start()
        wait_until(cdp, "document.querySelectorAll('mt-approvals .mt-approvals-item').length === 1", 15.0)
        views["approvals"] = view_text(cdp, "approvals")
        screenshot(cdp, shot_path)
        question = shown_text(cdp, "mt-approvals .mt-approvals-text") or ""
        result["names"] = {"name": name, "in": {view: name in text for view, text in views.items()},
                           "heard": heard,
                           "question": f"in workspace {number}, would replace" in question,
                           "handle": [view for view, text in views.items() if handle in text]}
        result["names"]["ok"] = (all(result["names"]["in"].values()) and f"Claude's workspace {number} opened" in heard and result["names"]["question"]
                                 and result["names"]["handle"] == [])
        first_lines = question.split("Their version of")[0]
        result["time"] = {"question": first_lines, "ok": "less than a minute ago" in first_lines and "UTC" not in question}
        # the same project a second time: read-only, and then the writer
        reader = Served(options, f"{stem}-reader.err")
        second = open_tab(reader.url)
        attach_wait(second)
        banner = shown_text(second, "#floor-notice") or ""
        show_browser(second)
        open_browser_on(second, "Agent", "Account", "accessing")
        select_in_browser(second, "selectors", "balance")
        browser_idle(second)
        set_editor(second, "balance\n\t^ 3")
        click_element(second, browser_button("Save"))
        browser_idle(second)
        refused = editor_state(second)["status"]
        screenshot(second, f"{stem}-read-only{ext or '.png'}")
        result["read_only"] = {"banner": banner, "refused": refused,
                               "ok": banner == read_only_banner(f"process 1 — manytalk serve --mcp on port {writer.port}: …")
                                     and refused == "Not saved: this page is read-only. The bar at the top says who is writing the project."
                                     and not re.search(r"mcp|attach|process \d", banner + refused, re.IGNORECASE)}
        writer.stop()
        now = wait_until(second, "document.getElementById('floor-notice').dataset.state === 'writes'", 20.0)
        banner = shown_text(second, "#floor-notice") or ""
        result["may_save"] = {"banner": banner, "ok": bool(now) and banner.startswith(f"You can save here now: ManyTalk on port {writer.port} has ended.")}
        words = json.loads(second.evaluate("(async () => { const { writerInWords } = await import('/web/app.js'); return JSON.stringify(%s.map(writerInWords)); })()"
                                           % json.dumps(list(WRITERS)), await_promise=True))
        result["words"] = {"ok": [(each["who"], each["then"]) for each in words] == [writer_in_words(each) for each in WRITERS]}
        result["ok"] = all(result[key]["ok"] for key in ("names", "time", "read_only", "may_save", "words"))
    except Exception as error:  # a step that never came true: the summary says which
        result["ok"] = False
        result["error"] = redact_token(str(error))
    finally:
        for server in (writer, reader):
            if server is not None:
                server.stop()
        shutil.rmtree(folder, ignore_errors=True)
    # The first page's server was stopped: that its connection is refused from then on is the browser's own log.
    summary["browser_problems"] = [each for tab in (cdp, second) if tab is not None for each in problems_of(tab)
                                   if "net::ERR_CONNECTION_REFUSED" not in each]
    return summary

# What a process that writes a project says of itself (crates/manytalk/src/serve.rs and mcp.rs), as the image hands it on.
WRITERS = (
    "process 4711 — manytalk serve --mcp on port 8796: attach to its server to write (http://127.0.0.1:8796/mcp; …)",
    "process 4711 — manytalk serve on port 8796, the browser tools: write in its page, or stop it",
    "process 4711 — manytalk mcp, over stdio (a Claude Code session): work in that session, or stop it, to write",
    "process 4711 — manytalk serve --mcp, starting",
    "process 4711 — manytalk serve, the browser tools, starting",
    "another process — another manytalk serving this project",
)

def writer_in_words(writer):
    """Who writes the project, and what makes this page the writer, in the words of somebody who works with the
    page (app.js's writerInWords)."""
    what = re.sub(r"^(?:process \d+|another process) — ", "", writer)
    port = re.match(r"manytalk serve\b.* on port (\d+)\b", what)
    if port:
        return f"ManyTalk on port {port.group(1)}", "Work in that one's page, or stop it: then this page can save."
    if what.startswith("manytalk mcp"):
        return "Claude Code", "This page can save once that session of Claude Code has ended."
    return "Another ManyTalk", "This page can save once that one has ended."

def read_only_banner(writer):
    """The banner of a page on a project that `writer` writes."""
    who, then = writer_in_words(writer)
    return f"Read-only: {who} is writing this project. You can read, evaluate and test here, but not save. {then}"

def main():
    flags = {"--two-tabs", "--actor-cycle", "--regions", "--attempts", "--edit", "--inspect",
             "--reload", "--busy", "--cancel-evaluation", "--takeover", "--cancel", "--workers", "--menus",
             "--system", "--disk", "--wait", "--restart", "--agent", "--localhost",
             "--removing", "--renaming"}
    args = [a for a in sys.argv[1:] if a not in flags]
    if "--two-tabs" in sys.argv[1:]:
        mode = two_tabs
    elif "--reload" in sys.argv[1:]:
        mode = reload_leg
    elif "--busy" in sys.argv[1:]:
        mode = busy_leg
    elif "--cancel-evaluation" in sys.argv[1:]:
        mode = cancel_evaluation_leg
    elif "--takeover" in sys.argv[1:]:
        mode = takeover_leg
    elif "--cancel" in sys.argv[1:]:
        mode = cancel_leg
    elif "--workers" in sys.argv[1:]:
        mode = workers_leg
    elif "--system" in sys.argv[1:]:
        mode = system_leg
    elif "--actor-cycle" in sys.argv[1:]:
        mode = actor_cycle
    elif "--regions" in sys.argv[1:]:
        mode = regions
    elif "--attempts" in sys.argv[1:]:
        mode = attempts
    elif "--edit" in sys.argv[1:]:
        mode = edit
    elif "--inspect" in sys.argv[1:]:
        mode = inspect
    elif "--menus" in sys.argv[1:]:
        mode = menus_leg
    elif "--disk" in sys.argv[1:]:
        mode = disk_leg
    elif "--wait" in sys.argv[1:]:
        mode = wait_leg
    elif "--restart" in sys.argv[1:]:
        mode = restart_leg
    elif "--agent" in sys.argv[1:]:
        mode = agent_leg
    elif "--localhost" in sys.argv[1:]:
        mode = localhost_leg
    elif "--removing" in sys.argv[1:]:
        mode = removing_leg
    elif "--renaming" in sys.argv[1:]:
        mode = renaming_leg
    else:
        mode = single_tab
    page_url, shot_path = args[0], args[1]
    if devtools_port_in_use():
        sys.exit(f"browser_check: port {PORT} is in use (another browser check?); set MT_DEVTOOLS_PORT to a free port")
    profile = tempfile.mkdtemp(prefix="mt-chrome-")
    # The browser as a tree (ADR-024 C.2, item 1): its helpers end with it, and on Windows the job
    # holds every process that could keep the profile open.
    chrome = proctree.Tree.start([browser_path(), "--headless=new", f"--remote-debugging-port={PORT}",
                                  f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check",
                                  "--disable-gpu", "--window-size=1200,800", "about:blank"],
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    summary = {}
    try:
        wait_for_devtools()
        summary = mode(page_url, shot_path)
    finally:
        try:
            chrome.wait(timeout=5)
        except subprocess.TimeoutExpired:
            pass
        chrome.stop(grace=2.0)  # what is left of the tree: a helper, or a browser that did not close
        chrome.close()
        remove_profile(profile)
    print(json.dumps(summary, indent=2))

if __name__ == "__main__":
    main()
