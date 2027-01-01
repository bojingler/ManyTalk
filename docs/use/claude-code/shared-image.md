# One image for you and Claude

*Part of [Developing applications with Claude Code](../claude-code.md). For whoever wants to watch Claude, work beside it, or give
the image more processors.*

There are two ways to have the browser tools and Claude on the same image:

| | The browser beside Claude | A server of your own |
|---|---|---|
| Who starts the image | Claude Code, with each session | you, in a terminal |
| It ends | with the session | when you stop it |
| You set up | the option `browser` | a server and a file in the project |
| Processors | one | all but one |
| Several sessions of Claude Code can write | no | yes |

Take the first unless you need something from the second.

## The browser beside Claude

Set the plugin's option `browser` to `on` ([how](setting-up.md#the-four-options)). With the next session your browser opens with
[ManyTalk's tools](../web-tools.md). You see Claude's classes and methods appear, and you can change some yourself.

- Claude is *Claude, workspace 5* in every view. In **Processes** you see what it evaluates, and **Cancel…** ends it.
- If you have a method open that Claude changes, the browser keeps your text and [shows both](../web-tools/browser.md).
- If the image has to start anew, the tab reconnects by itself within seconds.

The page opens once in each session. If you closed the tab, its address is gone: start a new session.

On a computer that you share with others, leave the option off. For a moment, the other programs can see the address with
which your browser was started, and [the address is a key](../web-tools.md#the-address-is-a-key).

## A server of your own

Start the server in the project before you start `claude`. Any free port will do:

```sh
cd greetings
manytalk serve --project . --mcp --port 8796 --open
```

The server prints the address of the browser tools, and where it has put the key for Claude Code. Then tell Claude Code where the
server is, in a file `.mcp.json` in the project:

```json
{
  "mcpServers": {
    "manytalk": {
      "type": "http",
      "url": "http://127.0.0.1:8796/mcp",
      "headersHelper": "manytalk mcp header --port 8796"
    }
  }
}
```

The last line lets Claude Code ask for the key each time it connects, so no key is in the file, and you may commit it. To see
that it works, without showing the key:

```sh
manytalk mcp header --port 8796 | sed -E 's/Bearer [^"]+/Bearer <hidden>/'
```

```
{"Authorization": "Bearer <hidden>"}
```

Start `claude`. It asks once whether it may use the project's server (`claude mcp reset-project-choices` lets it ask again),
and `/mcp` then shows `manytalk`. Each session of Claude Code in this project now uses your image.

Three things are different from the plugin's own image:

- **The tools have another name**, `mcp__manytalk__evaluate` instead of `mcp__plugin_manytalk_image__evaluate`. What you
  [allowed](permissions.md#allow-what-only-reads) has to be allowed for this name too.
- **The plugin still starts its own image**, which now only reads, because your server writes the project. Turn it off for
  this project: select `plugin:manytalk:image` in `/mcp` and disable it. The guides for Claude stay. Its *hooks* then report
  an error at each turn; they are harmless. [Copy them](#the-hooks-for-your-own-entry) for your server.
- **Things happen side by side**, on several processors, and so in another order each time. If a mistake shows only
  sometimes, start the server with `--reference`: then everything happens in an order that repeats.

Stop the server with `stop` or **Stop server…**. When you start it again, the key is a new one: choose **Reconnect** in
`/mcp`. If `claude` was started first, its own image writes the project, and your server only reads. End the session, or wait
for it to end.

## The hooks for your own entry

A *hook* is something that Claude Code does by itself at certain moments. The plugin has two: at the end of each turn it
tells the image that a piece of work may be done, so that you can [go back to
it](changes-and-recovery.md#go-back-to-an-earlier-moment), and before each of your questions it asks whether somebody else
has changed something. They go to the plugin's own image alone. For an entry of your own, copy them into the project's
`.claude/settings.json`, with the name of your entry as `server`:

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

If the file has `hooks` or `permissions` already, put these beside them. Where the plugin's hooks and yours both run, nothing
is done twice: each speaks to its own image.

## More processors

The plugin's image uses one processor. If your program does several things at once, you may want to see it run on more, and
with compiled code. The plugin has no option for that. An entry of your own has: here Claude Code starts the image, as with
the plugin, but with your options.

**You can ask Claude for it**: "Run the image with four workers." It writes the entry and the hooks; the steps in `/mcp` are
yours.

1. **Commit first.** A new image is built from the files, and what only the old one holds is gone.
2. Write the entry into `.mcp.json`:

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

   `--parallel` in place of `--workers 4` takes all processors but one. The plugin's options don't reach this entry, so name
   them here: `--writer` with your name for it (leave it out if you chose `session`), `--watch on`, `--browser on`. If the
   command isn't found, give its whole path.
3. Copy [the hooks](#the-hooks-for-your-own-entry).
4. Turn `plugin:manytalk:image` off in `/mcp`. It would take the project before your entry can.
5. Start a new session. Claude Code asks whether it may use the new server. (**Reconnect** in `/mcp` does it too, if
   `manytalk` is in the list.)
6. Ask Claude what runs. `image_info` should say `executor` `parallel`, `workers` 4, the name of your project, and `readOnly`
   `null`.

If `readOnly` names a process instead, the image from before still runs and has the project: [what to
do](troubleshooting.md#the-project-is-read-only).

Compiled code runs on macOS with Apple Silicon and on Windows and Linux with x86-64; elsewhere the same program is interpreted.
`"--jit", "off"` turns it off. [What the options mean](../cli.md#2-the-runtime-options).

**Back to the plugin's image**: turn `manytalk` off in `/mcp`, remove the entry and the copied hooks, turn
`plugin:manytalk:image` on again, and start a new session.

## Other reasons for an entry of your own

The entry above takes every option of [`manytalk mcp`](../cli.md#mcp). You need one for

- a project in **another folder** than the one where you start `claude`: `--project <folder>`. Then nothing has to be turned off;
- the page's address **in a file**: `--web-port <n> --token-file <file>`, for a computer where no browser can be opened;
- approvals **in the browser alone**: [`--approve-in browser`](permissions.md#answer-in-the-browser-alone);
- an image that can only **be read**: [`--mcp-tools read`](permissions.md#an-image-that-claude-can-only-read).

Two images can't both write one project. So for the folder where you start `claude`, the plugin's image has to be off.
