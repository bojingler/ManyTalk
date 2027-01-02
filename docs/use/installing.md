# Installing ManyTalk

How to unpack the release archive on macOS, Windows and Linux, what the systems say to an unsigned program, and how
`manytalk` finds its image. To build from the sources instead, follow the [README](../../README.md#quickstart).

## The archive for macOS

ManyTalk 0.11 for macOS on Apple Silicon comes as `manytalk-0.11.3-macos-arm64.tar.gz`, with its SHA-256 beside
it, on the page of the repository's release `v0.11.3`. There is no installer, and nothing to build. In it are the program,
`manytalk`; the *image* `kernel.mtimage`, the file from which it loads all its classes; their sources in `corpus/`; and
these documents.

```sh
shasum -a 256 -c manytalk-0.11.3-macos-arm64.tar.gz.sha256   # "manytalk-0.11.3-macos-arm64.tar.gz: OK"
tar xzf manytalk-0.11.3-macos-arm64.tar.gz                   # unpacks into manytalk-0.11.3-macos-arm64/
cd manytalk-0.11.3-macos-arm64
xattr -dr com.apple.quarantine .                            # only if a browser downloaded the archive: see the Gatekeeper note
./manytalk --version                                        # manytalk 0.11.3 (image format 4, bytecode 2, runtime layout 16)
./manytalk run --eval '3 + 4'                               # 7 — the image is found next to the executable, no --image needed
./manytalk verify corpus kernel.mtimage                     # "ok: kernel.mtimage matches corpus": the image was built from these sources
./manytalk serve --open                                     # opens ManyTalk's tools in your web browser; type stop to stop
```

Then go on with [the first expression](../learn/01-the-first-expression.md).

### Gatekeeper

The archive is unsigned and not notarised. A copy that a browser downloaded carries macOS's quarantine attribute, and Gatekeeper
then refuses to run `manytalk` ("cannot be opened because the developer cannot be verified" or
"Apple could not verify …"). Either remove the attribute from the unpacked directory after checking
the digest — `xattr -dr com.apple.quarantine manytalk-0.11.3-macos-arm64`, the line above — or, after
the first refusal, allow it under System Settings › Privacy & Security ("Open Anyway") and run the
command again. A copy fetched with `curl` or `git`, or built from source as above, carries no
quarantine attribute.

## The archive for Windows

For Windows 11 on x86_64 it comes as `manytalk-0.11.3-windows-x86_64.zip`, with the
same contents (`manytalk.exe` in place of `manytalk`) and its SHA-256 beside it. The executable needs no Visual C++ Redistributable. In PowerShell:

```powershell
(Get-FileHash .\manytalk-0.11.3-windows-x86_64.zip -Algorithm SHA256).Hash -eq (Get-Content .\manytalk-0.11.3-windows-x86_64.zip.sha256).Split(' ')[0]   # True
Unblock-File .\manytalk-0.11.3-windows-x86_64.zip                           # only if a browser downloaded the archive: see the SmartScreen note
Expand-Archive .\manytalk-0.11.3-windows-x86_64.zip -DestinationPath .      # unpacks into manytalk-0.11.3-windows-x86_64\
cd manytalk-0.11.3-windows-x86_64
.\manytalk.exe --version                                                   # manytalk 0.11.3 (image format 4, bytecode 2, runtime layout 16)
.\manytalk.exe run --eval '3 + 4'                                          # 7
.\manytalk.exe verify corpus kernel.mtimage                                # "ok: kernel.mtimage matches corpus"
.\manytalk.exe serve --open                                                # opens ManyTalk's tools in your web browser; type stop to stop
```

Then go on with [the first expression](../learn/01-the-first-expression.md).

### SmartScreen

The archive is unsigned too. A browser marks a
file it downloaded, and Windows' own extraction passes the mark on to what it unpacks: started from
Explorer, SmartScreen may then say "Windows protected your PC" (More info, then Run anyway).
`Unblock-File` on the zip after checking its digest, the line above, removes the mark before the
extraction. With Smart App Control on, which a fresh installation of Windows 11 may have, Windows
refuses an unsigned program it does not know outright: the archive may then not run at all, and
the one way out is to turn Smart App Control off, which Windows may not let you turn back on
without reinstalling it.

### Quotes, characters and other processors

- **PowerShell:** put an expression in single quotes, and double those of a Smalltalk string inside:
  `.\manytalk.exe run --eval 'Transcript show: ''hi'''`. In Git Bash every command of these documents runs as written.
  `cmd.exe`, whose quotes are double, is not covered.
- **Characters:** a console shows any text. Text that PowerShell captures or pipes is decoded with
  `[Console]::OutputEncoding`, the console's code page unless you set it to UTF-8.
- **Windows on ARM64:** ManyTalk builds there from source and is not tested. The x86_64 archive under Windows' x64
  emulation is not supported.

## The archive for Linux

There is one from 0.12 on. 0.11 has none: until 0.12 is out, build ManyTalk from
[the sources](../../README.md#quickstart). The archive is for processors of the x86-64 kind (Intel, AMD) and is called
`manytalk-0.12.0-linux-x86_64.tar.gz`, with the same contents as macOS's and its SHA-256 beside it:

```sh
sha256sum -c manytalk-0.12.0-linux-x86_64.tar.gz.sha256      # "manytalk-0.12.0-linux-x86_64.tar.gz: OK"
tar xzf manytalk-0.12.0-linux-x86_64.tar.gz                  # unpacks into manytalk-0.12.0-linux-x86_64/
cd manytalk-0.12.0-linux-x86_64
./manytalk run --eval '3 + 4'                                # 7
./manytalk verify corpus kernel.mtimage                      # "ok: kernel.mtimage matches corpus"
./manytalk serve                                             # prints the address of ManyTalk's tools; type stop to stop
```

There is nothing to install. The archive is unsigned here too, and Linux doesn't ask about that, so check the digest.

**Which distributions?** All that have the C library glibc in version 2.28 (2018) or later. `ldd --version` names
yours. Debian has had it since 10, Ubuntu since 18.10, and Red Hat Enterprise Linux and its relatives since 8. Alpine
has another C library, and the program doesn't start there.

**What is missing on Linux:**

- **ARM processors.** ManyTalk may build there from source; nobody has tested it. It makes no machine code there and interprets, so that a
  loop that only calculates takes many times as long.
- **`serve --open`** opens the browser only where the system has a command `/usr/bin/open`, as Ubuntu's desktop does. Elsewhere
  it says that it couldn't: open the printed address yourself.
- **The long tests before a release.** They run on macOS and Windows. On Linux the
  [checks at GitHub](../maintain/development.md#the-checks-at-github) run for every change, and the archive is tried in four
  distributions.

**Does your program run compiled?** `./manytalk run --jit on --eval '3 + 4'` prints a line that begins with `the JIT is off` if the system
forbids it. SELinux can do that for a service, and so can a container with rules of its own. Docker's and systemd's usual ones allow it. ManyTalk then
interprets.

Then go on with [the first expression](../learn/01-the-first-expression.md).

## If you had 0.10 before

Rebuild your images. 0.11 reads image format 4 (runtime layout 16), where 0.10 wrote
format 3. Every command refuses an older image and names the remedy; none converts it, since the
sources can always rebuild it. Rebuild an image you keep with `manytalk build`, or `manytalk build
--project <dir>` for an application's, with the `corpus/` that comes with 0.11. A checkout's
`build/kernel.mtimage` counts too: in that directory it takes precedence over the archive's image, so
rebuild it or remove it. The commands with `--project` build the project's image afresh at every start and
need nothing. The [CHANGELOG](../../CHANGELOG.md) says what to change in a program.

## Where `manytalk` finds its image

`manytalk run`, `test` and `serve` find the image in this order: `--image`, `$MANYTALK_IMAGE`,
`build/kernel.mtimage` in the working directory, then `kernel.mtimage` next to the executable;
with none of them they build one into `build/kernel.mtimage` from `corpus/` in the working
directory or next to the executable. So `./manytalk` works from the unpacked directory and through
a symlink into your `PATH`, and a checkout's `build/kernel.mtimage` still wins inside the
repository. The archive also carries `claude-code/`, the marketplace of the Claude Code
plugin `manytalk`, which the guide installs from the unpacked directory, kept in a
stable place with `manytalk` linked into your `PATH`
([Developing applications with Claude Code](claude-code/setting-up.md#a-fixed-place-for-manytalk)).
An image is code — see [SECURITY.md](../../SECURITY.md) before running `manytalk` in a directory you do
not trust.
