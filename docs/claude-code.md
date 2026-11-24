# Claude Code and the plugin `manytalk`

ManyTalk ships a Claude Code plugin, `manytalk`, in the repository's `claude-code/` and in the
release archive beside `corpus/` and `docs/` ([ADR-035 H](adr/ADR-035-claude-code-mcp.md); the
administrator's decision D119; slice WS-CC1). With it Claude Code develops an application project
against a live image: the plugin starts the image's MCP endpoint, `manytalk mcp`, for the project,
and its six skills teach Claude the workflow, the language and the rest. This page says what the
plugin is, how it is installed, and how it is kept true to the release: its check and its evals.
The full guide of ADR-035 G — the attach mode over HTTP, the two tokens, the security profile, the
troubleshooting and Windows — is slice WS-CC2's and extends this page.

In `main`, not released: the plugin ships with the release after 0.5.

## 1. What the plugin is

`claude-code/` is a Claude Code **marketplace**, `manytalk`, of one plugin, also `manytalk`:

| Path | What |
|---|---|
| `claude-code/.claude-plugin/marketplace.json` | the marketplace `manytalk`, its one entry `./plugins/manytalk` |
| `claude-code/plugins/manytalk/.claude-plugin/plugin.json` | the plugin: its name, the release's version, and one option, `manytalk`, the binary |
| `claude-code/plugins/manytalk/.mcp.json` | the MCP server `image`: `${user_config.manytalk} mcp --project ${CLAUDE_PROJECT_DIR}`, a call's wall clock 1 560 s |
| `claude-code/plugins/manytalk/skills/<name>/` | the six skills, each a `SKILL.md` with its `references/` |
| `claude-code/plugins/manytalk/hooks/hooks.json` | the recovery's end intents: `Stop` and `UserPromptSubmit` call the image's `checkpoint` (ADR-035 J.5) |
| `claude-code/plugins/manytalk/commands/rewind-image.md` | `/manytalk:rewind-image [unit]`, the user's command (ADR-035 J.7) |
| `claude-code/plugins/manytalk/evals/` | the evals: cases, mocks of the server, the scratch project |

- **The server.** Claude Code starts `manytalk mcp --project <the project>` at the session's start
  and stops it at its end ([the command line](cli.md#mcp)): a fresh image built from the kernel
  and the project's files, its code changes written back to the project's sources, never saved.
  In `/mcp` it is `plugin:manytalk:image`; Claude Code calls its tools
  `mcp__plugin_manytalk_image__<tool>`. Every tool, its arguments and its hints:
  [the tools' table](../claude-code/plugins/manytalk/skills/workflow/references/tools.md),
  generated from the image. The server's `timeout` (1 560 000 ms) is the image's own bound of a
  call, 1 500 s, and a margin, below Claude Code's 30-minute idle window of a stdio call, so that
  the image ends a long call and says why (ADR-035 E.4, H.2).
- **The skills**, invoked as `/manytalk:<name>` or by Claude when their description fits:

  | Skill | What it teaches |
  |---|---|
  | `workflow` | The project's layout and the loop: orient, change through the code tools, try with `evaluate` in a workspace, `run_tests`, review `git diff`, prove the files with `manytalk test --project .`; workspaces and handles, limits and cancelling, write-back's replies, results read as data. Its `allowed-tools` are the image's read-only tools, granted for the turn that invokes it |
  | `language` | ManyTalk beside standard Smalltalk: the two roots, assign-once temporaries and `var`, one `under:` plan per operation, value classes, sealed class-side state and its forms, package policies, the classifier and new versions |
  | `concurrency` | Futures and tasks, task scopes and parallel collections, actors, ownership and boundaries, shared storage, transactions, Level 0's flags; which construct for which job |
  | `testing` | SUnit in ManyTalk, `run_tests` in the live image against `manytalk test --project` from the files, seeds, schedule scripts and checkpoints |
  | `diagnostics` | The `diagnostics` views, a failure's stack, the transcript, cancelling, and §31's rule that an observation decides nothing |
  | `converting` | Classic Smalltalk into ManyTalk: `manytalk convert`, the package policies, the two roots, class-side state, `manytalk lint` |

- **The option** `manytalk` is the command the server starts: `manytalk` on `PATH` by default,
  else the binary's path in an unpacked release.
- **The hooks** ([ADR-035 J.5](adr/ADR-035-claude-code-mcp.md); slice WS-RJ1): at a turn's end
  (`Stop`) and before the next prompt (`UserPromptSubmit`) a hook of type `mcp_tool` calls
  `plugin:manytalk:image`'s `checkpoint`, 5 seconds at most: an end intent, after which the image
  closes the unit — a snapshot of the project's files in its change journal — at its next moment
  with no call in flight. The answer has no content, so a hook adds nothing to the context; a hook
  is a hint, never the only source of a unit, and fails without effect when the image hangs. The
  `Stop` hook passes Claude Code's `background_tasks`, which hold the close while background work
  runs. No prompt text reaches the image.
- **The command** `/manytalk:rewind-image [unit]` (J.7; only the user invokes it): the image
  rebuilt from the files as they were at a unit's close — the unit they now match after `/rewind`,
  a checkout or a hand edit, by default — with every later change offered for `replay_entry` and
  `replay_unit`. The workflow skill's section 9 is the agent's side of recovery.

## 2. Installing it

On macOS, from a release archive (the archive of `scripts/package.sh` for a checkout):

1. **ManyTalk in a stable place.** Unpack the archive and point a stable path at it — for example
   `~/manytalk/current`, a symbolic link to the release's directory, swapped at an upgrade — and
   put `manytalk` on `PATH` through a symbolic link to `~/manytalk/current/manytalk`. The binary
   finds the kernel's corpus next to itself through the link (the archive's layout); a checkout's
   `target/release/manytalk` has none beside it, so build the archive with `scripts/package.sh` and
   unpack it instead.
2. **The marketplace, once per machine**:
   `claude plugin marketplace add ~/manytalk/current/claude-code`. Claude Code reads a marketplace
   added from a local path in place, so an upgrade is the link swapped and the session restarted
   (or `/reload-plugins`): no marketplace added again, no plugin reinstalled. A plugin read in place
   is not pinned by its `version`; it is whatever the path holds (ADR-035 H.1, H.3).
3. **The plugin, in each application's repository**:
   `claude plugin install manytalk@manytalk --scope project`, which records the plugin in the
   project's `.claude/settings.json` for everyone who clones it. Project scope, so that an image
   starts only where an application is: a user-scope install would start one in every session.
   Claude Code asks for the option `manytalk` when the plugin is enabled; accept `manytalk`, or
   give the binary's path (also `--config manytalk=<path>` on the install, or `/config`).
4. **The project**: `project.st` at its root, its packages under `src/<Package>/`, a test package,
   and `build/` in its `.gitignore` ([the command line](cli.md#application-projects);
   `examples/shapes` in the repository is one). In a directory without `project.st` the server
   serves the kernel image with no write grant and `image_info` says so.
5. **Start `claude` in the project.** `/mcp` shows `plugin:manytalk:image` connected; the server's
   instructions point Claude at `manytalk:workflow`. A server marked failed shows its standard
   error there; **Reconnect** builds a fresh image from the files.
6. **The read-only tools allowed** (ADR-035 D.6). Claude Code asks before every MCP tool call
   unless an allow rule says otherwise; the workflow skill grants the read-only tools only for the
   turn that invokes it. The durable place is the project's `.claude/settings.json`:

   ```json
   {
     "permissions": {
       "allow": [
         "mcp__plugin_manytalk_image__image_info",
         "mcp__plugin_manytalk_image__inspect",
         "mcp__plugin_manytalk_image__transcript",
         "mcp__plugin_manytalk_image__list_packages",
         "mcp__plugin_manytalk_image__list_classes",
         "mcp__plugin_manytalk_image__find_class",
         "mcp__plugin_manytalk_image__describe_class",
         "mcp__plugin_manytalk_image__method_source",
         "mcp__plugin_manytalk_image__implementors",
         "mcp__plugin_manytalk_image__senders",
         "mcp__plugin_manytalk_image__class_references",
         "mcp__plugin_manytalk_image__export_tonel",
         "mcp__plugin_manytalk_image__classify_class",
         "mcp__plugin_manytalk_image__diagnostics"
       ]
     }
   }
   ```

   `evaluate`, `run_tests` and every code change keep asking unless the developer allows them too.

Windows (`manytalk.exe`, PowerShell) is slice WS-MC4's.

## 3. Resources and the `@` mention

The server also offers read-only resources for a person to pull into a conversation (ADR-035 E.7):
`manytalk://class/{name}` and `manytalk://package/{name}` (Tonel text), `manytalk://transcript`
and `manytalk://image`. Claude Code's documentation gives a mention's form as
`@server:protocol://resource/path` and registers the plugin's server as `plugin:manytalk:image`; it
shows no mention of a plugin server's resource. By that form a class reads
`@plugin:manytalk:image:manytalk://class/Square`, which is unconfirmed until a session shows it;
typing `@` lists the resources beside the files, searchable, so pick one from the menu. In
`claude -p` a mention stays plain text, so the evals do not exercise it.

## 4. Kept true to the release: the check

**The rule** (ADR-035 H.5, as [the command line's page](development.md#conventions) has its own): a
change that adds, removes or changes a tool, its arguments or results, a project option, or a
language rule a skill states updates the skills and this page in the same change.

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
- **tools**: every tool a skill, this page or an eval names is in the image's table, which
  `manytalk mcp --list-tools` prints from a fresh image — a name is an
  `mcp__plugin_manytalk_image__<tool>` anywhere, or an inline code span that is a snake_case word —;
  every mock mocks a tool of the table; the commands' files are read as the skills are, and every
  hook of type `mcp_tool` calls `plugin:manytalk:image`, a tool of the table with that tool's
  arguments, within J.5's 5 seconds (slice WS-RJ1); the workflow skill's `references/tools.md` and
  the evals' `mocks/image/_tools.json` are the table's renderings;
- **examples**: every example a skill marks evaluates to what it shows, under
  `manytalk run --eval` over the fresh image — a fenced block ```` ```smalltalk run ```` ends with
  its expected standard output, one `"=> <line>"` comment a line (a `"` inside doubled); a block
  ```` ```smalltalk refused ```` must fail with each `"=> <text>"` in standard error; a block
  ```` ```tonel ```` must read (`manytalk inspect` over a package of its own). Other fences are not
  run;
- **instructions**: the server's instructions, as `initialize` answers them under `--project`,
  within E.9's 1 500 characters and whole, naming `manytalk:workflow`;
- **scratch** and **evals**: the evals' scratch project (below) the rendering of
  `examples/shapes`, every case readable with at least one grader of a known type, and the scratch
  project built with `manytalk build --project`;
- **validate**: `claude plugin validate --strict` over the marketplace and over the plugin runs
  only when the administrator sets `MT_PLUGIN_VALIDATE=1`, and is reported skipped otherwise: no
  agent and no automatic check runs `claude`, even where it is installed (the integrator's ruling
  on H.5, for the administrator to confirm; ADR-035's notes of slice WS-CC1).

`--write` regenerates `tools.md`, `_tools.json`, the scratch project's script with every case's
copy, and the agent mock's copy of the project's sources; commit what it changes.

## 5. The evals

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
