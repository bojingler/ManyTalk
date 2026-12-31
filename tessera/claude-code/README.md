# TESSERA's Claude Code plugin

`tessera` teaches Claude how to develop TESSERA applications on ManyTalk: remote objects in homes,
requests that run at most once per key, and every answer with the caller's next step. It is a
plugin of its own, in a marketplace of its own (the decision T34), beside ManyTalk's
`manytalk` plugin, which it needs: `manytalk` starts the application's live image as an MCP server
and teaches the workflow and the language, and `tessera` works through that image.

## Installing

A project of its own can't build on TESSERA yet (ManyTalk's `--project` knows the kernel and one project). So the
application's packages go into `tessera/src` beside TESSERA's, on a branch of your own, and the directory `tessera/` of
the checkout is the project in which you install the plugins and start Claude Code. Every `--project .` in the skills
is meant there.

Add both marketplaces once, then install both plugins in that directory:

```sh
claude plugin marketplace add <checkout>/claude-code
claude plugin marketplace add <checkout>/tessera/claude-code
claude plugin install manytalk@manytalk --scope project
claude plugin install tessera@tessera --scope project
```

`<checkout>` is a checkout of ManyTalk's repository.
[`docs/use/claude-code.md`](../../docs/use/claude-code.md) explains the `manytalk` plugin's setup and
options.

## What it holds

| Part | What |
|---|---|
| `plugins/tessera/skills/requests` | Writing requests and reading their answers: keys, sessions and retries under the same request ID, the rules of a turn, strict queries and stale reads, every answer and the next step; `references/answers.md` is a copy of [`../docs/answers.md`](../docs/answers.md) |
| `plugins/tessera/skills/modelling` | Designing an application's objects: what a home may hold (residents, the kernel's five collections, values) and what is not persistable, stand-ins at the edge of a home, which values cross, deep immutability, the hashed order of a `Set` or `Dictionary`, what a turn is charged toward the transition bound and how to keep turns small; `references/modelling.md` is a copy of [`../docs/modelling.md`](../docs/modelling.md) |
| `plugins/tessera/skills/testing` | Testing an application under faults at four levels: one home in one image, a simulated group of three with scheduled faults and crash points, real node loops in one image, node processes killed and restarted; what to assert; `references/testing.md` is a copy of [`../docs/testing.md`](../docs/testing.md) |
| `plugins/tessera/skills/operating` | Running a group as node processes: starting, stopping and killing nodes, a caller in another process with its redirects and retries, what survives a node's end, the limits; `references/deploying.md` is a copy of [`../docs/deploying.md`](../docs/deploying.md) |
| `plugins/tessera/evals/rule-retry-under-the-same-key` | A graded case: a checkout that retries without ever selling twice |

## Kept true

The decision T36: a change to a request, answer or turn rule, a profile bound, a node
option, or a class or selector a skill names changes the skill, its references and the pages in
[`../docs/`](../docs/) in the same commit. `tessera/tools/plugin_check.py` checks what a tool can
see of it, in `scripts/check.sh`'s lane I: the manifests at the workspace's version; each
reference that copies a page is that page's rendering (`--write` writes them); every class a
skill names (`Tessera…`) is a class of the project; and every example a skill marks
(```` ```smalltalk run ````, ```` ```tonel ````) is evaluated in the project's image, as
`tools/plugin_check.py` does for `manytalk`.
