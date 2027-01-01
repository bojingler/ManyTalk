# An entry of the project's own: more workers, the JIT

What section 11 of the skill writes when the user asks for more workers or the JIT: the server
entry and the copied hooks. The guide's page `docs/use/claude-code/shared-image.md` in the
ManyTalk release is the whole procedure, with the user's steps.

## The values, read before the plugin's server is turned off

| Value | Where to read it |
|---|---|
| the writer | `image_info`'s `writer` on the plugin's server: pass `--writer <it>`; `null` (the option's `session`): leave `--writer` out |
| the watch task | `image_info`'s `watch`: `true`, pass `--watch on`; `false`, leave it out |
| the project | `image_info`'s `project`: the name in `project.st` (`null` is the kernel image, no project) |
| the binary and `--browser` | the plugin's server's command line, read only: its pid is in `build/mcp.lock` (while it writes the project); `ps -o command= -p <pid>` on macOS and Linux, `(Get-CimInstance Win32_Process -Filter "ProcessId=<pid>").CommandLine` in PowerShell on Windows. It begins with the binary as the plugin started it, everything before ` mcp ` (a path with spaces is shown unquoted); pass `--browser on` where it shows `--browser on` |

Where a value cannot be read, ask the user. Never pass a value you guessed.

## The entry

Under `mcpServers` in the project's `.mcp.json`, beside what is there; where an entry of the
project's own already serves it, change its `args` instead:

```json
"manytalk": {
  "command": "manytalk",
  "args": ["mcp", "--project", "${CLAUDE_PROJECT_DIR:-.}", "--writer", "ClaudeMCP",
           "--workers", "4"],
  "timeout": 1560000
}
```

- `command`: the binary read above.
- `--workers N` or `--parallel`: the parallel executor, and with it the JIT, on by default where
  it compiles (macOS on Apple Silicon, Windows on x86_64); `"--jit", "off"` beside one of them only
  when the user wants the JIT off; `"--jit", "on"` is not needed, and given without either it is a
  usage error (the server does not start).
- `--writer`, `--watch on`, `--browser on` as read above.
- `${CLAUDE_PROJECT_DIR:-.}` is the form Claude Code's MCP page gives for a project's entry. If the
  new server's `image_info` answers `project` `null` or another project's name, write the
  project's absolute path instead.

## The hooks

The plugin's hooks name its own server alone. Copy them for `manytalk` into the project's
`.claude/settings.json`, merged into its `hooks` beside what is there (a `permissions` block stays
as it is); the inputs exactly as here:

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

They apply at once and fail without effect until `manytalk` connects.
