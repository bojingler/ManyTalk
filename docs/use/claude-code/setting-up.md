# Setting up Claude Code with ManyTalk

*Part of [Developing applications with Claude Code](../claude-code.md), which has the short way. Here is what each step does, and
what differs on Windows.*

Claude Code talks to ManyTalk through a **plugin**, which comes with every ManyTalk. The plugin starts ManyTalk for your project,
teaches Claude the language, and tells the image when Claude has finished a turn.

## A fixed place for ManyTalk

Claude Code remembers where the plugin and the command are. So unpack ManyTalk in a place that stays, and let a link named
`current` point to the version that you use. Then a new version needs no new setup.

**macOS.** Put the version of your archive into the first line:

```sh
version=0.11.3
cd ~/Downloads
shasum -a 256 -c manytalk-$version-macos-arm64.tar.gz.sha256     # says OK
mkdir -p ~/manytalk ~/.local/bin
tar xzf manytalk-$version-macos-arm64.tar.gz -C ~/manytalk
ln -sfn manytalk-$version-macos-arm64 ~/manytalk/current
ln -sf ~/manytalk/current/manytalk ~/.local/bin/manytalk
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.zshrc
source ~/.zshrc
manytalk --version
```

If your browser downloaded the archive, macOS may refuse the program: [what to do](../installing.md#gatekeeper).

**Linux**, from 0.12 on: the same lines with `linux-x86_64` in place of `macos-arm64`, `sha256sum -c` in place of
`shasum -a 256 -c`, and your shell's own file in place of `~/.zshrc`, which is `~/.bashrc` for bash. Some distributions
have `~/.local/bin` in the path already.

**Windows**, in PowerShell:

```powershell
$version = '0.11.3'
cd $HOME\Downloads
(Get-FileHash .\manytalk-$version-windows-x86_64.zip -Algorithm SHA256).Hash -eq (Get-Content .\manytalk-$version-windows-x86_64.zip.sha256).Split(' ')[0]   # True
Unblock-File .\manytalk-$version-windows-x86_64.zip
New-Item -ItemType Directory -Force $HOME\manytalk | Out-Null
Expand-Archive .\manytalk-$version-windows-x86_64.zip -DestinationPath $HOME\manytalk
New-Item -ItemType Junction -Path $HOME\manytalk\current -Target $HOME\manytalk\manytalk-$version-windows-x86_64 | Out-Null
[Environment]::SetEnvironmentVariable('Path', "$HOME\manytalk\current;" + [Environment]::GetEnvironmentVariable('Path', 'User'), 'User')
```

Open a new PowerShell window; it finds `manytalk`. Windows may warn of a program that is not signed: [what to
do](../installing.md#smartscreen).

**From a checkout** of ManyTalk's sources, use `target/release/manytalk` as the command. It serves projects only; in a folder
without `project.st` it finds no image.

## A project

Claude Code works on a folder with a `project.st`. `manytalk new` makes one, with a package for your classes and one for their
tests:

```sh
manytalk new greetings
cd greetings
git init && git add . && git commit -m 'A new project'
```

Put it under git before Claude begins. Git then shows each change and can undo it. The folder `build/` is left out of git:
the image and the record of the session are there. [More about projects](../cli.md#application-projects).

On Windows, files may be saved with or without a byte-order mark, and with either kind of line end. A checkout that changes the line ends of every file is no change
to the image, and a save writes the line end that the file's first line has.

## The plugin

```sh
claude plugin marketplace add ~/manytalk/current/claude-code     # once on each computer
cd greetings
claude plugin install manytalk@manytalk --scope project \
  --config manytalk=manytalk --config watch=off --config browser=on --config writer=ClaudeMCP
```

On Windows the first line names `$HOME\manytalk\current\claude-code`, and the last command is written in one line.

`--scope project` records the plugin in the project's `.claude/settings.json`, so everybody who clones the project gets it. And
only there does an image start: with the plugin installed for you as a user, each session of Claude Code would start one,
whatever you work on.

### The four options

| Option | Usual value | What it does |
|---|---|---|
| `manytalk` | `manytalk` | the command that Claude Code starts. Give the whole path if it isn't found, such as `$HOME\manytalk\current\manytalk.exe` |
| `browser` | `off` | `on` opens ManyTalk's tools in your browser with each session, [on the image that Claude uses](shared-image.md#the-browser-beside-claude) |
| `writer` | `ClaudeMCP` | the name under which your sessions of Claude Code write. With one name for all, today's session may replace what yesterday's wrote without asking you. The word `session` makes each session [a writer of its own](permissions.md#who-counts-as-one-writer) |
| `watch` | `off` | `on` lets Claude hear of your changes while it does nothing, and tell you. Without it, Claude hears of them with its next step |

**On the command line, name all four.** Claude Code sets only the options that you name and doesn't fill in the others.
Without `manytalk` it has no command to start. To change them later, type `/plugin configure manytalk@manytalk` in a session;
they apply from the next session on.

Leave `watch` off if you have told Claude Code to wait for its tools (`CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS` at `0`, or
`CLAUDE_CODE_DISABLE_MCP_TASK_BACKGROUND` at `1`). Claude would stand still for up to ten minutes at a time.

## The first session

Start `claude` in the project, and type `/mcp`. It lists `plugin:manytalk:image`, connected. The first start builds the
image, which takes a second or two. If the list says *failed*, [look here](troubleshooting.md#the-server-doesnt-start).

Claude Code then asks before each tool that it uses. [Allow the ones that only read](permissions.md#allow-what-only-reads); that
spares you most of the questions.

Leave with `/exit`. Claude Code stops ManyTalk. On Windows it gives it only a moment for that: no written file is lost, but
the last lines of the transcript may be, and a change to several files may be half done. `git diff` shows it.

## A new version

Unpack the new archive beside the old one, and let `current` point to it:

```sh
ln -sfn manytalk-<new version>-macos-arm64 ~/manytalk/current
```

On Windows, remove the junction with `cmd /c rmdir "$HOME\manytalk\current"`, which leaves the old version in place, and make it
again. The next session uses the new version, its plugin included. The project's image is built afresh at each start, so there is
nothing to convert.
