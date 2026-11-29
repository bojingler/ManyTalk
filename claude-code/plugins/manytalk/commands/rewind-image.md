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
   `unit` whose files they now are; its `journal` names the open unit and lists the last units
   closed, newest first, each with its `label` and its time (`closedAt`, UTC). When the user asked
   for a unit by what it holds (a label, a time) rather than by its number, take the number from
   there; when the number they gave is not the one they describe, ask before going on.
2. Call `rewind_image`, with `unit` the number the user gave in `$ARGUMENTS`, or the number of the
   unit whose label or time they gave there, else without it (the unit the files match, else the
   last closed one). Pass `force: true` only when the user asked for their hand edits to be
   restored over too; they stay in the journal's store either way.
3. Report from its answer: the unit, with its label and time, the files restored, kept as found and
   removed, the methods installed again (not written to any file), and the entries offered by `seq`
   and unit. Say that `replay_entry` and `replay_unit` apply the offered changes again — each only
   if its target is as it was —, and that an offered evaluation is never run again by itself.

Under `manytalk serve --mcp` the image cannot restart in place: say so, and that a restart of the
server recovers its files the same way.
