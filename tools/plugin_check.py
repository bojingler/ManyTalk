#!/usr/bin/env python3
"""Check the Claude Code plugin ``manytalk`` against the release it ships with (ADR-035 H.5; slice
WS-CC1).

The plugin lives in ``claude-code/``, a marketplace of one plugin (ADR-035 H.1):
``claude-code/.claude-plugin/marketplace.json`` and ``claude-code/plugins/manytalk/`` with its
``.claude-plugin/plugin.json``, ``.mcp.json``, ``skills/<name>/SKILL.md`` with ``references/``,
and ``evals/``. The check is the half of H.5's rule ("a change that adds, removes or changes a tool,
its arguments or results, a project option, or a language rule a skill states updates the skills
and ``docs/use/claude-code.md`` in the same change") that a tool can see:

- **manifests**: the three manifests read; their versions are the workspace's (``Cargo.toml``);
  the marketplace ``manytalk`` lists the one plugin ``manytalk`` at ``./plugins/manytalk``; the
  plugin's ``userConfig`` options ``manytalk`` (the binary), since slice WS-MV3 ``watch`` (``off``
  by default; ADR-035 K.4 item 5), since slice WS-CC3 ``browser`` (``off`` by default: the
  browser tools on a free port and the browser opened on them) and since slice WS-MV8 ``writer``
  (``ClaudeMCP`` by default: one writer name for all of one's Claude Code sessions, D146), and
  every ``${user_config.…}`` the server's configuration names; the server ``image`` starts ``mcp
  --project ${CLAUDE_PROJECT_DIR} --watch ${user_config.watch} --browser ${user_config.browser}
  --writer ${user_config.writer}``, and its
  ``timeout`` (a call's wall clock, milliseconds) exceeds the
  image's own stdio bound of a call and stays below Claude Code's stdio idle window (E.4, H.2);
- **layout**: no file or directory of ``claude-code/`` that a guard entry of ``.gitignore`` names
  (``.claude/``, ``.remember/``, ``CLAUDE.md``, ``plans/``), nothing but the manifest in a plugin's
  ``.claude-plugin/`` (H.1);
- **skills**: H.4's six skills, each ``SKILL.md`` with complete front matter — ``name`` its
  directory's, a ``description`` that with ``when_to_use`` stays within the listing's cut of 1 536
  characters —, under 500 lines, with ``references/``, every reference file linked from it; the
  ``workflow`` skill's ``allowed-tools`` exactly the image's read-only tools (D.6);
- **tools**: every tool a skill, ``docs/use/claude-code.md``, a page below it or an eval names is in the image's table,
  which ``manytalk mcp --list-tools`` prints from a fresh image — a name is an
  ``mcp__plugin_manytalk_image__<tool>`` anywhere, or an inline code span that is a snake_case word
  (``save_method``) outside fenced blocks, a few words of Claude Code's own aside
  (``NOT_TOOLS``); the commands' files too (``commands/*.md``) —, every hook of type ``mcp_tool``
  (``hooks/hooks.json``) calls the plugin's server, a tool of the table with that tool's arguments,
  within J.5's 5 seconds (slice WS-RJ1), every mock (``evals/mocks/image/<tool>.md``) mocks a tool
  of the table; ``workflow/references/tools.md`` is the table's rendering (``render_tools_md``),
  ``evals/mocks/image/_tools.json`` the listing as ``tools/list`` answers it; in
  ``docs/use/claude-code/tools.md``, the reference for people, every tool has its heading and under it a region
  with its arguments from the table (``render_reference``; ADR-035 G item 6), and the table of errors has every
  tag that the endpoint's sources send (``error_tags``), and no other;
- **allowed**: the list of tools that ``docs/use/claude-code/permissions.md`` proposes to allow is the tools that
  only read, and ``checkpoint``;
- **examples**: every Smalltalk example a skill marks to run evaluates under ``manytalk run
  --eval`` to the result it shows — a fenced block ```` ```smalltalk run ```` whose trailing lines
  ``"=> <line>"`` are its expected standard output (exit status 0), or ```` ```smalltalk refused
  ```` whose ``"=> <text>"`` lines must appear in standard error (exit status not 0) —, and every
  Tonel example (```` ```tonel ````) reads: ``manytalk inspect`` over a package of its own. A
  fenced block ```` ```tools run ```` is a session with the image's tools: each line
  ``<tool> {arguments}`` is called in a workspace of ``manytalk mcp --project`` over a copy of
  ``examples/shapes``, and the lines ``=> <line>`` after it are lines of the reply's text, in their
  order. An expected line that ends in ``…`` shows the beginning. ``tools/page_examples.py`` runs the examples
  of the pages for readers with the same functions;
- **instructions**: the server's instructions, as ``initialize`` answers them under ``--project``,
  within E.9's bound of 1 500 characters and whole (ending with the toolset), naming the plugin's
  ``manytalk:workflow`` skill; the server's resources and templates, which ``tools.md`` lists;
- **evals**: every case has a ``prompt.md`` (or ``case.yaml``) with known front matter and at least
  one grader of a known type; a case's scaffold script makes a project that builds with
  ``manytalk build --project`` (the scratch project of the real-server cases);
- **validate**: ``claude plugin validate --strict`` over the marketplace and over the plugin, only
  when the administrator opts in with ``MT_PLUGIN_VALIDATE=1``, and reported skipped otherwise —
  the integrator's ruling on H.5 (WS-CC1's notes): no agent and no automatic check runs ``claude``,
  even where it is installed.

Usage:
    python3 -B tools/plugin_check.py [--manytalk BIN] [--image IMG] [--kernel DIR] [--root DIR]
                                     [--write] [--static] [--jobs N]

``--manytalk`` defaults to ``target/debug/manytalk`` under the root; ``--image`` to a fresh image
built from ``--kernel`` (the root's ``corpus/``) into a scratch directory; ``--write`` regenerates
``tools.md``, ``_tools.json`` and the guide's tools region from the image before checking;
``--static`` runs the checks that need no binary alone. A ``--manytalk`` ending in ``.py`` runs
under this interpreter (the tests' stand-in). ``scripts/check.sh`` runs it in lane I, beside the
lint of the corpus.

Exit codes: 0 every check passed, 1 a check failed, 2 a bad argument or a missing binary.
Standard library only.
"""

from __future__ import annotations

import argparse
import concurrent.futures
import contextlib
import json
import os
import posixpath
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import tomllib
from dataclasses import dataclass, field
from pathlib import Path

import proctree

WINDOWS = os.name == "nt"

ROOT = Path(__file__).resolve().parent.parent
MARKETPLACE_DIR = Path("claude-code")
MARKETPLACE = MARKETPLACE_DIR / ".claude-plugin" / "marketplace.json"
PLUGIN_DIR = MARKETPLACE_DIR / "plugins" / "manytalk"
PLUGIN_JSON = PLUGIN_DIR / ".claude-plugin" / "plugin.json"
MCP_JSON = PLUGIN_DIR / ".mcp.json"
SKILLS_DIR = PLUGIN_DIR / "skills"
EVALS_DIR = PLUGIN_DIR / "evals"
MOCKS_DIR = EVALS_DIR / "mocks" / "image"
TOOLS_MD = SKILLS_DIR / "workflow" / "references" / "tools.md"
TOOLS_JSON = MOCKS_DIR / "_tools.json"
# The pages for people: the guide, the pages below it, and the one that lists every tool (REFERENCE).
GUIDE = Path("docs") / "use" / "claude-code.md"
GUIDE_PAGES = Path("docs") / "use" / "claude-code"
REFERENCE = GUIDE_PAGES / "tools.md"
PERMISSIONS = GUIDE_PAGES / "permissions.md"
# The recovery's plugin parts (ADR-035 J.5, J.7; slice WS-RJ1): the hooks and the command.
HOOKS = PLUGIN_DIR / "hooks" / "hooks.json"
COMMANDS_DIR = PLUGIN_DIR / "commands"
# J.5: a hook's limit, so that it never holds a turn up.
HOOK_TIMEOUT = 5
# The evals' scratch project: the example project of the repository, written into a run's empty
# workspace by every case's scaffold script, and the agent mock's copy of its sources.
SCRATCH_SOURCE = Path("examples") / "shapes"
SCAFFOLD = EVALS_DIR / "scratch-project.sh"
SERVER_MOCK = MOCKS_DIR / "_server.md"
SOURCES_BEGIN = ("<!-- sources: generated by tools/plugin_check.py --write from examples/shapes; "
                 "do not edit -->")
SOURCES_END = "<!-- /sources -->"
# What the reference has from the image (ADR-035 G item 6): under each tool's heading the region between
# these comments, its arguments; and the resources. What a tool is for and what it answers is written
# there for people, outside the regions.
TOOL_BEGIN = "<!-- tool: {name} -->"
TOOL_END = "<!-- /tool -->"
TOOL_REGION_RE = re.compile(r"<!-- tool: ([a-z_]+) -->\n(.*?)<!-- /tool -->", re.DOTALL)
RESOURCES_BEGIN = "<!-- resources -->"
RESOURCES_END = "<!-- /resources -->"
# The reference's table of errors holds every tag that these sources send, and no other.
ERROR_SOURCES = ("corpus/Mcp-Server/McpEndpoint.class.st", "corpus/Mcp-Server/McpWorkspace.class.st",
                 "corpus/Web-Tools/ToolSession.class.st")
ERROR_TAG_RE = re.compile(r"(?:\b[tT]ag: |'tag' put: )'([a-z][A-Za-z]+)'")
# Tags of the browser page's own operations, which no tool of an agent reaches.
PAGE_TAGS = {"answered", "ownConnection", "unknownOperation"}
ERROR_ROW_RE = re.compile(r"^\| ((?:`[a-zA-Z]+`(?:, )?)+) \|", re.MULTILINE)
# The permission page's list of what may run unasked: the tools that only read, checkpoint, and the
# proof from the files.
ALLOW_RE = re.compile(r"<!-- allow: .*?-->(.*?)<!-- /allow -->", re.DOTALL)
ALLOW_TOO = ("checkpoint",)

NAME = "manytalk"
SERVER = "image"
TOOL_PREFIX = f"mcp__plugin_{NAME}_{SERVER}__"
# The plugin's options and their defaults: the binary (H.2), since slice WS-MV3 the watch task
# (ADR-035 K.4 item 5: opt-in, off by default) and since slice WS-CC3 the browser tools opened
# beside Claude (`--browser on`: a free port, the default browser opened; off by default) and since
# slice WS-MV8 one writer name for all of one's Claude Code sessions (`--writer`, the administrator's
# decision D146: ClaudeMCP by default, empty for a writer per session), which the server's
# arguments hand to the image.
OPTIONS = {NAME: NAME, "watch": "off", "browser": "off", "writer": "ClaudeMCP"}
SERVER_ARGS = ["mcp", "--project", "${CLAUDE_PROJECT_DIR}", "--watch", "${user_config.watch}",
               "--browser", "${user_config.browser}", "--writer", "${user_config.writer}"]
# The writer option's word for a writer per Claude Code session (`--writer session`; the review of
# slice WS-MV8, m1): Claude Code may resolve a cleared option to its default, so the option's text
# must tell the user to type it.
PER_SESSION_WORD = "the word session"
# H.4's skills.
SKILLS = ("workflow", "language", "concurrency", "testing", "diagnostics", "converting")
# Claude Code's limits (its skills and MCP pages, ADR-035's sources): the skill listing cuts a
# description with its when_to_use at 1 536 characters; a SKILL.md stays under 500 lines; a stdio
# server's call idles out after 30 minutes. E.9's bound of the server's instructions.
DESCRIPTION_LIMIT = 1536
SKILL_LINES = 500
STDIO_IDLE_MS = 30 * 60 * 1000
INSTRUCTIONS_LIMIT = 1500
# The front matter keys Claude Code reads in a SKILL.md (its skills page).
SKILL_KEYS = {"name", "description", "when_to_use", "argument-hint", "arguments",
              "disable-model-invocation", "user-invocable", "allowed-tools", "disallowed-tools",
              "model", "effort", "context", "agent", "background", "hooks", "paths", "shell",
              "metadata", "license", "compatibility"}
# The keys of a userConfig option (strict: an unknown one keeps the plugin from loading).
USER_CONFIG_KEYS = {"type", "title", "description", "required", "default", "options", "multiple",
                    "sensitive", "min", "max"}
# Names Claude Code reserves for Anthropic's own plugins (the manifest reference).
RESERVED_PREFIXES = ("claude-", "anthropic-", "anthropics-", "cc-plugin-")
RESERVED_NAMES = {"claude", "anthropic", "anthropics", "claude-code", "claude-mods"}
# The eval format (Claude Code's plugin-evals page): prompt.md's front matter keys, the graders'.
PROMPT_KEYS = {"schema_version", "name", "description", "tags", "plugins", "runs",
               "expected_outcome", "model", "max_turns", "timeout_seconds", "allowed_tools",
               "append_system_prompt", "env"}
GRADER_TYPES = {"regex", "tool_used", "tool_order", "file_exists", "llm", "baseline"}
GRADER_KEYS = {"type", "weight", "arm", "pattern", "flags", "match", "target", "tool",
               "input_match", "min", "max", "before", "after", "path", "exists", "criteria",
               "focus", "baseline_file"}
MOCK_KEYS = {"type", "expect", "error", "abort_when", "tools"}
# Snake_case words of Claude Code's own that the guide and the evals name in code spans and that
# are no tool of the image. Keep it short: every other snake_case code span must be a tool.
NOT_TOOLS = {"user_config", "allowed_tools", "max_turns", "timeout_seconds", "tool_used",
             "tool_order", "file_exists", "input_match", "mock_calls", "last_message",
             "scaffold_script", "add_dirs", "schema_version", "expected_outcome",
             # Claude Code's hooks (slice WS-RJ1): a hook's type and the Stop input's field.
             "mcp_tool", "background_tasks",
             # MCP's own words (slice WS-MV3): the multi round-trip result's and a task's status,
             # and the hook input's field the notices hook passes.
             "input_required", "session_id"}

SNAKE_RE = re.compile(r"[a-z][a-z0-9]*(?:_[a-z0-9]+)+")
PREFIXED_RE = re.compile(re.escape(TOOL_PREFIX) + r"([A-Za-z0-9_*]+)")
FENCE_RE = re.compile(r"^(\s*)(`{3,}|~{3,})(.*)$")
CODE_SPAN_RE = re.compile(r"(`+)(.+?)\1")
LINK_RE = re.compile(r"\]\(([^)\s]+)\)")
EXPECT_RE = re.compile(r'^\s*"=> ?(.*)"\s*$')
CALL_RE = re.compile(r"([a-z][a-z0-9_]*) (\{.*\})")
WORKSPACE_VERSION_RE = re.compile(r"Toolset (\d+)\.\s*$")


@dataclass
class Report:
    """The checks' outcome: per check, its problems and a note."""

    results: list[tuple[str, list[str], str]] = field(default_factory=list)

    def add(self, check: str, problems: list[str], note: str = "") -> None:
        self.results.append((check, problems, note))

    @property
    def failed(self) -> bool:
        return any(problems for _, problems, _ in self.results)

    def print(self, out=None) -> None:
        out = out or sys.stdout
        for check, problems, note in self.results:
            if problems:
                print(f"plugin_check: {check}: FAILED", file=out)
                for problem in problems:
                    print(f"  {problem}", file=out)
            else:
                print(f"plugin_check: {check}: {note or 'ok'}", file=out)
        failed = sum(1 for _, problems, _ in self.results if problems)
        if failed:
            print(f"plugin_check: FAILED: {failed} of {len(self.results)} checks", file=out)
        else:
            print(f"plugin_check: all {len(self.results)} checks passed", file=out)


# --- Reading -------------------------------------------------------------------------------------

def read_json(root: Path, rel: Path, problems: list[str]) -> dict | None:
    path = root / rel
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError:
        problems.append(f"{rel}: missing")
        return None
    except json.JSONDecodeError as error:
        problems.append(f"{rel}: not JSON: {error}")
        return None
    if not isinstance(value, dict):
        problems.append(f"{rel}: not a JSON object")
        return None
    return value


def workspace_version(root: Path) -> str:
    """The workspace's version, ``[workspace.package] version`` of the root's Cargo.toml."""
    data = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
    return data["workspace"]["package"]["version"]


def guard_names(root: Path) -> set[str]:
    """The names the guard entries of ``.gitignore`` hold out of git: the block under its first
    comment that names Claude Code (decision D7), each entry's name without its slash."""
    names: set[str] = set()
    lines = (root / ".gitignore").read_text(encoding="utf-8").splitlines()
    inside = False
    for line in lines:
        text = line.strip()
        if text.startswith("#"):
            if inside:
                break
            inside = "claude code" in text.lower()
            continue
        if not text:
            if inside and names:
                break
            continue
        if inside:
            names.add(text.strip("/"))
    return names or {".claude", ".remember", "CLAUDE.md", "plans"}


def parse_front_matter(text: str) -> tuple[dict | None, str]:
    """The YAML front matter of a Markdown file and its body: the subset the plugin's files use —
    ``key: value`` (plain or quoted), folded and literal block scalars (``>-``, ``>``, ``|``),
    lists of ``- item`` and one level of nested ``key: value`` maps. None when the file does not
    begin with ``---``."""
    lines = text.split("\n")
    if not lines or lines[0].rstrip() != "---":
        return None, text
    try:
        end = next(i for i in range(1, len(lines)) if lines[i].rstrip() == "---")
    except StopIteration:
        return None, text
    return parse_yaml(lines[1:end]), "\n".join(lines[end + 1:])


def _scalar(value: str):
    value = value.strip()
    if len(value) >= 2 and value[0] == value[-1] and value[0] in "'\"":
        inner = value[1:-1]
        return inner.replace("''", "'") if value[0] == "'" else inner.replace('\\"', '"')
    if value.startswith("[") and value.endswith("]"):
        inner = value[1:-1].strip()
        return [_scalar(item) for item in inner.split(",")] if inner else []
    if value in ("true", "false"):
        return value == "true"
    if re.fullmatch(r"-?\d+", value):
        return int(value)
    return value


def parse_yaml(lines: list[str]) -> dict:
    """A mapping from the YAML subset of ``parse_front_matter``, also case.yaml's."""
    result: dict = {}
    i = 0
    while i < len(lines):
        line = lines[i]
        if not line.strip() or line.lstrip().startswith("#"):
            i += 1
            continue
        match = re.match(r"^([A-Za-z_][\w.-]*):\s*(.*)$", line)
        if not match or line[0].isspace():
            raise ValueError(f"cannot read the YAML line {line!r}")
        key, rest = match.group(1), match.group(2).strip()
        i += 1
        block: list[str] = []
        while i < len(lines) and (not lines[i].strip() or lines[i][0].isspace()):
            block.append(lines[i])
            i += 1
        while block and not block[-1].strip():
            block.pop()
        if rest in (">", ">-", "|", "|-"):
            body = [b.strip() for b in block]
            if rest.startswith(">"):
                paragraphs, current = [], []
                for b in body:
                    if b:
                        current.append(b)
                    else:
                        paragraphs.append(" ".join(current))
                        current = []
                paragraphs.append(" ".join(current))
                result[key] = "\n".join(p for p in paragraphs if p)
            else:
                result[key] = "\n".join(body)
        elif rest:
            result[key] = _scalar(rest)
        elif block and block[0].strip().startswith("- "):
            result[key] = [_scalar(b.strip()[2:]) for b in block if b.strip()]
        elif block:
            width = len(block[0]) - len(block[0].lstrip())
            result[key] = parse_yaml([b[width:] if len(b) >= width else b.strip() for b in block])
        else:
            result[key] = None
    return result


def fenced_blocks(text: str) -> list[tuple[str, str, int]]:
    """Every fenced code block: its info string, its body and the line it opens on (1-based)."""
    blocks = []
    lines = text.split("\n")
    i = 0
    while i < len(lines):
        match = FENCE_RE.match(lines[i])
        if not match:
            i += 1
            continue
        indent, fence, info = match.group(1), match.group(2), match.group(3).strip()
        start = i + 1
        body = []
        i += 1
        while i < len(lines):
            close = lines[i].strip()
            if close.startswith(fence[0] * len(fence)) and close.strip(fence[0]) == "":
                break
            line = lines[i]
            body.append(line[len(indent):] if line.startswith(indent) else line)
            i += 1
        blocks.append((info, "\n".join(body), start))
        i += 1
    return blocks


def prose(text: str) -> str:
    """The text outside fenced code blocks, its lines kept (blanked inside the blocks)."""
    out = []
    fence = None
    for line in text.split("\n"):
        match = FENCE_RE.match(line)
        if fence is None and match:
            fence = match.group(2)
            out.append("")
            continue
        if fence is not None:
            close = line.strip()
            if close.startswith(fence[0] * len(fence)) and close.strip(fence[0]) == "":
                fence = None
            out.append("")
            continue
        out.append(line)
    return "\n".join(out)


# --- The binary ----------------------------------------------------------------------------------

@dataclass
class Binary:
    """The manytalk binary the dynamic checks run (a ``.py`` stand-in under this interpreter)."""

    path: Path

    def command(self, *args: str) -> list[str]:
        if self.path.suffix == ".py":
            return [sys.executable, "-B", str(self.path), *args]
        return [str(self.path), *args]

    def run(self, *args: str, timeout: float = 120, cwd: Path | None = None,
            stdin: str | None = None) -> subprocess.CompletedProcess:
        """The command's run, its input and outputs as bytes on the pipes — UTF-8, line feeds
        alone, so that no platform's newline translation reaches ``manytalk mcp``'s lines — and
        handed back as text with the carriage returns of a ``\\r\\n`` dropped."""
        env = dict(os.environ)
        env.pop("MANYTALK_IMAGE", None)
        done = subprocess.run(self.command(*args), capture_output=True, timeout=timeout, cwd=cwd,
                              env=env, input=None if stdin is None else stdin.encode("utf-8"))
        def text(data: bytes) -> str:
            return data.decode("utf-8", errors="replace").replace("\r\n", "\n")
        return subprocess.CompletedProcess(done.args, done.returncode, text(done.stdout),
                                           text(done.stderr))


def resolve_binary(path: Path, *, windows: bool = WINDOWS) -> Path | None:
    """The binary a ``--manytalk`` path names: the file itself, or on Windows the file with one of
    ``PATHEXT``'s extensions — cargo writes ``target/debug/manytalk.exe``, which
    ``scripts/check.sh`` names ``./target/debug/manytalk`` as Git Bash runs it —, as
    ``proctree.command`` resolves a path; None when there is none."""
    if path.is_file():
        return path
    if windows:
        for ext in proctree.pathext():
            candidate = path.with_name(path.name + ext)
            if candidate.is_file():
                return candidate
    return None


def tool_listing(binary: Binary, image: Path) -> list[dict]:
    """``manytalk mcp --list-tools --image IMAGE``: the tool table, one definition a line."""
    done = binary.run("mcp", "--list-tools", "--image", str(image))
    if done.returncode != 0:
        raise RuntimeError(f"manytalk mcp --list-tools failed ({done.returncode}): "
                           f"{done.stderr.strip()[-500:]}")
    return [json.loads(line) for line in done.stdout.splitlines() if line.strip()]


def evaluate(binary: Binary, image: Path, source: str) -> str:
    done = binary.run("run", "--image", str(image), "--eval", source, timeout=60)
    if done.returncode != 0:
        raise RuntimeError(f"manytalk run --eval {source!r} failed: {done.stderr.strip()[-300:]}")
    return done.stdout.strip()


@dataclass
class ServerFacts:
    instructions: str
    resources: list[dict]
    templates: list[dict]
    version: str


def server_facts(binary: Binary, kernel: Path, scratch: Path) -> ServerFacts:
    """Start ``manytalk mcp --project`` over a scratch project, as the plugin's server starts, and
    read what a client reads first: ``initialize``'s instructions and the resources."""
    project = scratch / "plugin-check-project"
    (project / "src" / "PluginCheck").mkdir(parents=True, exist_ok=True)
    (project / "project.st").write_text(
        "\"The plugin check's scratch project (tools/plugin_check.py).\"\n"
        "Project {\n\t#name : 'PluginCheck',\n\t#sources : 'src'\n}\n", encoding="utf-8")
    (project / "src" / "PluginCheck" / "package.st").write_text(
        "\"An empty package.\"\nPackage {\n\t#name : #PluginCheck,\n"
        "\t#requires : [ #'Kernel-Objects' ]\n}\n", encoding="utf-8")
    requests = [
        {"jsonrpc": "2.0", "id": 1, "method": "initialize",
         "params": {"protocolVersion": "2025-11-25", "capabilities": {},
                    "clientInfo": {"name": "plugin_check", "version": "1"}}},
        {"jsonrpc": "2.0", "method": "notifications/initialized"},
        {"jsonrpc": "2.0", "id": 2, "method": "resources/list", "params": {}},
        {"jsonrpc": "2.0", "id": 3, "method": "resources/templates/list", "params": {}},
    ]
    stdin = "".join(json.dumps(r) + "\n" for r in requests)
    done = binary.run("mcp", "--project", str(project), "--kernel", str(kernel), stdin=stdin,
                      timeout=180)
    replies = {}
    for line in done.stdout.splitlines():
        if line.strip():
            message = json.loads(line)
            # A message with a method is the server's own question, such as its `ping` on Windows to
            # learn whether anybody still reads (ADR-035 C.3), and no reply.
            if "id" in message and "method" not in message:
                replies[message["id"]] = message
    if done.returncode != 0 or set(replies) != {1, 2, 3}:
        raise RuntimeError(f"manytalk mcp --project answered {sorted(replies)} with exit status "
                           f"{done.returncode}: {done.stderr.strip()[-500:]}")
    init = replies[1]["result"]
    return ServerFacts(instructions=init.get("instructions", ""),
                       resources=replies[2]["result"].get("resources", []),
                       templates=replies[3]["result"].get("resourceTemplates", []),
                       version=init.get("serverInfo", {}).get("version", ""))


# --- Rendering -----------------------------------------------------------------------------------

def _hints(definition: dict) -> str:
    annotations = definition.get("annotations", {})
    hints = [label for key, label in (("readOnlyHint", "read-only"),
                                      ("destructiveHint", "destructive"),
                                      ("idempotentHint", "idempotent"))
             if annotations.get(key)]
    return ", ".join(hints) or "—"


def _properties(definition: dict) -> list[tuple[str, dict, bool]]:
    """The arguments in a fixed order: the required ones as the schema lists them, then the
    optional ones by name."""
    schema = definition.get("inputSchema", {})
    properties = schema.get("properties", {})
    required = [name for name in schema.get("required", []) if name in properties]
    optional = sorted(name for name in properties if name not in required)
    return ([(name, properties[name], True) for name in required]
            + [(name, properties[name], False) for name in optional])


def _type(spec: dict) -> str:
    if "enum" in spec:
        return "one of " + ", ".join(f"`{value}`" for value in spec["enum"])
    kind = spec.get("type", "any")
    if kind == "array":
        return f"array of {_type(spec.get('items', {'type': 'object'}))}"
    if isinstance(kind, list):
        return " or ".join(kind)
    return kind


def _cell(text: str) -> str:
    return " ".join(text.split()).replace("|", "\\|")


def _tool_rows(listing: list[dict]) -> list[str]:
    """The tool table's rows, one a tool in the table's order: its name, its arguments (``?`` for
    an optional one), its hints and its title."""
    rows = []
    for definition in listing:
        args = ", ".join(f"`{name}`" + ("" if required else "?")
                         for name, _, required in _properties(definition)) or "—"
        rows.append(f"| `{definition['name']}` | {args} | {_hints(definition)} | "
                    f"{_cell(definition.get('title', ''))} |")
    return rows


def _resource_rows(resources: list[dict], templates: list[dict]) -> list[str]:
    rows = []
    for entry in [*resources, *templates]:
        uri = entry.get("uri") or entry.get("uriTemplate", "")
        what = entry.get("description") or entry.get("title", "")
        rows.append(f"| `{uri}` | {_cell(entry.get('name', ''))} | {_cell(what)} |")
    return rows


def render_tools_md(listing: list[dict], toolset: int, resources: list[dict],
                    templates: list[dict]) -> str:
    """``references/tools.md``: the image's tool table and resources, as this check renders them
    (``--write``)."""
    out = [
        f"# The image's tools (toolset {toolset})",
        "",
        "Generated by `python3 tools/plugin_check.py --write` from `manytalk mcp --list-tools` and",
        "the server's resources; do not edit it by hand. Read it for a tool's exact arguments.",
        f"Claude Code calls each tool `{TOOL_PREFIX}<tool>`. The hints are the tools' own",
        "annotations; none reaches beyond the image (`openWorldHint` false everywhere).",
        "",
        "| Tool | Arguments | Hints | What it does |",
        "|---|---|---|---|",
        *_tool_rows(listing),
    ]
    out += ["", "`?` marks an optional argument.", "", "## Each tool", ""]
    for definition in listing:
        out.append(f"### `{definition['name']}`")
        out.append("")
        out.append(_cell(definition.get("description", "")))
        out.append("")
        properties = _properties(definition)
        if properties:
            for name, spec, required in properties:
                qualifier = "required" if required else "optional"
                text = _cell(spec.get("description", ""))
                out.append(f"- `{name}` ({_type(spec)}; {qualifier}): {text}".rstrip())
        else:
            out.append("No arguments.")
        limit = definition.get("_meta", {}).get("anthropic/maxResultSizeChars")
        if limit:
            out.append(f"- Its result may hold up to {limit} characters "
                       "(`anthropic/maxResultSizeChars`).")
        out.append("")
    out += ["## Resources", "",
            "Read-only, for a person's `@` mention in Claude Code; an agent uses the tools.", "",
            "| URI | Name | What it holds |", "|---|---|---|",
            *_resource_rows(resources, templates)]
    out.append("")
    return "\n".join(out)


def render_tool(definition: dict) -> str:
    """A tool's region of the reference: what its annotations say of it, and its arguments."""
    lines = [TOOL_BEGIN.format(name=definition["name"]), f"*{_hints(definition)}*".replace("*—*", "*no hint*"), ""]
    for name, spec, required in _properties(definition):
        text = re.sub(r"^Optional(?:: |, )", "", _cell(spec.get("description", "")))
        text = "" if name == "workspace" else ": " + text[:1].upper() + text[1:]
        lines.append(f"- `{name}` ({_type(spec)}{', required' if required else ''}){text}")
    limit = definition.get("_meta", {}).get("anthropic/maxResultSizeChars")
    if limit:
        lines.append(f"- The answer may have up to {limit} characters.")
    return "\n".join([*lines, *([""] if len(lines) > 3 else []), TOOL_END])


def render_reference(current: str, listing: list[dict], resources: list[dict],
                     templates: list[dict]) -> tuple[str, list[str]]:
    """``docs/use/claude-code/tools.md`` with its regions rendered from the image, and what it lacks:
    each tool of the table has one region, under its own heading, and no other tool has one."""
    table = {definition["name"]: definition for definition in listing}
    found = TOOL_REGION_RE.findall(current)
    names = [name for name, _ in found]
    problems = [f"the tool {name!r} has no region ({TOOL_BEGIN.format(name=name)} … {TOOL_END})"
                for name in table if name not in names]
    problems += [f"the region of {name!r} stands there twice" for name in sorted(set(names)) if names.count(name) > 1]
    problems += [f"a region names {name!r}, which the image's table lacks" for name in names if name not in table]
    for match in TOOL_REGION_RE.finditer(current):
        headings = re.findall(r"^### `([a-z_]+)`$", current[:match.start()], re.MULTILINE)
        if not headings or headings[-1] != match.group(1):
            problems.append(f"the region of {match.group(1)!r} does not stand under its heading")
    text = TOOL_REGION_RE.sub(lambda match: render_tool(table[match.group(1)]) if match.group(1) in table
                              else match.group(0), current)
    begin, end = text.find(RESOURCES_BEGIN), text.find(RESOURCES_END)
    if begin < 0 or end < begin:
        return text, [*problems, f"the comments of its resources are missing ({RESOURCES_BEGIN} … {RESOURCES_END})"]
    rows = "\n".join(["", "| Address | What it holds |", "|---|---|",
                      *(f"| `{entry.get('uri') or entry.get('uriTemplate', '')}` | "
                        f"{_cell(entry.get('description') or entry.get('title', ''))} |" for entry in [*resources, *templates]), "", ""])
    return text[:begin + len(RESOURCES_BEGIN)] + "\n" + rows + text[end:], problems


def error_tags(root: Path) -> set[str]:
    """Every tag that an answer to an agent may begin with, read in the sources that send them."""
    tags: set[str] = set()
    for source in ERROR_SOURCES:
        if (root / source).is_file():
            tags |= set(ERROR_TAG_RE.findall((root / source).read_text(encoding="utf-8")))
    return tags - PAGE_TAGS


def render_tools_json(listing: list[dict]) -> str:
    """``evals/mocks/image/_tools.json``: the listing as ``tools/list`` answers it, so that the
    evals' mocked tools carry the image's descriptions and schemas."""
    return json.dumps({"tools": listing}, indent=1, ensure_ascii=False, sort_keys=True) + "\n"


def posix_order(paths, base):
    """``paths`` under ``base`` in the order POSIX sorts them, whatever the platform: by their parts
    relative to ``base``, compared case-sensitively. Windows' paths compare case-insensitively, so
    a plain ``sorted`` put ``package.st`` before ``Rect.class.st`` there, and every rendering of the
    scratch project differed from the committed one (0.6.0's Windows release gate)."""
    return sorted(paths, key=lambda path: path.relative_to(base).parts)


def scratch_files(root: Path) -> list[tuple[str, str]]:
    """The scratch project's files, ``examples/shapes`` relative to it, ``build/`` left out, in
    POSIX's order on every platform (``posix_order``)."""
    base = root / SCRATCH_SOURCE
    files = []
    for path in posix_order(base.rglob("*"), base):
        rel = path.relative_to(base)
        if path.is_file() and "build" not in rel.parts and path.name != ".DS_Store":
            files.append((rel.as_posix(), path.read_text(encoding="utf-8")))
    return files


def render_scaffold(root: Path) -> str:
    """``evals/scratch-project.sh``, and every case's copy: the scratch project written into the
    run's empty workspace, with a ``.gitignore`` and a first commit so that ``git diff`` shows what
    a run changed."""
    lines = [
        "#!/usr/bin/env bash",
        "# The evals' scratch project (ADR-035 H.5; slice WS-CC1): the example",
        "# project examples/shapes of the ManyTalk repository, written into the run's",
        "# empty workspace with a first commit, so that git diff shows a run's changes;",
        "# claude plugin eval runs it with --scaffold. Generated by",
        "# python3 tools/plugin_check.py --write: do not edit; every case's",
        "# scratch-project.sh is this file.",
        "set -euo pipefail",
    ]
    for rel, text in scratch_files(root):
        if "MANYTALK_EOF" in text:
            raise ValueError(f"{(SCRATCH_SOURCE / rel).as_posix()} holds the heredoc's delimiter")
        parent = posixpath.dirname(rel)
        if parent:
            lines.append(f"mkdir -p '{parent}'")
        lines.append(f"cat > '{rel}' <<'MANYTALK_EOF'")
        lines.append(text.rstrip("\n"))
        lines.append("MANYTALK_EOF")
    lines += [
        "if command -v git > /dev/null 2>&1; then",
        "    git init -q",
        "    git add -A",
        "    git -c user.name=eval -c user.email=eval@example.invalid \\",
        "        commit -q -m 'The scratch project'",
        "fi",
        "",
    ]
    return "\n".join(lines)


def render_server_mock(root: Path, current: str) -> str:
    """``_server.md`` with its sources region rendered from the scratch project's files."""
    begin = current.find(SOURCES_BEGIN)
    end = current.find(SOURCES_END)
    if begin < 0 or end < begin:
        raise ValueError(f"{SERVER_MOCK}: the markers of its sources region are missing")
    region = [SOURCES_BEGIN, ""]
    for rel, text in scratch_files(root):
        region += [f"### `{rel}`", "", "```text", text.rstrip("\n"), "```", ""]
    return current[:begin] + "\n".join(region) + current[end:]


def scaffold_cases(root: Path) -> list[Path]:
    """The cases whose case.yaml names the scratch project's script."""
    cases = []
    for case in eval_cases(root):
        config_path = case / "case.yaml"
        if not config_path.is_file():
            continue
        try:
            config = parse_yaml(config_path.read_text(encoding="utf-8").split("\n"))
        except ValueError:
            continue
        context = config.get("context")
        if isinstance(context, dict) and context.get("scaffold_script") == SCAFFOLD.name:
            cases.append(case)
    return cases


# --- The checks ----------------------------------------------------------------------------------

def check_manifests(root: Path, stdio_limit_seconds: int | None = None) -> tuple[list[str], str]:
    problems: list[str] = []
    version = workspace_version(root)
    market = read_json(root, MARKETPLACE, problems)
    plugin = read_json(root, PLUGIN_JSON, problems)
    mcp = read_json(root, MCP_JSON, problems)
    if market is not None:
        if market.get("name") != NAME:
            problems.append(f"{MARKETPLACE}: name {market.get('name')!r}, not {NAME!r}")
        if not (market.get("owner") or {}).get("name"):
            problems.append(f"{MARKETPLACE}: owner.name is required")
        if market.get("version") != version:
            problems.append(f"{MARKETPLACE}: version {market.get('version')!r}, not the "
                            f"workspace's {version!r} (Cargo.toml)")
        entries = market.get("plugins") or []
        if len(entries) != 1 or entries[0].get("name") != NAME:
            problems.append(f"{MARKETPLACE}: plugins must be the one entry {NAME!r}")
        elif entries[0].get("source") != f"./{PLUGIN_DIR.relative_to(MARKETPLACE_DIR).as_posix()}":
            problems.append(f"{MARKETPLACE}: the entry's source {entries[0].get('source')!r} is "
                            f"not './{PLUGIN_DIR.relative_to(MARKETPLACE_DIR).as_posix()}'")
        elif "version" in entries[0]:
            problems.append(f"{MARKETPLACE}: the entry sets a version; plugin.json's is the one")
    options: dict = {}
    if plugin is not None:
        name = str(plugin.get("name", ""))
        if name != NAME:
            problems.append(f"{PLUGIN_JSON}: name {name!r}, not {NAME!r}")
        if name.lower().startswith(RESERVED_PREFIXES) or name.lower() in RESERVED_NAMES:
            problems.append(f"{PLUGIN_JSON}: the name {name!r} is reserved by Claude Code")
        if plugin.get("version") != version:
            problems.append(f"{PLUGIN_JSON}: version {plugin.get('version')!r}, not the "
                            f"workspace's {version!r} (Cargo.toml)")
        for key in ("description",):
            if not plugin.get(key):
                problems.append(f"{PLUGIN_JSON}: {key} is required")
        if not (plugin.get("author") or {}).get("name"):
            problems.append(f"{PLUGIN_JSON}: author.name is required")
        options = plugin.get("userConfig") or {}
        if set(options) != set(OPTIONS):
            problems.append(f"{PLUGIN_JSON}: userConfig must hold the options {sorted(OPTIONS)} "
                            f"(the binary, H.2; the watch task, K.4 item 5; the browser tools, "
                            f"slice WS-CC3; the writer name, D146), not {sorted(options)}")
        for key, option in options.items():
            unknown = set(option) - USER_CONFIG_KEYS
            if unknown:
                problems.append(f"{PLUGIN_JSON}: userConfig.{key} has unknown keys "
                                f"{sorted(unknown)}")
            for required in ("type", "title", "description"):
                if not option.get(required):
                    problems.append(f"{PLUGIN_JSON}: userConfig.{key}.{required} is required")
        for key, default in OPTIONS.items():
            if (options.get(key) or {}).get("default") != default:
                problems.append(f"{PLUGIN_JSON}: userConfig.{key}.default must be {default!r}")
        writer_text = str((options.get("writer") or {}).get("description", ""))
        if "writer" in options and PER_SESSION_WORD not in writer_text:
            problems.append(f"{PLUGIN_JSON}: userConfig.writer.description must name "
                            f"{PER_SESSION_WORD!r}, the value for a writer per session "
                            f"(`--writer session`; D146)")
    if mcp is not None:
        servers = mcp.get("mcpServers") or {}
        if set(servers) != {SERVER}:
            problems.append(f"{MCP_JSON}: mcpServers must be the one server {SERVER!r}")
        server = servers.get(SERVER) or {}
        if server.get("command") != "${user_config.manytalk}":
            problems.append(f"{MCP_JSON}: command {server.get('command')!r}, not "
                            "'${user_config.manytalk}'")
        if server.get("args") != SERVER_ARGS:
            problems.append(f"{MCP_JSON}: args {server.get('args')!r}, not {SERVER_ARGS!r}")
        for reference in re.findall(r"\$\{user_config\.([A-Za-z0-9_]+)\}", json.dumps(mcp)):
            if reference not in options:
                problems.append(f"{MCP_JSON}: ${{user_config.{reference}}} names no userConfig "
                                "option")
        timeout = server.get("timeout")
        limit = stdio_limit_seconds if stdio_limit_seconds is not None else 1500
        if not isinstance(timeout, int):
            problems.append(f"{MCP_JSON}: timeout must be an integer of milliseconds (H.2)")
        elif not limit * 1000 < timeout < STDIO_IDLE_MS:
            problems.append(f"{MCP_JSON}: timeout {timeout} ms must exceed the image's stdio bound "
                            f"of a call, {limit} s, and stay below Claude Code's stdio idle "
                            f"window, {STDIO_IDLE_MS} ms (E.4, H.2)")
    return problems, f"ok (version {version})"


def check_layout(root: Path) -> tuple[list[str], str]:
    problems: list[str] = []
    guards = guard_names(root)
    base = root / MARKETPLACE_DIR
    if not base.is_dir():
        return [f"{MARKETPLACE_DIR}/: missing"], ""
    count = 0
    for path in sorted(base.rglob("*")):
        rel = path.relative_to(root)
        parts = rel.parts
        if _is_results(rel):
            continue
        count += 1
        for part in parts:
            if part in guards:
                problems.append(f"{rel.as_posix()}: a guard entry of .gitignore names {part!r} "
                                "(H.1): Claude Code's files never go in the plugin")
                break
        if ".claude-plugin" in parts and path.is_file():
            if rel not in (MARKETPLACE, PLUGIN_JSON):
                problems.append(f"{rel.as_posix()}: only the manifest goes in .claude-plugin/")
    return problems, f"ok ({count} paths, none a guard entry names: {', '.join(sorted(guards))})"


def _is_results(rel: Path) -> bool:
    """A run's output, ``evals/results/``, untracked (.gitignore)."""
    parts = rel.parts
    if "evals" not in parts:
        return False
    after = parts.index("evals") + 1
    return parts[after:after + 1] == ("results",)


def skill_files(root: Path) -> list[Path]:
    """Every Markdown file of the skills, SKILL.md first in each."""
    files = []
    for skill in SKILLS:
        directory = root / SKILLS_DIR / skill
        if (directory / "SKILL.md").is_file():
            files.append(directory / "SKILL.md")
        files += sorted((directory / "references").glob("*.md"))
    return files


def check_skills(root: Path, read_only: list[str] | None = None) -> tuple[list[str], str]:
    problems: list[str] = []
    directory = root / SKILLS_DIR
    present = sorted(p.name for p in directory.iterdir() if p.is_dir()) \
        if directory.is_dir() else []
    if sorted(SKILLS) != present:
        problems.append(f"{SKILLS_DIR}/: the skills are {present}, not H.4's {sorted(SKILLS)}")
    lines_total = 0
    for skill in SKILLS:
        path = directory / skill / "SKILL.md"
        rel = path.relative_to(root).as_posix()
        if not path.is_file():
            problems.append(f"{rel}: missing")
            continue
        text = path.read_text(encoding="utf-8")
        lines = text.count("\n") + (0 if text.endswith("\n") else 1)
        lines_total += lines
        if lines >= SKILL_LINES:
            problems.append(f"{rel}: {lines} lines; a SKILL.md stays under {SKILL_LINES} (H.4): "
                            "move detail to references/")
        try:
            front, body = parse_front_matter(text)
        except ValueError as error:
            problems.append(f"{rel}: the front matter does not read: {error}")
            continue
        if front is None:
            problems.append(f"{rel}: no front matter (--- on the first line)")
            continue
        unknown = set(front) - SKILL_KEYS
        if unknown:
            problems.append(f"{rel}: unknown front matter keys {sorted(unknown)}")
        if front.get("name") != skill:
            problems.append(f"{rel}: name {front.get('name')!r}, not its directory's {skill!r}")
        description = front.get("description")
        if not isinstance(description, str) or not description.strip():
            problems.append(f"{rel}: a description is required")
        else:
            listed = description + (" " + front["when_to_use"] if front.get("when_to_use") else "")
            if len(listed) > DESCRIPTION_LIMIT:
                problems.append(f"{rel}: the description with when_to_use is {len(listed)} "
                                f"characters; the listing cuts at {DESCRIPTION_LIMIT}")
        references = directory / skill / "references"
        if not references.is_dir() or not any(references.glob("*.md")):
            problems.append(f"{rel}: no references/ (H.4)")
        else:
            linked = {Path(target.split("#")[0]).as_posix() for target in LINK_RE.findall(body)}
            for reference in sorted(references.glob("*.md")):
                if f"references/{reference.name}" not in linked:
                    problems.append(f"{rel}: references/{reference.name} is not linked from it")
        allowed = front.get("allowed-tools")
        if skill == "workflow" and read_only is not None:
            listed = allowed if isinstance(allowed, list) \
                else str(allowed or "").replace(",", " ").split()
            expected = [TOOL_PREFIX + name for name in read_only]
            if sorted(listed) != sorted(expected):
                missing = sorted(set(expected) - set(listed))
                extra = sorted(set(listed) - set(expected))
                problems.append(f"{rel}: allowed-tools must be the image's read-only tools (D.6): "
                                f"missing {missing}, extra {extra}")
    return problems, f"ok ({len(SKILLS)} skills, {lines_total} lines of SKILL.md)"


def named_tools(text: str) -> list[tuple[str, int]]:
    """The tool names a Markdown text names, each with its line: every
    ``mcp__plugin_manytalk_image__<tool>``, and every inline code span outside fenced blocks that
    is a snake_case word."""
    names = []
    for number, line in enumerate(text.split("\n"), 1):
        for match in PREFIXED_RE.finditer(line):
            names.append((match.group(1), number))
    for number, line in enumerate(prose(text).split("\n"), 1):
        for match in CODE_SPAN_RE.finditer(line):
            content = match.group(2).strip()
            if SNAKE_RE.fullmatch(content) and content not in NOT_TOOLS:
                names.append((content, number))
    return names


def guide_files(root: Path) -> list[Path]:
    """The pages for people about Claude Code: the guide and those below it."""
    return [path for path in (root / GUIDE, *sorted((root / GUIDE_PAGES).glob("*.md"))) if path.is_file()]


def check_tools(root: Path, listing: list[dict]) -> tuple[list[str], str]:
    problems: list[str] = []
    table = {definition["name"] for definition in listing}
    files = skill_files(root)
    files += guide_files(root)
    if (root / EVALS_DIR).is_dir():
        files += sorted(p for p in (root / EVALS_DIR).rglob("*.md")
                        if not _is_results(p.relative_to(root)))
    if (root / COMMANDS_DIR).is_dir():
        files += sorted((root / COMMANDS_DIR).glob("*.md"))
    seen = set()
    for path in files:
        rel = path.relative_to(root).as_posix()
        text = path.read_text(encoding="utf-8")
        for name, line in named_tools(text):
            if name.endswith("*"):
                continue
            seen.add(name)
            if name not in table:
                problems.append(f"{rel}:{line}: names the tool {name!r}, which the image's table "
                                "lacks (manytalk mcp --list-tools)")
    arguments = {d["name"]: set(d.get("inputSchema", {}).get("properties", {})) for d in listing}
    problems += check_hook_tools(root, table, arguments)
    problems += check_mock_tools(root, table, arguments)
    problems += check_grader_arguments(root, arguments)
    return problems, f"ok ({len(table)} tools in the image, {len(seen & table)} named)"


def check_hook_tools(root: Path, table: set[str], arguments: dict[str, set[str]]) -> list[str]:
    """The plugin's hooks (ADR-035 J.5; slice WS-RJ1): ``hooks/hooks.json`` reads, and every hook
    of type ``mcp_tool`` calls the plugin's own server ``plugin:manytalk:image``, a tool of the
    image's table, with arguments of that tool alone, within J.5's 5 seconds."""
    path = root / HOOKS
    if not path.is_file():
        return []
    rel = path.relative_to(root).as_posix()
    try:
        config = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        return [f"{rel}: does not read as JSON: {error}"]
    events = config.get("hooks") if isinstance(config, dict) else None
    if not isinstance(events, dict):
        return [f"{rel}: no hooks object"]
    problems: list[str] = []
    server = f"plugin:{NAME}:{SERVER}"
    for event, matchers in events.items():
        for matcher in matchers if isinstance(matchers, list) else []:
            hooks = matcher.get("hooks") if isinstance(matcher, dict) else None
            for hook in hooks if isinstance(hooks, list) else []:
                if not isinstance(hook, dict) or hook.get("type") != "mcp_tool":
                    continue
                where = f"{rel}: {event}"
                if hook.get("server") != server:
                    problems.append(f"{where}: calls the server {hook.get('server')!r}, not "
                                    f"{server!r}")
                tool = hook.get("tool")
                if tool not in table:
                    problems.append(f"{where}: names the tool {tool!r}, which the image's table "
                                    "lacks (manytalk mcp --list-tools)")
                    continue
                given = hook.get("input") or {}
                unknown = sorted(set(given) - arguments.get(tool, set())) \
                    if isinstance(given, dict) else ["(not an object)"]
                if unknown:
                    problems.append(f"{where}: passes {unknown} to {tool!r}, which takes "
                                    f"{sorted(arguments.get(tool, set()))}")
                timeout = hook.get("timeout")
                if not isinstance(timeout, (int, float)) or not 0 < timeout <= HOOK_TIMEOUT:
                    problems.append(f"{where}: its timeout {timeout!r} is not within J.5's "
                                    f"{HOOK_TIMEOUT} seconds")
    return problems


def check_mock_tools(root: Path, table: set[str], arguments: dict[str, set[str]]) -> list[str]:
    """Every mock of the server mocks a tool of the image's table — a ``<tool>.md`` by its name,
    an agent mock ``_server.md`` by its ``tools:`` list —, and every argument a mock's ``expect:``
    guards is one of its tool's (the first segment of a dotted path)."""
    problems: list[str] = []
    base = root / EVALS_DIR
    for mocks in sorted(base.rglob("mocks")) if base.is_dir() else []:
        server = mocks / SERVER
        if not server.is_dir() or _is_results(mocks.relative_to(root)):
            continue
        for mock in sorted(server.glob("*.md")):
            rel = mock.relative_to(root).as_posix()
            try:
                front, _ = parse_front_matter(mock.read_text(encoding="utf-8"))
            except ValueError:
                continue  # check_evals reports it
            front = front or {}
            if mock.name == "_server.md":
                names = front.get("tools")
                names = names if isinstance(names, list) else []
                if not names:
                    problems.append(f"{rel}: an agent mock lists no tools:")
                for name in names:
                    if name not in table:
                        problems.append(f"{rel}: its tools: name {name!r}, which the image's table "
                                        "lacks")
                guarded = [names[0]] if len(names) == 1 else []
            elif mock.name.startswith("_"):
                continue
            elif mock.stem not in table:
                problems.append(f"{rel}: mocks {mock.stem!r}, which the image's table lacks")
                continue
            else:
                guarded = [mock.stem]
            expect = front.get("expect")
            if isinstance(expect, dict):
                for tool in guarded:
                    for key in expect:
                        if str(key).split(".")[0] not in arguments.get(tool, set()):
                            problems.append(f"{rel}: expect: guards {key!r}, which {tool} does "
                                            f"not take ({', '.join(sorted(arguments[tool]))})")
    return problems


INPUT_KEY_RE = re.compile(r'"([A-Za-z_][A-Za-z0-9_]*)"\\s\*:|"([A-Za-z_][A-Za-z0-9_]*)":')


def check_grader_arguments(root: Path, arguments: dict[str, set[str]]) -> list[str]:
    """Every argument a grader's ``input_match`` names — a ``"name"`` followed by a colon in the
    pattern — is one of the image tool's it grades."""
    problems: list[str] = []
    base = root / EVALS_DIR
    for grader in sorted(base.rglob("graders/*.md")) if base.is_dir() else []:
        rel = grader.relative_to(root)
        if _is_results(rel):
            continue
        try:
            front, _ = parse_front_matter(grader.read_text(encoding="utf-8"))
        except ValueError:
            continue  # check_evals reports it
        front = front or {}
        specs = [(front.get("tool"), front.get("input_match"))]
        for key in ("before", "after"):
            value = front.get(key)
            if isinstance(value, dict):
                specs.append((value.get("tool"), value.get("input_match")))
        for tool, pattern in specs:
            if not isinstance(tool, str) or not tool.startswith(TOOL_PREFIX):
                continue
            name = tool[len(TOOL_PREFIX):]
            if name not in arguments or not isinstance(pattern, str):
                continue  # an unknown tool is check_tools' problem
            for match in INPUT_KEY_RE.finditer(pattern):
                key = match.group(1) or match.group(2)
                if key not in arguments[name]:
                    problems.append(f"{rel.as_posix()}: input_match names the argument {key!r}, "
                                    f"which {name} does not take "
                                    f"({', '.join(sorted(arguments[name]))})")
    return problems


def check_generated(root: Path, listing: list[dict], facts: ServerFacts, toolset: int,
                    write: bool) -> tuple[list[str], str]:
    problems: list[str] = []
    for rel, text in ((TOOLS_MD, render_tools_md(listing, toolset, facts.resources,
                                                  facts.templates)),
                      (TOOLS_JSON, render_tools_json(listing))):
        path = root / rel
        if write:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text, encoding="utf-8", newline="\n")
        elif not path.is_file() or path.read_text(encoding="utf-8") != text:
            problems.append(f"{Path(rel).as_posix()}: not the rendering of the image's table: run "
                            "python3 tools/plugin_check.py --write")
    reference = root / REFERENCE
    if not reference.is_file():
        problems.append(f"{REFERENCE.as_posix()}: missing: the page for people that lists the tools (ADR-035 G item 6)")
    else:
        current = reference.read_text(encoding="utf-8")
        text, lacks = render_reference(current, listing, facts.resources, facts.templates)
        problems += [f"{REFERENCE.as_posix()}: {lack}" for lack in lacks]
        if write and text != current:
            reference.write_text(text, encoding="utf-8", newline="\n")
        elif text != current:
            problems.append(f"{REFERENCE.as_posix()}: a region is not the rendering of the image's table: run "
                            "python3 tools/plugin_check.py --write")
        listed = [tag for row in ERROR_ROW_RE.findall(text) for tag in re.findall(r"`([a-zA-Z]+)`", row)]
        sent = error_tags(root)
        problems += [f"{REFERENCE.as_posix()}: the error {tag!r} is not in its table" for tag in sorted(sent - set(listed))]
        problems += [f"{REFERENCE.as_posix()}: nothing sends the error {tag!r}" for tag in sorted(set(listed) - sent)]
    return problems, "written" if write else "ok (tools.md, _tools.json and the reference for people current)"


def check_allowed(root: Path, listing: list[dict]) -> tuple[list[str], str]:
    """The list that ``docs/use/claude-code/permissions.md`` proposes to allow: the tools that only read,
    ``checkpoint``, and no other tool."""
    page = root / PERMISSIONS
    region = ALLOW_RE.search(page.read_text(encoding="utf-8")) if page.is_file() else None
    if region is None:
        return [f"{PERMISSIONS.as_posix()}: missing, or without its list of allowed tools"], ""
    allowed = set(PREFIXED_RE.findall(region.group(1)))
    wanted = {d["name"] for d in listing if d.get("annotations", {}).get("readOnlyHint")}
    wanted |= {name for name in ALLOW_TOO if name in {d["name"] for d in listing}}
    return [f"{PERMISSIONS.as_posix()}: its list of allowed tools {what} {sorted(names)}"
            for what, names in (("lacks", wanted - allowed), ("has beside the reading ones", allowed - wanted))
            if names], f"ok ({len(allowed)} tools)"


def check_scratch(root: Path, write: bool) -> tuple[list[str], str]:
    """The scratch project's script, every case's copy and the agent mock's sources: renderings of
    ``examples/shapes``."""
    problems: list[str] = []
    try:
        script = render_scaffold(root)
        server_path = root / SERVER_MOCK
        server = render_server_mock(root, server_path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        return [str(error)], ""
    targets = [(SCAFFOLD, script)]
    targets += [((case / SCAFFOLD.name).relative_to(root), script) for case in scaffold_cases(root)]
    targets.append((SERVER_MOCK, server))
    for rel, text in targets:
        path = root / rel
        if write:
            path.write_text(text, encoding="utf-8", newline="\n")
            if path.suffix == ".sh":
                path.chmod(0o755)
        elif not path.is_file() or path.read_text(encoding="utf-8") != text:
            problems.append(f"{Path(rel).as_posix()}: not the rendering of "
                            f"{SCRATCH_SOURCE.as_posix()}: run python3 tools/plugin_check.py --write")
    verb = "written" if write else "ok"
    return problems, (f"{verb} (the scratch project's script, {len(targets) - 2} case copies and "
                      "the agent mock's sources)")


@dataclass
class Example:
    file: str
    line: int
    kind: str  # run, refused, tonel, tools
    source: str
    expected: list[str]


def examples_in(root: Path) -> list[Example]:
    """The examples the skills mark: ```smalltalk run```, ```smalltalk refused```, ```tonel```,
    ```tools run```."""
    found = []
    for path in [*skill_files(root), *guide_files(root)]:
        rel = path.relative_to(root).as_posix()
        for info, body, line in fenced_blocks(path.read_text(encoding="utf-8")):
            words = info.split()
            if words[:2] == ["smalltalk", "run"] or words[:2] == ["smalltalk", "refused"]:
                lines = body.rstrip("\n").split("\n")
                expected: list[str] = []
                while lines and EXPECT_RE.match(lines[-1]):
                    expected.insert(0, EXPECT_RE.match(lines.pop()).group(1).replace('""', '"'))
                found.append(Example(rel, line, words[1], "\n".join(lines).strip(), expected))
            elif words[:1] == ["tonel"]:
                found.append(Example(rel, line, "tonel", body, []))
            elif words[:2] == ["tools", "run"]:
                found.append(Example(rel, line, "tools", body, []))
    return found


def calls_in(body: str) -> list[tuple[str, dict, list[str]]]:
    """The calls of a ```tools run``` example: each tool, its arguments and the lines shown of its
    reply. ValueError for a line that is neither."""
    calls: list[tuple[str, dict, list[str]]] = []
    for line in body.split("\n"):
        call = CALL_RE.fullmatch(line.strip())
        if line.startswith("=>") and calls:
            calls[-1][2].append(line[2:].removeprefix(" "))
        elif call:
            calls.append((call.group(1), json.loads(call.group(2)), []))
        elif line.strip():
            raise ValueError(f"{line!r} is no call, `<tool> {{arguments}}`, and no `=> ` line")
    if not any(shown for _, _, shown in calls):
        raise ValueError("a `tools run` example shows no `=> ` line")
    return calls


def shows(reply: list[str], shown: list[str]) -> str | None:
    """The first of the lines ``shown`` that ``reply`` lacks after the ones before it, or None."""
    lines = iter(reply)
    for wanted in shown:
        if not any(same_output([line], [wanted]) for line in lines):
            return wanted
    return None


def run_calls(binary: Binary, kernel: Path, root: Path, example: Example,
              scratch: Path) -> str | None:
    """None when the image answers the calls of a ```tools run``` example as it shows. Each example
    has a server and a copy of the example project of its own, and one workspace, which every call
    is given that names none."""
    where = f"{example.file}:{example.line}"
    try:
        calls = calls_in(example.source)
    except ValueError as error:
        return f"{where}: {error}"
    slug = re.sub(r"[^A-Za-z0-9]+", "-", where)
    project = scratch / f"tools-{slug}"
    shutil.copytree(root / SCRATCH_SOURCE, project, ignore=shutil.ignore_patterns("build"))
    env = {key: value for key, value in os.environ.items() if key != "MANYTALK_IMAGE"}
    errors = scratch / f"tools-{slug}.err"
    with errors.open("wb") as stderr:
        server = subprocess.Popen(
            binary.command("mcp", "--project", str(project), "--kernel", str(kernel)),
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr, env=env)
    late = threading.Timer(180, server.kill)
    late.start()

    def call(number: int, tool: str, arguments: dict) -> dict:
        request = {"jsonrpc": "2.0", "id": number, "method": "tools/call", "params": {
            "name": tool, "arguments": arguments, "_meta": {
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientCapabilities": {}}}}
        server.stdin.write((json.dumps(request) + "\n").encode("utf-8"))
        server.stdin.flush()
        for line in server.stdout:
            message = json.loads(line)
            if message.get("id") == number:
                return message.get("result") or {"content": [{"text": json.dumps(message)}]}
        raise RuntimeError(f"manytalk mcp ended: {errors.read_text('utf-8', 'replace')[-400:]}")

    try:
        opened = call(1, "open_workspace", {})
        workspace = opened.get("structuredContent", {}).get("workspace")
        for number, (tool, arguments, shown) in enumerate(calls, start=2):
            reply = call(number, tool, {"workspace": workspace, **arguments})
            text = _normalise(reply["content"][0]["text"])
            missing = shows(text, shown)
            if missing is not None:
                return f"{where}: {tool} answered {text!r}, which lacks {missing!r}"
        return None
    except (RuntimeError, OSError, ValueError) as error:
        return f"{where}: {error}"
    finally:
        with contextlib.suppress(OSError):
            server.stdin.close()
        server.wait()
        late.cancel()
        server.stdout.close()


def _normalise(text: str) -> list[str]:
    lines = text.replace("\r\n", "\n").replace("\r", "\n").rstrip("\n").split("\n")
    return [line.rstrip() for line in lines]


def same_output(actual: list[str], expected: list[str]) -> bool:
    """Whether the lines are those an example shows. A line shown with `…` at its end is the
    beginning of the actual one. One shown with `, for example` at its end is the answer of one run,
    with times in it: every number may be another."""
    def same(line: str, shown: str) -> bool:
        shown = shown.rstrip()
        if shown.endswith(", for example"):
            return re.sub(r"\d+", "0", line) == re.sub(r"\d+", "0", shown.removesuffix(", for example"))
        return line == shown or (shown.endswith("…") and line.startswith(shown[:-1].rstrip()))
    return len(actual) == len(expected) and all(map(same, actual, expected))


def run_example(binary: Binary, image: Path, example: Example, scratch: Path,
                times: int = 1) -> str | None:
    """None when the example shows what the binary does, else the difference. A program's processes
    run at the same time, so an answer that depends on their order may be the one shown in most runs:
    an example that is evaluated runs up to ``times`` times, until one run differs."""
    if example.kind not in ("run", "refused"):
        return run_once(binary, image, example, scratch)
    for turn in range(1, times + 1):
        problem = run_once(binary, image, example, scratch)
        if problem:
            return problem if times == 1 else f"{problem} (run {turn} of {times})"
    return None


def run_once(binary: Binary, image: Path, example: Example, scratch: Path) -> str | None:
    """One run of an example: None when it shows what the binary does, else the difference."""
    where = f"{example.file}:{example.line}"
    if example.kind in ("run", "refused"):
        if not example.expected:
            return f"{where}: a `smalltalk {example.kind}` example shows no \"=> …\" line"
        if not example.source:
            return f"{where}: an example with nothing to evaluate"
        try:
            done = binary.run("run", "--image", str(image), "--eval", example.source, timeout=60)
        except subprocess.TimeoutExpired:
            return f"{where}: manytalk run --eval did not end within 60 s"
        if example.kind == "run":
            if done.returncode != 0:
                return (f"{where}: exit status {done.returncode}, not 0: "
                        f"{done.stderr.strip()[-400:]}")
            actual = _normalise(done.stdout) if done.stdout.strip() else []
            if not same_output(actual, example.expected):
                return f"{where}: printed {actual!r}, the example shows {example.expected!r}"
            return None
        if done.returncode == 0:
            return (f"{where}: evaluated (exit 0, {done.stdout.strip()!r}); the example shows it "
                    "refused")
        missing = [text for text in example.expected if text not in done.stderr]
        if missing:
            return (f"{where}: standard error lacks {missing!r}: {done.stderr.strip()[-400:]!r}")
        return None
    slug = re.sub(r"[^A-Za-z0-9]+", "-", f"{example.file}-{example.line}")
    package = scratch / f"tonel-{slug}"
    directory = package / "Example"
    directory.mkdir(parents=True, exist_ok=True)
    (directory / "package.st").write_text("Package { #name : #Example }\n", encoding="utf-8")
    match = re.search(r"#name\s*:\s*#?'?([A-Za-z0-9_]+)", example.source)
    stem = match.group(1) if match else "Example"
    extension = re.search(r"^\s*Extension\s*\{", example.source, re.MULTILINE)
    suffix = "extension.st" if extension else "class.st"
    (directory / f"{stem}.{suffix}").write_text(example.source + "\n", encoding="utf-8")
    done = binary.run("inspect", str(package), timeout=60)
    if done.returncode != 0:
        return f"{where}: the Tonel example does not read: {done.stderr.strip()[-400:]}"
    return None


def check_examples(root: Path, binary: Binary, image: Path, kernel: Path, scratch: Path,
                   jobs: int, times: int = 1) -> tuple[list[str], str]:
    examples = examples_in(root)

    def run(example: Example) -> str | None:
        if example.kind == "tools":
            return run_calls(binary, kernel, root, example, scratch)
        return run_example(binary, image, example, scratch, times)

    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, jobs)) as pool:
        results = list(pool.map(run, examples))
    problems = [result for result in results if result]
    counts = {kind: sum(1 for e in examples if e.kind == kind)
              for kind in ("run", "refused", "tonel", "tools")}
    return problems, (f"ok ({counts['run']} run, {counts['refused']} refused, "
                      f"{counts['tonel']} Tonel examples, {counts['tools']} of tool calls)")


def check_instructions(root: Path, facts: ServerFacts) -> tuple[list[str], str, int]:
    problems: list[str] = []
    text = facts.instructions
    match = WORKSPACE_VERSION_RE.search(text)
    toolset = int(match.group(1)) if match else 0
    if len(text) > INSTRUCTIONS_LIMIT:
        problems.append(f"the server's instructions are {len(text)} characters; E.9's bound is "
                        f"{INSTRUCTIONS_LIMIT}")
    if not match:
        problems.append("the server's instructions do not end with their toolset: cut, or changed "
                        f"(…{text[-80:]!r})")
    for skill in re.findall(rf"\b{NAME}:([a-z-]+)", text):
        if skill not in SKILLS or not (root / SKILLS_DIR / skill / "SKILL.md").is_file():
            problems.append(f"the server's instructions name the skill {NAME}:{skill}, which the "
                            "plugin lacks")
    if f"{NAME}:workflow" not in text:
        problems.append(f"the server's instructions do not name the {NAME}:workflow skill (E.9)")
    version = workspace_version(root)
    if facts.version != version:
        problems.append(f"the server's version is {facts.version!r}, the workspace's {version!r}")
    return problems, (f"ok ({len(text)} of {INSTRUCTIONS_LIMIT} characters under a project, "
                      f"toolset {toolset}, {len(facts.resources)} resources and "
                      f"{len(facts.templates)} templates)"), toolset


def eval_cases(root: Path) -> list[Path]:
    """The case directories: those under evals/ holding a prompt.md or a case.yaml."""
    base = root / EVALS_DIR
    if not base.is_dir():
        return []
    cases = set()
    for name in ("prompt.md", "case.yaml"):
        for path in base.rglob(name):
            rel = path.relative_to(root)
            if not _is_results(rel) and "mocks" not in rel.parts:
                cases.add(path.parent)
    return sorted(cases)


def check_evals(root: Path, binary: Binary | None, kernel: Path | None,
                scratch: Path | None) -> tuple[list[str], str]:
    problems: list[str] = []
    cases = eval_cases(root)
    if not cases:
        return [f"{EVALS_DIR}/: no eval case (H.5)"], ""
    scaffolds = 0
    scripts: list[Path] = []
    for case in cases:
        rel = case.relative_to(root).as_posix()
        front: dict = {}
        prompt = case / "prompt.md"
        if prompt.is_file():
            try:
                parsed, body = parse_front_matter(prompt.read_text(encoding="utf-8"))
            except ValueError as error:
                problems.append(f"{rel}/prompt.md: the front matter does not read: {error}")
                continue
            front = parsed or {}
            unknown = set(front) - PROMPT_KEYS
            if unknown:
                problems.append(f"{rel}/prompt.md: unknown front matter keys {sorted(unknown)}")
            if not body.strip():
                problems.append(f"{rel}/prompt.md: no prompt")
        config: dict = {}
        if (case / "case.yaml").is_file():
            try:
                config = parse_yaml((case / "case.yaml").read_text(encoding="utf-8").split("\n"))
            except ValueError as error:
                problems.append(f"{rel}/case.yaml: does not read: {error}")
                continue
            for key in ("schema_version", "name"):
                if key not in config:
                    problems.append(f"{rel}/case.yaml: {key} is required")
        graders = sorted((case / "graders").glob("*.md")) if (case / "graders").is_dir() else []
        if not graders and not config.get("graders"):
            problems.append(f"{rel}: no grader")
        for grader in graders:
            try:
                parsed, _ = parse_front_matter(grader.read_text(encoding="utf-8"))
            except ValueError as error:
                problems.append(f"{rel}/graders/{grader.name}: does not read: {error}")
                continue
            parsed = parsed or {}
            if parsed.get("type") not in GRADER_TYPES:
                problems.append(f"{rel}/graders/{grader.name}: type {parsed.get('type')!r} is not "
                                f"one of {sorted(GRADER_TYPES)}")
            unknown = set(parsed) - GRADER_KEYS
            if unknown:
                problems.append(f"{rel}/graders/{grader.name}: unknown keys {sorted(unknown)}")
        context = config.get("context")
        script = context.get("scaffold_script") if isinstance(context, dict) else None
        if script:
            if not (case / script).is_file():
                problems.append(f"{rel}/case.yaml: the scaffold script {script!r} is missing")
            elif script != SCAFFOLD.name:
                scripts.append(case / script)
    # The scratch project's script once (every case's copy is it: check_scratch), and any other.
    if binary is not None and kernel is not None and scratch is not None:
        for script_path in [root / SCAFFOLD, *scripts]:
            if not script_path.is_file():
                continue
            scaffolds += 1
            problem = run_scaffold(binary, kernel, script_path,
                                   scratch / f"scaffold-{scaffolds}")
            if problem:
                problems.append(f"{script_path.relative_to(root).as_posix()}: {problem}")
    for mocks in sorted((root / EVALS_DIR).rglob("mocks")):
        for mock in sorted(mocks.rglob("*.md")):
            if ".replay" in mock.parts or "fixtures" in mock.parts:
                continue
            try:
                parsed, _ = parse_front_matter(mock.read_text(encoding="utf-8"))
            except ValueError as error:
                problems.append(f"{mock.relative_to(root).as_posix()}: does not read: {error}")
                continue
            unknown = set(parsed or {}) - MOCK_KEYS
            if unknown:
                problems.append(f"{mock.relative_to(root).as_posix()}: unknown keys "
                                f"{sorted(unknown)}")
    note = f"ok ({len(cases)} cases"
    note += f", {scaffolds} scaffolded projects built)" if binary is not None else ")"
    return problems, note


def run_scaffold(binary: Binary, kernel: Path, script: Path, workspace: Path) -> str | None:
    """Run a case's scaffold script in an empty directory, as ``claude plugin eval --scaffold``
    runs it, and build the project it makes."""
    shutil.rmtree(workspace, ignore_errors=True)
    workspace.mkdir(parents=True)
    bash = proctree.which("bash")
    if shutil.which(bash) is None:
        return "no bash to run it"
    home = workspace.parent / f"{workspace.name}-home"
    home.mkdir(exist_ok=True)
    env = scaffold_env(home, workspace.parent)
    done = subprocess.run(proctree.args([bash, script.as_posix()], workspace), cwd=workspace,
                          env=env, capture_output=True, text=True, encoding="utf-8",
                          errors="replace", timeout=120)
    if done.returncode != 0:
        return f"exit status {done.returncode}: {done.stderr.strip()[-300:]}"
    if not (workspace / "project.st").is_file():
        return "made no project.st"
    built = binary.run("build", "--project", str(workspace), "--kernel", str(kernel), timeout=300)
    if built.returncode != 0:
        return f"manytalk build --project failed: {built.stderr.strip()[-400:]}"
    return None


def scaffold_env(home: Path, temporary: Path, *, windows: bool = WINDOWS,
                 environ: dict | None = None) -> dict:
    """A scaffold script's environment, as ``claude plugin eval`` gives one: the shell's ``PATH``,
    ``HOME`` the run's home directory, ``TMPDIR`` and ``TERM=dumb``, nothing else of the shell's.
    On Windows also what a Windows program needs to start and what Git Bash's ``git`` reads for
    the home — ``SYSTEMROOT``, ``WINDIR``, ``COMSPEC`` and ``PATHEXT`` passed on, ``USERPROFILE``
    the home, ``TEMP`` and ``TMP`` the temporary directory —, without which Winsock and the C
    runtime of the programs the script starts fail to initialise."""
    environ = os.environ if environ is None else environ
    env = {"PATH": environ.get("PATH", ""), "HOME": str(home), "TERM": "dumb",
           "TMPDIR": str(temporary)}
    if windows:
        upper = {key.upper(): value for key, value in environ.items()}  # Windows ignores case
        for name in ("SYSTEMROOT", "WINDIR", "COMSPEC", "PATHEXT"):
            if upper.get(name):
                env[name] = upper[name]
        env.update(USERPROFILE=str(home), TEMP=str(temporary), TMP=str(temporary))
    return env


def check_validate(root: Path) -> tuple[list[str], str]:
    if os.environ.get("MT_PLUGIN_VALIDATE") != "1":
        return [], ("skipped: MT_PLUGIN_VALIDATE=1 runs claude plugin validate --strict, the "
                    "administrator's opt-in (no automatic check runs claude)")
    claude = shutil.which("claude")
    if claude is None:
        return ["MT_PLUGIN_VALIDATE=1, and no claude on PATH"], ""
    problems = []
    for target in (MARKETPLACE_DIR, PLUGIN_DIR):
        done = subprocess.run([claude, "plugin", "validate", "--strict", str(root / target)],
                              capture_output=True, text=True, timeout=300)
        if done.returncode != 0:
            problems.append(f"claude plugin validate --strict {target}: exit status "
                            f"{done.returncode}: {(done.stdout + done.stderr).strip()[-800:]}")
    return problems, "ok (claude plugin validate --strict: the marketplace and the plugin)"


# --- Main ----------------------------------------------------------------------------------------

def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--manytalk", type=Path)
    parser.add_argument("--image", type=Path)
    parser.add_argument("--kernel", type=Path)
    parser.add_argument("--write", action="store_true")
    parser.add_argument("--static", action="store_true")
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--times", type=int, default=1,
                        help="how often each evaluated example runs (an order that is not sure shows then)")
    args = parser.parse_args(argv)
    root = args.root.resolve()
    report = Report()

    if args.static:
        for name, check in (("manifests", check_manifests), ("layout", check_layout),
                            ("skills", check_skills)):
            problems, note = check(root)
            report.add(name, problems, note)
        report.add("scratch", *check_scratch(root, args.write))
        problems, note = check_evals(root, None, None, None)
        report.add("evals", problems, note)
        report.add("validate", *check_validate(root))
        report.print()
        return 1 if report.failed else 0

    named = (args.manytalk or root / "target" / "debug" / "manytalk").resolve()
    binary_path = resolve_binary(named)
    if binary_path is None:
        print(f"plugin_check: no manytalk binary at {named} (build it, or give --manytalk; "
              "--static checks without it)", file=sys.stderr)
        return 2
    binary = Binary(binary_path)
    kernel = (args.kernel or root / "corpus").resolve()
    with tempfile.TemporaryDirectory(prefix="plugin-check-") as temporary:
        scratch = Path(temporary)
        image = args.image.resolve() if args.image else None
        if image is None:
            image = scratch / "kernel.mtimage"
            built = binary.run("build", str(kernel), "-o", str(image), timeout=600)
            if built.returncode != 0:
                print(f"plugin_check: building a fresh image failed: {built.stderr.strip()[-500:]}",
                      file=sys.stderr)
                return 2
        try:
            listing = tool_listing(binary, image)
            stdio_limit = int(evaluate(binary, image, "McpEndpoint stdioTimeoutMaximum"))
            facts = server_facts(binary, kernel, scratch)
        except (RuntimeError, ValueError, subprocess.TimeoutExpired) as error:
            print(f"plugin_check: the image did not answer: {error}", file=sys.stderr)
            return 2
        read_only = [d["name"] for d in listing if d.get("annotations", {}).get("readOnlyHint")]
        problems, note, toolset = check_instructions(root, facts)
        report.add("manifests", *check_manifests(root, stdio_limit))
        report.add("layout", *check_layout(root))
        report.add("skills", *check_skills(root, read_only))
        report.add("instructions", problems, note)
        report.add("generated", *check_generated(root, listing, facts, toolset, args.write))
        report.add("tools", *check_tools(root, listing))
        report.add("allowed", *check_allowed(root, listing))
        report.add("examples", *check_examples(root, binary, image, kernel, scratch,
                                                     args.jobs, args.times))
        report.add("scratch", *check_scratch(root, args.write))
        report.add("evals", *check_evals(root, binary, kernel, scratch))
        report.add("validate", *check_validate(root))
    report.print()
    return 1 if report.failed else 0


if __name__ == "__main__":
    sys.exit(main())
