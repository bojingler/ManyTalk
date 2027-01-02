# The tools of the image

*Reference, part of [Developing applications with Claude Code](../claude-code.md). For whoever wants to know what a tool does
that Claude asks to use, or connects another agent to the image.*

The image offers these tools to an agent, over the Model Context Protocol (MCP). You never call them yourself. But Claude
Code shows their names when it asks you, and you allow them by name.

In Claude Code each name has a prefix: `mcp__plugin_manytalk_image__evaluate` for the plugin's image, and with [a server of your
own](shared-image.md#a-server-of-your-own) the name of its entry, such as `mcp__manytalk__evaluate`.

- [Look around](#look-around) · [Workspaces](#workspaces) · [Read code](#read-code) · [Change code](#change-code) ·
  [Evaluate and test](#evaluate-and-test)
- [Hear of other writers](#hear-of-other-writers) · [Go back](#go-back) · [Resources](#resources)
- [Errors](#errors) · [Limits](#limits)

## What the words mean

Under each name stands what the tool says about itself. Claude Code knows it too:

- *read-only*: it changes nothing.
- *destructive*: it may change or remove something that is there.
- *idempotent*: doing it twice is the same as doing it once.

Arguments that several tools take:

- **`workspace`** is the name of a workspace, such as `w5b21c3c26f23876e`, as `open_workspace` answered it. For the tools
  that read code it may be left out. With it, the image remembers what was read, and tells this workspace when somebody else
  changes it.
- **`base`** says which version a change was made on. Reading answers it, and changing takes it back. For something new it is
  the word `absent`. If the code has another version by now, the change is refused as `stale`.
- **`from`** and **`limit`** ask for a part of a long list.

An answer has a text, which Claude reads, and the same as fields, which are named below. Every answer to a call with a
workspace may begin with the *notices* of what others have changed, in the field `notices`.

Here is how a few of them go together, in the example project *shapes*:

```tools run
method_source {"class": "Square", "side": "instance", "selector": "area"}
=> "Square >> area, category 'measuring', base 'm0.…
save_method {"class": "Square", "side": "instance", "source": "perimeter\n\t^ side * 4", "category": "measuring", "base": "absent"}
=> {"base":"m…
evaluate {"source": "(Square side: 3) perimeter"}
=> 12
=> (a SmallInteger)
save_method {"class": "Square", "side": "instance", "source": "perimeter\n\t^ side + side", "category": "measuring", "base": "absent"}
=> stale: …
```

## Look around

### `image_info`

What runs here: the version, the project, who writes it, and what is open. Claude calls it first.

<!-- tool: image_info -->
*read-only, idempotent*

<!-- /tool -->

**It answers** many fields. The ones to know:

- `project` and `applicationPackages`, 200 of them at most; `project` is `null` if the folder has no `project.st`
- `executor` and `workers`: `reference` and 1 for the plugin's image, `parallel` and a number for others
- `writeGrant`, the folder of the sources; `readOnly`, who else writes the project, or `null`; `tookOverFrom`, who did before
- `changesNotWritten`, what evaluations changed and no file has; `writesOwed`, what was saved and could not be written yet; `filesNotRead`, up to 50 files in folders without a `package.st`, which no build reads; `diverged` and `filesChanged`, which files differ from the image. Of more than 50 it names the first 50, and `divergedByPackage` counts all by package
- `workspaces` and `workspaceLimit`; `journal`, with the last units, their names and times, and `linesSetAside` and `setAsideIn` where a start could not read all of it; `recovery`, what is offered after
  a crash; `restarted`, why the image started anew
- `writer`, the common name of the sessions, or `null`; `watch`, `approveIn`, `profile`, `transport`: how the server was started
- `lowSpace`: whether memory runs out
- the rest says which ManyTalk this is and how it is spoken to: `release`, `statement`, `bytecode`, `imageFormat`,
  `levelZero`, `toolset`, `protocol`, `approval`, `callsInFlight`, `changesLost`, `writeGrantHolder`, and a `note` if
  something is unusual

### `transcript`

What the program has printed, by any process.

<!-- tool: transcript -->
*read-only, idempotent*

- `since` (integer): The cursor a previous call answered; 0 or absent for all that is kept.

<!-- /tool -->

**It answers** `text`, and `from` where it begins; `next`, the position for the next call; `more`, whether there is more by
now; `dropped`, how many characters are too old to be kept.

### `diagnostics`

One view of what the system is doing: `processes`, `workers`, `actors`, `waitChains` (who waits for whom), `attempts`
(transactions in progress), `grants` (what is lent), `regions`, `collections` and `system` (memory and options),
`evaluations`, and two more. They are snapshots, good for a person to look at, and no basis for a program.

<!-- tool: diagnostics -->
*read-only, idempotent*

- `view` (one of `processes`, `workers`, `actors`, `waitChains`, `attempts`, `levelZero`, `grants`, `collections`, `system`, `regions`, `sessionActors`, `evaluations`, required): The view.
- `limit` (integer): At most this many records, for actors, waitChains, grants and attempts.
- `workspace` (string)

<!-- /tool -->

**It answers** `view`, `records`, and `observation`, which says that these decide nothing. In the browser it is [Looking
inside](../web-tools/looking-inside.md).

## Workspaces

### `open_workspace`

A place to evaluate expressions, where their results stay. Eight can be open. One more closes the one that has been idle
longest, and an hour without use closes one too.

<!-- tool: open_workspace -->
*no hint*

- `client` (string): The Claude Code session that opens it (the workflow skill passes its session id), so that the plugin's prompt hook counts this workspace's notices for that session.
- `name` (string): A name shown in the Processes view and image_info.

<!-- /tool -->

**It answers** `workspace`, the name for all other calls; `session`, its number, by which the browser calls it *Claude,
workspace 5*; `name`, `client`, `watch`, `idleCloseSeconds`, and the names of its two processes, `process` and `evaluator`.
`clientRefused` is `true` if the session of Claude Code is not the one that it claims to be.

### `close_workspace`

Ends what is running in it, and lets go of its objects.

<!-- tool: close_workspace -->
*destructive, idempotent*

- `workspace` (string, required)

<!-- /tool -->

**It answers** `workspace` and `closed`.

## Read code

### `list_packages`

All packages.

<!-- tool: list_packages -->
*read-only, idempotent*

- `from` (integer): The first, 1 by default.
- `limit` (integer): How many, 100 by default; a page is cut where a reply would be too long.
- `workspace` (string)

<!-- /tool -->

**It answers** `packages`, each with its `name`, the number of its `classes`, its `base`, and as `origin` either
`application` or `kernel`, which is ManyTalk's own code. `total` says how many there are in all, and `next`, if more
follow, the `from` of the next page.

### `list_classes`

The classes of one package.

<!-- tool: list_classes -->
*read-only, idempotent*

- `package` (string, required): The package name.
- `from` (integer): The first, 1 by default.
- `limit` (integer): How many, 100 by default; a page is cut where a reply would be too long.
- `workspace` (string)

<!-- /tool -->

**It answers** `classes`, each with `name`, `superclass`, `superclassPackage`, `kind`, `version`, `category` and `retired`;
`total` and `next` are as for the packages.

### `find_class`

Classes by a part of their name. `OC` finds OrderedCollection.

<!-- tool: find_class -->
*read-only, idempotent*

- `pattern` (string, required): The pattern.
- `limit` (integer): At most this many, 50 by default.
- `workspace` (string)

<!-- /tool -->

**It answers** `classes`, each with its `package` and how it matched (`match`); `total`, `limit` and `pattern`.

### `describe_class`

A class without its methods' text: header, comment, and the names of the methods.

<!-- tool: describe_class -->
*read-only, idempotent*

- `class` (string, required): The class name.
- `identityHash` (integer): A retired version's identity hash, as list_classes answers it.
- `workspace` (string)

<!-- /tool -->

**It answers** `definition`, `comment` and `base`; `protocols` and `classProtocols` with their selectors; and the parts of
the header one by one, such as `superclass`, `package`, `kind`, `version`, `fields` and `instanceVariableNames`.

### `method_source`

One method.

<!-- tool: method_source -->
*read-only, idempotent*

- `class` (string, required): The class name.
- `side` (one of `instance`, `class`, required): Instance for the class's own methods, class for its class side.
- `selector` (string, required): The selector.
- `workspace` (string)

<!-- /tool -->

**It answers** `source`, `base` and `category`; `primitive` and `pragmas`; `epoch`, the number of its last change;
`generated` for a method that ManyTalk made itself, and `retired` for one of a class that is replaced.

### `implementors`

Every class that has a method of this name.

<!-- tool: implementors -->
*read-only, idempotent*

- `selector` (string, required): The selector.
- `from` (integer): The first, 1 by default.
- `limit` (integer): How many, 100 by default.
- `workspace` (string)

<!-- /tool -->

**It answers** `methods`, each with `class`, `side`, `selector`, `protocol` and `package`; `total`, `from` and `limit`;
`kind` and `note`, which say so if the compiler treats the selector specially.

### `senders`

Every method that sends this message.

<!-- tool: senders -->
*read-only, idempotent*

- `selector` (string, required): The selector.
- `from` (integer): The first, 1 by default.
- `limit` (integer): How many, 100 by default.
- `workspace` (string)

<!-- /tool -->

**It answers** the same fields as `implementors`.

### `class_references`

Every method that names this class.

<!-- tool: class_references -->
*read-only, idempotent*

- `class` (string, required): The class name.
- `from` (integer): The first, 1 by default.
- `limit` (integer): How many, 100 by default.
- `workspace` (string)

<!-- /tool -->

**It answers** `methods`, `total`, `from`, `limit` and `name`. If a class of this name was removed and made again, methods
may still mean the removed one. They are in `retired`, counted in `retiredTotal`, and `retiredText` says what to do: save
each again.

### `export_tonel`

The text of a class or a package as its files have it. Give one of the two.

<!-- tool: export_tonel -->
*read-only, idempotent*

- `class` (string): A class name (or package).
- `package` (string): A package name (or class).
- `workspace` (string)
- The answer may have up to 200000 characters.

<!-- /tool -->

**It answers** `tonel`, the whole text, and `files`, file by file. A text of more than 190,000 characters is refused, with what
Claude can read instead: your files, or the classes one by one.

## Change code

Each of these changes the running image **and** the project's files. They answer

- `written`, the files, and `warnings`;
- `base`, the version that is there now, for the next change, where something is left that has one;
- `epoch`, the number of the change.

If somebody else changed it last, [you are asked first](permissions.md#the-questions-that-the-image-asks-you). ManyTalk's own
classes can't be changed in a project. They can get new methods, in a category that begins with `*` and the name of your
package, `*Greetings` or `*Greetings-counting`; such a method is kept in a file of yours, such as `src/Greetings/Integer.extension.st`.

### `classify_class`

What would happen if the class got this header? It changes nothing.

<!-- tool: classify_class -->
*read-only, idempotent*

- `definition` (string, required): The Tonel class header.
- `class` (string): The class the header edits.
- `package` (string): The package the class would be in.
- `renamed` (object): The instance variables that only get another name, as define_class takes them.
- `workspace` (string)

<!-- /tool -->

**It answers** `kind`, such as `noChange`, `ordinary`, `layoutChanging` or `descriptorChanging`; the `properties` that
decide, and `text`, which says it in a sentence; `newVersionPossible`, `subclasses`, `reason`, and with other instance variables
`objects`, about how many objects would change, and `changes`. There `removed` says how many objects have a value in a variable that
goes. Claude asks you before it saves such a header: *412 objects have a value in `limit`. Remove it, and the values are gone.*

### `save_method`

Adds a method or replaces one.

<!-- tool: save_method -->
*destructive, idempotent*

- `workspace` (string, required)
- `class` (string, required): The class name.
- `side` (one of `instance`, `class`, required): Instance for the class's own methods, class for its class side.
- `source` (string, required): The method's source.
- `base` (string, required): The base method_source answered, or the string "absent" for a new method.
- `category` (string): The protocol.

<!-- /tool -->

**It answers** `selector`, `category`, `base`, `epoch`, `written` and `warnings`.

### `remove_method`

Removes one.

<!-- tool: remove_method -->
*destructive, idempotent*

- `workspace` (string, required)
- `class` (string, required): The class name.
- `side` (one of `instance`, `class`, required): Instance for the class's own methods, class for its class side.
- `selector` (string, required): The selector.
- `base` (string, required): The base method_source answered.

<!-- /tool -->

**It answers** `epoch`, `written` and `warnings`.

### `remove_protocol`

Removes all methods of a protocol. `bases` names each, so that none is removed unseen.

<!-- tool: remove_protocol -->
*destructive, idempotent*

- `workspace` (string, required)
- `class` (string, required): The class name.
- `side` (one of `instance`, `class`, required): Instance for the class's own methods, class for its class side.
- `protocol` (string, required): The protocol.
- `bases` (object, required): Each method of the protocol, its selector to its base.

<!-- /tool -->

**It answers** `protocol`, `removed`, `epoch`, `written` and `warnings`.

### `define_class`

Makes a class, or changes its header. Other instance variables reach the objects that exist, together with the methods in `methods`:
a new one holds `nil`, one that is left out is gone with its values, and every other value stays, in whatever order. If one goes and another
comes, `renamed` says whether the new one is the old one under another name. Then its values stay, and the new name comes into the methods by itself.
Values go only when you have agreed: a dialog tells you how many objects have one, and if there are more by your yes, it asks again. With
`removed` Claude only says that it knows the number; without it, nobody is asked, and nothing happens.
With `newVersion` a second version is made, and old objects keep the old one.

<!-- tool: define_class -->
*destructive*

- `workspace` (string, required)
- `package` (string, required): The package.
- `definition` (string, required): The Tonel class header.
- `base` (string, required): The base describe_class answered, or the string "absent" for a new class.
- `comment` (string): The class comment.
- `methods` (array of object): The methods of a new class, a new version or other instance variables (any other header change takes none: save_method), each { class, side, source, category, base }: class for a method of a class below the changed one, base for a method that exists.
- `newVersion` (boolean): True for a new version of an existing class, whose objects keep the old one.
- `removed` (object): The instance variables that go with values in them, { "name": 412 }, each with the number of objects that classify_class or a refusal said. It is no permission: the user is asked.
- `renamed` (object): The instance variables that only get another name, { "old": "new" }, whose contents stay; {} says that none does. Needed where one goes and another comes.

<!-- /tool -->

**It answers** `name`, `package`, `kind`, `version`, `base`, `epoch`, `written` and `warnings`; `change`, such as
`classDefined` or `classChanged`; for other instance variables `variables`, the new ones, `objects`, how many objects have changed, and `report`, which says what
has happened, such as *`ceiling` is called `limit` now in 412 objects, and its values stay*.

To make a class again that was removed, read it once more with `describe_class` and give the `base` from there. `absent` is
refused as `stale`.

### `remove_class`

Removes a class. Its file stays, and a warning names it.

<!-- tool: remove_class -->
*destructive, idempotent*

- `workspace` (string, required)
- `class` (string, required): The class name.
- `base` (string, required): The base describe_class answered.

<!-- /tool -->

**It answers** `epoch`, `written`, `warnings`, and `retiredReferences`, how many methods still name the class.

### `define_package`

Makes a package, or changes its comment and what it requires. A new one is refused if methods of another package stand in a category
that would be its own. The answer says what to save first. Its name has the letters A to Z, digits, `-` and `_`, as its folder does.

<!-- tool: define_package -->
*destructive*

- `workspace` (string, required)
- `name` (string, required): The package name.
- `base` (string, required): The string "absent" for a new package, or the base list_packages answered.
- `comment` (string): The package comment; left out, a redefinition keeps it, null removes it.
- `requires` (array of string): The packages it requires; left out, a redefinition keeps them.

<!-- /tool -->

**It answers** `name`, `base`, `epoch`, `written` and `warnings`.

### `remove_package`

Removes a package without classes, and without methods in classes of other packages. Its folder stays, and a warning names it.

<!-- tool: remove_package -->
*destructive*

- `workspace` (string, required)
- `name` (string, required): The package name.
- `base` (string, required): The base list_packages answered.

<!-- /tool -->

**It answers** `name`, `epoch`, `written` and `warnings`.

## Evaluate and test

### `evaluate`

Evaluates an expression. With `arguments`, which are numbers of objects, the source is a block that gets them.

<!-- tool: evaluate -->
*destructive*

- `workspace` (string, required)
- `source` (string, required): The Smalltalk expression, or with arguments a block taking them.
- `arguments` (array of integer): Handles of this workspace's objects, the block's arguments.
- `timeoutSeconds` (integer): The limit, 60 seconds by default; the evaluation is cancelled when it passes.
- `waitAtError` (boolean): False by default: true lets the evaluation wait at an error that leaves a choice instead of ending with it. The reply then has waiting, and answer_evaluation says how it goes on. Only when the work so far is worth keeping: until somebody answers, 600 seconds at most by default, this workspace evaluates nothing else, and what the evaluation has borrowed stays borrowed.

<!-- /tool -->

**It answers** `printString` and `className`; `object`, a number for the result, if there is something to look into;
`transcript`, what was printed meanwhile. With `waitAtError`, and an error that leaves a choice, it answers `waiting`
instead: the error, its stack and what there is to choose.

### `answer_evaluation`

Says how an evaluation goes on that [waits at its error](../claude-code.md#an-evaluation-that-waits-at-its-error).

<!-- tool: answer_evaluation -->
*destructive*

- `workspace` (string, required)
- `number` (integer, required): The number waiting has.
- `choice` (one of `restart`, `value`, `sendAgain`, `giveUp`, required): How the evaluation goes on.
- `handles` (array of integer or null): The arguments as handles of this workspace's objects, null where sources has the argument.
- `restart` (string): With the choice restart: the restart's name, as waiting lists it.
- `sources` (array of string or null): The arguments as literals, each a number or a String as Smalltalk writes it: 42, -1.5, 'a text'. A name or an expression is refused. null where handles has the argument.
- `timeoutSeconds` (integer): The limit of what runs after the choice, 60 seconds by default; the evaluation is cancelled when it passes.

<!-- /tool -->

**It answers** what `evaluate` answers, or `waiting` again at the next error.

### `inspect`

Looks into an object by its number.

<!-- tool: inspect -->
*read-only, idempotent*

- `workspace` (string, required)
- `handle` (integer, required): The object's handle, from evaluate or an earlier inspect.
- `from` (integer): The first indexed element, 1 by default.
- `limit` (integer): How many elements, 64 by default, at most 256.

<!-- /tool -->

**It answers** `object`, its class and what it prints; `fields`, its variables; `elements`, a page of its elements; and
`owner`, to which process or actor it belongs. Each part with something inside has a number, `ref`, with which it can be
inspected in turn. Of a block that `evaluate` answered, `fields` has the variables that it uses of the scopes around it, as they were
then, and its method. Of a block found inside another object it has only their names: only the evaluation that made a block can read them.

### `release`

Lets go of objects. A workspace keeps the last 64 by itself.

<!-- tool: release -->
*idempotent*

- `workspace` (string, required)
- `handles` (array of integer, required): The handles to release.

<!-- /tool -->

**It answers** `released` and `notFound`.

### `run_tests`

Runs tests in the image, by default those of your project. It is the quick check. What the tests change in the image stays there.

<!-- tool: run_tests -->
*no hint*

- `workspace` (string, required)
- `class` (string): One test class.
- `kernel` (boolean): True to add the kernel's tests to the application's.
- `package` (string): A package whose test classes run.
- `selector` (string): Only the tests with this selector.
- `timeoutSeconds` (integer): The limit of each test, 10 seconds by default; a test past it is cancelled and reported as an error.

<!-- /tool -->

**It answers** `passed`, `failed`, `errors` and `skipped`; `tests`, each with `name`, `outcome`, `message`, `stack` and
`millis`, the ones that didn't pass first; `selected`, `listed`, `unlisted`, `limitMillis` and `millis`. A test that could
not be ended is in `stillRunning`.

### `cancel_evaluation`

Ends an evaluation of any workspace or browser tab, by the number of its process, which `diagnostics` shows.

<!-- tool: cancel_evaluation -->
*idempotent*

- `pid` (integer, required): The pid of the process running the evaluation.

<!-- /tool -->

**It answers** `cancelled` and `workspace`; `stillRunning` if it hasn't ended by then.

### `collect_garbage`

Frees memory now.

<!-- tool: collect_garbage -->
*idempotent*

- `compacting` (boolean): True for a compacting collection.

<!-- /tool -->

**It answers** `pauseMillis`, and the memory `before` and `after`; `collections`, `compacting` and `compacted`.

## Hear of other writers

[What this is about](changes-and-recovery.md#who-is-told-of-what).

### `watch`

Registers code that the workspace relies on without having read it, such as a class that only an evaluation used.

<!-- tool: watch -->
*idempotent*

- `workspace` (string, required)
- `items` (array of object): Each { class, side?, selector? } a method, { class } a whole class, { package } a whole package.

<!-- /tool -->

**It answers** `watched`, how many are new, and `registrations`, counted by kind.

### `unwatch`

Forgets registered code again.

<!-- tool: unwatch -->
*idempotent*

- `workspace` (string, required)
- `all` (boolean): True drops every registration of the workspace.
- `items` (array of object): Each { class, side?, selector? }, { class } or { package }.

<!-- /tool -->

**It answers** `registrations`, what is left.

### `watch_changes`

Waits until somebody else changes something that the workspace relies on, ten minutes at most. Only with the plugin's option
`watch`.

<!-- tool: watch_changes -->
*read-only, idempotent*

- `workspace` (string, required)

<!-- /tool -->

**It answers** `watching`; if it is `false`, `why`.

### `adopt_changes`

Takes files into the image that were changed outside. You are asked first, with each difference. If a class's file leaves out a variable in
which objects have a value, or has a new name in the place of an old one, Claude has to say with `removed` that it knows how many, and with
`renamed` what you want. As long as it doesn't, nothing is taken in. The dialog then tells you the number too.

What can't be taken in stands apart in the question, with the reason: a method whose category names another package, for instance, or one that
doesn't compile. Of a file that no build takes nothing is taken in: the answer has its line and the reason, and what else has
changed in that file waits until somebody has mended it. If nothing can come in, you are not asked. Where a class comes in
too, nobody knows yet whether a method compiles. It is taken "if it compiles".

For more than 50 files the question is shorter, and begins with what you have to look at:

1. By name, whatever the number of files: classes and methods that go, classes that lose variables or values or rename a variable, packages with
   other requirements, changes made in the image that the file's version replaces, and files that are written over. If these are more than 200, it gives their number by kind and names the first 200.
2. The other changes in the first 50 files.
3. For the rest, how many files and changes each package has.

You can read all of it before you answer: in the browser under **Load from disk…**, or with `git diff`. After you have switched branches,
`git diff @{-1}` shows what differs from the one before.

<!-- tool: adopt_changes -->
*destructive*

- `workspace` (string, required)
- `keep` (array of string): The keys of targets changed in both whose image version stays and is written over the file.
- `paths` (array of string): The files, relative to the sources root (Shapes/Shape.class.st); every file that differs by default.
- `removed` (object): By class, the instance variables that go with values in them, { "Account": { "name": 412 } }, each with the number of objects that the refusal said. It is no permission: the dialog asks the user.
- `renamed` (object): By class, the instance variables that only have another name in the file, { "Account": { "old": "new" } }, whose values stay; {} for a class says that none does.

<!-- /tool -->

**It answers** `files`, each with its `state`; `refused`, `remaining`, `written`, `warnings` and `filesChanged`; and `reports`, what has happened to
the objects of a class. Of more than 50 files it counts those that came in, `adopted`, for each package in `adoptedByPackage`, and `files` has only the
others. Each list ends after 50, and `filesMore`, `refusedMore` and so on say how many more there are.

Where something has to be said about the variables of many classes, the refusal has the first of these `questions`, and `questionsMore` counts the
rest. Claude gets the next ones when it calls again with the answers.

### `notices`

For the plugin, which calls it before each of your questions: how many changes wait for which workspace. It tells nobody what
they are.

<!-- tool: notices -->
*read-only, idempotent*

- `client` (string, required): The Claude Code session id the workspaces were opened with.

<!-- /tool -->

**It answers** `workspaces`.

## Go back

[What a unit is, and how one goes back](changes-and-recovery.md#go-back-to-an-earlier-moment).

### `checkpoint`

Notes that a piece of work is done. The unit ends as soon as nothing runs. The plugin calls it at the end of each turn.

<!-- tool: checkpoint -->
*no hint*

- `accept` (boolean): True asks the user, in a dialog the image shows, whether the unit may close with the project's files as they are while they differ from the image; only the user's answer accepts them, never this argument.
- `backgroundTasks` (integer or array or string): The background tasks still running, a count, their list or a JSON text of either; any holds the close.
- `intent` (one of `checkpoint`, `stop`, `prompt`): What calls: checkpoint (a skill, the default), stop or prompt (the plugin's hooks).
- `label` (string): A label for the eye, kept with the unit this checkpoint closes (one closes even when nothing changed since the last); its first line is kept, cut at 80 characters.

<!-- /tool -->

**It answers** no text, unless something that was saved is not in the files. It tries to write it then, and names what is
still missing, for the unit is made of the files. Its fields are `recording`, `unit`, `held`, which is `true` while work in the
background keeps the unit open, `accept`, and then `writesOwed`.

### `rewind_image`

Builds the image anew from the files of a unit. Only for the plugin's image and your own entry; a server that you started has
to be restarted instead. If others have changed code after that unit, or have run code in the browser, or if an application in the image serves, you are
asked first.

<!-- tool: rewind_image -->
*destructive*

- `force` (boolean): True to restore files edited by hand too.
- `unit` (integer): The unit to rebuild from; image_info's journal lists the last ones with their labels and times.

<!-- /tool -->

**It answers** `recovery`: which `files` went back, which were kept, what is `offered`, and in `told` which changes stay
because of a file that you edited.

### `replay_entry`

Makes one offered change again, if its place is still as it was.

<!-- tool: replay_entry -->
*destructive*

- `seq` (integer, required): The entry's seq, as the recovery lists it.
- `workspace` (string)

<!-- /tool -->

**It answers** `replayed`, each with `seq`, `kind`, `outcome` and `text`. An evaluation is shown and not run.

### `replay_unit`

The same for all changes of a unit, in their order.

<!-- tool: replay_unit -->
*destructive*

- `unit` (integer, required): The unit, as the recovery lists its entries.
- `workspace` (string)

<!-- /tool -->

**It answers** `replayed`, as above.

## Resources

You can hand Claude a piece of the image yourself: type `@` in Claude Code and choose it from the list.

<!-- resources -->

| Address | What it holds |
|---|---|
| `manytalk://image` | What image_info answers, as JSON. |
| `manytalk://transcript` | The image's Transcript output the endpoint keeps. |
| `manytalk://class/{name}` | A class's Tonel text |
| `manytalk://package/{name}` | A package's Tonel text |

<!-- /resources -->

## Errors

The text of an error begins with one of these words.

| Word | What it means | What helps |
|---|---|---|
| `badRequest` | an argument doesn't fit | the text says which |
| `workspaceRequired` | the tool needs a workspace | open one |
| `baseRequired` | the change doesn't say which version it was made on | read the code first |
| `notFound` | there is no such class, method, workspace, object or unit | |
| `closed` | the workspace was closed, by itself or because the image started anew | open another |
| `refused` | not allowed, and nothing has changed; for example a change of ManyTalk's own code | the text says what is possible instead |
| `readOnly` | another program writes the project | [work there, or stop it](troubleshooting.md#the-project-is-read-only) |
| `unavailable` | this image doesn't have what the tool needs, such as a project with a record | |
| `tooLong` | the export is too long for a reply | read the files, or class by class |
| `compileFailed` | the method or the header has a mistake | the text has the line and the column |
| `evaluationFailed` | the expression signalled an error or didn't compile | the stack is below it |
| `evaluationCancelled` | somebody ended it, or the call was given up | |
| `timeout` | it took longer than it was allowed to | a larger `timeoutSeconds` |
| `evaluatorBusy` | an evaluation in this workspace was told to stop and is still cleaning up | go on in another workspace |
| `evaluationWaiting` | an evaluation in this workspace [waits at its error](../claude-code.md#an-evaluation-that-waits-at-its-error) | answer it first |
| `evaluationNotWaiting` | that wait is over | |
| `notReadable` | the object is lent at the moment or belongs to another process | try again later |
| `stale` | the code was changed after it was read | read it again |
| `dependenciesChanged` | somebody changed what this workspace relies on. The news stands before the error | read it and call again |
| `conflict`, `filesChanged` | the file was changed outside the image | [take it in or undo it](changes-and-recovery.md#when-files-change-outside-the-image) |
| `declined` | you chose *keep* | |
| `awaitingApproval` | another change of this workspace waits for your answer | answer it |
| `approvalPending` | the question waits in the browser, under *Approvals* | answer it there; then Claude calls again |
| `approvalUnavailable` | Claude Code can't show a question, and no browser page is open | |
| `approvalExpired`, `approvalTimedOut` | nobody answered in time, or the answer was used already | |
| `restarted` | the image started anew while the call ran | do it again if it is still wanted |

Claude Code shows a call with a missing argument or an unknown tool as a failed call, without such a word.

## Limits

| What | How much |
|---|---|
| an evaluation | 60 seconds, unless `timeoutSeconds` says more: at most 1,500 with the plugin's image, 240 with a server of your own |
| a single test | 10 seconds, with the same largest values |
| an evaluation that waits at its error | 600 seconds |
| a question to you | 10 minutes |
| a printed result | 10,000 characters |
| objects that a workspace keeps | 64 |
| workspaces | 8 |
| changes that wait to be told | 100 for each workspace; after that it is told to read everything again |
| a name or a `base` in a call | 4,096 characters |
| a whole call | 1 MiB |

Claude Code has limits of its own. It goes on with other things when a call takes more than two minutes, and it puts long
results into a file for Claude to read.

**What a limit can't end.** When an evaluation is stopped, it may still clean up after itself (`ensure:`), and nothing cuts
that short. If this takes more than five seconds, the answer comes all the same and names the process in `stillRunning`.
Until it has ended, this workspace takes no other evaluation; the others go on. A test gets two seconds, and then the next
one runs.
