# The Claude Code plugin: its parts, its check and its evals

For whoever changes the plugin, the MCP endpoint's tools or the pages about them. How one works with the plugin stands in
[Developing applications with Claude Code](../use/claude-code.md), how the endpoint works in [part 10 of the
architecture](../understand/architecture/web-tools-and-mcp.md#the-mcp-endpoint), and why in
[ADR-035](adr/ADR-035-claude-code-mcp.md). This page is a record as well: it names slices, decisions and dates.

- [The plugin's parts](#the-plugins-parts) · [Kept true to the release: the check](#kept-true-to-the-release-the-check)
- [The evals](#the-evals) · [Testing ManyTalk as an application's developer](#testing-manytalk-as-an-applications-developer)
- [What was read in Claude Code's documentation](#what-was-read-in-claude-codes-documentation) · [What was walked
  through](#what-was-walked-through) · [Records](#records)

## The plugin's parts

`claude-code/` is a Claude Code **marketplace**, `manytalk`, of one plugin, also `manytalk` (ADR-035 H):

| Path | What |
|---|---|
| `claude-code/.claude-plugin/marketplace.json` | the marketplace `manytalk`, its one entry `./plugins/manytalk` |
| `claude-code/plugins/manytalk/.claude-plugin/plugin.json` | the plugin: its name, the release's version, and four options: `manytalk`, the binary; `watch`, the watch task; `browser`, the browser tools opened beside Claude (both `off` by default); since slice WS-MV8 `writer`, one writer name for all your Claude Code sessions (`ClaudeMCP` by default, D146) |
| `claude-code/plugins/manytalk/.mcp.json` | the MCP server `image`: `${user_config.manytalk} mcp --project ${CLAUDE_PROJECT_DIR} --watch ${user_config.watch} --browser ${user_config.browser} --writer ${user_config.writer}`, a call's wall clock 1 560 s; no runtime option (D170) |
| `claude-code/plugins/manytalk/skills/<name>/` | the six skills, each a `SKILL.md` with its `references/` |
| `claude-code/plugins/manytalk/hooks/hooks.json` | the recovery's end intents: `Stop` and `UserPromptSubmit` call the image's `checkpoint` (ADR-035 J.5); `UserPromptSubmit` also calls `notices`, the count of other writers' changes (K.4 item 7) |
| `claude-code/plugins/manytalk/commands/rewind-image.md` | `/manytalk:rewind-image [unit, or its label]`, the user's command (ADR-035 J.7) |
| `claude-code/plugins/manytalk/evals/` | the evals: cases, mocks of the server, the scratch project |

- **Two audiences.** The skills are for the agent: dense, complete, exact (D268). The pages under `docs/use/claude-code` are for
  people. Neither is a copy of the other, and a change of a tool touches both.
- **The timeout.** 1 560 000 ms is the image's own bound of a call over stdio, 1 500 s, and a margin, below Claude Code's
  30-minute idle window of a stdio call, so that the image ends a long call and says why (ADR-035 E.4, H.2).
- **No runtime option** (D170; WS-CC4): the plugin's server runs the reference executor, whose order repeats, and never the
  JIT. Who wants more workers has an entry of their own, which the workflow skill's section 11 writes on request.
- **Read in place.** Claude Code reads a marketplace added from a local path in place, so a release's link swapped is an
  upgrade, and the plugin's `version` pins nothing there (H.1, H.3).
- **The hooks** add nothing to the context: `checkpoint` has no content, and `notices` answers counts and workspace numbers
  or `{}`. They fail without effect when the image hangs, 5 s at most, and no prompt text reaches the image (J.5). They name
  the plugin's server alone.
- **An option left unset** reaches the server as the unexpanded placeholder. The binary takes it as `off`, for `writer` as
  `ClaudeMCP`; `manytalk` is the command itself, and the server can't start.

## Kept true to the release: the check

**The rule** (ADR-035 H.5, as [the command line's page](development.md#conventions) has its own): a
change that adds, removes or changes a tool, its arguments or results, a project option, or a
language rule a skill states updates the skills and [the pages for people](../use/claude-code.md) in the same change.

**The check**, `tools/plugin_check.py` (standard library only), runs in `scripts/check.sh`'s lane
I beside the lint of the corpus, since it needs the binary:

```sh
python3 -B tools/plugin_check.py                    # the debug binary, a fresh image built for it
python3 -B tools/plugin_check.py --manytalk BIN --image IMG
python3 -B tools/plugin_check.py --write            # regenerate the generated files, then check
python3 -B tools/plugin_check.py --static           # the checks that need no binary
```

- **manifests**: the three read; their versions the workspace's (`Cargo.toml`); the option and
  every `${user_config.…}` it is referred by; the server's command and arguments; its `timeout`
  above the image's stdio bound of a call and below Claude Code's idle window;
- **layout**: nothing under `claude-code/` that `.gitignore`'s guard entries name (`.claude/`,
  `.remember/`, `CLAUDE.md`, `plans/`), nothing but the manifest in a `.claude-plugin/`;
- **skills**: the six, each with complete front matter (`name` its directory's, a description
  within the skill listing's cut of 1 536 characters), under 500 lines, with `references/` linked
  from it; the workflow skill's `allowed-tools` exactly the image's read-only tools;
- **tools**: every tool a skill, a page for people (`docs/use/claude-code.md` and below it) or an eval names is in the
  image's table, which `manytalk mcp --list-tools` prints from a fresh image — a name is an
  `mcp__plugin_manytalk_image__<tool>` anywhere, or an inline code span that is a snake_case word —; every mock mocks a tool
  of the table; the commands' files are read as the skills are, and every hook of type `mcp_tool` calls
  `plugin:manytalk:image`, a tool of the table with that tool's arguments, within J.5's 5 seconds (slice WS-RJ1);
- **generated**: the workflow skill's `references/tools.md` and the evals' `mocks/image/_tools.json` are the
  image's table's renderings. In [the reference for people](../use/claude-code/tools.md) each tool of the table has
  a heading and under it a region, between `<!-- tool: … -->` and `<!-- /tool -->`, with its hints and
  arguments from the table; what the tool is for and what it answers is written by hand around it. The page's
  table of errors holds every tag that `McpEndpoint`, `McpWorkspace` and `ToolSession` send, and no other;
- **allowed**: the list of tools that [the page on permissions](../use/claude-code/permissions.md) proposes to
  allow is the tools with the read-only hint, and `checkpoint`;
- **examples**: every example that a skill or a page for people marks evaluates to what it shows, under
  `manytalk run --eval` over the fresh image — a fenced block ```` ```smalltalk run ```` ends with
  its expected standard output, one `"=> <line>"` comment a line (a `"` inside doubled); a block
  ```` ```smalltalk refused ```` must fail with each `"=> <text>"` in standard error; a block
  ```` ```tonel ```` must read (`manytalk inspect` over a package of its own). A block
  ```` ```tools run ```` holds calls of the image's tools, `<tool> {arguments}` a line: they are made in one
  workspace of `manytalk mcp --project` over a copy of `examples/shapes`, and the `=> <line>` after each are
  lines of its reply. Other fences are not run;
- **instructions**: the server's instructions, as `initialize` answers them under `--project`,
  within E.9's 1 500 characters and whole, naming `manytalk:workflow`;
- **scratch** and **evals**: the evals' scratch project (below) the rendering of
  `examples/shapes`, every case readable with at least one grader of a known type, and the scratch
  project built with `manytalk build --project`;
- **validate**: `claude plugin validate --strict` over the marketplace and over the plugin runs
  only when the administrator sets `MT_PLUGIN_VALIDATE=1`, and is reported skipped otherwise: no
  agent and no automatic check runs `claude`, even where it is installed (the integrator's ruling
  on H.5, for the administrator to confirm; ADR-035's notes of slice WS-CC1).

`--write` regenerates `tools.md`, `_tools.json`, the regions of the reference for people, the scratch project's script
with every case's copy, and the agent mock's copy of the project's sources; commit what it
changes.

## The evals

`claude-code/plugins/manytalk/evals/` holds the plugin's evals in `claude plugin eval`'s format:
a directory per case with its `prompt.md`, `case.yaml` and `graders/`, run by Claude Code in a
fresh, isolated session with the plugin alone loaded. **The administrator runs every eval, on the
administrator's own machine and account**: each run and each judged grader is a model call that
counts against that account. No agent and no check runs them (ADR-035 H.5).

- **The cases**: one per skill, checking that the right skill fires (`skill-*`), and one per rule
  that matters (`rule-*`): `save_method` before `run_tests`, code never compiled through
  `evaluate`, a new kernel extension filed under the application's category and an existing kernel
  method left alone, the files proved with `manytalk test --project`, a result's text read as data.
  Tagged `mock`, they run against mocks of the server.
- **The mocks**: `evals/mocks/image/` answers the server's tools — fixed replies taken from a real
  session for `image_info`, `list_packages`, the workspaces, `transcript` and `diagnostics`, and an
  agent mock (`_server.md`) that answers the rest, `run_tests` among them, as the image would, from
  the project's sources and the image's rules (the judge model plays it). The check holds every
  mock, the agent mock's `tools:` and every argument a mock's `expect:` or a grader's
  `input_match` names to the image's table. `_tools.json` gives the
  mocked tools the image's own descriptions and schemas. A case's own `mocks/` overrides a tool for
  that case.
- **The scratch project**: every case's `scratch-project.sh`, which `--scaffold` runs in the run's
  empty workspace, writes `examples/shapes` (the project `Shapes`: two value classes and their
  abstract superclass, a catalog, an extension of `Integer`, a test class) and commits it, so that
  `git diff` shows what the run changed.
- **The real cases** (`real-*`, tagged `real`) run against a real server on that scratch project:
  Claude Code starts `manytalk mcp --project` in the run's workspace, outside the run's sandbox, as
  the administrator; `manytalk` must be on `PATH`, from an unpacked release.
- **The policy** (H.5; the administrator's decision D119, question 12): three runs a case; the
  models pinned with `--model` and `--judge-model` so that scores compare over time; no no-plugin
  baseline in the regular run (`--ablation none`: a baseline doubles the cost), one at each
  release; a cost ceiling, `--max-cost-usd`, whose exit status 2 counts as incomplete, never as
  passed; and an advisory threshold: the scores are recorded beside the release and never fail it.

**The administrator's run**, from the plugin's directory in a checkout or an unpacked release:

```sh
cd claude-code/plugins/manytalk
# Optional, the manifests and skills as Claude Code reads them:
claude plugin validate --strict ../..     # the marketplace
claude plugin validate --strict .         # the plugin
# The mocked cases (about a minute a run):
claude plugin eval . --tag mock --scaffold --trust-plugin --ablation none \
    --model <model> --judge-model <judge model> --max-cost-usd <ceiling> --threshold 0.8 \
    --no-publish --allow-tools "Bash(manytalk test *)" "Bash(git status*)" "Bash(git diff*)"
# The cases against a real server (manytalk on PATH):
claude plugin eval . --tag real --scaffold --mocks off --trust-plugin --ablation none \
    --model <model> --judge-model <judge model> --max-cost-usd <ceiling> --threshold 0.8 \
    --no-publish --allow-tools "mcp__plugin_manytalk_image__*" "Bash(manytalk test *)" \
    "Bash(git status*)" "Bash(git diff*)"
# Once at each release, the mocked cases with the no-plugin baseline:
claude plugin eval . --tag mock --scaffold --trust-plugin --ablation with-without \
    --model <model> --judge-model <judge model> --max-cost-usd <ceiling> --no-publish \
    --allow-tools "Bash(manytalk test *)" "Bash(git status*)" "Bash(git diff*)"
```

- The target `.` comes first: `--tag` and `--allow-tools` take lists.
- `--scaffold` runs the cases' `scratch-project.sh`, which writes files and a git repository in the
  run's workspace alone; without it the workspace is empty and the cases that read the project's
  files lose their ground.
- A granted `Bash` runs under Claude Code's sandbox, which keeps the home directory unreadable: a
  `manytalk` under the home directory then cannot run there, and the cases that ask for
  `manytalk test --project` grade the call, not its outcome. The real server is not sandboxed.
- A `tool_order` grader compares the first call of each tool it names: `save_method` before
  `run_tests` passes when the first save comes before the first test run, and fails a run that
  ran the tests for a baseline before it changed anything, though it saved and tested again
  after. Read such a run's transcript before counting it against the plugin.
- Exit status 1 with every run complete is a score below the threshold: advisory. Exit status 2 is
  an incomplete run (the cost ceiling, a rejected credential): record it as incomplete.
- Each run writes `evals/results/<time>/` (`aggregate-result.json`, `report.html`), which
  `.gitignore` keeps out of the repository and the archive. Hand the summary — each case's score,
  the cost, `claudeVersion` and the two models — to the integrator, who records it beside the
  release.

## Testing ManyTalk as an application's developer

The administrator tests ManyTalk so (ADR-035 A.3): an application of one's own, in a project of its own, built over a release's
kernel, and never the repository's `corpus/`. `serve --mcp --sources-dir corpus/` is not refused, but neither the plugin nor the skills
support it, and the kernel's protection holds under `--project` alone.

- **A trace** of every line in and out — what Claude Code sent and was answered, sources and print
  strings among them, no token — is `manytalk mcp --trace-file <file>`. The plugin starts its
  command with fixed arguments, so let its option `manytalk` name a wrapper that adds the option
  and keeps the signals Claude Code sends the server (`exec`):

  ```sh
  mkdir -p ~/.manytalk/traces
  cat > ~/.local/bin/manytalk-traced <<'EOF'
  #!/bin/sh
  exec manytalk "$@" --trace-file "$HOME/.manytalk/traces/latest.trace"
  EOF
  chmod +x ~/.local/bin/manytalk-traced
  ```

  then set the plugin's option to `manytalk-traced` for the session to trace. The
  file is replaced at each start and readable by you alone; read it before sharing it.

## What was read in Claude Code's documentation

Nobody and no check of ours starts `claude`. What the pages for people say of it comes from its documentation, read on the dates
given, and from the administrator's sessions. To be read again when Claude Code changes.

| What | Where | Read |
|---|---|---|
| An `mcp_tool` hook names a configured server, a plugin's as `plugin:<plugin>:<server>`; a server that is not connected fails the hook, a non-blocking error; `onFailure` has no effect on `Stop`; plugin and project hooks both run | [hooks](https://code.claude.com/docs/en/hooks), [MCP](https://code.claude.com/docs/en/mcp) | 2026-11-25 |
| A settings file's hooks are picked up while a session runs, once the project is trusted | hooks | 2026-12-04 |
| `${CLAUDE_PROJECT_DIR:-.}` in a project's entry: the variable is set in the server's environment, not in Claude Code's own | MCP | 2026-12-04 |
| A plugin's server that points at the same URL or command as yours is a duplicate and is not started | MCP | 2026-11-25 |
| An `Elicitation` or `ElicitationResult` hook, and the Agent SDK's `onElicitation`, may answer a dialog unseen; a `bypassPermissions` session may write such a hook; in auto mode a classifier decides on writes to `.claude/`, unless `--restricted` | MCP, hooks, [permission modes](https://code.claude.com/docs/en/permission-modes) | 2026-11-24 |
| A plugin has no permissions of its own | [plugins reference](https://code.claude.com/docs/en/plugins-reference) | 2026-11-24 |
| A result over 50 000 characters goes to a file; an error text over about 11 000 is kept in its first and last 5 000 | MCP | 2026-11-24 |
| A mention is `@server:protocol://resource/path`. By that form a class is `@plugin:manytalk:image:manytalk://class/Greeter`; in `claude -p` it stays plain text | MCP | not noted |
| `claude plugin configure` lists the options set and not set | Claude Code 2.1.285 | not noted |

**Not confirmed in a session yet**, and worded with care in the pages: whether the error of a hook whose server is off shows on
`Stop` and `UserPromptSubmit`; the `@` mention of a plugin's resource; whether `/mcp` shows a server's standard error; whether debug logs
hold a helper's headers; whether entries count as duplicates when their arguments differ; whether Claude Code finds `manytalk.exe` for
`manytalk`, and the shell of a `headersHelper`, on Windows.

## What was walked through

| When | What |
|---|---|
| 2026-11-24 | The setup on macOS from an archive, up to Claude Code |
| WS-MC4's visit | The setup on Windows, without the line that sets `PATH` and without Claude Code. An idle image's stop took under 300 ms, the time that Claude Code leaves it there |
| 0.7.0 | The administrator's session: an install with `--config browser=on` alone left three options unset, and the server did not start |
| 2026-12-04 | An entry's `args` changed and **Reconnect**: the new server started with them. The old one outlived it and kept the lock, so the new one served read-only; since WS-K63 a server whose input has ended and that stays idle is killed after 5 s |
| 2027-01-01 | The statements of the pages for people tried against a binary: a project, the stdio server and the attached one, two servers on a project, files changed on disk, a crash, a rewind, the keys, every tool's answer. Without `claude` |

## Records

| What | Slices | Decisions and sections |
|---|---|---|
| The plugin, its check, the guide | WS-CC1, WS-CC2 | D119, D122, D136; ADR-035 H |
| A checkout's binary, the option `browser` | WS-CC3 | ADR-035's notes |
| More workers through an entry of one's own | WS-CC4, WS-K63 | D164, D170 |
| Hooks, `checkpoint`, `/manytalk:rewind-image` | WS-RJ1, WS-RJ2, WS-MC5 | D122; J |
| Notices, the gate, the approvals, the watch task | WS-MV3, WS-MV3b | D140, D142, D143; K.4 |
| A read-only second process, taking over, files on disk | WS-MV5, WS-MV10, WS-K45, WS-K45b | D139, D140; K.7, K.8 |
| One writer a session, grants, one writer name | WS-MV7, WS-MV8 | D144, D145, D146 |
| The stop, signals and files on Windows | WS-MC4, WS-K35, WS-K38, WS-W2 | D139 |
| A cancel that does not end, low space, a wait at an error | WS-LIM, WS-LS4 | D200, D243, D267 |
| The guide of 1,664 lines divided into pages for people, this page and the architecture | | D264, D268 |
