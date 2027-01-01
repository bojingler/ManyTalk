---
description: Rebuild the live ManyTalk image from the project's files as they were at a unit's close — after /rewind, a git checkout or a hand edit of the Tonel files
argument-hint: "[unit, or its label]"
disable-model-invocation: true
allowed-tools: mcp__plugin_manytalk_image__image_info, mcp__plugin_manytalk_image__rewind_image
---

Rewind this ManyTalk project's live image (ADR-035 J.7): the image is rebuilt from the project's
Tonel files as they were at the close of a unit — the unit the files now match, or the one the
user names — and every change after that unit is offered again, never lost.

1. Call `image_info`. Its `filesChanged` names the files that no longer match the image and the
   `unit` whose files they now are; its `journal` names the open unit and lists the last 8 units
   closed, newest first, each with its `label` and the date and time of its close (`closedAt`,
   ISO 8601 in UTC). When the user asked for a unit by what it holds (a label, a time) rather than
   by its number, take the number from there. Ask the user which unit they mean, naming the
   candidates with their numbers, labels and times, and go on only with their answer, when two
   listed units carry the label they gave, when no listed unit carries it (it may be older than
   the 8 listed: ask for its number), or when the number they gave is not the unit they describe.
2. Call `rewind_image`, with `unit` the number the user gave in `$ARGUMENTS`, or the number of the
   one unit whose label or time they gave there, else without it (the unit the files match, else the
   last closed one). Pass `force: true` only when the user asked for their hand edits to be
   restored over too; they stay in the journal's store either way. Where others have changed code
   since that unit, or have run code in the browser, or an application in the image serves, a
   dialog asks the user; `force` doesn't answer it. On `declined` nothing was rewound: ask what
   they want instead.
3. Report from its answer: the unit, with its label and time, the files restored, kept as found and
   removed, the methods installed again (not written to any file), and the entries offered by `seq`
   and unit. Say that `replay_entry` and `replay_unit` apply the offered changes again — each only
   if its target is as it was —, that an offered evaluation is never run again by itself, and that
   the objects of the image before are gone, with what was stored in them.

Under `manytalk serve --mcp` the image cannot restart in place, and no unit's files are restored: say
so, and that the user takes the files back with git, stops the server and starts it again. The image
is then built from the files as they are. Nothing is offered for replay: a clean stop ends the
session, whose changes stay readable in `build/journal/previous/1/journal.jsonl`. Only a server that
crashed recovers to its last closed unit at its next start and offers what followed.
