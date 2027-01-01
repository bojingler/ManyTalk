# Developing applications with Claude Code

ManyTalk lets Claude Code develop an application in a live image of it: Claude browses the
application's classes, evaluates and inspects, changes its code with every change written to the
application's Tonel files, runs its tests in the image and from the files, and reads the
diagnostics — the browser tools' operations, offered as the tools of an MCP server in the image
([ADR-035](../maintain/adr/ADR-035-claude-code-mcp.md); the administrator's decisions D119 and D122). A Claude
Code plugin, `manytalk`, shipped in the repository's `claude-code/` and in the release archive
beside `corpus/` and `docs/`, starts that server for the project and teaches Claude the workflow,
the language and the rest. This page is the guide: what it is, its setup on macOS and Windows,
attaching to a running image, the workflow, the tools, security and permissions, troubleshooting,
recovery, Claude beside the browser and other writers, and how the plugin is kept true to the
release (slices WS-CC1, WS-CC2, WS-RJ1 and WS-MV3).

The plugin and this guide are released with ManyTalk 0.7, MCP's own release (the administrator's
decision D136, question 4); ManyTalk 0.6 carried them as a preview. This page describes ManyTalk
0.11 (version `0.11.0`): the plugin's server stays interpreted by default, and the JIT, since 0.8,
comes with more workers (section 5.2). A project of 0.10 needs no step for 0.11's new image format,
since every start builds the project's image afresh.

1. [What it is and what it is not](#1-what-it-is-and-what-it-is-not)
2. [The plugin](#2-the-plugin)
3. [Setup on macOS](#3-setup-on-macos)
4. [Setup on Windows](#4-setup-on-windows)
5. [Attaching to a running image](#5-attaching-to-a-running-image)
6. [The workflow](#6-the-workflow)
7. [The tools and resources](#7-the-tools-and-resources)
8. [Security and permissions](#8-security-and-permissions)
9. [Troubleshooting](#9-troubleshooting)
10. [Testing ManyTalk this way](#10-testing-manytalk-this-way)
11. [Recovery](#11-recovery)
12. [Claude, the browser and other writers](#12-claude-the-browser-and-other-writers)
13. [Kept true to the release: the check](#13-kept-true-to-the-release-the-check)
14. [The evals](#14-the-evals)

## 1. What it is and what it is not

**For whom.** A developer building an application in ManyTalk with Claude Code, and the
administrator testing ManyTalk as one (section 10). The application is an **application project**
([the command line](cli.md#application-projects)): a directory with a `project.st` and its Tonel
packages under a sources root of its own, `src/` by default, built over the release's kernel.

**Two ways to connect** (ADR-035 C.1):

- **Claude Code starts the image** — the plugin's default. Each session starts
  `manytalk mcp --project <the project>` ([the command line](cli.md#mcp)), which builds a fresh
  image from the kernel and the project's files and serves it over standard input and output: no
  port, no token, nothing to start by hand. The image ends with the session (section 3).
- **Claude Code attaches to a running image**: `manytalk serve --project . --mcp` serves the
  browser tools and the MCP endpoint at `/mcp` on one image, so that you watch Claude's changes in
  the browser, its evaluations in the Processes view and its output in the Transcript, and edit
  beside it (section 5).

**What it is not** (ADR-035 A.2, A.4):

| | ManyTalk's own development | Application development (this guide) |
|---|---|---|
| What changes | the kernel's corpus, the crates, the specification, the ADRs | the application's Tonel packages alone |
| The image | built from a checkout of the repository | the release's kernel and the application, built from both roots |
| What may be written | the kernel's working copy (`serve --sources-dir corpus/`) | the application's sources root; the kernel never |
| The checks | `scripts/check.sh` and the gates | the application's tests: live (`run_tests`) and fresh (`manytalk test --project`) |
| Where an agent learns the rules | [the development guide](../maintain/development.md) | the plugin's skills and this guide |

The image is never saved: changes reach disk only as the Tonel files the code tools write, and as
the project's change journal, from which a crashed or rewound image is recovered (section 11). There
is no debugger (no stepping, no other process's context), one application per image, no loading
of an application into a running kernel (parcels, M10), and no binding beyond 127.0.0.1.

**One writer per project, a second one read-only.** A project's sources are written by one process
at a time: the first `manytalk mcp --project` or `manytalk serve --project` takes the project's lock,
and since slice WS-MV5 a second one for the same project — a second Claude Code session, a server
started beside it — is not refused but **serves the project read-only** (the administrator's
decisions D139 and D140; [ADR-035 K.7](../maintain/adr/ADR-035-claude-code-mcp.md)): it browses, evaluates and
tests, says so in `image_info`, at the page and in the refusal of every write, and names the writer
and how to attach to it. When the writer ends — stopped or killed — the read-only process
**takes writing over** within a few seconds (since slice WS-MV10; K.7): it holds the project's lock
from then on, opens the project's change journal, and its next reply and its page say that it writes
now. What the writer before wrote that its image never took in stays listed as changed on disk, and
its writes are refused until you take it in (`adopt_changes`, on your yes; **Load from disk…** in
the browser) or restart the server from the files. Of two read-only processes one takes writing
over and the other goes on reading, naming it; a start after that reads only. To work together,
serve the browser and Claude from one image (section 5); on one image Claude and you are told of
each other's changes (section 12). Files changed on disk while the image runs are noticed and taken
in on your word (section 12).

## 2. The plugin

`claude-code/` is a Claude Code **marketplace**, `manytalk`, of one plugin, also `manytalk`
(ADR-035 H):

| Path | What |
|---|---|
| `claude-code/.claude-plugin/marketplace.json` | the marketplace `manytalk`, its one entry `./plugins/manytalk` |
| `claude-code/plugins/manytalk/.claude-plugin/plugin.json` | the plugin: its name, the release's version, and four options: `manytalk`, the binary; `watch`, the watch task; `browser`, the browser tools opened beside Claude (both `off` by default); since slice WS-MV8 `writer`, one writer name for all your Claude Code sessions (`ClaudeMCP` by default, D146) |
| `claude-code/plugins/manytalk/.mcp.json` | the MCP server `image`: `${user_config.manytalk} mcp --project ${CLAUDE_PROJECT_DIR} --watch ${user_config.watch} --browser ${user_config.browser} --writer ${user_config.writer}`, a call's wall clock 1 560 s; no runtime option (section 2) |
| `claude-code/plugins/manytalk/skills/<name>/` | the six skills, each a `SKILL.md` with its `references/` |
| `claude-code/plugins/manytalk/hooks/hooks.json` | the recovery's end intents: `Stop` and `UserPromptSubmit` call the image's `checkpoint` (ADR-035 J.5); `UserPromptSubmit` also calls `notices`, the count of other writers' changes (K.4 item 7) |
| `claude-code/plugins/manytalk/commands/rewind-image.md` | `/manytalk:rewind-image [unit, or its label]`, the user's command (ADR-035 J.7) |
| `claude-code/plugins/manytalk/evals/` | the evals: cases, mocks of the server, the scratch project |

- **The server.** Claude Code starts `manytalk mcp --project <the project>` at the session's start
  and stops it at its end: a fresh image built from the kernel and the project's files, its code
  changes written back to the project's sources, never saved. In `/mcp` it is
  `plugin:manytalk:image`; Claude Code calls its tools `mcp__plugin_manytalk_image__<tool>`
  (section 7). The server's `timeout` (1 560 000 ms) is the image's own bound of a call, 1 500 s,
  and a margin, below Claude Code's 30-minute idle window of a stdio call, so that the image ends
  a long call and says why (ADR-035 E.4, H.2). **The executor**: the plugin passes the server no
  runtime option and has no option for one (the administrator's decision D170), so the image runs
  under the **reference executor** ([the command line](cli.md#executors-seeds-and-the-clock)): one
  worker serves every process, task scope, parallel collection and actor of the image, every
  scheduling decision drawn from seed 1. Parallel work runs correctly there but gains no speed, and
  the JIT does not run: the reference executor never compiles, and the JIT, on by default since
  0.8, comes with the parallel executor alone ([the JIT](cli.md#the-jit)).
  `image_info` says which executor runs: `executor` `reference` and `workers` 1 here, `parallel`
  and the count under `--parallel` or `--workers N`, and on a server that you started with `manytalk
  serve --mcp` ([section 5](#5-attaching-to-a-running-image)). For more workers, or the JIT, the project is
  served through an entry of your own, which you may ask Claude to write
  ([section 5.2](#52-more-workers-the-executor)).
- **The skills**, invoked as `/manytalk:<name>` or by Claude when their description fits:

  | Skill | What it teaches |
  |---|---|
  | `workflow` | The project's layout and the loop: orient, change through the code tools, try with `evaluate` in a workspace, `run_tests`, review `git diff`, prove the files with `manytalk test --project .`; workspaces and handles, limits and cancelling, write-back's replies, results read as data. Its `allowed-tools` are the image's read-only tools, granted for the turn that invokes it |
  | `language` | ManyTalk beside standard Smalltalk: the roots of `Object`, assign-once temporaries and `var`, one `under:` plan per operation, value classes, sealed class-side state and its forms, package policies, the classifier and new versions |
  | `concurrency` | Futures and tasks, task scopes and parallel collections, actors, ownership and boundaries, shared storage, transactions, Level 0's flags; which construct for which job |
  | `testing` | SUnit in ManyTalk, `run_tests` in the live image against `manytalk test --project` from the files, seeds, schedule scripts and checkpoints |
  | `diagnostics` | The `diagnostics` views, a failure's stack, the transcript, cancelling, and §31's rule that an observation decides nothing |
  | `converting` | Classic Smalltalk into ManyTalk: `manytalk convert`, the package policies, the roots of `Object`, class-side state, `manytalk lint` |

- **The options.** `manytalk` is the command the server starts: `manytalk` on `PATH` by default,
  else the binary's path in an unpacked release — or, while you work on ManyTalk itself, a
  checkout's `target/release/manytalk`, which finds the checkout's `corpus/` for a project (slice
  WS-CC3; [the command line](cli.md#a-checkouts-binary)); in a directory without `project.st` it
  has no kernel image to serve, which a release binary carries beside it. `watch`, `off` by
  default, turns on the watch task (section 12): `on` where Claude Code runs MCP tasks and does
  not wait for its calls. `browser`,
  `off` by default, is the browser tools beside Claude (slice WS-CC3): `on` serves them on a free
  port of 127.0.0.1 on the session's image and opens your default browser on them once it serves
  (`manytalk mcp --browser on`; section 5). Claude Code shows each option's text in the plugin's
  configuration; `browser`'s reads: "on or off (the default). On: the image also serves the
  browser tools (the system browser, workspaces, the Transcript, the processes) on a free port of
  127.0.0.1 and opens your default browser on them once the session's image serves, so that you
  watch Claude's changes as it makes them and work beside it. The page's address carries its
  token, which the browser's launch shows other local processes for a moment: leave it off on a
  shared machine. After the image restarts (a crash, /manytalk:rewind-image) the tab opened
  before reconnects to the new image by itself, on the same address; should another program have
  taken the port meanwhile, your browser opens on the new one." `writer`, `ClaudeMCP` by default
  (slice WS-MV8, the administrator's decision D146), is the one writer every Claude Code session the
  plugin serves writes under (`manytalk mcp --writer`), so that your sessions replace each
  other's code without asking, two at once included; the word `session`, each session is a writer
  of its own (section 12).
- **The hooks** ([ADR-035 J.5](../maintain/adr/ADR-035-claude-code-mcp.md); slice WS-RJ1): at a turn's end
  (`Stop`) and before the next prompt (`UserPromptSubmit`) a hook of type `mcp_tool` calls
  `plugin:manytalk:image`'s `checkpoint`, 5 seconds at most: an end intent, after which the image
  closes the unit — a snapshot of the project's files in its change journal — at its next moment
  with no call in flight. The answer has no content, so a hook adds nothing to the context; a hook
  is a hint, never the only source of a unit, and fails without effect when the image hangs. The
  `Stop` hook passes Claude Code's `background_tasks`, which hold the close while background work
  runs. No prompt text reaches the image. Since slice WS-MV3 a second `UserPromptSubmit` hook calls
  `notices` with Claude Code's `${session_id}`, whose answer — counts and workspace numbers, or
  `{}` — reminds Claude of other writers' changes it has not read yet (section 12). The hooks name
  the plugin's server alone: a server entry of your own gets none of them unless you copy them
  ([section 5.1](#51-hooks-for-an-entry-of-your-own)).
- **The command** `/manytalk:rewind-image [unit, or its label]` (J.7; only the user invokes it):
  the image rebuilt from the files as they were at a unit's close — the unit they now match after
  `/rewind`, a checkout or a hand edit, by default, or the one you name by its number or its label
  (`image_info`'s journal lists the last units with their labels and times, slice WS-MC5) — with
  every later change offered for `replay_entry` and `replay_unit`. The workflow skill's section 9 is
  the agent's side of recovery, this guide's section 11 the user's.

## 3. Setup on macOS

Walked through on 2026-11-24 from an archive of `scripts/package.sh`, unpacked under a scratch
home directory, up to Claude Code: every command below ran as printed there. The steps marked
**(Claude Code)** need Claude Code and await the administrator's walk-through.

### 3.1 ManyTalk in a stable place

ManyTalk comes as the release archive `manytalk-<version>-macos-arm64.tar.gz` with its SHA-256
beside it ([Installing](installing.md)); from a checkout,
`scripts/package.sh` makes the same archive in `build/release/`. A checkout's
`target/release/manytalk` serves too, while you work on ManyTalk itself: it has no kernel's corpus
beside it, which the archive's layout gives the binary, and finds the checkout's `corpus/` instead
for a project (slice WS-CC3; [the command line](cli.md#a-checkouts-binary)) — name it in the
plugin's `manytalk` option (section 3.5). Outside a project it finds no image, where the archive's
binary serves the `kernel.mtimage` beside it. Unpack the archive once under `~/manytalk`, point
`~/manytalk/current` at the release's directory and put `manytalk` on `PATH` through a link into
`~/.local/bin`:

```sh
version=0.11.0                                  # the version in the archive's name
cd ~/Downloads                                  # where the archive and its .sha256 are
shasum -a 256 -c manytalk-$version-macos-arm64.tar.gz.sha256
mkdir -p ~/manytalk
tar xzf manytalk-$version-macos-arm64.tar.gz -C ~/manytalk
ln -sfn manytalk-$version-macos-arm64 ~/manytalk/current
mkdir -p ~/.local/bin
ln -sf ~/manytalk/current/manytalk ~/.local/bin/manytalk
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
source ~/.zshrc
manytalk --version                              # manytalk 0.11.0 (image format …)
```

The binary finds the kernel's corpus and image next to itself through the links. If a browser
downloaded the archive, remove the quarantine attribute after checking the digest
(`xattr -dr com.apple.quarantine ~/manytalk/manytalk-$version-macos-arm64`; [the
Gatekeeper note](installing.md#gatekeeper)). **An upgrade** is the link swapped — unpack the new release beside the old one
and run `ln -sfn manytalk-<new version>-macos-arm64 ~/manytalk/current` — and the next session
(or `/reload-plugins` in a running one) uses it: no marketplace added again, no plugin
reinstalled (ADR-035 H.3).

### 3.2 Claude Code

Install Claude Code and sign in as its documentation says. Its MCP client
([Claude Code's MCP page](https://code.claude.com/docs/en/mcp)) and its plugins
([plugin marketplaces](https://code.claude.com/docs/en/plugin-marketplaces)) are what this guide
uses; nothing of ManyTalk is installed into it but the marketplace and the plugin.

### 3.3 A project

A project is a directory with a `project.st`, its packages under `src/`, a test package, and
`build/` in its `.gitignore` ([the command line](cli.md#application-projects); `examples/shapes`
in the repository is a larger one). `manytalk new` makes one. A first one, as a git repository, with a class and a
test:

```sh
mkdir -p ~/src && cd ~/src
manytalk new greetings       # project.st, src/Greetings, src/Greetings-Tests, .gitignore
cd greetings
git init -q
cat > src/Greetings/Greeter.class.st <<'EOF'
"A greeter, a value: it greets by name with its salutation."
Class {
	#name : #Greeter,
	#superclass : #ValueObject,
	#kind : #value,
	#fields : [ #salutation ],
	#category : 'Greetings'
}

{ #category : #'instance creation' }
Greeter class >> salutation: aString [
	^ self basicNew setSalutation: aString; complete
]

{ #category : #initialization }
Greeter >> setSalutation: aString [
	salutation := aString
]

{ #category : #greeting }
Greeter >> greet: aName [
	^ salutation , ', ' , aName , '!'
]
EOF
cat > src/Greetings-Tests/GreeterTest.class.st <<'EOF'
"Greeter's greeting."
Class {
	#name : #GreeterTest,
	#superclass : #TestCase,
	#category : 'Greetings-Tests'
}

{ #category : #tests }
GreeterTest >> testGreet [
	self assert: ((Greeter salutation: 'Hello') greet: 'World') equals: 'Hello, World!'
]
EOF
git add . && git commit -qm 'Greetings'
manytalk test --project .                       # 1 tests: 1 passed, 0 failed, 0 errors, 0 skipped
```

`manytalk test --project .` builds `build/Greetings.mtimage` from the kernel and `src/` and runs
the application's tests, one fresh process each: the authority before a commit, here as later.

### 3.4 The marketplace, once per machine (Claude Code)

```sh
claude plugin marketplace add ~/manytalk/current/claude-code
```

Claude Code reads a marketplace added from a local path in place, so the link of section 3.1 is
all an upgrade changes. A plugin read in place is not pinned by its `version`; it is whatever the
path holds (ADR-035 H.1).

### 3.5 The plugin, in the project (Claude Code)

```sh
cd ~/src/greetings
claude plugin install manytalk@manytalk --scope project
```

The install records the plugin in the project's `.claude/settings.json`, for everyone who clones
the project. Project scope, so that an image starts only where an application is: a user-scope
install would start one in every session. Claude Code asks for the option `manytalk` when the
plugin is enabled; accept `manytalk`, or give the binary's path (or `/config`). It asks for
`watch` and `browser` too, both `off` by default: `browser` `on` opens the browser tools on the
session's image in your default browser at each start (section 5). It asks for `writer` as well,
`ClaudeMCP` by default (`session` for a writer per session; section 12). A plugin installed
before an option leaves its placeholder unexpanded, which the binary takes as `off` — and, for
`writer`, as the default name.

**Options on the command line: name all four.** `claude plugin install … --config <key>=<value>`
sets only the options it names: 0.7.0's walk-through installed with `--config browser=on` alone,
and Claude Code then said `3 userConfig options not yet set` — `manytalk`, `watch` and `writer`
were unset. An unset option's placeholder reaches the server's command line unexpanded, and
`manytalk` is the server's command itself, so the server cannot start; its default (`manytalk`)
is the configuration dialog's, not the command line's. Give every option:

```sh
claude plugin install manytalk@manytalk --scope project \
  --config manytalk=manytalk --config watch=off --config browser=on --config writer=ClaudeMCP
```

(`manytalk=<path>` for a binary not on `PATH`, `writer=session` for a writer per session). After an
install that named fewer, `claude plugin configure manytalk@manytalk` lists each option as `set` or
`not set` — so Claude Code's documentation says (Claude Code 2.1.285 or later); not yet walked
here —, and `/plugin configure manytalk@manytalk` in a session opens the dialog that sets them;
then start the session again.

### 3.6 The read-only tools allowed

Claude Code asks before every MCP tool call unless an allow rule says otherwise (ADR-035 D.6); the
workflow skill grants the read-only tools only for the turn that invokes it. The durable place is
the project's `.claude/settings.json`, beside what the install wrote there:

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
      "mcp__plugin_manytalk_image__diagnostics",
      "mcp__plugin_manytalk_image__watch_changes",
      "mcp__plugin_manytalk_image__notices",
      "mcp__plugin_manytalk_image__checkpoint",
      "Bash(manytalk test --project .)"
    ]
  }
}
```

These are the tools whose annotations say read-only (section 7); `checkpoint`, which the plugin's
hooks call at every turn's end and which writes the change journal alone (section 11); and the
workflow's proof, exactly `manytalk test --project .`. No rule for `git status` or `git diff`:
Claude Code runs its read-only git commands without asking, and a prefix rule such as
`Bash(git diff*)` would also allow `git difftool -x <command>`, which runs any command, and
`git diff --output=<file>`, which writes any file — for everyone who clones the project.
`evaluate`, `answer_evaluation`, `run_tests`, `open_workspace`, `watch`, `unwatch`, the replays, the rewind and every
code change keep asking unless you allow them too; section 8 says what allowing them grants. An
allow rule never answers the image's own approval dialog (section 12): that one is yours.

### 3.7 The first session (Claude Code)

Start `claude` in the project:

```sh
cd ~/src/greetings
claude
```

- `/mcp` shows `plugin:manytalk:image` connected. Its first start builds the image (a second or
  two); a server marked failed is section 9's first entry.
- The server's instructions point Claude at `/manytalk:workflow`; ask, for example, "Add
  `Greeter >> greetAll:`, which greets every name of a collection, with a test, and prove it".
- What follows — as the server answered the same calls of a scripted client in the
  walk-through —: `image_info` names the project `Greetings`, its packages and the write grant
  `src/`; `save_method` answers the file it wrote, `Greetings/Greeter.class.st`, under the sources
  root; `open_workspace` answers a handle and the session's number (`session 1 mcp …` in the
  Processes view); `evaluate` in it answers `#('Hi, Ann!' 'Hi, Bob!')`; `run_tests` passes
  `GreeterTest`'s tests in the image; `git diff` shows the method in
  `src/Greetings/Greeter.class.st`; and `manytalk test --project .` proves the files from a fresh
  image.
- Leave with `/exit`: Claude Code stops the server, every workspace is closed, and what the image
  held beyond the files is gone (section 6).

## 4. Setup on Windows

Written from ADR-035, the Windows notes of [Installing](installing.md) and the notes of slices WS-K35, WS-K38 and WS-MC3,
and corrected by slice WS-MC4's visit to the administrator's Windows machine, which ran the
commands below but the `PATH` line (a user setting the visit changes nothing of) and Claude Code's
steps, the administrator's own. The same steps as on macOS, in PowerShell with `manytalk.exe`:

```powershell
$version = '0.11.0'                             # the version in the archive's name
cd $HOME\Downloads
(Get-FileHash .\manytalk-$version-windows-x86_64.zip -Algorithm SHA256).Hash -eq (Get-Content .\manytalk-$version-windows-x86_64.zip.sha256).Split(' ')[0]   # True
Unblock-File .\manytalk-$version-windows-x86_64.zip
New-Item -ItemType Directory -Force $HOME\manytalk | Out-Null
Expand-Archive .\manytalk-$version-windows-x86_64.zip -DestinationPath $HOME\manytalk
New-Item -ItemType Junction -Path $HOME\manytalk\current -Target $HOME\manytalk\manytalk-$version-windows-x86_64 | Out-Null
[Environment]::SetEnvironmentVariable('Path', "$HOME\manytalk\current;" + [Environment]::GetEnvironmentVariable('Path', 'User'), 'User')
```

- **A new PowerShell window** then finds `manytalk` (`manytalk --version`). The junction plays the
  link's part and needs no administrator's rights; an upgrade removes it
  (`cmd /c rmdir "$HOME\manytalk\current"`, which leaves the release's directory) and makes it
  again for the new release.
- **SmartScreen and Smart App Control**: the archive is unsigned; `Unblock-File` before the
  extraction, and what Smart App Control refuses
  ([Installing](installing.md#smartscreen)).
- **The project**: the files of section 3.3, saved as UTF-8 by an editor — with or without a
  byte-order mark, with CRLF or LF line ends: the build, the poll and the image's saves read them
  alike, a save keeping the mark (slice WS-MC4) —, then `manytalk test --project .`. A file
  rewritten with the same size within a few milliseconds of the image's own write of it is noticed
  too, however late the next poll comes (slice WS-W2; 0.6.0 could miss it).
- **Claude Code**: `claude plugin marketplace add $HOME\manytalk\current\claude-code` once, and
  `claude plugin install manytalk@manytalk --scope project` in the project, as on macOS. Whether
  Claude Code starts the option's default, `manytalk`, as `manytalk.exe` from `PATH` is for
  WS-MC4 to confirm; if it does not, give the option the full path
  (`$HOME\manytalk\current\manytalk.exe`, written out).
- **The stop**: Claude Code closes the server's standard input and ends its process tree 300 ms
  later, which can come before the image's clean stop has finished (it has 5 s after the end of
  its input; an idle image's stop took under 300 ms on the visit). Nothing
  written is lost — the image is never saved, and every file is whole, written as a temporary and
  renamed over its target —, but the last Transcript lines may not reach standard error, a change
  that rewrites several files may be left half renamed (`git diff` shows it), and the operating
  system releases the project's lock with the process: the next start takes it over, naming the
  gone pid, and removes the temporaries left behind.
- **The project's lock** is held on `build\mcp.held` beside `build\mcp.lock`, which holds the pid
  unlocked, so that a read-only second process names the holder as on macOS (slice WS-K35).
- **A console's Ctrl-C** (and Ctrl-Break, and the window closed) stops a `manytalk mcp` run by
  hand cleanly, exit 0, the lock released and `--token-file`'s file removed, and makes `manytalk
  serve` remove its token files before it ends with `0xC000013A` (`SetConsoleCtrlHandler`, the
  administrator's decision D139; slice WS-MC4). `stop` or **Stop server…** stop a server cleanly
  too.
- **Attaching** (section 5): the same `.mcp.json`; the MCP token's file is
  `$HOME\.manytalk\tokens\<port>.mcp.token`, its directory inheriting the profile's owner-only
  access (the user, `SYSTEM` and the Administrators). `manytalk mcp header --port <n>` prints the
  same header from PowerShell and from `cmd`; which shell Claude Code runs the `headersHelper` in
  is the administrator's to read.
- **More workers, the JIT** (section 5.2): the same entry and steps, its `command` the binary's
  full path where `manytalk` is not found, as for the plugin's option above. The JIT compiles on
  Windows on x86-64, on by default under the parallel executor, its code region charged to the
  commit limit whole (64 MiB; `--jit off` makes none); on Windows on arm64 the session runs
  interpreted, without a notice unless the entry gives `--jit on` ([the command
  line](cli.md#the-jit)). An old server is ended outright there (section 5.2).

## 5. Attaching to a running image

Attach when you want to watch and take part: the browser tools and Claude on one image, Claude's
changes in the system browser as it makes them, its evaluations in the Processes view, your own
edits beside them. The server is yours to start and stop (ADR-035 C.5, D.3).

**Start the server** in the project, on a port of the project's own (8796 here; any free port):

```sh
cd ~/src/greetings
manytalk serve --project . --mcp --port 8796
```

It builds the image afresh, takes the project's lock, prints the browser tools' URL with the
page's token — `serving http://127.0.0.1:8796/?token=…` — and names the MCP token's file on
standard error: `manytalk serve: the MCP endpoint serves http://127.0.0.1:8796/mcp; its token is
in ~/.manytalk/tokens/8796.mcp.token` (abbreviated here). Open the URL in the browser (or add
`--open`). Type `stop` to stop it.

This server runs the image on all cores but one and with compiled code, as `manytalk serve` always does,
while the plugin's own server runs it on one core, in an order that repeats. So processes that Claude
starts side by side may end, and write their lines on the transcript, in another order each time. When
that hides a mistake, start the server with `--reference`.

**The project's `.mcp.json`** names the endpoint, and a `headersHelper` that reads the MCP token
afresh on every connection — no token in any file of the project or of Claude Code's:

```sh
cat > .mcp.json <<'EOF'
{
  "mcpServers": {
    "manytalk": {
      "type": "http",
      "url": "http://127.0.0.1:8796/mcp",
      "headersHelper": "manytalk mcp header --port 8796"
    }
  }
}
EOF
manytalk mcp header --port 8796 | sed -E 's/Bearer [^"]+/Bearer <redacted>/'
```

The last line checks the helper without showing the token: `{"Authorization": "Bearer
<redacted>"}`. Never print the header itself where a terminal's scrollback or a log keeps it.

`manytalk mcp header --port 8796` prints the header from the default token file of the server on
that port, so `.mcp.json` names no home path and may be committed. **(Claude Code)** Start
`claude` in the project: it asks once whether to use the project's servers, and `/mcp` shows
`manytalk` connected. The tools are the same, called `mcp__manytalk__<tool>`, so the allow rules
of section 3.6 need their `mcp__manytalk__` twins (`mcp__manytalk__image_info` and so on) for this
server.

- **The plugin's own server reads only meanwhile.** With the plugin installed in the project,
  Claude Code also starts `plugin:manytalk:image`, whose `manytalk mcp --project` finds the lock
  the server holds and, since slice WS-MV5, serves the project read-only instead of failing (which
  resolves slice WS-CC2's finding that `/mcp` showed it failed): its `image_info` names the server
  (`readOnly`: `process <pid> — manytalk serve --mcp on port <n>: attach to its server to write`),
  and every write through it is refused `readOnly` — until the server stops, when it takes
  writing over (slice WS-MV10) and says so in its next reply. Claude works through `manytalk`; the
  skills, which name the tools by their short names, hold for both servers (the workflow skill's
  grant of the read-only tools names the plugin's alone). Start the server before `claude`: a
  session started first holds the lock through the plugin's server, and `serve --project . --mcp`
  then serves read-only itself. To keep `/mcp` to one server, disable `plugin:manytalk:image` for
  the project in `/mcp`, which Claude Code remembers per project, and enable it again when you go
  back to the plugin's own image — but its hooks then fail at every prompt and every turn's end,
  and `manytalk` gets no `checkpoint` either way unless you give it the hooks (section 5.1).
- **A second Claude Code session** in the project attaches to the same server through the same
  `.mcp.json`: one image, one lock, each session in workspaces of its own.
- **The browser beside.** Each workspace is a session row of the Processes view
  (*Claude, workspace \<n\>*, the name that it has in every view of the page, its evaluator beside it); a tab's **Cancel…** cancels a workspace's
  evaluation, and **Stop server…** stops the server and every workspace with it. The browser and
  the agent hold separate tokens: the page's token opens the page and `/ws` alone, the MCP token
  `/mcp` alone (section 8).
- **Editing beside Claude, today.** A save names the epoch it read the method at, so a method the
  browser changed since is refused `stale` to Claude, never overwritten unseen; a code tool given
  a workspace reports in its reply the latest changes made elsewhere since that workspace's last
  call; and a browser editor whose method changed shows "changed elsewhere", keeping your text.
  Claude is told of your edits before it acts on them, the browser's Changes view shows who changed what, and
  your approval is asked before Claude replaces your version (section 12).
- **Stopping.** `stop`, the page's **Stop server…**, or Ctrl-C (which removes both token files
  first; in a Windows console since slice WS-MC4) ends the server; Claude Code retries a dropped HTTP server five times, then marks
  it failed. A restart makes both tokens afresh, and the helper reads the new file: **Reconnect**
  in `/mcp` needs no edit.
- **The browser on the plugin's image instead** (slice WS-CC3): the plugin's option `browser`
  `on` (section 3.5) starts `manytalk mcp --browser on` — the browser tools on a free port of
  127.0.0.1, sharing the stdio server's image, and your default browser opened on them once the
  image serves —, so that you watch Claude's changes in the system browser with no server of your
  own, and the plugin's hooks fire. The browser opens once per server. Since slice WS-MC5 a
  restart of the image — a crash or a hang, `/manytalk:rewind-image` — serves the page on the
  same port under the same token, so the tab opened before reconnects to the new image by itself
  ("Disconnected, reconnecting", then a new session of the page); standard error says `… serve the
  page on port <n> again, under the same token`. Should another program have taken the port in
  the moment between, the new image takes a free one under a fresh token and your browser opens on
  it. (Until 0.7.0
  the tab stopped answering, and `/mcp` offers no **Reconnect** for a server that stays
  connected: there was no way back to the page inside the session.) No token file is written, so no
  file holds the page's token for Claude's tools to read; the launcher's command line shows it to
  local processes for a moment, as `serve --open` does ([SECURITY.md](../../SECURITY.md)). By hand,
  `manytalk mcp --web-port <n> [--token-file <file>] [--open]` ([the command line](cli.md#mcp)): a
  fixed port, the URL in a file that a restart rewrites — in a `.mcp.json` entry of the project's
  own, which then needs the hooks of section 5.1 and, for the session's own project, the plugin's
  server off (section 5.1).
- **Read-only**: `manytalk serve --project . --mcp --mcp-tools read --port 8796` lists 15 tools —
  browsing, the transcript, `image_info`, the diagnostics, `notices` and `checkpoint`, which writes the change
  journal alone — and no request on `/mcp` evaluates, changes code or cancels (section 8).

### 5.1 Hooks for an entry of your own

The plugin's hooks call `checkpoint` and `notices` on `plugin:manytalk:image` alone (section 2). A
session whose project is served through an entry of its own — a `.mcp.json` server of the
project's, or one `claude mcp add` made — gets no automatic `checkpoint` at a turn's end or before
a prompt, so no unit closes unless Claude calls `checkpoint` itself, and no `notices` reminder —
nor, over stdio, the binding of its workspaces to the session's id that this hook brings (section
12).

**Prefer the plugin's options.** Since slice WS-CC3 the plugin's own entry serves what used to
need an entry of one's own: a checkout's binary in its `manytalk` option
(`<checkout>/target/release/manytalk`, which finds the checkout's corpus for a project, with no
`--kernel`) and the browser tools with its `browser` option. Then no entry of your own is needed,
and the plugin's hooks fire.

An entry of your own is for what the options cannot say: another project directory than the
session's (`--project <dir>`), or flags the plugin does not pass (`--kernel`, a fixed `--web-port`
with `--token-file`, `--approve-in browser`, `--trace-file`, `--mcp-tools read`, the runtime
options such as `--parallel`, `--workers N` and `--jit off` of section 5.2), and attaching to
`serve --mcp` (section 5).

- **Another directory than the session's.** Both servers start, the plugin's on the session's
  directory and yours on its project; nothing needs to be off. Give yours the hooks below. (A
  session's directory without `project.st` is served as the kernel image by a release binary; a
  checkout's binary in the plugin's `manytalk` option has no kernel image beside it and fails
  there, and then the plugin's hooks fail as below.)
- **The session's own project, with other flags.** Both servers would serve the same project:
  whichever starts first takes its lock (`build/mcp.lock`) and writes, and the other serves the
  project read-only (section 5) — which one is not yours to choose, so `--approve-in browser`, say,
  could sit on the read-only one while the plugin's server writes with `--approve-in any`. One of
  the two must be off:
  - **the plugin's server**, disabled for the project in `/mcp` (Claude Code remembers it per
    project): the skills and `/manytalk:rewind-image` stay, but the plugin's hooks, which name
    that server, then fail at every prompt and every turn's end (below); copy the hooks for your
    entry. The way that keeps the skills.
  - **or the plugin itself**, for you in this project: `claude plugin disable manytalk@manytalk
    --scope local`, which turns a project-enabled plugin off for you alone. Its server, hooks,
    skills and command go with it, so no hook fails and no skill is there; copy the hooks for your
    entry.
  - **or your entry**: back to the plugin's options.
- **Attaching** (section 5) is the session's own project too: start `manytalk serve --project .
  --mcp` before `claude`, and the plugin's server finds the lock held and serves read-only, as
  section 5 says; started the other way round, the plugin's server writes and `serve` reads only.
  Give `manytalk` the hooks, and keep or disable the plugin's server as above.

The hooks for your entry go into the project's `.claude/settings.json`, with its own server name —
here `manytalk`, section 5's entry; replace it with your entry's name:

```json
{
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "mcp_tool",
            "server": "manytalk",
            "tool": "checkpoint",
            "input": { "intent": "stop", "backgroundTasks": "${background_tasks}" },
            "timeout": 5
          }
        ]
      }
    ],
    "UserPromptSubmit": [
      {
        "hooks": [
          {
            "type": "mcp_tool",
            "server": "manytalk",
            "tool": "checkpoint",
            "input": { "intent": "prompt" },
            "timeout": 5
          },
          {
            "type": "mcp_tool",
            "server": "manytalk",
            "tool": "notices",
            "input": { "client": "${session_id}" },
            "timeout": 5
          }
        ]
      }
    ]
  }
}
```

Merge it into the file's `hooks` beside what is there; a `permissions` block stays as it is. What
Claude Code's hooks page says ([hooks](https://code.claude.com/docs/en/hooks) and
[MCP](https://code.claude.com/docs/en/mcp), read 2026-11-25):

- **The server's name.** An `mcp_tool` hook's `server` is "Name of a configured MCP server"; for a
  plugin-bundled server, "the scoped name `plugin:<plugin-name>:<server-name>` … not the bare
  server key". A server of the project's `.mcp.json` or of `claude mcp add` is named as it was
  configured: the key under `mcpServers`, or the name given to `claude mcp add` — `manytalk`
  above, whose tools are `mcp__manytalk__<tool>`.
- **A server that is not connected.** "If the server isn't connected at that point, the hook
  fails": an MCP failure, which without `onFailure: "block"` is a non-blocking error — the prompt
  goes on, the turn ends —, and the page says that a non-blocking error shows a "`<hook name>`
  hook error" notice in the transcript "on events such as `PreToolUse`"; it names no silent skip.
  On `Stop` "Claude Code waits for a connecting server before it calls the tool, for at most
  `MCP_TIMEOUT` and within the hook's own `timeout`" (5 s here), and `onFailure` has no effect on
  `Stop`. The page says nothing of a server disabled in `/mcp` in particular; such a server is not
  connected, so the plugin's hooks then fail at every prompt and every turn's end, without effect
  on the session. Whether Claude Code shows the notice for these two events is for the
  administrator's session to confirm.
- **Both sets firing.** "When a plugin is enabled, its hooks merge with your user and project
  hooks"; "When an event fires, its matching hooks run in parallel"; and "If you define the same
  handler in more than one settings file, it runs once. A plugin's or skill's copy of the same
  handler stays separate." So where both servers run, the plugin's hooks and yours both run, in
  parallel, each on its own server, and that is harmless: each `checkpoint` closes units of its
  own server's project, or answers `recording: false` where its server keeps no change journal (a
  directory served as the kernel image, a project served read-only), and each `notices` counts
  only the workspaces of its own image.
- **A duplicate.** The MCP page also says that a plugin's server is matched against yours "by
  endpoint, so one that points at the same URL or command as an enabled server above counts as a
  duplicate" and is not started. Whether the arguments count in "the same command" the page leaves
  open: an entry of your own that starts the plugin's binary may leave the plugin's server
  unstarted, and its hooks failing as above — check `/mcp`.
- Claude Code "checks workspace trust before it runs any hook from a settings file", so the copy in
  `.claude/settings.json` runs once the project is trusted; `/hooks` lists both sets. Whether the
  failure notice shows on `Stop` and `UserPromptSubmit` is for the administrator's session to
  confirm.

### 5.2 More workers: the executor

The plugin's server runs the image under the reference executor, one worker, and the plugin has no
option to change that (section 2; the administrator's decision D170, slice WS-CC4). That suits
most work, but concurrent code gains no speed in the live image, and the JIT does not run there.
The parallel executor, and with it the JIT, is an entry of your own that serves the session's
project with a runtime option
([the command line](cli.md#2-the-runtime-options)), the plugin's server off, as section 5.1 says
for the session's own project:

- `--parallel`: the processors less one worker threads; `--workers N`: N of them;
- the JIT comes with either: on by default under the parallel executor since 0.8 (the
  administrator's decision D164), on macOS on Apple Silicon and Windows on x86_64; `"--jit",
  "off"` beside either is the opt-out. `--jit on` given without either is a usage error and the
  server does not start (section 9).

**You can ask Claude to make this change for you**, in the session ("run the image with four
workers"). Claude writes the entry and the copied hooks (steps 2 and 3), as the workflow skill
teaches it; steps 4 and 5 are yours: Claude cannot turn a server off in `/mcp`, approve a
project's server, reconnect a server or start a session. The image changes only when you reconnect
the server or start a new session. The copied hooks apply at once — Claude Code's file watcher
normally picks up a settings file's hooks ([hooks](https://code.claude.com/docs/en/hooks), read
2026-12-04) — and fail without effect until `manytalk` connects.

1. **Commit first**, or at least read `git status`: the new server builds a fresh image from the
   files, and whatever only the old image held — objects, workspaces, a method an evaluation
   installed — is gone with it.
2. **The entry**, in the project's `.mcp.json`, beside what is there:

   ```json
   {
     "mcpServers": {
       "manytalk": {
         "command": "manytalk",
         "args": ["mcp", "--project", "${CLAUDE_PROJECT_DIR:-.}", "--writer", "ClaudeMCP",
                  "--workers", "4"],
         "timeout": 1560000
       }
     }
   }
   ```

   - `--workers 4` or `--parallel`, which bring the JIT; `"--jit", "off"` beside either opts out.
   - `command` is what the plugin's `manytalk` option names (the binary's path where `manytalk` is
     not on `PATH`); `timeout` is the plugin's (section 2).
   - The plugin's options do not reach this entry: carry them over while the plugin's server still
     runs. `--writer` takes the name its `image_info` answers as `writer` (`ClaudeMCP` by
     default); where that is `null` — the option's `session` —, leave `--writer` out, so that each
     session stays a writer of its own (section 12). Add `--watch on` where it answers `watch`
     `true`, and `--browser on` if you set that option.
   - `${CLAUDE_PROJECT_DIR:-.}` is the form Claude Code's MCP page gives for a project's entry
     ([MCP](https://code.claude.com/docs/en/mcp), read 2026-12-04): the variable is set in the
     server's environment, not in Claude Code's own, so the server may be given the default `.`.
     `image_info`'s `project` is the name in the served project's `project.st`, and `null`, with
     a `note`, where the directory served has none and the kernel image is served: should it be
     `null` or another project's name, write the project's absolute path.
   - Where an entry of your own already serves the project, change its `args` instead.
   - The tools are now `mcp__manytalk__<tool>`, and section 3.6's allow rules need their
     `mcp__manytalk__` twins (section 5). `.mcp.json` and `.claude/settings.json` are the
     project's, shared with everyone who clones it.
3. **The hooks**, copied into the project's `.claude/settings.json` with `"server": "manytalk"`
   (section 5.1's block), so that units close and the notices reach Claude as before.
4. **The plugin's server off** (yours): in `/mcp`, turn `plugin:manytalk:image` off for the project,
   which keeps the skills; its hooks then fail at every prompt and turn's end (section 5.1). Or
   disable the plugin for yourself in the project, `claude plugin disable manytalk@manytalk --scope
   local` and then `/reload-plugins`, which takes the skills along, this guidance among them.
   Claude Code keeps the `/mcp` choice in its own state, not in a file of the project: Claude does
   not edit it. Claude Code may also leave the plugin's server unstarted as a duplicate of your
   entry, which starts the same binary (section 5.1): then there is nothing to turn off.
5. **The new server** (yours): approve the project's new server when Claude Code asks (it asks in
   interactive sessions before it uses one; `claude mcp reset-project-choices` resets the answers).
   Then select `manytalk` in `/mcp` and **Reconnect**. If `/mcp` does not list it, start a new
   session: a new session always takes the change. Each start builds the project's image afresh,
   as heavy as a session's start.
6. **Check** (ask Claude): `image_info` answers `executor` `parallel`, `workers` the count,
   `project` the project's name (not `null`, the kernel image) and `readOnly` `null`.

What Claude Code's documentation does not say, and one run showed (2026-12-04): whether
**Reconnect** takes a changed entry. There an existing entry's `args` were changed (`--workers 4`
appended) and **Reconnect** in `/mcp` started the server with them, no new session needed: a later
change of the workers takes a Reconnect. A first entry, its approval and the plugin's server turned
off were not part of that run. Two things went wrong in it:

- **The new server read-only after the Reconnect.** The server before outlived the Reconnect and
  kept the project's lock, so the new one served the project read-only. That run did not show
  whether Claude Code had closed the old server's standard input. A server whose input ends answers
  what was queued before the end and then stops; since slice WS-K63 one whose image is left idle
  without beginning its stop is killed 5 s later, its lock released (exit 1, said on its standard
  error). Nothing ends by itself a server whose input stays open, and that bound lives in the
  server's supervisor: an image whose supervisor was killed outright, and that never begins its
  stop, is ended by nothing. When the new server serves the project read-only, `image_info`'s
  `readOnly` names that process, `process <pid> — manytalk mcp, over stdio (a Claude Code session):
  work in that session, or stop it, to write`, and `build/mcp.lock` holds the same pid (`ps -o
  command= -p <pid>` shows its command line on macOS and Linux). The text reads the same for any
  process that writes the project: another Claude Code session of yours in it, or the plugin's
  server where step 4 was skipped. With no other session in the project and the plugin's server off
  in `/mcp`, it is the server before the Reconnect: end it — `kill <pid>` on macOS, a clean stop;
  when its input had ended (since slice WS-K63) the calls it still had queued finish as long as each
  answers within 5 s, a single call that runs longer without an answer (a long save or compile) is
  stopped, its write offered again at the next start, and a server still starting is waited for
  until it serves; `Stop-Process -Id <pid>` on Windows, which ends it outright, as Claude Code's own
  stop does there (section 4), nothing written lost. Within a few seconds the new server takes
  writing over (section 1): `readOnly` `null`, `tookOverFrom` naming the old one, the files as they
  were.
- **The browser tab stayed on the old server.** Each start makes a new page token: with
  `--browser on` the new server opens a tab of its own, with `--web-port <n> --token-file <file>`
  the file holds the new URL. Close the old tab.

**Back to the plugin's server**: turn `manytalk` off in `/mcp` first, or end with a new session —
removing the entry does not stop its running server, which holds the project's lock; then the
entry and the copied hooks removed (Claude can), and the plugin's server turned on again in `/mcp`
and reconnected, or a new session (you).

## 6. The workflow

The workflow skill teaches it; this is its outline (ADR-035 F).

1. **Orient**: `image_info` (the project, its packages, the write grant, the changes not written,
   the open workspaces), then `list_packages`, `find_class`, `describe_class`, `method_source`.
2. **Change in the image** through the code tools — `save_method`, `define_class`,
   `define_package`, `remove_method`, `remove_protocol`, `remove_class`, `remove_package` —, never
   by evaluation. Each reply names the files `written` and its `warnings`; a write that failed
   never undoes the image's change, and saving again closes the gap. A new instance variable reaches
   the objects that exist, together with the methods that use it, in one `define_class`; the
   reply says how many `objects` have it.
3. **Try**: `open_workspace`, then `evaluate` and `inspect` in it; `run_tests` runs the
   application's tests in the image; `close_workspace` at the end.
4. **Review** the files: `git status` and `git diff` of the sources root, from Claude Code's
   shell.
5. **Prove the files**: `manytalk test --project .` builds a fresh image from both roots and runs
   every test; what the image held and the files do not is found here.
6. **Commit** by the project's own rules.

- **What is not written** (F.3). The writer deletes no file: a removal's reply names the file to
  delete, and Claude deletes it (`git rm`); a class moved to another package leaves its old file,
  named the same way. A method an evaluation installs (`addSelector:withMethod:` with a method it
  compiled) or a global it binds (`Smalltalk at:put:`) is the image's alone: `image_info` lists
  it among the changes not written and the next replies warn about it; saving it through
  `save_method` writes it.
- **Code bound to a removed class** (ADR-021 C.6; slice WS-K43). A method keeps the binding of the
  class it was compiled against (§28.6.2, §28.6.6): after `remove_class` and a `define_class` of
  the name again, it still refers to the removed class, and nothing rebinds it by itself.
  `remove_class` answers how many methods keep the removed class (`retiredReferences`, and a
  warning), `define_class` of the name warns with their count, and `class_references` lists them
  apart, under `retired` with `retiredTotal` and the removed `retiredVersion`; saving each again
  with its source rebinds it. A new version (`newVersion: true`) rebinds the name's binding in
  place: the code compiled before it refers to the new version.
- **A class is the name it was defined under.** A class-side `name` answering another string is
  legal Smalltalk and the application's own business (its `printString`, its code), never refused;
  the tools, the change records, the journal and the files go by the defined name (`Behavior
  nameOf:`), and saving or defining such a method warns so. The same holds for `class`, `isClass`,
  `isMeta`, `instanceSide`, `package`, `category` and `comment`, and since slice WS-K44 for the
  rest of the reflective protocol — `superclass` and the chain, `subclasses`, `methodDictionary`,
  `selectors`, `compiledMethodAt:`, the protocols, `instanceVariableNames`, `classVariableNames`,
  `classSideDeclarations`, `instanceShape`, `isValueClass`, `valueDescriptor` — and for the
  changes, `addSelector:withMethod:`, `removeSelector:` and a definition's steps: the tools read
  the class's own state and change its code without a message to it (`Behavior superclassOf:`,
  `methodDictionaryOf:`, `in:addSelector:withMethod:` and kin), and the reply's warning says only
  that the application's own code sees the override. What still follows a class's own answer is
  SUnit's protocol, which `run_tests` follows as SUnit means it to (a test class's `isAbstract`,
  the runner's `allSubclasses` and `testSelectors`), and the object protocol every object answers
  (`printString`, `identityHash` …; the tools compare classes and test them for nil by identity,
  so `=`, `hash`, `isNil`, `notNil`, `ifNil:`, `ifNotNil:`, `isKindOf:` and `isMemberOf:` are not
  among them).
- **Files edited on disk** while the image runs — by hand, a checkout, Claude Code's own edit of a
  Tonel file or its `/rewind` — are not taken into the image (F.4), but noticed: a call whose
  target's file changed is refused `filesChanged`, and the image is rebuilt from the files by a
  rewind (section 11), or takes the files' changes in with `adopt_changes` once you have approved them
  (section 12). Change a loaded package through the tools.
- **Other writers** — you in the browser, another workspace — are told to Claude as notices heading
  its replies; its writes and evaluations wait until it has read them, every write carries the
  base it read, and replacing your version asks you first (section 12).
- **Low space** (ADR-032 E.11.10; the administrator's decision D200; slice WS-LS4): every
  workspace open on the endpoint is told when the image's heap enters low space or critical and
  when it leaves them — a notice of kind `lowSpace` heading its next reply, at most one, of the
  present state, however many changes came between two calls; it holds no call, the watch task
  completes with it and the prompt hook counts it. The endpoint registers itself with the level
  changes (`RuntimeDiagnostics watchLowSpace`), so a change ends its wait at once; `image_info`'s
  `lowSpace` shows the present state. The workflow skill tells you once on `low space`, and on
  `critical` that a larger `--heap-limit` at the next start or less held in the image would help,
  acting on neither unasked.
- <a id="an-evaluation-that-waits-at-its-error"></a>**An evaluation that waits at its error** (decisions
  D243 and D267). When Claude evaluates with `waitAtError`, an error that leaves a choice does not end the evaluation. Claude is told the error, its stack and the choices, and answers with
  `answer_evaluation`: a restart that the code offers, a value in place of what failed, the message once more after Claude
  has written the missing method, or giving up. So a long computation survives a missing method. Claude Code asks you
  before each answer, as before each evaluation, unless you allow the tool. Meanwhile that workspace evaluates nothing
  else; everything else goes on. After ten minutes without an answer the evaluation gives up. To give Claude more time,
  evaluate `Smalltalk at: #EvaluationWaitSeconds put: 1800` in the browser's workspace: the setting is yours, and an
  evaluation of Claude's cannot change it. In the browser you see that the workspace evaluates and can end it with
  **Cancel…**; you cannot choose for Claude there. Your own handlers inside the program are asked first, as always.
- **Close a unit** when a piece of work is done: `checkpoint`, which the plugin's hooks also call
  at every turn's end, snapshots the project's files into the change journal (section 11).
- **A stop or a crash** loses the image's state alone — objects, workspaces, handles, changes made
  by evaluation; the next start is a fresh image from the files (F.5).
- **Packages**: `define_package` with the base `absent` defines one and writes its `package.st`;
  on the base `list_packages` answered it redefines an existing package's comment and requirements
  (an argument left out keeps the package's own; `null` removes the comment), refusing a
  requirement no package meets and a requirement cycle, and asking you first when another writer
  changed the package last. A package defined so is the application's at once: `image_info` lists
  it among the project's packages and `run_tests` runs its tests by default; `remove_package`
  takes it out again (slice WS-K42). A `package.st` edited by hand while the image runs is taken in
  by `adopt_changes` (section 12), and the browser's **Edit package…** changes a package's
  requirements and comment on your click (slice WS-K45).
- **Kernel code is read-only** under a project: a change to a kernel method, class or package is
  refused before effect, with the fix in its text; a new method on a kernel class is filed under
  an extension category of an application package (`*Greetings`) and lands in
  `src/Greetings/<Class>.extension.st` ([serving a project](cli.md#serving-a-project)).

## 7. The tools and resources

The image's tools, generated from the image by `python3 -B tools/plugin_check.py --write` (ADR-035
E.2, H.5) — over stdio Claude Code calls each `mcp__plugin_manytalk_image__<tool>`, attached
`mcp__manytalk__<tool>`. Every tool's description and arguments:
[the workflow skill's tools reference](../../claude-code/plugins/manytalk/skills/workflow/references/tools.md),
generated the same way.

<!-- tools: generated by tools/plugin_check.py --write from the image; do not edit -->

Toolset 2. `?` marks an optional argument; the hints are the tools' own annotations.

| Tool | Arguments | Hints | What it does |
|---|---|---|---|
| `image_info` | — | read-only, idempotent | Image information |
| `open_workspace` | `client`?, `name`? | — | Open a workspace |
| `close_workspace` | `workspace` | destructive, idempotent | Close a workspace |
| `evaluate` | `workspace`, `source`, `arguments`?, `timeoutSeconds`?, `waitAtError`? | destructive | Evaluate Smalltalk |
| `answer_evaluation` | `workspace`, `number`, `choice`, `handles`?, `restart`?, `sources`?, `timeoutSeconds`? | destructive | Answer a waiting evaluation |
| `inspect` | `workspace`, `handle`, `from`?, `limit`? | read-only, idempotent | Inspect an object |
| `release` | `workspace`, `handles` | idempotent | Release handles |
| `transcript` | `since`? | read-only, idempotent | Read the transcript |
| `list_packages` | `workspace`? | read-only, idempotent | List packages |
| `list_classes` | `package`, `workspace`? | read-only, idempotent | List classes |
| `find_class` | `pattern`, `limit`?, `workspace`? | read-only, idempotent | Find a class |
| `describe_class` | `class`, `identityHash`?, `workspace`? | read-only, idempotent | Describe a class |
| `method_source` | `class`, `side`, `selector`, `workspace`? | read-only, idempotent | Read a method |
| `implementors` | `selector`, `from`?, `limit`?, `workspace`? | read-only, idempotent | Implementors |
| `senders` | `selector`, `from`?, `limit`?, `workspace`? | read-only, idempotent | Senders |
| `class_references` | `class`, `from`?, `limit`?, `workspace`? | read-only, idempotent | Class references |
| `export_tonel` | `class`?, `package`?, `workspace`? | read-only, idempotent | Export Tonel |
| `classify_class` | `definition`, `class`?, `package`?, `workspace`? | read-only, idempotent | Classify a class header |
| `save_method` | `workspace`, `class`, `side`, `source`, `base`, `category`? | destructive, idempotent | Save a method |
| `remove_method` | `workspace`, `class`, `side`, `selector`, `base` | destructive, idempotent | Remove a method |
| `remove_protocol` | `workspace`, `class`, `side`, `protocol`, `bases` | destructive, idempotent | Remove a protocol |
| `define_class` | `workspace`, `package`, `definition`, `base`, `comment`?, `methods`?, `newVersion`? | destructive | Define a class |
| `remove_class` | `workspace`, `class`, `base` | destructive, idempotent | Remove a class |
| `define_package` | `workspace`, `name`, `base`, `comment`?, `requires`? | destructive | Define a package |
| `remove_package` | `workspace`, `name`, `base` | destructive | Remove a package |
| `run_tests` | `workspace`, `class`?, `kernel`?, `package`?, `selector`?, `timeoutSeconds`? | — | Run tests |
| `diagnostics` | `view`, `limit`?, `workspace`? | read-only, idempotent | Diagnostics |
| `cancel_evaluation` | `pid` | idempotent | Cancel an evaluation |
| `collect_garbage` | `compacting`? | idempotent | Collect garbage |
| `checkpoint` | `accept`?, `backgroundTasks`?, `intent`?, `label`? | — | Checkpoint |
| `replay_entry` | `seq`, `workspace`? | destructive | Replay an offered entry |
| `replay_unit` | `unit`, `workspace`? | destructive | Replay an offered unit |
| `rewind_image` | `force`?, `unit`? | destructive | Rewind the image |
| `watch` | `workspace`, `items`? | idempotent | Watch code |
| `unwatch` | `workspace`, `all`?, `items`? | idempotent | Stop watching code |
| `watch_changes` | `workspace` | read-only, idempotent | Watch for changes |
| `adopt_changes` | `workspace`, `keep`?, `paths`? | destructive | Take in files changed on disk |
| `notices` | `client` | read-only, idempotent | Count notices |

The resources, read-only, for a person's `@` mention:

| URI | Name | What it holds |
|---|---|---|
| `manytalk://image` | image | What image_info answers, as JSON. |
| `manytalk://transcript` | transcript | The image's Transcript output the endpoint keeps. |
| `manytalk://class/{name}` | class | A class's Tonel text |
| `manytalk://package/{name}` | package | A package's Tonel text |

<!-- /tools -->

**The `@` mention** (E.7). The resources are for a person to pull into a conversation. Claude
Code's documentation gives a mention's form as `@server:protocol://resource/path` and registers
the plugin's server as `plugin:manytalk:image`; it shows no mention of a plugin server's resource.
By that form a class reads `@plugin:manytalk:image:manytalk://class/Greeter`, which is unconfirmed
until a session shows it; typing `@` lists the resources beside the files, searchable, so pick one
from the menu. In `claude -p` a mention stays plain text.

**Limits** (E.4, E.6). `evaluate` stops at its `timeoutSeconds`, 60 by default and at most 1 500
over stdio, 240 attached, and so does what runs after an `answer_evaluation`; `run_tests` limits each test to 10 s by default. An evaluation's print
string is cut at 10 000 characters; lists come a hundred at a time. `export_tonel` declares a result
of up to 200 000 characters, above Claude Code's 50 000 at which it saves a result to a file. A name
in a call — a class, a selector, a package, a path, a handle, a `base` — has at most 4 096 characters;
`source`, `sources`, `definition`, `comment` and `backgroundTasks` have no limit but the message's 1 MiB. A
number, and a request's `id`, has at most 64 bits.

**What a limit cannot end.** A limit, like every cancel, lets the cleanup of an `ensure:` that has
begun run to its end (§8.3), so a cleanup that never ends outlives it. An evaluation also goes on
when a cleanup the cancel began fails inside a task scope, a parallel collection or a transaction
and the evaluation handles that one's failure (§8.7, §8.9). The call is answered all the same, and
says that the work was asked to stop and still runs, not what it is doing:

- `evaluate` and `inspect` answer at most 5 s after their limit. The error `timeout` then has
  `stillRunning`, the process that goes on. Until that ends, that workspace refuses `evaluate`,
  `inspect`, `release`, `run_tests` and its `regions` view at once with `evaluatorBusy`; its other
  tools, and every other workspace, go on. Continue in another workspace, or close this one:
  `close_workspace` answers at once and names the process it asked to stop. `cancel_evaluation` of
  that process asks it once more, and its answer is always `cancelled: false` with `stillRunning`,
  since the process has not ended then: an evaluation that goes on after such a failure ends soon
  after, a cleanup is not cut off.
- `run_tests` leaves a test that has not ended 2 s after its limit: the test is an error naming the
  process, the tests after it run, and `stillRunning` in the reply names each such test with its
  process. A later test may fail because of what one left behind still does. The workspace is free
  once the run is answered.
- A cancel is for the whole call: `inspect` reads an object in four steps, and none after the
  cancelled one runs. A client's cancel of its call and `cancel_evaluation` meet the same as a
  limit: the workspace is free again once the evaluation has ended, and refuses as above until then.

Nothing is ended inside its cleanup. The process stays in the Processes view and in `diagnostics`'
`processes` view until it ends, with the image at the latest; the workspace then takes evaluations
again by itself. `manytalk mcp` and `serve --mcp` stop beside it. A cleanup that is merely slow,
over 5 s, is answered in the same way and ends later: what it did is in the change journal, its
result is not told. When a cleanup fails after the cancel, the error has its text as `failure`, and
the change journal says cancelled, with that text.

## 8. Security and permissions

Whoever reaches the endpoint controls the image: evaluation is remote code execution by design,
as for a browser tab ([SECURITY.md](../../SECURITY.md); ADR-035 D.1). An agent may evaluate
anything; under a project it may also write the application's sources, never the kernel's.

**Over stdio** there is no credential: the channel is the pipes of the process Claude Code
started. No port is bound and no token made unless `--web-port`, or the plugin's `browser` option
(`--browser on`), asks (D.2).

**Attached, two tokens** (D.3; the administrator's decision D119, question 9):

| | The page's token | The MCP token |
|---|---|---|
| Opens | the page and `/ws` | `/mcp` |
| Presented as | `?token=` in the URL | `Authorization: Bearer <token>`, never in a URL |
| Travels | on the serving line (standard output, once), the address bar and the tab's storage, every `/ws` upgrade, `--open`'s command line, a `--token-file` | its file, through `manytalk mcp header`'s output into Claude Code, and the header of each `POST` over the loopback |
| Its file | only with `--token-file <file>` | `~/.manytalk/tokens/<port>.mcp.token` (`--mcp-token-file`), mode 0600, outside every project |
| On the other's routes | `401` on `/mcp`, a wrong token there | `403` on the page and `/ws` |

Both are made afresh at every start and die with the server; their files are removed at a clean
stop and, on macOS and Linux, at `SIGINT`, `SIGTERM` and `SIGHUP`. The MCP token never appears on
a command line, in an environment, on standard output or error, in a reply or a log: no process
listing shows it. Its file lies in your home, outside the project, because Claude Code reads files
under its working directory without asking. Every request must also name the server in its `Host`
header, and a request carrying another site's `Origin` is refused, so that a page in a browser
cannot rebind to the server.

**The allow rules** (D.6) of section 3.6 let the read-only tools run without asking; every other
tool asks ([Claude Code's permissions](https://code.claude.com/docs/en/permissions)). Allowing
`evaluate` or `answer_evaluation` — or `mcp__plugin_manytalk_image__*` — gives Claude the image without a prompt: any
code, any of its process's authority, the application's files written. Allow by tool, in the
project's `.claude/settings.json` for the team or `.claude/settings.local.json` for yourself.

**The read-only profile**, `--mcp-tools read` (D.5), lists and answers browsing, the transcript,
`image_info`, the diagnostics, `notices` and `checkpoint` alone: no workspace, no evaluation, no code change, no cancel.

- **Attached** (`serve --mcp --mcp-tools read`) it is a boundary for an agent that never sees the
  page's token: no request on `/mcp` evaluates or changes code, and the MCP token opens nothing
  else.
- **Over stdio** it is a profile, not a boundary: the process that starts the image owns it, and
  an agent able to change the server's configuration or to run `manytalk` starts its own image
  without it.
- **Neither is a sandbox** for an agent with a shell or file access under your account: it could
  read the page's token where it lies (a terminal's scrollback, a `--token-file`), run its own
  `manytalk serve` or `mcp` on the project with every tool, or edit the sources directly. For an
  agent the profile should hold, deny it those in the settings it runs under — the shells, writes,
  reads of the token files and the plugin's own server, which serves every tool —, and allow the
  attached server's read-only tools by name, for example in the project's
  `.claude/settings.local.json`:

  ```json
  {
    "permissions": {
      "allow": [
        "mcp__manytalk__image_info",
        "mcp__manytalk__transcript",
        "mcp__manytalk__list_packages",
        "mcp__manytalk__list_classes",
        "mcp__manytalk__find_class",
        "mcp__manytalk__describe_class",
        "mcp__manytalk__method_source",
        "mcp__manytalk__implementors",
        "mcp__manytalk__senders",
        "mcp__manytalk__class_references",
        "mcp__manytalk__export_tonel",
        "mcp__manytalk__classify_class",
        "mcp__manytalk__diagnostics"
      ],
      "deny": [
        "Bash",
        "PowerShell",
        "Edit",
        "Write",
        "Read(~/.manytalk/**)",
        "mcp__plugin_manytalk_image"
      ]
    }
  }
  ```

  with the server started as `manytalk serve --project . --mcp --mcp-tools read --port 8796`, its
  serving line kept out of the agent's reach (another terminal), and no `--token-file` the agent
  could read. By name, not `mcp__manytalk__*`: `settings.local.json` holds for every session in
  the project, and a full server started later on the same entry and port would otherwise get
  `evaluate` and every code change without a prompt; by name, its other tools ask. `PowerShell`
  is Claude Code's shell on Windows without Git Bash, which a `Bash` rule does not cover. Deny
  rules win over allow rules; add a `Read(…)` deny for any other place a page URL lies. What these
  rules give is that much: no shell, no file written by Claude Code's own tools, no token file
  read, and the attached server's other tools and the plugin's server held back. They are no
  sandbox: a tool or server this list does not name keeps its own rules, so review the session's
  other permissions too.

**Results are data** (D.7). A print string, a source, transcript text or a test's message may
carry text the application took from outside; the server marks nothing as an instruction, and the
skills tell Claude to read results as data — still, review what an agent proposes after reading
untrusted data.

**Logs** (D.8). Over stdio the Transcript — whatever an evaluation prints — goes to standard
error, which Claude Code may keep in its logs. Whether Claude Code's debug logs record a helper's
headers is unconfirmed: treat a debug log of an attached session as holding the MCP token.

## 9. Troubleshooting

| What you see | What it means, and what to do |
|---|---|
| `/mcp` shows the server failed | Its standard error says why: the build's errors with file and line, a usage error, the lock. Whether `/mcp` shows a stdio server's standard error is not documented: `manytalk build --project .` in the project prints the build's errors, and while a server holds the project's lock, `build/mcp.lock` holds its pid. A start by hand after a crash (`manytalk mcp --project . < /dev/null`) recovers the session and keeps its offer for the next session (slice WS-RJ2). Fix the cause and **Reconnect**; a fresh image is built from the files. After three restarts within ten minutes (section 11) the supervisor stopped restarting: its standard error names each crash or hang. |
| A second session reads only: `image_info`'s `readOnly`, writes refused `readOnly`, standard error saying `process <pid> — … writes this project; this process serves it read-only` | Another process holds the project's lock: a `manytalk mcp` (another Claude Code session in the project) or a `manytalk serve --project`. Since slice WS-MV5 the second start is not refused but browses, evaluates and tests read-only, and sees the writer's writes as files changed on disk. To write, attach to that server when it serves HTTP (section 5; the refusal names its port), or work in that session, or end it: since slice WS-MV10 the read-only process then takes writing over within a few seconds — `image_info`'s `readOnly` is `null` and `tookOverFrom` names the writer before —, and a start after that reads only. A lock whose holder is gone is taken over at the next start, naming the gone pid. |
| A reply saying `This process writes the project now: process <pid> — … ended`, `floor` in its structured content | The writer ended and this read-only process took writing over (slice WS-MV10): its tools write now and its change journal records. The files it lists — what the writer before changed that this image never took in — are refused until taken in: `adopt_changes` asks you (section 12), or restart the server to build from the files. |
| A save refused `conflict`, or notices `changed on disk by a file on disk` | A file of the class changed on disk since the image read or wrote it — a hand edit, a checkout, your own `Edit` of a Tonel file, another process — and is never overwritten. `adopt_changes` takes the files' changes in on your yes (section 12), **Load from disk…** in the browser; or make the file the image's again. |
| `manytalk mcp: removed …/.<name>.writing-<pid>-<n>, a temporary file an interrupted write left` | A write of a process that ended mid-write (a kill, a crash, Windows' stop) left its temporary; the start removed it. Check `git status`: the change it belonged to may be half written. |
| The image disagrees with the files, or a call is refused `filesChanged` | Files were changed on disk while it ran — a hand edit, a checkout, `/rewind` (section 6): the refusal names them and the unit they match. A change of code the image takes in with `adopt_changes` on your yes (section 12); a rewind's files the image is rebuilt from with `/manytalk:rewind-image` (section 11), or a restart of `serve` when attached; bytes alone (blank lines) a unit closes over with `checkpoint`'s accept on your yes. |
| A call answered `restarted`, a workspace's handle `closed` | A rewind rebuilt the image, or the image crashed or hung and the supervisor restarted it (the answer says which, and the unit it recovered to; `image_info`'s `restarted` too): open a new workspace; the next reply lists what is offered. |
| After a crash, entries offered | The start recovered to the last closed unit (section 11): replay what you still want with `replay_entry` or `replay_unit`; evaluate again what is still needed. |
| `journalClosed`, recovery down to the snapshots | The journal reached its cap of 256 MiB; the session goes on without it. The next start after a clean stop begins a new journal. |
| A reply's warning that a file was not written, or a change listed as not written in `image_info` | A write failed — save again —, or the change was made by evaluation: save it through the code tools, or let it go with the image. A removal's warning names a file to delete by hand. |
| `stale` from a write | The target changed since the base Claude read: it reads again, merges and writes on the new base (section 12). |
| A dialog: "Claude, in workspace 2, would replace code another writer changed last" | Claude's write would replace your version (or another workspace's): **replace** lets it, **keep** writes nothing and Claude is told so (section 12). |
| `dependenciesChanged`, `declined`, `approvalUnavailable`, `awaitingApproval` | The gate held a call until Claude read the notices; you kept your version; this client shows no approval dialog, so nothing was written; a write waits for your answer in a dialog (section 12). |
| `401` on `/mcp` after a restart | The helper presented an old token: the server's new token is in its file, which the helper reads at every connection; **Reconnect**. Still `401`: check that `.mcp.json`'s port and the helper's `--port` name the server's port, and that `manytalk` is on the `PATH` of the shell that runs the helper. |
| `cannot listen on port 8796: another program has it.` (or `another ManyTalk has it already`) | Stop the other one or choose another port, in the command and in `.mcp.json`. |
| `manytalk mcp header` refuses: "… ended without its stop (killed or crashed), so its token opens nothing" | The server on that port was killed or crashed; the helper removed its token file rather than hand Claude Code a dead token (slice WS-K53). Start the server again, then **Reconnect**. |
| `manytalk mcp header` prints a token, yet `/mcp` refuses it | A server ended without its clean stop left a token file whose holder cannot be told — a server of manytalk 0.7.0 or earlier; each start names such a file (`left <file>: which process wrote it cannot be told`). Remove it once no server of that port runs; the next start on the port replaces it too. Meanwhile whatever listens on the port would receive the client's requests. |
| A call moves to the background, or ends naming a limit | Claude Code moves a call still running after two minutes to a background task; the image ends an evaluation at its `timeoutSeconds` (60 s by default) and a test at its limit, with a reply naming the limit. Give a longer limit for known long work; a `cancel_evaluation` or **Cancel…** in the browser ends one at once. |
| `evaluatorBusy`, or `stillRunning` in a reply | An evaluation or a test was asked to stop and still runs, perhaps in the cleanup of an `ensure:`, which nothing cuts off (section 7, Limits). Go on in another workspace, or ask it to stop again with `cancel_evaluation`; the workspace is free again once it ends. If it never does, close the workspace; the process ends with the image. |
| `evaluationWaiting` | An evaluation in that workspace waits at its error (section 6). The refusal names the choices, and Claude answers with `answer_evaluation`; or end it with **Cancel…** in the browser. |
| A result saved to a file | Claude Code keeps a result over 50 000 characters in a file the model reads on demand: ask for less (a class rather than a package), or let Claude read the file. |
| Standard error: `the image runs in process <pid> (supervised by process <pid>)` | The two processes of one server (section 11): the first holds the channel, the lock and, attached, the port and the tokens; the second serves the image. End the first to stop both; ending the second alone is a crash, which the first recovers from. |
| Windows: the last Transcript lines missing, a lock taken over at the next start | Claude Code's stop ends the process 300 ms after closing its input (section 4); nothing written is lost. |
| A hook error naming `plugin:manytalk:image` at every prompt or turn's end | The plugin's server is disabled in `/mcp`, failed, or not started as a duplicate of an entry of yours: its hooks cannot reach it (section 5.1). Enable it where no entry of yours serves the same project; else keep it off and live with the errors, or disable the plugin for yourself in the project (`claude plugin disable manytalk@manytalk --scope local`), losing its skills. |
| `/mcp` shows the plugin's server failed, standard error `no image: …`, with a checkout's binary in the `manytalk` option | The session's directory has no `project.st`: a checkout's binary serves projects, and has no kernel image beside it for anything else ([the command line](cli.md#a-checkouts-binary)). Use a release binary there, or start the session in a project. |
| With the `browser` option, the tab says "Disconnected, reconnecting" | The image restarted — a crash, a hang or `/manytalk:rewind-image` — and serves the page again on the same port under the same token: the tab reconnects by itself within seconds, to a new session of the page (section 5). Had another program taken the port, the browser opened a new tab on the new one; close the old tab. A tab that never comes back is a server that stopped: `/mcp` shows it failed or gone. |
| `/mcp` shows the plugin's server failed right after `claude plugin install … --config …` | The install set only the options it named, and an unset `manytalk` leaves the server without its command (section 3.5): `claude plugin configure manytalk@manytalk` lists the options `not set` (by Claude Code's documentation; not yet walked here); set them with `/plugin configure manytalk@manytalk` or install again naming all four, then start the session again. |
| `/mcp` shows the server failed, standard error `…/<Class>.class.st:<line>:<column>: unterminated string in method body, in the body of the method defined at line <n> (…)` | A Tonel file that does not read: the start builds the image from every file of the project and stops at the first that does not read, naming it — and, since slice WS-MC5, the definition whose body the reader could not end. 0.7.0's writer wrote such a file for a method whose source began with a comment (`Farewell >> "Edited in [` on the definition line); fix the definition line by hand (`git diff` shows the change), or check the file out again, then **Reconnect** in `/mcp`. Since slice WS-MC5 the writer puts such a comment in the body and never writes a file it cannot read back. |
| `/mcp` shows your entry's server failed, standard error ``manytalk: `--jit on` needs the parallel executor (`--parallel` or `--workers <n>`): the reference executor runs no compiled code`` | The entry gave `--jit on` without `--parallel` or `--workers N`: a usage error, exit status 2, before anything is served ([the JIT](cli.md#the-jit)). Add `"--workers", "4"` or `"--parallel"` beside it (section 5.2) — which bring the JIT by default, so `--jit on` may go —, then **Reconnect**. The plugin's server cannot ask for the JIT: it runs the reference executor (section 2). |
| After a Reconnect, `image_info`'s `readOnly` names `process <pid> — manytalk mcp, over stdio (a Claude Code session) …` | Another process writes the project: another session of yours in it, the plugin's server while it is on in `/mcp`, or, with neither, the server before the Reconnect, which outlived it (section 5.2 says what ends one by itself and what does not). End that last one — `kill <pid>` on macOS, a clean stop (when its input had ended, its queued calls finish as long as each answers within 5 s, a single longer call such as a long save is stopped and its write offered again at the next start, and a server still starting is waited for until it serves); `Stop-Process -Id <pid>` on Windows, outright —; the pid is in `build/mcp.lock` too, and the new server takes writing over within seconds (section 5.2). |
| `manytalk mcp: … could not be opened` with the `browser` option | The default browser did not start (no browser, a headless machine): the server serves all the same; a `.mcp.json` entry of your own with `--web-port <n> --token-file <file>` gives you the URL in a file (section 5.1). |

## 10. Testing ManyTalk this way

The administrator tests ManyTalk as an application developer (ADR-035 A.3): an application of
one's own, in a project of its own, built over a release's kernel — never the repository's
`corpus/` (`serve --mcp --sources-dir corpus/` is not refused, but neither the plugin nor the
skills support it, and the kernel's protection holds under `--project` alone).

- **Report** what goes wrong against ManyTalk, with `manytalk --version`, the server's standard
  error (in `/mcp`), `image_info`'s reply, the steps, and what Claude Code reported.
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

  then set the plugin's option to `manytalk-traced` (section 3.5) for the session to trace. The
  file is replaced at each start and readable by you alone; read it before sharing it.
- **The evals** (section 14) measure the skills over time.

## 11. Recovery

Under `manytalk mcp --project` and `serve --project --mcp` the image keeps the project's **change
journal**, so that a crash, a kill or a rewind of the files costs the image's own state, never a
change written or journaled, and the image is rebuilt from the files as they were at a known point
([ADR-035 J](../maintain/adr/ADR-035-claude-code-mcp.md); the administrator's decision D122; slice WS-RJ1).
The workflow skill's section 9 tells Claude the same.

- **The journal**, `build/journal/` (git-ignored with `build/`): `journal.jsonl`, one line for
  every code change — with the source it replaced and the files written —, every evaluation — its
  source and its print string cut at 1 000 characters —, every test run and every unit's close;
  `units/<n>.json`, each unit's snapshot of the sources root's Tonel files (each path with its
  SHA-256); `store/`, their contents kept once; `previous/1` to `previous/4`, the four sessions
  before this one. Every line is appended before the reply of the call that made it, and the file
  is synced at each unit's close.
- **Units.** Recovery goes back to a unit, never to a single message. Unit 0 closes at the start.
  A unit closes at an end intent followed by a quiet point, a moment with no call in flight:
  `checkpoint`, which the workflow skill calls when a piece of work is done, and the plugin's hooks
  (section 2), which call it at a turn's end and before the next prompt — hints, 5 s at most, that
  add nothing to the context and hold the close while background tasks run. No unit closes while
  the files differ from the image.
- **After a crash or a kill.** A start that finds the journal without its clean stop recovers the
  session to its last closed unit: the image's own writes since are taken back from the store, files
  changed otherwise — a hand edit, a checkout — are kept as found, the methods evaluations had
  installed are installed again (not written), and the image is built afresh from the files, byte
  for byte the build of those files. What came after the unit is **offered**: `image_info`'s
  `recovery` and the next reply list the files restored and kept and the entries by `seq` and unit.
  `replay_entry` (`seq`) and `replay_unit` (`unit`) apply a code change again, each only if its
  target is still as the entry found it, else `stale`; an evaluation is offered with its source and
  never run again by itself — it had effects outside the image —, so Claude evaluates again what is
  still needed. The offer survives until a reply carries it: a session that ends before any reply
  did — a start by hand after a crash, say — keeps it for the next session.
- **The supervisor** (ADR-035 J.6, slice WS-RJ2). `manytalk mcp` runs the image in a child process
  and watches it: a child that crashes, or hangs — its host loop silent, or a call unanswered past
  its own limit (30 s for a browsing call, an evaluation's `timeoutSeconds` and 30 s) while the
  endpoint answers no ping either; a call waiting for its workspace or for your approval, in the
  dialog or the browser page, is no hang — is killed and a new image starts, recovering as above, without Claude Code noticing more than the answers:
  each call in flight is answered with a tool error, tag `restarted`, naming the crash or the hang
  and the unit recovered to; the next reply carries the recovery's report; the old workspaces'
  handles answer `closed` ("the image restarted"). Three restarts within ten minutes stop the
  restarting: then `/mcp` shows the server failed, and **Reconnect** starts it afresh. Attached,
  `serve --project --mcp` does the same and keeps its port and both tokens: the tabs reconnect on
  the same URL and Claude Code's next request reaches the new image with the same token. Since
  slice WS-MC5 the stdio server keeps the browser tools' port and token too (the `browser` option,
  `--web-port`), across a crash's restart and a rewind alike, so that their tab reconnects.
- **Files changed under the image** — Claude Code's `/rewind`, which restores the files Claude's
  own file tools changed and not the image's writes, a checkout, a hand edit. Before every call the
  image compares the sources root with its last snapshot and its own writes. A call whose target's
  file differs — the class's file or an extension file of it, the package's directory — is refused
  before any effect with `filesChanged`, naming the files and the unit they now match; every other
  call goes on and reports the difference. A file a removal's reply asked to be deleted is expected
  absent.
- **The ways on are the user's.** Claude names the files and asks. `/manytalk:rewind-image [unit,
  or its label]`, a command only the user invokes, or `rewind_image` on the user's word, rebuilds
  the image from the files as they were at a unit's close — by default the unit the files match,
  else the last closed one —, keeps hand edits as found unless `force` restores over them (they stay
  in the store either way), and offers every later change for `replay_entry` and `replay_unit`, so
  that a rewind that went too far is undone with `replay_unit`. The image starts anew: the objects
  that it had are gone, with what was stored in them. The old workspaces' handles answer
  `closed`, and calls in flight `restarted`: open a new workspace. Attached, the image cannot
  restart in place: `rewind_image` is refused with the fix, and a restart of the server recovers
  the same way (the supervisor holds the port across its child's restarts, but a rewind there is a
  follow-up of slice WS-RJ2's). To take the changed files as they are into a unit Claude sends `checkpoint` with
  `accept: true`, which asks for your approval (section 12).
- **Privacy** (J.8; [SECURITY.md](../../SECURITY.md)). The journal keeps the sources of evaluations
  and their print strings — whatever Claude typed or an evaluation printed, secrets included — for
  the last five sessions, and every replaced source. No prompt text reaches it: the hooks pass
  none. Its directory is owner-only (0700, its files 0600, on POSIX; on Windows every start gives it
  exactly the access of a directory under your profile — you, `SYSTEM` and the Administrators —
  wherever the project lies, you its owner and the owner of all it holds, since a project on
  another drive would otherwise let every user of the machine read it, and keeps no journal if
  that fails; on a FAT or exFAT drive, which holds no access control, the journal is every user's
  to read and the start says so; slice WS-W2). What protects the journal does not protect the
  project: a folder other accounts may write — its sources, its image, `build/` — is theirs to
  change, so keep a project where only you can write.
  Remove `build/journal/` to forget the sessions. Recovery reads the journal as untrusted data:
  every line validated, a line that fails stopping the reading and set aside, a stored file checked
  against its hash, a source compiled under the session's rules and never evaluated for being
  there.

## 12. Claude, the browser and other writers

One image may have several writers: you in the browser tabs, Claude in one workspace or more (a
subagent's among them), evaluations that install methods. The image tells each of Claude's
workspaces of the others' changes to what it took into account, holds Claude back until it has
read them, and asks **you** before Claude replaces your work ([ADR-035 K.4](../maintain/adr/ADR-035-claude-code-mcp.md);
the administrator's decision D140; slice WS-MV3). The browser's side — its views told of Claude's
changes, the compare view of a conflict — is slice WS-MV2's ([the web tools](web-tools.md)).

**What this guards against, and what not** (the administrator's decision D143). The notices, the
gate and the approvals protect you against Claude acting on stale knowledge of the code or
overwriting your work by mistake. They are **not a sandbox** against a model that sets out to get
around them: `evaluate` runs any code in the same image, and the checks are code in that image
too — an evaluation that means to can reach past them. The limit there is Claude Code's own
permissions and your settings: which tools and shells the session may use, and whether you let it
run `evaluate` at all (section 8).

**Who is one writer** (the administrator's decision D144; slice WS-MV7). A writer may overwrite its
own code without being asked. The writer of Claude's change is the **Claude Code session** that made
it: `open_workspace`'s `client`, which the workflow skill passes as Claude Code's session id (a
UUID: anything else names no session). Every workspace of that session — a subagent's included — is
the same writer, and so is the same session after `claude --resume` or after the image or its
supervised child restarted, since the change journal names the session on every line and the image
starts from it. A workspace opened without a `client` (or with a placeholder left unexpanded) is a
writer of its own, as before. The `client` is Claude's argument, copied from the skill's text: over
stdio — the plugin's own server — the image binds a workspace to the session id the plugin's prompt
hook reports, which Claude Code fills in itself, so that a session forked with `--fork-session`,
passing its parent's id, is told `clientRefused` and is a writer of its own; over HTTP (`serve
--mcp`), before the hook first ran or with hooks off, the `client` is taken as given, and a fork is
its parent's writer — a guard against mistakes, as the rest of this section, not against a model
that sets out to get around it. Every tab of the browser page is one writer, **the browser**.
Another Claude Code session, the browser, files changed on disk and the image's own code stay other
writers: the checks below hold for them as they did. What stays per workspace: the notices (a
workspace still hears of what another workspace of its session changed, and the gate still holds it
once) and the base (a write on a base another workspace's change made stale is still refused
`stale`); between tabs, likewise, the compare view still opens when another tab's change lands under
your unsaved text.

**One writer name for all your sessions** (the administrator's decision D146; slice WS-MV8). The
plugin's option **writer** (in `/plugin`, the plugin's settings) names one writer for every Claude
Code session the plugin's server serves: `ClaudeMCP` unless you name another, which the plugin
passes as `manytalk mcp --writer ${user_config.writer}`. Every workspace a session opens with its
`client` is then the writer **Claude Code ClaudeMCP**: today's session replaces what yesterday's
saved without asking, as does a session after `/clear`, and a grant (below) given in one session
holds for every session under the name (a fork that passes its parent's id is still told
`clientRefused`, and its workspace stays a writer of its own). **Two sessions working at once on
one image under one name are one writer too** — sessions that share a `manytalk serve --mcp`,
whose own `--writer` names theirs, since a second `manytalk mcp` on a project serves it read-only:
they replace each other's code without asking. Each workspace is still told of the other's changes
— the notices, the gate and the base stay the workspace's, as above —, but no dialog stops one
session from overwriting what the other just saved. Where several people, or
several unrelated tasks, work on one image at once, give each a name of its own, or type the word
**`session`** in the option for a writer per Claude Code session as above — not an empty field,
which Claude Code may hand back as the default, `ClaudeMCP` (`manytalk mcp --writer ""` is a writer
per session too). The name is visible ASCII — letters,
digits and punctuation, no space —, at most 64 characters, and not in a session id's shape;
anything else stops the server at its start with a message saying why. A placeholder left
unexpanded (a plugin installed before the option, so that Claude Code has no value for it) counts as
the default, `ClaudeMCP`, as an unexpanded `browser` counts as off. The change journal's lines name
the writer (`client`), so that a change keeps the name it was made under across a restart and a
change of the option: after switching to another name, or from a name to a writer per session, the
first write over the old writer's code asks once. The workspace still knows its own session: the
prompt hook counts that session's workspaces, and over stdio the binding to the hook's session id
(`clientRefused`) holds as before. `image_info` answers the name as `writer` (`null` for a writer
per session); `manytalk serve --mcp --writer <name>` gives the sessions of a shared server one name
the same way. The two readings — `session` (or an empty value) a writer per session, two sessions
at once one writer — are the integrator's, for the administrator to confirm or change.

**What registers.** Every read naming a workspace registers what it read with the image's
dependency registry: `method_source` the method, `describe_class` the class's header, comment and
protocols, `list_classes` the package's classes, `list_packages` the packages, `implementors`,
`senders` and `class_references` their lists, `export_tonel` the whole class or package; every
write its target. What Claude used without reading it through a tool — code in a test's failure, a
class an evaluation used — it registers with `watch` and drops with `unwatch`. A workspace holds
2 000 registrations; beyond, many methods of one class become the whole class, then the oldest
read ones go, and the next notice says so. The registrations end with the workspace. An
evaluation, a test run and an inspection register nothing.

**An evaluation does not replace another writer's methods directly.** An evaluation or a test run in
a workspace that would install or remove a method another writer changed last — you in the browser,
another Claude Code session, a workspace that named no session — is refused inside the evaluation
with `CodeChangeConflict`, naming the method and its writer, before anything changes; Claude reads
the method and saves it with `save_method` on that base, which asks you (below). Nor can an
evaluation name another writer or workspace for what it changes (`ChangeJournal writer:during:`,
`origin:during:`, nor the binding's own `privateBind:` or `privateUnbind`). Since slice WS-MV3b the
same holds for classes and globals: an evaluation that would define a class under the name of one
another writer changed last, bind a new version over it, change its header, rebind or remove its
name (`Behavior primDefine:`, `primBind`, `primUpdate:`, `Smalltalk at:put:`, `removeKey:`,
`ValueClass named:…`, and its own `PackageManager apply:` of a class definition, a header change, a
class's or a package's removal), or replace a class one of whose methods another writer changed
last, is refused with `CodeChangeConflict` naming the class, the global or the method; Claude
changes it with `define_class` or `remove_class`, which ask you. Since slice WS-K42 an evaluation
is refused any redefinition of a package's record (`PackageManager apply:` of `PackageDefinition
redefining:…`): `define_package` on the package's base does it, and asks you where another writer
changed the package last. An actor an evaluation spawns
changes code for that evaluation in every turn, and so does a future or a task it starts: their
installs are checked as the evaluation's own. A method the workspace itself changed last, the
image's build and a recovery are not affected; the notices still tell every other workspace of what
an evaluation changes. Since D143 the **image's own code** counts as another writer's: what the
build loaded and nobody changed since — without a project every package the image was built with,
under a project every package that is not the application's — is refused to an evaluation that would
replace or remove one of its methods or change, rebind or remove one of its classes or globals,
naming it "the image's own code"; `save_method`, `define_class` and `remove_class` ask you, the
dialog naming the build, and since slice WS-K42 so do `define_package` and `remove_package` of such a
package's record (under a project the kernel's code is refused to the tools anyway, B.5). New
methods on its classes stay free, and the application's code follows the rules above.

**Notices.** When another writer changes something a workspace registered, the next reply to a
call naming that workspace begins with `Notices:` — what changed, who changed it (the browser by
its session, a workspace by its number, an evaluation) and when, and for a method its source now,
within 2 000 characters, and its new base — for a class its definition, for a package defined or
redefined its record (requirements and comment) — before the call's own result. A notice is delivered
once a reply carrying it was sent whole within what Claude Code passes to the model: a successful
reply within 45 000 characters (Claude Code saves one over 50 000 to a file), an error reply —
the gate's refusal among them — within 9 500 (Claude Code keeps an error text over about 11 000
characters only in its first and last 5 000; [its MCP page](https://code.claude.com/docs/en/mcp#mcp-output-limits-and-warnings),
read 2026-11-24). What does not fit waits for the next reply, which says how many wait; a notice
too long for any reply goes without its source. A call Claude Code moved to the background (one
still running after two minutes) delivers none. A workspace keeps 100 notices not yet delivered;
beyond, one says that more changed and to read again.

**The gate.** While a workspace has notices not yet delivered, each of its calls that changes or
runs code — the code tools, `evaluate`, `run_tests` — is refused before any effect with
`dependenciesChanged`, the notices heading the refusal. That delivers them: Claude reads them,
reads again what it builds on, and calls again. The cost is one round trip per batch of changes,
not one per call. A write you approved passes the gate again when your answer resumes it.

**The base.** Every write names its workspace and its **base**, the token `method_source`,
`describe_class` or `list_packages` answered — `absent` for something new (toolset 2). A target
changed since is refused `stale`, never replaced unseen; the image compares the target once more
in the turn that applies the write, so that a change landing in between is refused too.

**Your approval.** When a write would replace a version another writer made — its latest change not
that Claude Code session's (or that workspace's, without a session), whatever base the write names
—, or re-create what another writer removed, the image asks you in a dialog: each target, who
changed it and when, the difference from their version to Claude's for every target (40 lines in
all) and one choice, **replace** or **keep**. Your answer goes to the image through Claude Code, not
through Claude's tool calls, and it is good for that one write, the targets as you saw them; a call
cancelled meanwhile writes nothing on a later yes. **replace** applies Claude's write; **keep**
writes nothing, and Claude is told `declined` with the other version, to tell you and merge only if
you want. Once Claude's version stands, its next write to the same target asks nothing — from any
workspace of the same Claude Code session. The record of who changed what last outlives a restart
and a `rewind_image` (it is read from the change journal, the session before's included after a
crash): after one, the same session's code is still its own, and your work and other sessions' are
still asked about. The same dialog asks you before a unit of the change journal closes over files
that differ from the image (`checkpoint` with `accept`; section 11), your answer bound to the files'
contents as shown: a file edited again after the dialog is asked about again.

- **Don't ask again for this session** (the administrator's decision D145; slice WS-MV7). For a
  workspace a Claude Code session opened, the dialog — and the page, below — offers a third choice,
  **replace, and don't ask again for this session**, as Claude Code's own permission prompts offer
  "don't ask again": the write is applied, and that session then replaces other writers' versions —
  yours in the browser, another session's, what came from disk — without asking, from any of its
  workspaces. It never covers the **image's own code**, which still asks; it never opens the gate,
  so the notices still come first; and it lasts while the session has a workspace open in this
  image: it ends when the session's last workspace closes (the idle close after an hour included),
  at a restart of the image or its supervised child — a grant is never restored, it fails closed —
  and when you **Revoke** it in the page's **Approvals** view, which lists every grant in force. The
  grant is your answer, given in the dialog or the page like any other; no tool call of Claude's
  can make one. Under `--approve-in browser` it is given in the page alone. These limits are the
  integrator's defaults, for the administrator to confirm or change. Under a writer name (D146,
  above) the grant is the name's: the choice reads **replace, and don't ask again for Claude Code
  ClaudeMCP**, it holds for every session under the name, the page's **Standing grants** names the
  writer, and it ends when the name's last open workspace closes.
- **What the dialog cannot guarantee.** Claude Code lets an `Elicitation` or `ElicitationResult`
  hook answer a dialog, or change your answer, without showing it to you ([its MCP
  page](https://code.claude.com/docs/en/mcp#respond-to-mcp-elicitation-requests); [its hooks
  reference](https://code.claude.com/docs/en/hooks); read 2026-11-24), and the Agent SDK's
  `onElicitation` callback does the same. Such a hook may sit in any settings scope, in another
  plugin, or in a repository's committed `.claude/settings.json`, and a session in
  `bypassPermissions` mode lets Claude write one. The image cannot tell its answer from yours, so
  **your approval holds only where no such hook or callback answers**: look for `Elicitation` and
  `ElicitationResult` hooks in `/hooks` and in your settings and plugins, and never run Claude Code
  with `bypassPermissions` (`--dangerously-skip-permissions`) while this plugin is enabled. In
  **auto mode** a classifier model, not you, decides on writes to protected paths such as
  `.claude/` ([permission modes](https://code.claude.com/docs/en/permission-modes), read
  2026-11-24), so a write that installs such a hook may pass unasked: prefer the default mode, or
  start auto-mode sessions with `--restricted`, where the classifier cannot approve those writes.
- **Approve in the browser** (the administrator's decision D142; slice WS-MV3b). Where the browser
  tools serve the same image — `manytalk serve --project --mcp`, `manytalk mcp --web-port <n>
  --token-file <file>`, or the plugin's `browser` option — every approval Claude asks for is listed
  in each tab too: a banner over the
  tools says how many wait, and **Approvals** shows each one with the dialog's text, the
  difference, how long it stays answerable and **Replace** and **Keep** (**Accept the files** and
  **Keep** for `checkpoint`'s accept; for a workspace a Claude Code session opened also **Replace,
  and don't ask again for this session**, whose grants the view lists under **Standing grants**,
  each with **Revoke**). Answer in either place; the first answer decides, and the
  other is passed over — Claude Code's dialog stays open until you answer it too, and its answer
  then only lets the call go on with the page's. The page's answer comes from a tab's own session,
  which the image checks, and a tab needs the page's token: no Claude Code hook and no MCP tool call
  of Claude's can give it, and no evaluation reaches the web server's sockets (each socket is held
  by the process that opened or accepted it). What the page adds is that: an answer no hook can
  give. What it does not add is a guarantee against an evaluation that sets out to subvert the
  image — code of Claude's running where the page's answer is taken (D143, above). **Keeping the
  token from Claude is your settings' part**: the plugin has no permissions of its own ([plugins
  reference](https://code.claude.com/docs/en/plugins-reference), read 2026-11-24), `manytalk mcp
  --web-port --token-file` writes the page's URL with its token to that file, and `serve`
  prints it in its serving line; with `--open` alone, the plugin's `browser` option among them, no
  file holds it, and only the launcher's command line shows it, for a moment. Start the server in
  a terminal of your own, never through
  Claude's shell, and deny Claude the token file and the shells in the settings the session runs
  under, as section 8 shows — for example `"Read(/path/to/page.url)"`, `"Bash"`, `"PowerShell"`
  under `permissions.deny` in the project's `.claude/settings.local.json`. Without such rules a
  Claude with a shell can read the token, open a tab of its own and answer there: the page then
  guards your approval against hooks that answer the dialog, not against the model. With
  **`--approve-in browser`** (on `manytalk mcp`,
  with `--web-port`, and on `serve --mcp`) the page's answer is the only yes: the dialog then
  offers `continue`, which waits up to a minute for your answer in the page, and `keep`, and a hook
  that answers the dialog can only decline. The dialog stays either way; the plugin's own server
  passes no `--approve-in` (its `browser` option serves a page, approving in either place), so the
  setting belongs in a project whose `.mcp.json` attaches to `serve --mcp`
  ([section 5](#5-attaching-to-a-running-image)) or starts `manytalk mcp` with `--web-port` or
  `--browser on` — an entry of its own, with the hooks of
  [section 5.1](#51-hooks-for-an-entry-of-your-own) and the plugin's server off for that project,
  so that the entry with `--approve-in browser` is the one that writes.

- **How it is asked.** On the call itself: under revision 2026-07-28 Claude Code's v2 runtime is
  answered with `input_required` and retries the call with your answer; in the legacy revisions the
  image sends `elicitation/create` while the call waits. `manytalk mcp --approval task` (and
  `serve --mcp --approval task`) answers such a write as an MCP task waiting for your answer
  instead — the documented path of Claude Code's MCP tasks —, during which the workspace's other
  writes and evaluations are refused `awaitingApproval`. Which of the two shows the dialog in your
  Claude Code is for the administrator's session to confirm; the default is the call.
- **Where no dialog can be shown** — a client that declares no elicitation (under `--approval
  task` too), or `claude -p`, which never answers one — nothing is written: the write is refused
  `approvalUnavailable`, or its question expires after ten minutes, and Claude tells you what it
  would change. Where the browser page serves the image, such a write is refused `approvalPending`
  instead, the approval waiting in the page under its number: Claude asks you to answer it there
  and then calls again with the same arguments, which finds your answer. An approval nobody
  answers expires after ten minutes, in the page too — and in the legacy revisions the image
  withdraws its question from Claude Code, whose dialog closes where it honours the withdrawal —,
  and the next call asks again.

**The watch task** (opt-in: the plugin's `watch` option, `on`; `manytalk mcp --watch on`). Where
Claude Code runs MCP tasks — its interactive terminal sessions, for the main conversation, on
revision 2026-07-28 —, `watch_changes` answers with a task that completes as soon as another
writer changes code the workspace depends on, or empty after ten minutes; the workflow skill keeps
one open per workspace. Its result tells Claude sooner, and an idle Claude starts on it — the
skill has it report the change and ask you what to do, never act on it unasked —, but it delivers
nothing: the notices still head the next reply, and the gate holds the next write either way.
Leave the option off if you make Claude wait for its calls — `CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS`
at `0`, or `CLAUDE_CODE_DISABLE_MCP_TASK_BACKGROUND` at `1` in `settings.json`'s `env` ([Claude
Code's MCP tasks](https://code.claude.com/docs/en/mcp#make-claude-wait-for-the-result-of-an-mcp-task)):
a watch task would then become a call Claude waits on, up to its ten minutes.

**Between turns.** Before each prompt the plugin's `UserPromptSubmit` hook calls the image's
`notices` with Claude Code's session id; for the workspaces that session opened
(`open_workspace`'s `client`, which the workflow skill passes) it adds a reminder of counts and
workspace numbers alone — "2 changes by other writers to code that workspace 3 depends on: call a
manytalk tool naming the workspace" —, nothing when nothing changed. The session id is a name the
model passes, not a credential: it chooses which workspaces are counted and, since D144, which
writer a workspace's changes are — a guard against mistakes, as the rest of this section, not
against a model that passes another session's id on purpose.

**What it does not cover.** Claude may act outside the image — a shell command, an edit of a file,
an answer to you — on what it read before a change it has not been told of yet; the watch task
narrows that window where Claude Code serves it. A subagent's calls get no MCP task. A call that
names no workspace registers and learns nothing, which is why the workflow skill names it on every
call. A second process on the project reads only (section 1).

**Files changed on disk** ([ADR-035 K.7, K.8](../maintain/adr/ADR-035-claude-code-mcp.md); the administrator's
decision D140, K7 (a); slice WS-MV5). The image knows each Tonel file as it last read, wrote or took
it in, and before every call — and every two seconds while a browser tab is connected — it looks at
the files (a directory listing and a size and time per file; a file that differs is read). A file
changed since — your hand edit, a `git checkout`, Claude Code's own `Edit` of a Tonel file, another
process — is a change of the writer **disk**, method by method: a workspace that read or watched a
changed method is told by a notice (`changed on disk by a file on disk`, with its source on disk;
the image's version is unchanged), `image_info` lists the file under `diverged`, and a write of the
class is refused (`conflict`, or under the change journal `filesChanged`) before any effect — the
file is never overwritten. A file put back as the image last read or wrote it — your edit undone, a
checkout back — is told by a notice marked `returned` (`returned on disk by a file on disk … back
to what the image last read or wrote there`; since slice WS-K45b): the change on disk is gone,
nothing is left to take in, and writes of it go through again; a file that no longer reads as
Tonel is told by a notice marked `unread` (fix the file, or restart from the files), which
`adopt_changes` never offers you. **`adopt_changes`** takes the
files' changes into the image: the image
asks you in the dialog of section 12, with each change's difference; on **adopt** the methods and
headers on disk are applied through the package manager, nothing written; on **keep** nothing.
A method changed both on disk and in the image takes the file's version unless Claude names it in
`keep`, which keeps the image's version and writes it over the file — the dialog shows which. After
it, Claude's next write over what came from disk asks you again, as over any other writer's work.
In the browser, a bar names the files and **Load from disk…** does the same on your click. A
package's `package.st` is taken in too (since slice WS-K45): its requirements and its comment
redefine the package, as `define_package` would, so that a requirement no package meets or a
requirement cycle is refused with the image's own words and the file left as it is, nothing half
applied; a `package.st` that differs in its formatting alone is no change. Not taken in, each said
in the reply: a package added or removed on disk (while its `package.st` differs, the package's
definition, change and removal are refused `conflict`), a change of a package's `#temporaries`,
`#classVariables` or `#globals`, which the build reads, and a file too large for a poll —
**Reconnect** or restart the server for those. In the browser,
**Edit package…** in the packages' menu edits the selected package's requirements and comment, a
change another writer made meanwhile opening the compare view as for a class (disabled for a package
of the kernel under a project).
Claude Code's `/rewind` of files is still section 11's `rewind_image`.

## 13. Kept true to the release: the check

**The rule** (ADR-035 H.5, as [the command line's page](../maintain/development.md#conventions) has its own): a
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
  arguments, within J.5's 5 seconds (slice WS-RJ1);
- **generated**: the workflow skill's `references/tools.md`, the evals' `mocks/image/_tools.json`
  and this page's table of section 7, between its `tools` comments, are the image's table's
  renderings;
- **examples**: every example a skill marks evaluates to what it shows, under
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

`--write` regenerates `tools.md`, `_tools.json`, this page's table, the scratch project's script
with every case's copy, and the agent mock's copy of the project's sources; commit what it
changes.

## 14. The evals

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
